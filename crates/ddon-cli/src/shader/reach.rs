//! `shader reach`: the entries of the root shader package's request table whose ids follow
//! from a client material and the draw states the game sets.
//!
//! Each material of every archive under `rom` is read in place, with its technique and states
//! as `rMaterial::load` sets them; each of its technique's passes is walked through
//! `request_words` under every draw state of the product [`draws::draws`] lists; and each
//! request's stage words, after each input-layout head the package lists and each render-target
//! encoding, give an id that the package's table holds or not. Prints the counts and the
//! requests reached of the table's, per technique and in all; with `--out`, writes
//! `reached.tsv`.

mod draws;
mod materials;

use super::thousands;
use crate::Failure;
use crate::inputs;
use clap::Args;
use ddon_client::Layout;
use ddon_client::container::{Archive, Cipher};
use ddon_client::core::Resource;
use ddon_client::shader::{Effect, Shader};
use ddon_client::shader_package::key::{RequestHead, States, request_words, shader_id};
use ddon_client::shader_package::{Package, ShaderPackage};
use draws::{Brdf, Writes};
use materials::{Collected, Info, Origin, Reader, Set, Tally};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The effect file, under the client folder.
const EFFECT_FILE: &str = "usershader/DDOShaderPackage.mfx";
/// The archive that holds the root shader package, under the client folder.
const PACKAGE_ARCHIVE: &str = "sa/DX9/root.arc";
/// The render-target encodings a request's head takes: six bits.
const ENCODINGS: u32 = 64;

/// The arguments of `shader reach`.
#[derive(Args, Debug)]
pub(super) struct ReachArgs {
    /// The client's `nativePC` folder.
    native: PathBuf,
    /// The folder `reached.tsv` goes to: each reached request's id, technique, the first
    /// material file that reaches it and the technique's pass, sorted by id.
    #[arg(long)]
    out: Option<PathBuf>,
    /// The threads the walk runs on.
    #[arg(long, default_value_t = 4)]
    jobs: usize,
}

pub(super) fn run(args: &ReachArgs, out: &mut impl Write) -> Result<(), Failure> {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(args.jobs.max(1))
        .build()
        .map_err(|error| Failure::Refused(format!("--jobs {}: {error}", args.jobs)))?;
    let effect = read_effect(&args.native.join(EFFECT_FILE))?;
    let package = read_root_package(&args.native.join(PACKAGE_ARCHIVE))?;
    let (collected, reached) = pool.install(|| {
        let collected = Reader::new(&effect)?.collect(&args.native.join("rom"))?;
        let reached = Walk::new(&effect, &package, &collected).reached();
        Ok::<_, Failure>((collected, reached))
    })?;
    print_tally(&collected, out)?;
    let sets: Vec<(&Set, &Origin)> = collected.sets.iter().collect();
    let mut by_technique: BTreeMap<String, (BTreeSet<u64>, usize)> = BTreeMap::new();
    for (set, origin) in &sets {
        by_technique
            .entry(effect.name_of(set.technique))
            .or_default()
            .1 += origin.materials;
    }
    for hit in reached.values() {
        let technique = effect.name_of(sets[hit.set].0.technique);
        by_technique.entry(technique).or_default().0.insert(hit.id);
    }
    for (technique, (ids, materials)) in &by_technique {
        writeln!(
            out,
            "reached\t{technique}\t{}\tof materials\t{}",
            thousands(ids.len()),
            thousands(*materials)
        )?;
    }
    writeln!(out, "reached {} of {}", reached.len(), package.tables.len())?;
    if let Some(folder) = &args.out {
        let path = folder.join("reached.tsv");
        inputs::write(&path, listing(&effect, &sets, &reached).as_bytes())
            .map_err(Failure::Output)?;
        writeln!(out, "wrote {}", path.display())?;
    }
    Ok(())
}

fn print_tally(collected: &Collected, out: &mut impl Write) -> Result<(), Failure> {
    let Tally {
        archives,
        unread_archives,
        files,
        unread_files,
        materials,
        unnamed,
        texture_states,
        texture_found,
        texture_missing,
        texture_default,
        texture_lookup,
    } = collected.tally;
    writeln!(
        out,
        "archives {} (unread {unread_archives}), material files {} (unread {unread_files}), \
         materials {} (no technique {unnamed}), distinct sets {}",
        thousands(archives),
        thousands(files),
        thousands(materials),
        thousands(collected.sets.len())
    )?;
    writeln!(
        out,
        "texture states {}: found in the archive {}, missing {}, shader default {}, lookup {}",
        thousands(texture_states),
        thousands(texture_found),
        thousands(texture_missing),
        thousands(texture_default),
        thousands(texture_lookup)
    )?;
    Ok(())
}

/// `reached.tsv`: a header, then each reached request's id, technique, material file and
/// pass, by id.
fn listing(effect: &Effect, sets: &[(&Set, &Origin)], reached: &BTreeMap<u64, Hit>) -> String {
    let mut text = String::from("request\ttechnique\tmaterial\tpass\n");
    for hit in reached.values() {
        let (set, origin) = sets[hit.set];
        let _ = writeln!(
            text,
            "{:016x}\t{}\t{}\t{}",
            hit.id,
            effect.name_of(set.technique),
            origin.path,
            hit.pass
        );
    }
    text
}

fn read_effect(path: &Path) -> Result<Effect, Failure> {
    let bytes = std::fs::read(path).map_err(Failure::Input)?;
    let shader = Shader::read(&bytes, Layout::Pc)
        .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))?;
    shader.effect().cloned().ok_or_else(|| {
        Failure::Refused(format!(
            "{}: an effect file of this version is kept as bytes",
            path.display()
        ))
    })
}

