use crate::edit::{BuiltArchivesBundle, EditKey, ModFolderBundle, ReplaceArchivePlan};
use crate::export_io::{ExportPayload, ImportRequest};
use serde::{Deserialize, Serialize};

/// A pane of the dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pane {
    /// The resource tree and its filters.
    Tree,
    /// The game objects by their names, and the files of the one chosen.
    Objects,
    /// The selected record as text.
    Text,
    /// Interactive message, parameter, or XFS spreadsheet view.
    Table,
    /// Dedicated shader, material, or effect inspector.
    Inspector,
    /// Its image: a texture's levels and layers, a font's pages.
    Picture,
    /// Its mesh: a model's or a collision's, seen through an orbit camera.
    Model,
    /// Its sounds: a wave's, a stream's or a bank's waves, played.
    Sound,
    /// Its class's fields.
    Fields,
    /// Its bytes.
    Hex,
    /// The resources it names.
    Dependencies,
    /// Staged in-memory edits, diffs, validation findings, and save/build actions.
    Changes,
    /// Rich interactive panel for the object chosen in the Objects pane.
    ObjectDetails,
}

impl Pane {
    /// The pane's title on its tab.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Tree => "Tree",
            Self::Objects => "Objects",
            Self::Text => "Text",
            Self::Table => "Table",
            Self::Inspector => "Inspector",
            Self::Picture => "2D",
            Self::Model => "3D",
            Self::Sound => "Sound",
            Self::Fields => "Fields",
            Self::Hex => "Hex",
            Self::Dependencies => "Dependencies",
            Self::Changes => "Changes",
            Self::ObjectDetails => "Details",
        }
    }
}

/// What the window asks of the composition root.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Pick a client folder and open it.
    OpenFolder,
    /// Pick one archive and open it.
    OpenArchive,
    /// Pick a translation's CSV and name the Text tab's messages with it.
    OpenTranslation,
    /// Open a known path (for example from Recent clients).
    OpenPath(String),
    /// Pick a separate output folder and write `mod.json` plus edited documents.
    SaveMod(ModFolderBundle),
    /// Pick a separate output folder and write atomically verified modded `.arc` files.
    BuildModdedArchives(BuiltArchivesBundle),
    /// Overwrite one client archive on disk after explicit confirmation modal approval.
    ReplaceInArchive(ReplaceArchivePlan),
    /// Pick an edited document or raw file to stage in memory for `key`.
    ImportEditFile {
        /// Target entry key.
        key: EditKey,
        /// Entry class name.
        class: &'static str,
    },
    /// Save an exported single file, multi-file folder bundle, or offscreen 3D screenshot.
    Export(ExportPayload),
    /// Pick external media or interchange files to convert and stage into the edit buffer.
    Import(ImportRequest),
}

/// State of the 2D tab when showing `Flat::Map` across frames.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MapDrawn {
    None,
    Shown(Option<usize>),
}

/// Last arranged content tab mode in [`Explorer`].
#[derive(Clone, PartialEq, Eq)]
pub(super) struct TabsKey {
    pub(super) mode: TabsMode,
    pub(super) object_details: bool,
    pub(super) has_map: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum TabsMode {
    Empty,
    StagePreview,
    MapPreview,
    Record(String),
    ObjectDetails,
}

impl TabsKey {
    pub(super) fn from_mode(
        mode: crate::tabs::ContentMode<'_>,
        object_details: bool,
        has_map: bool,
    ) -> Self {
        let mode = match mode {
            crate::tabs::ContentMode::Empty => TabsMode::Empty,
            crate::tabs::ContentMode::StagePreview => TabsMode::StagePreview,
            crate::tabs::ContentMode::MapPreview => TabsMode::MapPreview,
            crate::tabs::ContentMode::Record(class) => TabsMode::Record(class.to_owned()),
            crate::tabs::ContentMode::ObjectDetails => TabsMode::ObjectDetails,
        };
        Self {
            mode,
            object_details,
            has_map,
        }
    }
}
