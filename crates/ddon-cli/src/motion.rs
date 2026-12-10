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

pub(crate) use ddon_export::motion::*;

use crate::{Context, Failure, inputs};
use clap::{Args, Subcommand, ValueEnum};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::motion_list::MotionList;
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
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// Looks a list path that is not a local file up in the client's archives: the client
    /// folder (its native folder or `rom`), or without a value the one `DDON_CLIENT_DIR` names.
    #[arg(long, num_args = 0..=1)]
    #[expect(
        clippy::option_option,
        reason = "clap's form of a flag with an optional value: absent, bare, or a folder"
    )]
    client: Option<Option<PathBuf>>,
    /// An archive under `rom` to look an entry up in first.
    #[arg(long, alias = "arc")]
    archive: Option<String>,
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

pub(crate) fn run(
    command: &MotionCommand,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    match command {
        MotionCommand::Export(args) => run_export(args, context, out),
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

fn load_list_files(
    args: &ExportArgs,
    context: &Context,
) -> Result<Vec<(String, String, Vec<u8>)>, Failure> {
    let all_local = args.lists.iter().all(|path| path.is_file());
    let client = if all_local {
        None
    } else {
        crate::archive_input::open_client(args.client.as_ref(), context)?
    };
    let cipher = client
        .as_ref()
        .map(|_| Cipher::pc().map_err(Failure::Container))
        .transpose()?;
    args.lists
        .iter()
        .map(|path| {
            if path.is_file() {
                Ok((path.display().to_string(), stem(path), read(path)?))
            } else if let (Some(client), Some(cipher)) = (client.as_ref(), cipher.as_ref()) {
                let resolved = crate::archive_input::read_entry(
                    client,
                    cipher,
                    path,
                    &[MotionList::CLASS],
                    args.archive.as_deref(),
                )?;
                let slashed = resolved.path.replace('\\', "/");
                let name = stem(Path::new(&slashed));
                Ok((
                    format!("{slashed}.{}", MotionList::EXTENSION),
                    name,
                    resolved.bytes,
                ))
            } else {
                Ok((path.display().to_string(), stem(path), read(path)?))
            }
        })
        .collect()
}

fn run_export(args: &ExportArgs, context: &Context, out: &mut impl Write) -> Result<(), Failure> {
    let files = load_list_files(args, context)?;
    let lists: Vec<ListSource<'_>> = files
        .iter()
        .map(|(path, name, bytes)| ListSource {
            path: path.clone(),
            name: name.clone(),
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
