//! The stage sidecar (`st<NNNN>.ddon-stage.json`) written beside an exported stage scene for
//! stage import to validate the edited scene against.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// File extension suffix for the stage sidecar beside `<scene>.gltf` or `<scene>.glb`.
pub const SIDECAR_SUFFIX: &str = "ddon-stage.json";

/// Folder prefix of parts layouts whose objects receive a runtime parts group offset.
pub const PARTS_FOLDER: &str = "scr\\pd\\";

/// An entry of the client's archives, as a mod's manifest names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClientEntry {
    /// The archive, relative to the client's `rom` folder, `/`-separated.
    pub archive: String,
    /// The entry, as `extract` names its file inside the archive's folder, `/`-separated.
    pub entry: String,
    /// The SHA-256 of the entry's content, in lowercase hexadecimal.
    pub base_sha256: String,
}

impl ClientEntry {
    /// Builds a sidecar entry from `/`-normalized `archive` and `entry` strings and its raw
    /// `bytes`.
    #[must_use]
    pub fn new(archive: impl Into<String>, entry: impl Into<String>, bytes: &[u8]) -> Self {
        Self {
            archive: archive.into().replace('\\', "/"),
            entry: entry.into().replace('\\', "/"),
            base_sha256: crate::sha256_hex(bytes),
        }
    }
}

/// A layout whose records the objects layer places.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedLayout {
    /// The layout's path in the archives, as an instance node's `extras.file` names it.
    pub file: String,
    /// The archive entry holding the layout.
    #[serde(flatten)]
    pub entry: ClientEntry,
    /// The `mID` of each record the objects layer draws, in the layout's order.
    pub placed: Vec<i32>,
}

/// A file the scene draws: its folder under the export, its name, its layer, its entry, and
/// the SHA-256 of each file its export wrote that an edit changes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawnFile {
    /// Output folder relative to the scene directory (`/`-separated).
    pub folder: String,
    /// Base file stem of the drawn document.
    pub name: String,
    /// Scene layer name (`scenery`, `objects`, `shadow proxy`, or a collision layer).
    pub layer: String,
    /// The archive entry holding the drawn resource.
    #[serde(flatten)]
    pub entry: ClientEntry,
    /// Each file's name in the folder, and its SHA-256 as written.
    pub written: BTreeMap<String, String>,
}

/// The stage sidecar written beside an exported stage scene.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageSidecar {
    /// The stage's number (`mStageNo`).
    pub stage: u32,
    /// Every placed layout whose objects the scene draws.
    pub layouts: Vec<PlacedLayout>,
    /// The path of each layout of `layouts` that is a parts layout, whose objects take their
    /// parts group's run-time offset, which the scene does not apply.
    pub parts_layouts: Vec<String>,
    /// Every model or collision file the scene draws.
    pub drawn: Vec<DrawnFile>,
}

impl StageSidecar {
    /// Parses a stage sidecar from JSON bytes.
    ///
    /// # Errors
    ///
    /// Returns a [`serde_json::Error`] if `bytes` is not valid sidecar JSON.
    pub fn from_slice(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        serde_json::from_slice(bytes)
    }

    /// Serializes this stage sidecar as pretty-printed JSON bytes.
    ///
    /// # Errors
    ///
    /// Returns a [`serde_json::Error`] if serialization fails.
    pub fn to_json_pretty(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec_pretty(self)
    }
}

/// Returns the path of each layout in `layouts` that is a parts layout (placed at a parts
/// group's run-time offset).
#[must_use]
pub fn parts_layouts(layouts: &[PlacedLayout]) -> Vec<String> {
    layouts
        .iter()
        .filter(|layout| layout.file.starts_with(PARTS_FOLDER))
        .map(|layout| layout.file.clone())
        .collect()
}
