//! A mod's manifest (`mod.json` or `mod.yaml`): the client build the mod is made for and, for
//! each edited file, the archive and the entry it replaces and the SHA-256 of the entry it was
//! made from. An edited file is a JSON or YAML document of the entry's class, a glTF document of
//! a model, a motion list or a camera list with the sidecar its export wrote, or a PNG image of
//! a texture.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A mod's manifest: the client build it is made for, and each edited file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModManifest {
    /// The client build the mod is made for, as the client names its version (`02030004`).
    pub client: String,
    /// The edited files, each replacing one archive entry.
    pub files: Vec<ModFile>,
}

impl ModManifest {
    /// The manifest's files grouped by their archive path, sorted by archive path.
    #[must_use]
    pub fn by_archive(&self) -> BTreeMap<&str, Vec<&ModFile>> {
        let mut by_archive = BTreeMap::<&str, Vec<&ModFile>>::new();
        for file in &self.files {
            by_archive.entry(&file.archive).or_default().push(file);
        }
        by_archive
    }

    /// Serializes this manifest as pretty-printed JSON with a trailing newline.
    ///
    /// # Errors
    ///
    /// Serialization fails.
    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self).map(|text| text + "\n")
    }

    /// Parses a manifest from JSON bytes.
    ///
    /// # Errors
    ///
    /// The JSON is malformed or does not match [`ModManifest`].
    pub fn from_json_slice(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        serde_json::from_slice(bytes)
    }
}

/// One edited file, the entry it replaces, and the entry it was made from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModFile {
    /// The edited file, relative to the mod's folder, `/`-separated: a `.json`, `.yaml` or
    /// `.yml` document of the entry's class; a `.gltf` or `.glb` document of a model, a motion
    /// list or a camera list; or a `.png` image of a texture's first level.
    pub document: String,
    /// The sidecar a glTF document's export wrote, relative to the mod's folder; without it,
    /// the file beside the document under the name the export gives it (`<stem>.ddon.json`
    /// for a model, `<document>.ddon-motion.json`, `<document>.ddon-camera.json`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidecar: Option<String>,
    /// The archive, relative to the client's `rom` folder, `/`-separated.
    pub archive: String,
    /// The entry, as `extract` names its file inside the archive's folder:
    /// `<path>.<extension>`.
    pub entry: String,
    /// The SHA-256 of the entry's content in the client the mod is made from, in hex.
    pub base_sha256: String,
}

/// The manifest's JSON Schema (draft 2020-12), for an editor to check a manifest as it is
/// written.
pub fn manifest_schema() -> serde_json::Value {
    schemars::generate::SchemaSettings::draft2020_12()
        .for_deserialize()
        .into_generator()
        .root_schema_for::<ModManifest>()
        .to_value()
}
