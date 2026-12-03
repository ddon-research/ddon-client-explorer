//! Every model's dependency tree, resolved through the archive index alone: the model's place
//! in the archives, its material file, montage and effect file, and the material file's
//! textures, each node counted by edge and status; and Leo's models exported with the client
//! folder alone, every missing resource drawn at run time and every document valid.

use crate::model_gltf::scene;
use crate::support::{FamilyInfo, walked};
use ddon_cli::verify::{self, Files};
use ddon_cli::{Context, run};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, Reading, ResourceKey};
use ddon_client::dti;
use ddon_client::model::ModelFile;
use ddon_client::shader::Shader;
use ddon_client_fs::{
    ArchiveIndex, ClientArchives, ClientFolder, EFFECT_FILE, Origin, Resolver, Status,
    archive_paths, read_range,
};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo::NONE;

/// A node's edge kind, for the counts.
fn kind(edge: Option<&Edge>) -> &'static str {
    match edge {
        None => "model",
        Some(Edge::Material) => "material",
        Some(Edge::Effect) => "effect",
        Some(Edge::Montage) => "montage",
        Some(Edge::Texture { .. }) => "texture",
        Some(_) => "stage",
    }
}

/// The reason of a node's status, for the counts: the route, or why it is missing.
fn reason(origin: &Origin, unreadable: Option<&String>) -> String {
    match (origin, unreadable) {
        (_, Some(why)) => format!("unreadable: {}", why.chars().take(60).collect::<String>()),
        (Origin::Loose { .. }, _) => "loose".to_owned(),
        (Origin::OwnArchive { .. }, _) => "own archive".to_owned(),
        (Origin::Indexed { .. }, _) => "another archive".to_owned(),
        (Origin::RunTimeOnly { .. }, _) => "run-time only".to_owned(),
        (Origin::Absent { held_as, .. }, _) if held_as.is_empty() => "absent: no entry".to_owned(),
        (Origin::Absent { held_as, .. }, _) => format!("absent: held as {}", held_as.join("+")),
    }
}

/// The counts of a set of models' trees.
#[derive(Default)]
struct Tally {
    models: usize,
    /// Models the index does not hold as a model at a tail of their path.
    unplaced: Vec<String>,
    /// Nodes by edge kind, status and reason.
    nodes: BTreeMap<(&'static str, String, String), usize>,
    /// The models with a node absent or unreadable, by the missing node's class.
    incomplete: BTreeMap<String, Vec<String>>,
    /// The models with a montage at their path.
    montages: usize,
}

impl Tally {
    fn merge(mut self, other: Self) -> Self {
        self.models += other.models;
        self.unplaced.extend(other.unplaced);
        for (key, count) in other.nodes {
            *self.nodes.entry(key).or_default() += count;
        }
        for (class, models) in other.incomplete {
            self.incomplete.entry(class).or_default().extend(models);
        }
        self.montages += other.montages;
        self
    }
}

/// The class a key names, by name.
fn class(key: &ResourceKey) -> String {
    key.type_id().map_or_else(
        || "a native file".to_owned(),
        |type_id| {
            dti::class_of(type_id)
                .map_or_else(|| format!("0x{type_id:08x}"), |class| class.name.to_owned())
        },
    )
}

#[test]
#[ignore = "milestone: every model, through the index of every archive"]
fn every_model_s_dependencies_resolve_through_the_index() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let native = rom.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let shader = Shader::read(
        &std::fs::read(native.join(EFFECT_FILE)).expect("the effect file reads"),
        Layout::Pc,
    )
    .expect("the effect file parses");
    let effect = shader.effect().expect("an effect version with layouts");
    let started = Instant::now();
    let archives = archive_paths(&rom).expect("the archives list");
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let read = |archive: &Path, offset: u64, len: usize| read_range(&rom.join(archive), offset, len);
    let index = ArchiveIndex::build(&archives, &read, &cipher);
    let model_class = dti::type_id_of_class(ModelFile::CLASS).expect("rModel has a DTI id");
    let reading = Reading {
        layout: Layout::Pc,
        effect: Some(effect),
        objects: None,
    };
    let models: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| path.extension().is_some_and(|extension| extension == "mod"))
        .collect();
    let tally = models
        .par_iter()
        .map(|file| {
            let mut tally = Tally {
                models: 1,
                ..Tally::default()
            };
            let shown = file.strip_prefix(&rom).unwrap_or(file).display().to_string();
            let Some(holder) = index.find_file(file, model_class) else {
                tally.unplaced.push(shown);
                return tally;
            };
            let resolver = Resolver {
                native: Some(native.clone()),
                archives: Some(ClientArchives {
                    index: &index,
                    read: &read,
                    cipher: &cipher,
                    own: Some(index.archive_of(holder)),
                }),
                ..Resolver::default()
            };
            let key = ResourceKey::Path {
                type_id: model_class,
                path: holder.info.path_text(),
            };
            let tree = resolver.tree(&key, &reading);
            for placed in tree.walk() {
                let node = placed.node;
                let edge = kind(node.edge.as_ref());
                tally.montages += usize::from(edge == "montage");
                let status = format!("{:?}", node.status());
                let why = reason(&node.origin, node.unreadable.as_ref());
                *tally.nodes.entry((edge, status, why)).or_default() += 1;
                if matches!(node.status(), Status::Absent | Status::Unreadable) {
                    let models = tally.incomplete.entry(class(&node.key)).or_default();
                    models.push(format!("{shown}: {} {}", placed.path, node.key));
                }
            }
            tally
        })
        .reduce(Tally::default, Tally::merge);
    eprintln!(
        "conformance: dependencies: {} models, {} not placed in the index {:?}, {} with a \
         montage at their path, in {:.1} s",
        tally.models,
        tally.unplaced.len(),
        &tally.unplaced[..tally.unplaced.len().min(5)],
        tally.montages,
        started.elapsed().as_secs_f64()
    );
    let incomplete = report(&tally);
    assert_eq!(tally.unplaced, Vec::<String>::new());
    assert_eq!(incomplete, BTreeSet::new(), "{:?}", tally.incomplete.keys());
}

