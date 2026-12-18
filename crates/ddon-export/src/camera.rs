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

use ddon_client::Layout;
use ddon_client::camera_list::{Camera, View};
use glam::{Mat3, Quat, Vec3};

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
    pub buffer: &'a dyn Fn(&str) -> Result<Vec<u8>, crate::gltf_builder::BufferError>,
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
pub fn look_at(eye: [f32; 3], target: [f32; 3], up: [f32; 3]) -> [f32; 4] {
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
