//! User-experience helpers for the window: persisted settings, back/forward selection
//! history, a bounded cancellable worker queue with progress reporting, styled error and
//! warning banners, and the keyboard shortcuts cheat sheet.

pub mod banner;
pub mod history;
pub mod jobs;
pub mod settings;
pub mod shortcuts;
pub(crate) mod views;

pub use banner::{ErrorBanner, Severity, format_bytes};
pub use history::History;
pub use jobs::{CancelToken, Debounce, JobProgress, JobQueue};
pub use settings::{
    DockNode, Look3dSettings, Settings, ShadingMode, ThemeMode, View2dSettings, WgpuBackend,
    WindowGeometry, capture_dock, restore_dock,
};
pub use shortcuts::{ShortcutEntry, ShortcutsHelp};

use ddon_client::enrich::Translation;
use std::sync::Arc;

/// Where what a tab asks of the selected record stands: its mesh, its sounds.
#[derive(Debug, Clone, Default)]
pub enum Asked<T> {
    /// The tab has not asked for it.
    #[default]
    No,
    /// A worker makes it.
    Building,
    /// Made: `None` for a class the tab does not show, else what it shows or why it is
    /// refused.
    Built(Option<Result<Arc<T>, String>>),
}

/// The translation the Text tab names messages with.
#[derive(Debug, Clone, Default)]
pub enum Translating {
    /// None is loaded.
    #[default]
    None,
    /// The translation in the file `name`.
    Loaded {
        /// The file's name.
        name: String,
        /// Its messages.
        translation: Arc<Translation>,
    },
    /// The file `name` did not read as a translation, and why.
    Refused {
        /// The file's name.
        name: String,
        /// Why.
        why: String,
    },
}

impl Translating {
    /// The translation loaded, if any.
    pub fn translation(&self) -> Option<&Translation> {
        match self {
            Self::Loaded { translation, .. } => Some(translation),
            Self::None | Self::Refused { .. } => None,
        }
    }

    /// The translation `bytes` hold, read from the file `name`.
    pub fn read(name: &str, bytes: &[u8]) -> Self {
        match Translation::read(bytes) {
            Ok(translation) => Self::Loaded {
                name: name.to_owned(),
                translation: Arc::new(translation),
            },
            Err(error) => Self::Refused {
                name: name.to_owned(),
                why: error.to_string(),
            },
        }
    }
}

impl std::fmt::Display for Translating {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::None => f.write_str("no translation"),
            Self::Loaded { name, translation } => {
                write!(f, "translation {name}: {} messages", translation.len())
            }
            Self::Refused { name, why } => write!(f, "translation {name} refused: {why}"),
        }
    }
}

/// Per-view interactive UI state kept alongside the document state.
#[derive(Debug, Default)]
pub struct ViewState {
    /// Hex tab offset jump text input.
    pub hex_jump: String,
    /// Hex tab offset jump parse or range error.
    pub hex_jump_error: Option<String>,
    /// Fields tab search query.
    pub fields_filter: String,
    /// Highlighted row index in the Tree pane for keyboard traversal.
    pub tree_cursor: Option<usize>,
    /// Whether a 2D screen's frame playback is running.
    pub screen_playing: bool,
    /// Accumulated seconds toward the next 2D screen frame.
    pub screen_elapsed: f32,
}

impl ViewState {
    /// Resets per-selection inputs while preserving session-level filters.
    pub fn clear_selection(&mut self) {
        self.hex_jump.clear();
        self.hex_jump_error = None;
        self.screen_playing = false;
        self.screen_elapsed = 0.0;
    }
}
