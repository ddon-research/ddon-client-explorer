//! Every texture path the client's material files name, looked up the way `model export` looks
//! it up: as a loose `.tex` under the folders above the material file, and through the archive
//! index with the model's own archive first. The routes are counted, the paths several archives
//! hold compared by content, and named models export with every texture found or drawn at run
//! time.

use crate::support::{FamilyInfo, walked};
use ddon_cli::model::{Container, Source, TextureOrigin, export};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::dti;
use ddon_client::material::Material;
use ddon_client::model::ModelFile;
use ddon_client::shader::Shader;
use ddon_client::deps::ResourceKey;
use ddon_client_fs::{
    ArchiveIndex, ClientArchives, EFFECT_FILE, Resolver, archive_paths, read_range,
};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::Instant;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo::NONE;

/// The client's archive index and how its archives read.
struct Client {
    rom: PathBuf,
    index: ArchiveIndex,
    cipher: Cipher,
    /// Each archive's path without its extension, lower-cased with `/`: the folder its entries
    /// extract to, which names the archive a loose file came from.
    by_folder: HashMap<String, PathBuf>,
}

impl Client {
    fn build(rom: &Path) -> Self {
        let started = Instant::now();
        let archives = archive_paths(rom).expect("the archives list");
        let cipher = Cipher::pc().expect("the PC key suits Blowfish");
        let read =
            |archive: &Path, offset: u64, len: usize| read_range(&rom.join(archive), offset, len);
        let index = ArchiveIndex::build(&archives, &read, &cipher);
        let collisions = index.collisions();
        eprintln!(
            "conformance: archive index: {} archives, {} records, {} ARCS files, {} unindexed, \
             {} key collisions {:?}, built in {:.1} s",
            index.archives().len(),
            index.records(),
            index.id_lists(),
            index.unindexed().len(),
            collisions.len(),
            &collisions[..collisions.len().min(5)],
            started.elapsed().as_secs_f64()
        );
        let by_folder = index
            .archives()
            .into_iter()
            .map(|archive| {
                (
                    folder_key(&archive.with_extension("")),
                    archive.to_path_buf(),
                )
            })
            .collect();
        Self {
            rom: rom.to_path_buf(),
            index,
            cipher,
            by_folder,
        }
    }

    fn read(&self, archive: &Path, offset: u64, len: usize) -> std::io::Result<Vec<u8>> {
        read_range(&self.rom.join(archive), offset, len)
    }

    /// The archive a loose file under `rom` was extracted from: the nearest folder above it
    /// that an archive extracts to.
    fn own_archive(&self, file: &Path) -> Option<&Path> {
        let relative = file.strip_prefix(&self.rom).ok()?;
        relative
            .ancestors()
            .skip(1)
            .find_map(|folder| self.by_folder.get(&folder_key(folder)))
            .map(PathBuf::as_path)
    }
}

fn folder_key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase()
}

/// The key of the texture at `path`.
fn texture_key(path: &str) -> ResourceKey {
    ResourceKey::of_class("rTexture", path).expect("rTexture has a DTI id")
}

/// The texture paths a material file's table names.
fn texture_paths(mrl: &Path) -> Option<BTreeSet<String>> {
    let bytes = std::fs::read(mrl).ok()?;
    let Ok(Material::V34(materials)) = Material::read(&bytes, Layout::Pc) else {
        return None;
    };
    Some(
        (0..materials.textures.len())
            .filter_map(|texture| materials.texture_path(texture))
            .map(|path| String::from_utf8_lossy(path.as_bytes()).into_owned())
            .filter(|path| !path.is_empty())
            .collect(),
    )
}

/// The counts of one route's outcomes.
#[derive(Default)]
struct Routes {
    loose: usize,
    own: usize,
    indexed: usize,
    run_time: usize,
    no_entry: usize,
    held_as: BTreeMap<String, usize>,
    examples: Vec<String>,
}

