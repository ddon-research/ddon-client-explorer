//! The `.ddon-motion.json` beside a motion export: what the glTF document has no place for, so
//! that each motion list can be built again from the two.
//!
//! Per list, its path, its file's hash and the bytes of its PC image outside the tracks' keys;
//! per motion, its fields and the animation that holds it; per track, its header, its range and
//! bottom and its keys as stored, with their hash. The rig the animations drive: the model's
//! joints with their rest, or one node per joint number, each node by its index and its name.

use ddon_client::Layout;
use serde::{Deserialize, Serialize};

/// The sidecar's `format` value.
pub const FORMAT: &str = "ddon-motion-gltf";

/// What the glTF document of a motion export has no place for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sidecar {
    /// [`FORMAT`].
    pub format: String,
    /// The layout the lists were read in, and are written back in.
    pub layout: Layout,
    /// What the animations drive.
    pub rig: RigMap,
    /// Whether the `root_motion` node carries the root tracks.
    pub root: RootChoice,
    /// Each list, in the order the export read them.
    pub lists: Vec<ListMap>,
}

/// What the animations drive.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub enum RigMap {
    /// A model's joints: each motion's pose baked per frame, its limbs solved.
    Model {
        joints: Vec<JointMap>,
        /// The `root_motion` node above the skeleton's roots.
        root_motion: usize,
    },
    /// One node per joint number at the identity rest: each track as its channel as stored.
    Stored {
        /// Each joint number's node.
        nodes: Vec<NumberNode>,
        root_motion: usize,
    },
}

impl RigMap {
    /// The `root_motion` node.
    pub const fn root_motion(&self) -> usize {
        match self {
            Self::Model { root_motion, .. } | Self::Stored { root_motion, .. } => *root_motion,
        }
    }
}

/// A model joint and its node.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JointMap {
    /// The node, by its index in the document.
    pub node: usize,
    /// The node's name, which finds it again in a document whose nodes changed places.
    pub name: String,
    /// The joint's number (`mJointTable`).
    pub no: u8,
    /// The parent joint, by its index among the joints; `None` for a root.
    pub parent: Option<usize>,
    /// The rest offset from the parent the pose starts from.
    pub offset: [f32; 3],
    /// The node's rest transform as the document holds it.
    pub rest: TrsMap,
}

/// A transform: translation, rotation (x, y, z, w) and scale.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrsMap {
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
}

/// A joint number and its node, by its index in the document and by its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NumberNode {
    pub no: u8,
    pub node: usize,
    pub name: String,
}

/// How the root tracks move the document's `root_motion` node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RootChoice {
    /// The model travels by the root tracks' change since frame 0.
    Travel,
    /// The model stays where it is.
    InPlace,
}

/// One motion list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListMap {
    /// The file's path as the export was given it.
    pub path: String,
    /// The file's stem, which names its animations.
    pub name: String,
    /// The SHA-256 of the file's bytes, in hex.
    pub sha256: String,
    /// The length of the list's PC image.
    pub length: usize,
    /// The PC image's bytes outside every track's keys.
    pub kept: Vec<Span>,
    /// Each motion of the table that is not null.
    pub motions: Vec<MotionMap>,
}

/// Bytes at an offset.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Span {
    pub offset: usize,
    #[serde(with = "base64_bytes")]
    pub bytes: Vec<u8>,
}

/// One motion: `nMotion::MOTION_INFO`'s fields and its tracks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotionMap {
    /// Its index in the list's table.
    pub index: usize,
    /// The animation that holds it, by its index in the document; `None` for one not exported.
    pub animation: Option<usize>,
    pub frame_num: u32,
    pub loop_frame: i32,
    /// `info.attr`.
    pub attr: u16,
    /// `info.duplicate`: the records the motion shares with another.
    pub duplicate: u8,
    pub tracks: Vec<TrackMap>,
    /// The limbs the pose solves.
    pub chains: Vec<ChainMap>,
    /// The joint numbers its tracks name and the model lacks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unmatched: Vec<u8>,
    /// Why the motion has no animation, where it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

/// One track: `nMotion::MOTION_PARAM`'s header, its range and bottom, and its keys as stored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackMap {
    /// The codec's name in `nMotion.h`, without its `T_`.
    pub codec: String,
    /// The codec's `type` value.
    pub kind: u8,
    pub usage: u8,
    pub jnt_type: u8,
    pub jnt_no: u8,
    pub weight: f32,
    /// `MOTION_PARAM_EX`, for a type that carries one, and its file offset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ex: Option<ExMap>,
    /// The keys' file offset in the PC image.
    pub key_offset: u32,
    /// The keys as stored.
    #[serde(with = "base64_bytes")]
    pub keys: Vec<u8>,
    /// The SHA-256 of [`TrackMap::keys`], in hex.
    pub sha256: String,
}

/// `MOTION_PARAM_EX` and where it lies.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExMap {
    pub offset: u32,
    pub range: [f32; 4],
    pub bottom: [f32; 4],
}

/// A limb: the joint numbers N, N + 1 and N + 2 and the joint type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChainMap {
    pub root_no: u8,
    pub mid_no: u8,
    pub end_no: u8,
    pub joint_type: u8,
}

/// Bytes as base64 text.
mod base64_bytes {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use serde::{Deserialize, Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(bytes))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(deserializer)?;
        STANDARD.decode(text).map_err(serde::de::Error::custom)
    }
}