/// The shader package in the archive at `path` whose entry is named `root`.
fn read_root_package(path: &Path) -> Result<Package, Failure> {
    let refused = |why: String| Failure::Refused(format!("{}: {why}", path.display()));
    let bytes = std::fs::read(path).map_err(Failure::Input)?;
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    let Archive::Resources(archive) =
        Archive::read(&bytes, &cipher).map_err(|error| refused(error.to_string()))?
    else {
        return Err(refused("not an archive of resources".to_owned()));
    };
    let entry = archive
        .entries
        .iter()
        .find(|entry| entry.info().path_text().rsplit('\\').next() == Some("root"))
        .ok_or_else(|| refused("no shader package `root`".to_owned()))?;
    let data = entry
        .inflate()
        .map_err(|error| refused(error.to_string()))?
        .data;
    let package =
        ShaderPackage::read(&data, Layout::Pc).map_err(|error| refused(error.to_string()))?;
    package
        .package()
        .cloned()
        .ok_or_else(|| refused("a package of this version is kept as bytes".to_owned()))
}

/// A request the table holds: its id, and the first set and pass whose words give it.
#[derive(Clone, Copy, Debug)]
struct Hit {
    id: u64,
    set: usize,
    pass: usize,
}

/// The walk of each set's passes under each draw.
struct Walk<'a> {
    effect: &'a Effect,
    sets: Vec<&'a Set>,
    /// The request table: each id.
    ids: HashMap<u64, usize>,
    /// The package's distinct input-layout heads.
    heads: Vec<[u32; 4]>,
}

impl<'a> Walk<'a> {
    fn new(effect: &'a Effect, package: &Package, collected: &'a Collected) -> Self {
        Self {
            effect,
            sets: collected.sets.keys().collect(),
            ids: package
                .tables
                .iter()
                .map(|table| (table.id, table.index as usize))
                .collect(),
            heads: package
                .inputs
                .iter()
                .map(|input| input.layouts)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
        }
    }

    /// Each request the table holds, by id, with the first set and pass that gives it.
    fn reached(&self) -> BTreeMap<u64, Hit> {
        let suffixes = self.suffixes();
        let found: Vec<Hit> = suffixes
            .par_iter()
            .flat_map_iter(|(suffix, &(set, pass))| {
                self.heads.iter().flat_map(move |layouts| {
                    (0..ENCODINGS).filter_map(move |encode_targets| {
                        let mut words = RequestHead {
                            layouts: *layouts,
                            encode_targets,
                        }
                        .words();
                        words.extend_from_slice(suffix);
                        let id = shader_id(&words);
                        self.ids.contains_key(&id).then_some(Hit { id, set, pass })
                    })
                })
            })
            .collect();
        let mut reached = BTreeMap::new();
        for hit in found {
            reached
                .entry(hit.id)
                .and_modify(|held: &mut Hit| {
                    if (hit.set, hit.pass) < (held.set, held.pass) {
                        *held = hit;
                    }
                })
                .or_insert(hit);
        }
        reached
    }

    /// Each distinct request's stage words, after the head's, with the first set and pass
    /// that give them.
    fn suffixes(&self) -> BTreeMap<Vec<u32>, (usize, usize)> {
        let brdf = Brdf::of(self.effect);
        let infos: BTreeSet<Info> = self.sets.iter().map(|set| set.info).collect();
        let writes: BTreeMap<Info, Vec<Writes>> = infos
            .par_iter()
            .map(|&info| {
                let list = draws::draws(info)
                    .iter()
                    .filter_map(|draw| draws::writes(self.effect, brdf.as_ref(), draw))
                    .collect();
                (info, list)
            })
            .collect();
        let per_set: Vec<BTreeMap<Vec<u32>, (usize, usize)>> = self
            .sets
            .par_iter()
            .enumerate()
            .map(|(index, set)| self.set_suffixes(index, set, brdf.as_ref(), &writes))
            .collect();
        let mut suffixes = BTreeMap::new();
        for map in per_set {
            for (words, at) in map {
                suffixes.entry(words).or_insert(at);
            }
        }
        suffixes
    }

    /// One set's distinct stage words, each with the set and the first pass that give them.
    fn set_suffixes(
        &self,
        index: usize,
        set: &Set,
        brdf: Option<&Brdf>,
        writes: &BTreeMap<Info, Vec<Writes>>,
    ) -> BTreeMap<Vec<u32>, (usize, usize)> {
        let mut out = BTreeMap::new();
        let passes = self
            .effect
            .object(set.technique)
            .and_then(|technique| technique.passes().ok())
            .unwrap_or_default();
        let mut base = States::defaults(self.effect);
        for (object, crc) in set.crcs.iter().enumerate() {
            let _ = base.set(object, *crc);
        }
        let allowed = brdf.is_some_and(|brdf| brdf.allows(&set.crcs));
        let empty = RequestHead {
            layouts: [0; 4],
            encode_targets: 0,
        };
        let draws = writes.get(&set.info).map_or(&[][..], Vec::as_slice);
        for (pass_index, pass) in passes.iter().enumerate() {
            for draw in draws {
                let mut states = base.clone();
                let written = if allowed {
                    &draw.allowed
                } else {
                    &draw.refused
                };
                for &(object, crc) in written {
                    let _ = states.set(object, crc);
                }
                let Ok(words) = request_words(self.effect, pass, &states, &empty) else {
                    continue;
                };
                // The empty head is one word: the encodings.
                out.entry(words[1..].to_vec())
                    .or_insert((index, pass_index));
            }
        }
        out
    }
}
