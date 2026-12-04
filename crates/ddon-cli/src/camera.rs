//! `camera export <.lcm>… --out <.gltf|.glb>`: camera lists as glTF cameras, one perspective
//! camera per cut on a node at the eye, turned each frame to look at a second node at the
//! point the camera looks at, with the list's up vector; its field of view per frame in the
//! animation's `extras` ([`YfovRoute`]); beside it a `.ddon-camera.json` sidecar ([`Sidecar`])
//! of what glTF has no place for.
//!
//! `camera import <.gltf|.glb> --sidecar <.ddon-camera.json> --out-dir <dir>`: each list built
//! again from the two, byte for byte where the document's values did not change, and a report
//! of each track: `kept`, `re-encoded` or `not-applied` with why.
//!
//! A cut's animation is named `<list>_<slot>`: the list's file stem and the camera's slot in
//! three digits. It is keyed at every frame from 0 to `frame_num − 1`, a frame lasting
//! `1 / FRAMES_PER_SECOND` seconds. The camera node's rotation is the look-at orientation: its
//! −z toward the target, its +y the up vector made square to that direction.

mod export;
mod import;
mod sidecar;

pub use crate::model::Container;
pub use crate::motion::{ImportedList, ListSource, Outcome};
pub use sidecar::{CutMap, FORMAT, ListMap, Sidecar, YfovRoute};

use crate::motion::{ImportFiles, read, stem};
use crate::{Failure, inputs};
use clap::{Args, Subcommand};
use ddon_client::Layout;
use ddon_client::camera_list::{Camera, View};
use glam::{Mat3, Quat, Vec3};
use std::io::Write;
use std::path::{Path, PathBuf};

/// `camera`'s subcommands.
#[derive(Subcommand, Debug)]
pub(crate) enum CameraCommand {
    /// Write camera lists as glTF cameras, one animated camera per cut, and a
    /// `.ddon-camera.json` sidecar beside them; then list per list its cuts and frames.
    Export(ExportArgs),
    /// Build each camera list again from a document `camera export` wrote and its sidecar, as
    /// edited; then list each track `kept`, `re-encoded` or `not-applied`, and exit 1 when a
    /// track's edit was not applied.
    Import(ImportArgs),
}

/// The arguments of `camera export`.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// The `.lcm` files.
    #[arg(required = true)]
    lists: Vec<PathBuf>,
    /// The layout the lists are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
    /// The file to write: `.gltf` or `.glb`.
    #[arg(long)]
    out: PathBuf,
}

/// The arguments of `camera import`.
#[derive(Args, Debug)]
pub(crate) struct ImportArgs {
    /// The `.gltf` or `.glb` file.
    document: PathBuf,
    /// The `.ddon-camera.json` sidecar `camera export` wrote beside it.
    #[arg(long)]
    sidecar: PathBuf,
    /// The folder each list is written to, as `<name>.lcm`.
    #[arg(long)]
    out_dir: PathBuf,
}

/// How an export is written.
pub struct ExportOptions {
    /// The layout the lists are in.
    pub layout: Layout,
    pub container: Container,
    /// The output's file stem, which names its buffer.
    pub name: String,
}

/// One list's export: its cuts and their frames.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListSummary {
    pub name: String,
    pub cuts: usize,
    pub frames: u64,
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
pub struct CameraError(pub String);

/// The lists exported as `options` asks.
pub fn export(lists: &[ListSource<'_>], options: &ExportOptions) -> Result<Exported, CameraError> {
    export::export(lists, options)
}

/// What an import reads: the document, the files its buffers' URIs name and its sidecar.
pub struct ImportSource<'a> {
    pub document: &'a [u8],
    pub buffer: &'a dyn Fn(&str) -> Result<Vec<u8>, String>,
    pub sidecar: &'a Sidecar,
}

/// A camera's tracks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// `mot_pos`.
    Pos,
    /// `mot_target`.
    Target,
    /// `mot_quat`.
    Quat,
    /// `mot_fov`.
    Fov,
}

impl Part {
    /// The track's name in reports.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pos => "pos",
            Self::Target => "target",
            Self::Quat => "quat",
            Self::Fov => "fov",
        }
    }
}

/// One track's outcome: its list, its camera's slot and the track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackReport {
    pub list: String,
    pub slot: u16,
    pub part: Part,
    pub outcome: Outcome,
}

/// An import: each list and each track's outcome.
#[derive(Debug)]
pub struct Imported {
    pub lists: Vec<ImportedList>,
    pub report: Vec<TrackReport>,
}

/// The lists of `source`'s document and sidecar.
pub fn import(source: &ImportSource<'_>) -> Result<Imported, CameraError> {
    import::import(source)
}

