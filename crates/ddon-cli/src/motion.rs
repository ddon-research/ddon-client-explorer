//! `motion export <.lmt>… --model <.gltf|.glb|none> [--motions <i,j,…>] [--root travel|in-place]
//! --out <.gltf|.glb>`: motion lists as named glTF animations, on the skeleton of a document
//! `model export` wrote or, with `--model none`, on one node per joint number; beside it a
//! `.ddon-motion.json` sidecar ([`Sidecar`]) of what glTF has no place for.
//!
//! `motion import <.gltf|.glb> --sidecar <.ddon-motion.json> --out-dir <dir>`: each list built
//! again from the two, byte for byte where the document's values did not change, and a report
//! of each track: `kept`, `re-encoded`, `relaid` with what moved or `not-applied` with why.
//!
//! An animation is named `<list>_<index>`: the list's file stem and the motion's index in its
//! table, in three digits; a stem an earlier list has takes `-<k>` after it, `k` from 2. A frame lasts `1 / FRAMES_PER_SECOND` seconds.

mod asked;
mod distance;
mod export;
pub(crate) mod frames;
pub(crate) mod gltf_io;
mod import;
mod limbs;
mod nodes;
mod relay;
mod sidecar;

pub use crate::model::Container;
pub(crate) use distance::{Compared, Distance, between, distance};
pub use sidecar::{
    ChainMap, ExMap, FORMAT, JointMap, ListMap, MotionMap, NumberNode, RigMap, RootChoice, Sidecar,
    Span, TrackMap, TrsMap,
};

use crate::{Failure, inputs};
use clap::{Args, Subcommand, ValueEnum};
use ddon_client::Layout;
use sha2::Digest;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

/// `motion`'s subcommands.
#[derive(Subcommand, Debug)]
pub(crate) enum MotionCommand {
    /// Write motion lists as named glTF animations on a model document's skeleton, or with
    /// `--model none` on one node per joint number, and a `.ddon-motion.json` sidecar beside it;
    /// then list per list its motions and tracks, the joint numbers the model lacks and each
    /// motion not exported.
    Export(ExportArgs),
    /// Build each motion list again from a document `motion export` wrote and its sidecar, as
    /// edited; then list each track `kept`, `re-encoded`, `relaid` or `not-applied`, and exit 1 when a
    /// track's edit was not applied.
    Import(ImportArgs),
}

/// How the export moves the `root_motion` node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum RootArg {
    /// By the root tracks' change since frame 0.
    Travel,
    /// Not at all.
    InPlace,
}

/// The arguments of `motion export`.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// The `.lmt` files.
    #[arg(required = true)]
    lists: Vec<PathBuf>,
    /// The `.gltf` or `.glb` document `model export` wrote, or `none`.
    #[arg(long)]
    model: PathBuf,
    /// The motions to export, by their index in each list's table; without it, every motion.
    #[arg(long, value_delimiter = ',')]
    motions: Option<Vec<usize>>,
    /// How the root tracks move the model.
    #[arg(long, value_enum, default_value = "travel")]
    root: RootArg,
    /// The layout the lists are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
    /// The file to write: `.gltf` or `.glb`.
    #[arg(long)]
    out: PathBuf,
}

/// The arguments of `motion import`.
#[derive(Args, Debug)]
pub(crate) struct ImportArgs {
    /// The `.gltf` or `.glb` file.
    document: PathBuf,
    /// The `.ddon-motion.json` sidecar `motion export` wrote beside it.
    #[arg(long)]
    sidecar: PathBuf,
    /// The folder each list is written to, as `<name>.lmt` by the name its animations take.
    #[arg(long)]
    out_dir: PathBuf,
}

/// A motion list to export: its path as shown, its file stem and its bytes.
pub struct ListSource<'a> {
    pub path: String,
    pub name: String,
    pub bytes: &'a [u8],
}

/// A document `model export` wrote and the files its buffer's URI names.
pub struct ModelDocument<'a> {
    /// The `.gltf` or `.glb` file's bytes.
    pub document: &'a [u8],
    /// A buffer's bytes by the URI the document names, or why there are none.
    pub buffer: &'a dyn Fn(&str) -> Result<Vec<u8>, String>,
}

/// What the animations drive.
pub enum RigSource<'a> {
    /// A model document's skeleton.
    Model(ModelDocument<'a>),
    /// One node per joint number.
    None,
}

/// How an export is written.
pub struct ExportOptions {
    /// The motions to export by table index; `None` for all.
    pub motions: Option<Vec<usize>>,
    pub root: RootChoice,
    /// The layout the lists are in.
    pub layout: Layout,
    pub container: Container,
    /// The output's file stem, which names its buffer.
    pub name: String,
    /// What goes before each relative image URI of the model document, so that the output
    /// finds the images from its own folder.
    pub uri_prefix: String,
}

