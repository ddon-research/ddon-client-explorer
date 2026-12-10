//! Timeline sampling and state/dialogue graph structures for `rScheduler` (`.sdl`),
//! `rAIFSM` (`.fsm`), `rScenario` (`.sce`), `rPawnQuestTalk` (`.pqt`), and `rGUIMessage` (`.gmd`).
//!
//! Every entry point accepts raw client file bytes (or a parsed model) and produces pure,
//! deterministic data structures with layered `(x, y)` coordinates ready for interactive viewing
//! without touching the file system or process environment.

mod dialogue;
mod dialogue_pqt;
mod dialogue_scenario;
mod fsm;
mod layout;
mod scheduler;
mod scheduler_sample;
mod xfs_util;

pub use dialogue::{
    DialogueEdge, DialogueGraph, DialogueNode, DialogueNodeKind, GmdLookup, MessageLookup,
};
pub use fsm::{StateEdge, StateGraph, StateNode, StateNodeKind};
pub use scheduler::{
    KeyframeMode, SampledTrack, SampledValue, TimelineCue, TimelineCueKind, TimelineKeyframe,
    TimelinePreview, TimelineSample, TimelineTrack, TrackKind,
};

use std::fmt;

/// Why a timeline or graph could not be built from the input bytes.
#[derive(Debug)]
pub enum ConvoGraphError {
    /// Reading or typing the binary resource failed.
    Read {
        /// The resource class name (`rScheduler`, `rAIFSM`, `rScenario`, `rPawnQuestTalk`, `rGUIMessage`).
        class: &'static str,
        /// The underlying schema error.
        error: ddon_client::Error,
    },
    /// The file's format version has no layout in `ddon-client`.
    UnsupportedVersion {
        /// The resource class name.
        class: &'static str,
        /// The unsupported version number read from the header.
        version: u32,
    },
    /// The parsed object graph could not be interpreted as the expected structure.
    InvalidStructure {
        /// The resource class name.
        class: &'static str,
        /// Explanation of the structural issue.
        detail: String,
    },
}

impl fmt::Display for ConvoGraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { class, error } => write!(f, "{class}: {error}"),
            Self::UnsupportedVersion { class, version } => {
                write!(f, "{class}: unsupported format version {version}")
            }
            Self::InvalidStructure { class, detail } => write!(f, "{class}: {detail}"),
        }
    }
}

impl std::error::Error for ConvoGraphError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read { error, .. } => Some(error),
            Self::UnsupportedVersion { .. } | Self::InvalidStructure { .. } => None,
        }
    }
}