impl Routes {
    fn add(&mut self, origin: &TextureOrigin, path: &str) {
        match origin {
            TextureOrigin::Loose { .. } => self.loose += 1,
            TextureOrigin::OwnArchive { .. } => self.own += 1,
            TextureOrigin::Indexed { .. } => self.indexed += 1,
            TextureOrigin::RunTimeOnly { .. } => self.run_time += 1,
            TextureOrigin::Absent { held_as, .. } if held_as.is_empty() => {
                self.no_entry += 1;
                if self.examples.len() < 10 {
                    self.examples.push(path.to_owned());
                }
            }
            TextureOrigin::Absent { held_as, .. } => {
                *self.held_as.entry(held_as.join("+")).or_default() += 1;
            }
        }
    }

    fn merge(mut self, other: Self) -> Self {
        self.loose += other.loose;
        self.own += other.own;
        self.indexed += other.indexed;
        self.run_time += other.run_time;
        self.no_entry += other.no_entry;
        for (class, count) in other.held_as {
            *self.held_as.entry(class).or_default() += count;
        }
        self.examples.extend(other.examples);
        self.examples.truncate(10);
        self
    }

    fn absent(&self) -> usize {
        self.no_entry + self.held_as.values().sum::<usize>()
    }

    fn report(&self, name: &str, lookups: usize) {
        eprintln!(
            "conformance: texture paths, {name}: {lookups} lookups: {} loose, {} own archive, {} \
             another archive, {} run-time only, {} absent ({} no entry, held as {:?}); no entry \
             e.g. {:?}",
            self.loose,
            self.own,
            self.indexed,
            self.run_time,
            self.absent(),
            self.no_entry,
            self.held_as,
            self.examples
        );
    }
}

/// The lookups of a set of models: each route's counts and the distinct paths.
#[derive(Default)]
struct Tally {
    lookups: usize,
    /// The loose files under the folders above the material file alone.
    loose: Routes,
    /// The archive index alone, the model's own archive first.
    archives: Routes,
    /// The loose files, then the index, as `model export --client` looks.
    combined: Routes,
    /// The paths, lower-cased.
    distinct: BTreeSet<String>,
}

impl Tally {
    /// The lookups of the model at `model` and the material file beside it.
    fn of(client: &Client, model: &Path) -> Self {
        let mut tally = Self::default();
        let mrl = model.with_extension("mrl");
        let Some(textures) = texture_paths(&mrl) else {
            return tally;
        };
        let read = |archive: &Path, offset: u64, len: usize| client.read(archive, offset, len);
        let loose_only = Resolver {
            roots: mrl.ancestors().skip(1).map(Path::to_path_buf).collect(),
            ..Resolver::default()
        };
        let archives_only = Resolver {
            archives: Some(ClientArchives {
                index: &client.index,
                read: &read,
                cipher: &client.cipher,
                own: client.own_archive(model),
            }),
            ..Resolver::default()
        };
        for path in textures {
            tally.lookups += 1;
            let key = texture_key(&path);
            let before = loose_only.locate(&key);
            let after = archives_only.locate(&key);
            tally.loose.add(&before, &path);
            tally.archives.add(&after, &path);
            let both = if matches!(before, TextureOrigin::Loose { .. }) {
                &before
            } else {
                &after
            };
            tally.combined.add(both, &path);
            tally.distinct.insert(path.to_ascii_lowercase());
        }
        tally
    }

    fn merge(mut self, other: Self) -> Self {
        self.distinct.extend(other.distinct);
        Self {
            lookups: self.lookups + other.lookups,
            loose: self.loose.merge(other.loose),
            archives: self.archives.merge(other.archives),
            combined: self.combined.merge(other.combined),
            distinct: self.distinct,
        }
    }
}

#[test]
#[ignore = "milestone: every model, through the index of every archive"]
fn every_model_s_texture_paths_are_found_or_named_by_class() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let client = Client::build(&rom);
    let started = Instant::now();
    let models: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| path.extension().is_some_and(|extension| extension == "mod"))
        .collect();
    let tally = models
        .par_iter()
        .map(|model| Tally::of(&client, model))
        .reduce(Tally::default, Tally::merge);
    let lookups = tally.lookups;
    eprintln!(
        "conformance: texture paths: {} models, {lookups} lookups, {} distinct paths, in {:.1} s",
        models.len(),
        tally.distinct.len(),
        started.elapsed().as_secs_f64()
    );
    tally.loose.report("loose under rom (before)", lookups);
    tally.archives.report("the archive index alone", lookups);
    tally
        .combined
        .report("loose, then the index (after)", lookups);
    compare_holders(&client, &tally.distinct);
    assert_eq!(
        tally.archives.absent(),
        0,
        "texture paths the archives hold as no texture: {:?}, {:?}",
        tally.archives.held_as,
        tally.archives.examples
    );
}