/// `camera`'s view at each frame from 0 to `frame_num − 1` (one frame for a cut of none).
fn views(camera: &Camera) -> Result<Vec<View>, ddon_client::Error> {
    (0..camera.frame_num.max(1))
        .map(|frame| camera.view(crate::motion::frames::frame_value(frame)))
        .collect()
}

/// The rotation (x, y, z, w) of a glTF camera at `eye` looking at `target` with `up`: its −z
/// toward the target, its +y `up` made square to that direction. A camera on its target, or
/// one looking along `up`, keeps the rotation that turns −z toward the target alone.
pub(crate) fn look_at(eye: [f32; 3], target: [f32; 3], up: [f32; 3]) -> [f32; 4] {
    let forward = (Vec3::from(target) - Vec3::from(eye)).normalize_or_zero();
    if forward == Vec3::ZERO {
        return Quat::IDENTITY.to_array();
    }
    let right = forward.cross(Vec3::from(up)).normalize_or_zero();
    if right == Vec3::ZERO {
        return Quat::from_rotation_arc(Vec3::NEG_Z, forward).to_array();
    }
    let above = right.cross(forward);
    Quat::from_mat3(&Mat3::from_cols(right, above, -forward))
        .normalize()
        .to_array()
}

pub(crate) fn run(command: &CameraCommand, out: &mut impl Write) -> Result<(), Failure> {
    match command {
        CameraCommand::Export(args) => run_export(args, out),
        CameraCommand::Import(args) => run_import(args, out),
    }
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
    let container = if inputs::has_extension(&args.out, "glb") {
        Container::Glb
    } else {
        Container::Gltf
    };
    let name = stem(&args.out);
    let options = ExportOptions {
        layout: args.layout,
        container,
        name: name.clone(),
    };
    let exported = export(&lists, &options).map_err(|error| Failure::Refused(error.0))?;
    let sidecar = serde_json::to_vec(&exported.sidecar)
        .map_err(|error| Failure::Refused(format!("the sidecar does not write: {error}")))?;
    let out_folder = args.out.parent().unwrap_or_else(|| Path::new(""));
    let mut written = vec![(args.out.clone(), exported.document.as_slice())];
    if let Some(buffer) = &exported.buffer {
        written.push((out_folder.join(format!("{name}.bin")), buffer.as_slice()));
    }
    let sidecar_path = inputs::with_suffix(&args.out, "ddon-camera.json");
    written.push((sidecar_path, sidecar.as_slice()));
    for (path, bytes) in written {
        inputs::write(&path, bytes).map_err(Failure::Output)?;
        writeln!(out, "wrote\t{}", path.display())?;
    }
    for list in &exported.lists {
        writeln!(
            out,
            "list\t{}\tcuts {}\tframes {}",
            list.name, list.cuts, list.frames
        )?;
    }
    Ok(())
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

/// The camera list `built`, the list `list` of `files`' sidecar, beside the document of
/// `files`, which it was imported from: the list exported again, and where each cut's eye and
/// target are beside the document's at every frame. The camera's rotation follows from the two,
/// and the field of view is no channel: neither is compared.
pub(crate) fn distance(
    files: &ImportFiles<Sidecar>,
    list: &str,
    built: &[u8],
) -> Result<crate::motion::Distance, String> {
    use crate::motion::gltf_io;
    let map = files
        .sidecar
        .lists
        .iter()
        .find(|map| map.name == list)
        .ok_or_else(|| format!("the sidecar holds no list `{list}`"))?;
    let lists = [ListSource {
        path: map.path.clone(),
        name: map.name.clone(),
        bytes: built,
    }];
    let options = ExportOptions {
        layout: files.sidecar.layout,
        container: Container::Glb,
        name: "built".to_owned(),
    };
    let exported = export(&lists, &options).map_err(|error| error.0)?;
    let no_buffer = |uri: &str| Err(format!("no {uri}"));
    let again = gltf_io::read(&exported.document, &no_buffer).map_err(|error| error.0)?;
    let edited =
        gltf_io::read(&files.document, &|uri| files.buffer(uri)).map_err(|error| error.0)?;
    Ok(crate::motion::between(
        &edited,
        &again,
        crate::motion::Compared::Places,
    ))
}

fn run_import(args: &ImportArgs, out: &mut impl Write) -> Result<(), Failure> {
    let imported = import_files(&ImportFiles::read(&args.document, &args.sidecar)?)?;
    for list in &imported.lists {
        let path = args.out_dir.join(format!("{}.lcm", list.name));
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
            "{word}\t{}_{:03}\t{}\t{why}",
            report.list,
            report.slot,
            report.part.name()
        )?;
    }
    match not_applied {
        0 => Ok(()),
        count => Err(Failure::Findings(count)),
    }
}
