//! The stage sidecar: what `stage export` writes beside its scene, `st<NNNN>.ddon-stage.json`,
//! for `stage import` to read the edited scene against. It names, as a mod's manifest names an
//! entry, each layout whose records the objects layer places, with the records it places, and
//! each file the scene draws, with the SHA-256 of each file its export wrote.

use crate::Failure;
use crate::modding::sha256;
use ddon_client::deps::ResourceKey;
use ddon_client::dti::extension_of;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// The sidecar's name beside the scene `<name>.gltf`.
pub(super) fn path_of(scene: &Path) -> std::path::PathBuf {
    scene.with_extension("ddon-stage.json")
}

/// An entry of the client's archives, as a mod's manifest names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ClientEntry {
    /// The archive, relative to the client's `rom` folder, `/`-separated.
    pub(super) archive: String,
    /// The entry, as `extract` names its file inside the archive's folder.
    pub(super) entry: String,
    /// The SHA-256 of the entry's content, in hex.
    pub(super) base_sha256: String,
}

impl ClientEntry {
    /// The entry of `key` in `archive` (relative to `rom`), whose content is `bytes`.
    pub(super) fn of(key: &ResourceKey, archive: &Path, bytes: &[u8]) -> Result<Self, String> {
        let ResourceKey::Path { type_id, path } = key else {
            return Err(format!("{key}: no path names the entry"));
        };
        let entry = ddon_client_fs::entry_file(path, &extension_of(*type_id))
            .map_err(|error| error.to_string())?;
        Ok(Self {
            archive: slashed(archive),
            entry: slashed(&entry),
            base_sha256: sha256(bytes),
        })
    }
}

/// `path` with `/` separators.
fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// A layout whose records the objects layer places.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PlacedLayout {
    /// The layout's path in the archives, as an instance node's `extras.file` names it.
    pub(super) file: String,
    #[serde(flatten)]
    pub(super) entry: ClientEntry,
    /// The `mID` of each record the objects layer draws, in the layout's order.
    pub(super) placed: Vec<i32>,
}

/// A file the scene draws: its folder under the export, its name, its layer, its entry and
/// the SHA-256 of each file its export wrote that an edit changes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DrawnFile {
    pub(super) folder: String,
    pub(super) name: String,
    pub(super) layer: String,
    #[serde(flatten)]
    pub(super) entry: ClientEntry,
    /// Each file's name in the folder, and its SHA-256 as written.
    pub(super) written: BTreeMap<String, String>,
}

/// The stage sidecar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StageSidecar {
    /// The stage's number.
    pub(super) stage: u32,
    pub(super) layouts: Vec<PlacedLayout>,
    /// The path of each layout of `layouts` that is a parts layout, whose objects take their
    /// parts group's run-time offset, which the scene does not apply ([`super::groups`]).
    pub(super) parts_layouts: Vec<String>,
    pub(super) drawn: Vec<DrawnFile>,
}

impl StageSidecar {
    /// The sidecar beside the scene at `scene`.
    pub(super) fn read(scene: &Path) -> Result<Self, Failure> {
        let path = path_of(scene);
        let bytes = std::fs::read(&path)
            .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))?;
        serde_json::from_slice(&bytes)
            .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))
    }
}
