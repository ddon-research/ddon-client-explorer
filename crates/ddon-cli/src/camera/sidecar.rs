//! The `.ddon-camera.json` beside a camera export: what the glTF document has no place for, so
//! that each camera list can be built again from the two.
//!
//! Per list, its path, its file's hash and its cameras as the list holds them (each track's
//! type, usage, weight, range and bottom and its keys as stored, the curve's type and keys,
//! `fovtype`, `userdata` and the slots); per cut, the animation and the nodes that hold it.

use ddon_client::Layout;
use ddon_client::camera_list::Cameras;
use serde::{Deserialize, Serialize};

/// The sidecar's `format` value.
pub const FORMAT: &str = "ddon-camera-gltf";

/// What the glTF document of a camera export has no place for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sidecar {
    /// [`FORMAT`].
    pub format: String,
    /// The layout the lists were read in, and are written back in.
    pub layout: Layout,
    /// Where the document keeps each frame's field of view.
    pub yfov: YfovRoute,
    /// Each list, in the order the export read them.
    pub lists: Vec<ListMap>,
}

/// Where a document keeps the field of view over the frames: core glTF animates no camera
/// property.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum YfovRoute {
    /// The animation's `extras`: `yfov`, the camera node and its vertical field of view in
    /// radians at each frame.
    AnimationExtras,
}

/// One camera list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListMap {
    /// The file's path as the export was given it.
    pub path: String,
    /// The file's stem, which names its animations.
    pub name: String,
    /// The SHA-256 of the file's bytes, in hex.
    pub sha256: String,
    /// The list's cameras as it holds them.
    pub cameras: Cameras,
    /// Each camera's cut, in the cameras' order.
    pub cuts: Vec<CutMap>,
}

/// A camera's cut in the document: its animation and its nodes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CutMap {
    /// The camera's slot in the list.
    pub slot: u16,
    /// The animation, `<list>_<slot>`.
    pub animation: String,
    /// The node that carries the glTF camera: the eye, looking at the target.
    pub camera_node: usize,
    /// The node at the point the camera looks at.
    pub target_node: usize,
}