/// The distinct texture paths several archives hold, and how many of those hold other content
/// in some archive.
fn compare_holders(client: &Client, distinct: &BTreeSet<String>) {
    let started = Instant::now();
    let Some(texture) = dti::type_id_of_class("rTexture") else {
        return;
    };
    let read = |archive: &Path, offset: u64, len: usize| client.read(archive, offset, len);
    let shared: Vec<&String> = distinct
        .iter()
        .filter(|path| client.index.holders(path, texture).len() > 1)
        .collect();
    let differ: Vec<String> = shared
        .par_iter()
        .filter(|path| {
            let holders = client.index.holders(path, texture);
            let contents: BTreeSet<Vec<u8>> = holders
                .iter()
                .filter_map(|holder| client.index.read_entry(holder, &read, &client.cipher).ok())
                .collect();
            contents.len() > 1
        })
        .map(|path| (*path).clone())
        .collect();
    eprintln!(
        "conformance: texture paths several archives hold: {} of {} distinct, {} with other \
         content in some archive (e.g. {:?}), compared in {:.1} s",
        shared.len(),
        distinct.len(),
        differ.len(),
        &differ[..differ.len().min(5)],
        started.elapsed().as_secs_f64()
    );
}

/// Leo's models (NPC n0005, look 00 and variant 01), each in its own archive.
const LEO: [&str; 15] = [
    "Human/obj/pl/pl000000/model/pl000000_00.mod",
    "edit/hr101003_mod/obj/hr/hr101003/model/hr101003.mod",
    "edit/bd110000_mod/obj/bd/bd110000/model/bd110000.mod",
    "armor/wb240000_00/obj/wb/wb240000/model/wb240000_00.mod",
    "armor/wl250000_00/obj/wl/wl250000/model/wl250000_00.mod",
    "armor/ab210000_00/obj/ab/ab210000/model/ab210000_00.mod",
    "armor/aa200000_00/obj/aa/aa200000/model/aa200000_00.mod",
    "armor/al230000_00/obj/al/al230000/model/al230000_00.mod",
    "armor/ac260000_00/obj/ac/ac260000/model/ac260000_00.mod",
    "wp/wp300014/obj/wp/wp300/wp300014/model/wp300014.mod",
    "wp/wp301010/obj/wp/wp301/wp301010/model/wp301010.mod",
    "armor/ac260007_00/obj/ac/ac260007/model/ac260007_00.mod",
    "wp/wp300010/obj/wp/wp300/wp300010/model/wp300010.mod",
    "wp/wp301001/obj/wp/wp301/wp301001/model/wp301001.mod",
    "armor/wb240010_00/obj/wb/wb240010/model/wb240010_00.mod",
];

/// Each texture route the export of the model at `model` (relative to `rom`) took, with the
/// client's archives alone and `own` as its archive.
fn exported_routes(
    client: &Client,
    model: &str,
    own: Option<&Path>,
) -> Vec<(String, TextureOrigin)> {
    let file = client.rom.join(model);
    let bytes = std::fs::read(&file).expect("the model reads");
    let model = match ModelFile::read(&bytes, Layout::Pc) {
        Ok(ModelFile::V210(model)) => Some(model),
        _ => None,
    }
    .expect("a version 210 model");
    let mrl = std::fs::read(file.with_extension("mrl")).expect("the material file reads");
    let materials = match Material::read(&mrl, Layout::Pc) {
        Ok(Material::V34(materials)) => Some(materials),
        _ => None,
    }
    .expect("a version 34 material file");
    let native = client
        .rom
        .parent()
        .map_or_else(PathBuf::new, Path::to_path_buf);
    let shader = Shader::read(
        &std::fs::read(native.join(EFFECT_FILE)).expect("the effect file reads"),
        Layout::Pc,
    )
    .expect("the effect file parses");
    let effect = shader.effect().expect("an effect version with layouts");
    let read = |archive: &Path, offset: u64, len: usize| client.read(archive, offset, len);
    let routes = Resolver {
        archives: Some(ClientArchives {
            index: &client.index,
            read: &read,
            cipher: &client.cipher,
            own,
        }),
        ..Resolver::default()
    };
    let texture = |path: &str| routes.lookup(&texture_key(path));
    let source = Source {
        model: &model,
        layout: Layout::Pc,
        effect,
        materials: Some(&materials),
        texture: &texture,
    };
    let exported = export(&source, Container::Glb, "model").expect("the model exports");
    exported
        .sidecar
        .materials
        .iter()
        .flat_map(|material| &material.textures)
        .filter_map(|texture| Some((texture.path.clone(), texture.origin.clone()?)))
        .collect()
}

