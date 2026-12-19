//! Editable screen documents (`rGUI`, `.gui`), sprite atlas cutting, and compilation back to
//! binary screens.
//!
//! A [`GuiDocument`] holds a screen's animations, object trees, per-sequence keyed parameters,
//! instance trees, flow graph, resolved resource records, and inline parameter values
//! (`INIT_BOOL`/`INIT_INT`, value pools, strings, `ControlPoint` and text `Layout`
//! alignments).
//!
//! [`import_document`] writes a [`GuiDocument`] back against its source `.gui`:
//!
//! - When no editable field changed, it returns the source `.gui` bytes unchanged.
//! - When only parameter values changed, it updates those values on the source screen and writes
//!   through `ddon_client::gui`'s pool placement so shared pool entries remain untouched and
//!   sections stay 16-byte aligned with zero padding.
//! - When record counts changed (objects, sequences, keys, parameters, instances, or
//!   resources added or removed), it rebuilds all contiguous index ranges (`objectIndex`,
//!   `sequenceIndex`, `initParamIndex`, `objSequenceIndex`, `paramIndex`, `frameOffset`),
//!   pools, string pool, extend data blocks, animation counters, and `rGUI::loadEnd` counters,
//!   writes the binary screen, and re-reads it to verify.

mod doc;
mod export;
mod import;
mod need;
mod pool_ref;
mod rebuild;
mod sprites;

pub use doc::*;
pub use export::{export_document, resolved_paths};
pub use import::import_document;
pub use need::{NeedCounters, need_counters};
pub use sprites::{SpriteEntry, SpritesReport, cut_sprites};

use ddon_client::Layout;
use ddon_client::dti::{class_id, name_of, type_id_of_class};
use ddon_client::gui::records::Vertex;
use ddon_client::gui::sections::SectionName;
use serde::{Deserialize, Serialize};

/// The current schema version of [`GuiDocument`].
pub const DOCUMENT_VERSION: u32 = 1;

/// `rGUI::HEADER`'s version `0x21f13`.
const VERSION_21F13: u32 = 0x0002_1f13;
const NONE: u32 = u32::MAX;

/// Known GUI object, instance, and variable DTI class names.
const KNOWN_GUI_CLASSES: &[&str] = &[
    "cGUIObjRoot",
    "cGUIObjNull",
    "cGUIObjPolygon",
    "cGUIObjTexture",
    "cGUIObjTextureSet",
    "cGUIObjTextureRef",
    "cGUIObjMessage",
    "cGUIObjText",
    "cGUIObjColorAdjust",
    "cGUIObjChildAnimationRoot",
    "cGUIObjScissorMask",
    "cGUIObjFreePolygon",
    "cGUIInstNull",
    "cGUIInstAnimation",
    "cGUIInstScissorMask",
    "cGUIInstAnimVariable",
    "cGUIInstAnimControl",
    "cGUIInstGroup",
    "cGUIVarInt",
    "cGUIVarFloat",
];