/// One list's export: its motions, its tracks, its motions with `D_MOTION` set, the joint
/// numbers the model lacks and the motions not exported, with why.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListSummary {
    pub name: String,
    pub motions: usize,
    pub tracks: usize,
    pub d_motion: usize,
    pub unmatched: BTreeSet<u8>,
    pub refused: Vec<(usize, String)>,
}

/// An export: the document, the `.bin` buffer of a `.gltf` file, the sidecar and each list's
/// summary.
#[derive(Debug)]
pub struct Exported {
    pub document: Vec<u8>,
    pub buffer: Option<Vec<u8>>,
    pub sidecar: Sidecar,
    pub lists: Vec<ListSummary>,
}

/// Why an export or an import did not run.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct MotionError(pub String);

/// The lists exported as `options` asks, on `rig`.
pub fn export(
    lists: &[ListSource<'_>],
    rig: &RigSource<'_>,
    options: &ExportOptions,
) -> Result<Exported, MotionError> {
    export::export(lists, rig, options)
}

/// What an import reads: the document, the files its buffers' URIs name and its sidecar.
pub struct ImportSource<'a> {
    pub document: &'a [u8],
    pub buffer: &'a dyn Fn(&str) -> Result<Vec<u8>, String>,
    pub sidecar: &'a Sidecar,
}

/// What became of one track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Its keys as stored.
    Kept,
    /// Its keys encoded again from the document's values.
    ReEncoded,
    /// The document's edit written with the track laid out again (new keys appended, or a
    /// constant's value in place), with what moved.
    Relaid(String),
    /// The document's edit is not written, with why; its keys are kept.
    NotApplied(String),
}

impl Outcome {
    /// The outcome's word in a report, and its detail.
    pub fn label(&self) -> (&'static str, &str) {
        match self {
            Self::Kept => ("kept", ""),
            Self::ReEncoded => ("re-encoded", ""),
            Self::Relaid(what) => ("relaid", what.as_str()),
            Self::NotApplied(why) => ("not-applied", why.as_str()),
        }
    }
}

/// One track's outcome: its list, its motion's table index and its index in the motion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackReport {
    pub list: String,
    pub motion: usize,
    pub track: usize,
    pub outcome: Outcome,
}

/// A list built again: its path as the export was given it, its file stem, its bytes and
/// whether they are the original file's.
#[derive(Debug)]
pub struct ImportedList {
    pub path: String,
    pub name: String,
    pub bytes: Vec<u8>,
    pub identical: bool,
}

/// An import: each list and each track's outcome.
#[derive(Debug)]
pub struct Imported {
    pub lists: Vec<ImportedList>,
    pub report: Vec<TrackReport>,
}

/// The lists of `source`'s document and sidecar.
pub fn import(source: &ImportSource<'_>) -> Result<Imported, MotionError> {
    import::import(source)
}

/// The SHA-256 of `bytes`, in hex.
pub(crate) fn sha256(bytes: &[u8]) -> String {
    base16ct::lower::encode_string(&sha2::Sha256::digest(bytes))
}

pub(crate) fn run(command: &MotionCommand, out: &mut impl Write) -> Result<(), Failure> {
    match command {
        MotionCommand::Export(args) => run_export(args, out),
        MotionCommand::Import(args) => run_import(args, out),
    }
}

pub(crate) fn read(path: &Path) -> Result<Vec<u8>, Failure> {
    std::fs::read(path).map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))
}

/// A buffer's bytes by its URI, under `folder`.
pub(crate) fn buffer_under(folder: &Path, uri: &str) -> Result<Vec<u8>, String> {
    let file = folder.join(uri.split(['\\', '/']).collect::<PathBuf>());
    std::fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))
}

pub(crate) fn stem(path: &Path) -> String {
    path.file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
}