/// The counts' lines; the models with a node absent or unreadable.
fn report(tally: &Tally) -> BTreeSet<&str> {
    for ((edge, status, why), count) in &tally.nodes {
        eprintln!("conformance: dependencies: {edge}\t{status}\t{why}\t{count}");
    }
    let mut incomplete = BTreeSet::new();
    for (class, models) in &tally.incomplete {
        incomplete.extend(models.iter().map(|model| model.split(':').next().unwrap_or("")));
        eprintln!(
            "conformance: dependencies: {} nodes of {class} absent or unreadable, e.g. {:?}",
            models.len(),
            &models[..models.len().min(5)]
        );
    }
    eprintln!(
        "conformance: dependencies: {} of {} models with a node absent or unreadable",
        incomplete.len(),
        tally.models
    );
    incomplete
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

#[test]
#[ignore = "milestone: the index of every archive"]
fn leo_s_models_export_with_the_client_alone() {
    let Some((rom, _)) = walked() else {
        return;
    };
    let context = Context {
        client_from_env: ClientFolder::from_env(),
        is_dir: Path::is_dir,
        files: Files {
            walk: verify::walk,
            read: |path| std::fs::read(path),
        },
    };
    let folder = tempfile::tempdir().expect("a temporary folder");
    // The models export in parallel; their outcomes keep LEO's order.
    let exported: Vec<Exported> = LEO
        .par_iter()
        .enumerate()
        .map(|(at, model)| {
            let out = folder.path().join(format!("model_{at}.glb"));
            export_with_the_client(&context, &rom.join(model), &out, model)
        })
        .collect();
    let mut missing = BTreeSet::new();
    let mut completeness = Vec::new();
    let mut failures = Vec::new();
    for model in exported {
        missing.extend(model.missing);
        completeness.extend(model.completeness);
        failures.extend(model.failures);
    }
    eprintln!("conformance: Leo with --client alone: {completeness:#?}; missing {missing:?}");
    assert_eq!(failures, Vec::<String>::new());
    assert_eq!(
        missing,
        BTreeSet::from(["scr\\sky\\DDCube0_CM.rtex\trun-time only".to_owned()])
    );
}

/// One model exported with the client alone: what failed, the keys it reports missing and its
/// completeness lines.
#[derive(Default)]
struct Exported {
    failures: Vec<String>,
    missing: Vec<String>,
    completeness: Vec<String>,
}

/// The model `file` (`model` under `rom`) exported to `out` with `--strict --client`, its
/// document validated and its skin checked against the model.
fn export_with_the_client(context: &Context, file: &Path, out: &Path, model: &str) -> Exported {
    let mut exported = Exported::default();
    let args = [
        "ddon-client-explorer".to_owned(),
        "model".to_owned(),
        "export".to_owned(),
        file.display().to_string(),
        "--strict".to_owned(),
        "--out".to_owned(),
        out.display().to_string(),
        "--client".to_owned(),
    ];
    let mut output = Vec::new();
    let result = run(args, context, &mut output);
    let output = String::from_utf8(output).expect("UTF-8");
    if let Err(error) = &result {
        exported
            .failures
            .push(format!("{model}: {error}: {output}"));
    }
    for line in output.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        match fields.as_slice() {
            ["missing", _, key, why] => exported
                .missing
                .push(format!("{key}\t{}", why.split(':').next().unwrap_or(""))),
            ["completeness", counts] => exported.completeness.push(format!("{model}: {counts}")),
            _ => {}
        }
    }
    let Ok(document) = std::fs::read(out) else {
        exported.failures.push(format!("{model}: no document"));
        return exported;
    };
    if let Err(error) = gltf::Gltf::from_slice(&document) {
        exported
            .failures
            .push(format!("{model}: does not validate: {error}"));
    }
    let Ok(ModelFile::V210(read)) =
        ModelFile::read(&std::fs::read(file).expect("the model reads"), Layout::Pc)
    else {
        exported.failures.push(format!("{model}: does not read"));
        return exported;
    };
    let checked = scene::check(&document, &read, &BTreeMap::new(), model);
    if checked.joints_off != 0 || checked.outside != 0 {
        exported.failures.push(format!(
            "{model}: W · IBM is not I for {} joints, {} bind-pose positions outside the box",
            checked.joints_off, checked.outside
        ));
    }
    exported
}