/// Why a screen export, import, or sprite cut was refused.
#[derive(Debug, thiserror::Error)]
pub enum GuiError {
    /// The binary `.gui` could not be read or written by the schema.
    #[error("rGUI schema error: {0}")]
    Schema(#[from] ddon_client::Error),
    /// The `.gui` uses an unsupported format version.
    #[error("rGUI version 0x{0:08x} has no layout here")]
    UnsupportedVersion(u32),
    /// The editable document uses an unknown document schema version.
    #[error("unsupported GUI document format_version {0} (expected {DOCUMENT_VERSION})")]
    UnsupportedDocumentVersion(u32),
    /// The editable document is not for `rGUI`.
    #[error("expected class `rGUI`, found `{0}`")]
    UnexpectedClass(String),
    /// A document field has an invalid value or type mismatch.
    #[error("{what}: {why}")]
    InvalidDocument {
        /// The field or record that failed.
        what: String,
        /// Why it was refused.
        why: String,
    },
    /// A sprite PNG failed to encode.
    #[error("encoding sprite `{name}` failed: {why}")]
    SpriteEncode {
        /// The sprite's output file name.
        name: String,
        /// Why PNG encoding failed.
        why: String,
    },
    /// The document text failed to serialize or deserialize.
    #[error("GUI document codec error: {0}")]
    Document(#[from] ddon_client::document::DocumentError),
    /// The sprites sidecar JSON failed to serialize.
    #[error("sprites sidecar JSON error: {0}")]
    SidecarJson(#[from] serde_json::Error),
}

/// An editable GUI screen document, round-trippable through JSON or YAML.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GuiDocument {
    /// Document schema version ([`DOCUMENT_VERSION`]).
    pub format_version: u32,
    /// Resource class (`"rGUI"`).
    pub class: String,
    /// Binary layout (`pc` or `ps4`).
    pub layout: Layout,
    /// `rGUI::HEADER::version` (`0x21f13`).
    pub version: u32,
    /// Header metadata and global indices.
    pub header: HeaderDoc,
    /// Textures, fonts, messages, included screens, general resources, font filters, and cameras.
    pub resources: ResourcesDoc,
    /// Screen animations, each with its sequences and object hierarchy.
    pub animations: Vec<AnimationDoc>,
    /// Screen instance hierarchy.
    pub instances: Vec<InstanceDoc>,
    /// Unlinked instances outside `start_instance_index`'s tree, if any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unlinked_instances: Vec<InstanceDoc>,
    /// Flow graph, actions, conditions, operators, and variables.
    pub flow: FlowSectionDoc,
    /// Instance-executed parameters (`instExeParamOffset..+instExeParamNum`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inst_exe_params: Vec<KeyedParamDoc>,
    /// `nGUI::VERTEX` buffer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vertices: Vec<Vertex>,
    /// Sections omitted from the file (offset 0 in `HEADER`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub absent: Vec<SectionName>,
    /// Computed `rGUI::loadEnd` counters and buffer sizes (view-only, ignored on import).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub need_counters: Option<NeedCounters>,
}

/// How [`import_document`] produced the binary `.gui`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportKind {
    /// No editable field differed; the source `.gui` bytes were returned unchanged.
    Identical,
    /// Only parameter values differed; pools were rebuilt from the patched parameters.
    ValuesEdited,
    /// Record counts or structure changed; all section indices and counters were rebuilt.
    Rebuilt,
}

/// Result of [`import_document`].
#[derive(Clone, Debug)]
pub struct ImportOutcome {
    /// The written `.gui` bytes, verified by re-reading with [`ddon_client::core::Resource::read`].
    pub bytes: Vec<u8>,
    /// Which compilation tier ran.
    pub kind: ImportKind,
    /// Computed `rGUI::loadEnd` counters for the written screen.
    pub need_counters: NeedCounters,
}

/// Formats a DTI class id as `(class, explicit_dti_id)` for GUI objects/instances/variables.
fn gui_class_pair(dti: u32) -> (String, Option<u32>) {
    if let Some(name) = KNOWN_GUI_CLASSES
        .iter()
        .copied()
        .find(|name| class_id(name) == dti)
    {
        (name.to_owned(), None)
    } else if let Some(name) = name_of(dti) {
        (name.to_owned(), None)
    } else {
        (format!("0x{dti:08x}"), Some(dti))
    }
}

/// Resolves a `(class, explicit_dti_id)` back to its `u32` DTI id.
fn resolve_dti(class: &str, explicit: Option<u32>) -> Result<u32, GuiError> {
    if let Some(id) = explicit
        && class.starts_with("0x")
    {
        return Ok(id);
    }
    if let Some(hex) = class
        .strip_prefix("0x")
        .or_else(|| class.strip_prefix("0X"))
    {
        return u32::from_str_radix(hex, 16).map_err(|_| GuiError::InvalidDocument {
            what: format!("class `{class}`"),
            why: "invalid hexadecimal DTI id".to_owned(),
        });
    }
    if let Some(id) = type_id_of_class(class) {
        return Ok(id);
    }
    Ok(class_id(class))
}