fn run_export(args: &ExportArgs, out: &mut impl Write) -> Result<(), Failure> {
    let files: Vec<(PathBuf, Vec<u8>)> = args
        .lists
        .iter()
        .map(|path| Ok((path.clone(), read(path)?)))
        .collect::<Result<_, Failure>>()?;
    let lists: Vec<ListSource<'_>> = files
        .iter()
        .map(|(path, bytes)| ListSource {
            path: path.display().to_string(),
            name: stem(path),
            bytes,
        })
        .collect();
    let out_folder = args.out.parent().unwrap_or_else(|| Path::new(""));
    let none = args.model.as_os_str() == "none";
    let model_bytes = if none { Vec::new() } else { read(&args.model)? };
    let model_folder = args
        .model
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .to_path_buf();
    let buffer = |uri: &str| buffer_under(&model_folder, uri);
    let rig = if none {
        RigSource::None
    } else {
        RigSource::Model(ModelDocument {
            document: &model_bytes,
            buffer: &buffer,
        })
    };
    let uri_prefix = uri_prefix(&model_folder, out_folder);
    let container = if inputs::has_extension(&args.out, "glb") {
        Container::Glb
    } else {
        Container::Gltf
    };
    let name = stem(&args.out);
    let options = ExportOptions {
        motions: args.motions.clone(),
        root: match args.root {
            RootArg::Travel => RootChoice::Travel,
            RootArg::InPlace => RootChoice::InPlace,
        },
        layout: args.layout,
        container,
        name: name.clone(),
        uri_prefix,
    };
    let exported = export(&lists, &rig, &options).map_err(|error| Failure::Refused(error.0))?;
    let sidecar = serde_json::to_vec(&exported.sidecar)
        .map_err(|error| Failure::Refused(format!("the sidecar does not write: {error}")))?;
    let mut written = vec![(args.out.clone(), exported.document.as_slice())];
    if let Some(buffer) = &exported.buffer {
        written.push((out_folder.join(format!("{name}.bin")), buffer.as_slice()));
    }
    let sidecar_path = inputs::with_suffix(&args.out, "ddon-motion.json");
    written.push((sidecar_path, sidecar.as_slice()));
    for (path, bytes) in written {
        inputs::write(&path, bytes).map_err(Failure::Output)?;
        writeln!(out, "wrote\t{}", path.display())?;
    }
    for list in &exported.lists {
        let unmatched: Vec<String> = list.unmatched.iter().map(u8::to_string).collect();
        writeln!(
            out,
            "list\t{}\tmotions {}\ttracks {}\td_motion {}\tunmatched {}",
            list.name,
            list.motions,
            list.tracks,
            list.d_motion,
            if unmatched.is_empty() {
                "-".to_owned()
            } else {
                unmatched.join(",")
            }
        )?;
        for (index, why) in &list.refused {
            writeln!(out, "not-exported\t{}_{index:03}\t{why}", list.name)?;
        }
    }
    Ok(())
}

/// The relative path from `out` to `model`, with a trailing `/`; empty for one folder.
fn uri_prefix(model: &Path, out: &Path) -> String {
    let absolute = |path: &Path| std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let (model, out) = (absolute(model), absolute(out));
    if model == out {
        return String::new();
    }
    pathdiff::diff_paths(&model, &out).map_or_else(String::new, |relative| {
        let parts: Vec<String> = relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        if parts.is_empty() {
            String::new()
        } else {
            format!("{}/", parts.join("/"))
        }
    })
}

/// What an import reads, from its files: the document, the folder its buffers are under and
/// its sidecar.
pub(crate) struct ImportFiles<S> {
    pub(crate) document: Vec<u8>,
    folder: PathBuf,
    pub(crate) sidecar: S,
}

impl<S: serde::de::DeserializeOwned> ImportFiles<S> {
    pub(crate) fn read(document: &Path, sidecar: &Path) -> Result<Self, Failure> {
        let parsed = serde_json::from_slice(&read(sidecar)?)
            .map_err(|error| Failure::Refused(format!("{}: {error}", sidecar.display())))?;
        Ok(Self {
            document: read(document)?,
            folder: document
                .parent()
                .unwrap_or_else(|| Path::new(""))
                .to_path_buf(),
            sidecar: parsed,
        })
    }

    /// A buffer's bytes by its URI, beside the document.
    pub(crate) fn buffer(&self, uri: &str) -> Result<Vec<u8>, String> {
        buffer_under(&self.folder, uri)
    }
}

/// The lists the document and sidecar of `files` build.
pub(crate) fn import_files(files: &ImportFiles<Sidecar>) -> Result<Imported, Failure> {
    let buffer = |uri: &str| files.buffer(uri);
    let source = ImportSource {
        document: &files.document,
        buffer: &buffer,
        sidecar: &files.sidecar,
    };
    import(&source).map_err(|error| Failure::Refused(error.0))
}

fn run_import(args: &ImportArgs, out: &mut impl Write) -> Result<(), Failure> {
    let imported = import_files(&ImportFiles::read(&args.document, &args.sidecar)?)?;
    for list in &imported.lists {
        let extension = Path::new(&list.path).extension().map_or_else(
            || "lmt".to_owned(),
            |ext| ext.to_string_lossy().into_owned(),
        );
        let path = args.out_dir.join(format!("{}.{extension}", list.name));
        inputs::write(&path, &list.bytes).map_err(Failure::Output)?;
        let state = if list.identical {
            "identical"
        } else {
            "changed"
        };
        writeln!(out, "wrote\t{}\t{state}", path.display())?;
    }
    let mut not_applied = 0;
    for report in &imported.report {
        let (word, why) = report.outcome.label();
        if matches!(report.outcome, Outcome::NotApplied(_)) {
            not_applied += 1;
        }
        writeln!(
            out,
            "{word}\t{}_{:03}\ttrack {}\t{why}",
            report.list, report.motion, report.track
        )?;
    }
    match not_applied {
        0 => Ok(()),
        count => Err(Failure::Findings(count)),
    }
}