#[test]
#[ignore = "milestone: the index of every archive"]
fn leo_s_models_find_every_texture_with_the_client_alone() {
    let Some((rom, _)) = walked() else {
        return;
    };
    let client = Client::build(&rom);
    let mut lookups = 0;
    let mut run_time = BTreeSet::new();
    let mut run_time_lookups = 0;
    let mut missing = Vec::new();
    for model in LEO {
        for (path, origin) in exported_routes(&client, model, None) {
            lookups += 1;
            match origin {
                TextureOrigin::OwnArchive { .. } | TextureOrigin::Indexed { .. } => {}
                TextureOrigin::RunTimeOnly { .. } => {
                    run_time_lookups += 1;
                    run_time.insert(path);
                }
                other => missing.push(format!("{model}: {path}: {other:?}")),
            }
        }
    }
    eprintln!(
        "conformance: Leo's {} models: {lookups} texture lookups, {run_time_lookups} run-time \
         only ({run_time:?}), {} missing",
        LEO.len(),
        missing.len()
    );
    assert_eq!(missing, Vec::<String>::new());
    assert_eq!(
        run_time,
        BTreeSet::from(["scr\\sky\\DDCube0_CM".to_owned()])
    );
}

#[test]
#[ignore = "milestone: the index of every archive"]
fn an_effect_model_finds_its_textures_in_its_archive_and_in_index_order() {
    let Some((rom, _)) = walked() else {
        return;
    };
    let client = Client::build(&rom);
    let own = Path::new("EM/EM010113.arc");
    let cm01 = "EM/EM010113/effect/mod/cm/m_cm01_00/m_cm01_00_00.mod";
    let cm03 = "EM/EM010113/effect/mod/cm/m_cm03_00/m_cm03_00_00.mod";
    for model in [cm01, cm03] {
        let routes = exported_routes(&client, model, Some(own));
        let missing: Vec<&(String, TextureOrigin)> = routes
            .iter()
            .filter(|(_, origin)| matches!(origin, TextureOrigin::Absent { .. }))
            .collect();
        eprintln!(
            "conformance: {model} with its archive {}: {} lookups, {} missing: {routes:?}",
            own.display(),
            routes.len(),
            missing.len()
        );
        assert_eq!(missing, Vec::<&(String, TextureOrigin)>::new());
    }
    let bm = "effect\\mod\\cm\\m_cm01_00\\m_cm01_00_00_BM";
    let texture = dti::type_id_of_class("rTexture").expect("rTexture has a DTI id");
    let holders: Vec<String> = client
        .index
        .holders(bm, texture)
        .iter()
        .map(|holder| client.index.archive_of(holder).display().to_string())
        .collect();
    let routes = exported_routes(&client, cm01, None);
    let found = routes
        .iter()
        .find(|(path, _)| path.eq_ignore_ascii_case(bm))
        .map(|(_, origin)| origin.clone());
    eprintln!(
        "conformance: {bm}: {} holders (first {:?}); without --arc: {found:?}",
        holders.len(),
        &holders[..holders.len().min(5)]
    );
    let first = holders.first().map(|archive| archive.replace('\\', "/"));
    assert!(
        matches!(&found, Some(TextureOrigin::Indexed { archive, .. }) if Some(archive) == first.as_ref()),
        "{found:?}"
    );
}
