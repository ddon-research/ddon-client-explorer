use crate::document::DocumentError;
use ddon_client::container::ContainerError;
use ddon_client::deps::ReferenceError;
use ddon_client::index::EntryError;
use std::fmt;

/// Why a modding validation, diff, reference check, or archive operation failed.
#[derive(Debug, thiserror::Error)]
pub enum ModdingError {
    /// Reading, parsing, or writing a resource schema failed.
    #[error("{0}")]
    Schema(#[from] ddon_client::Error),
    /// Extracting dependency references from a resource failed.
    #[error("{0}")]
    Reference(#[from] ReferenceError),
    /// Exporting or importing a resource document failed.
    #[error("{0}")]
    Document(#[from] DocumentError),
    /// Parsing or formatting JSON failed.
    #[error("{0}")]
    Json(#[from] serde_json::Error),
    /// Reading, relaying out, or writing an ARC/ARCC container failed.
    #[error("{0}")]
    Container(#[from] ContainerError),
    /// Inflating or updating an archive entry failed.
    #[error("{0}")]
    Entry(#[from] EntryError),
    /// An ARCS file holds resource ids rather than entries.
    #[error("an ARCS file holds ids, not entries")]
    ArcsArchiveHasIds,
    /// Zero or multiple archive entries matched the requested path.
    #[error("no single entry is `{name}`; `extract` names each entry's file")]
    EntryNotUnique {
        /// Requested entry path.
        name: String,
    },
    /// A compiled entry did not round-trip byte for byte.
    #[error("it does not write back to its own bytes")]
    RoundTripMismatch,
    /// An entry failed game load findings.
    #[error("{}", .findings.join("; "))]
    LoadFindings {
        /// Load findings reported for the entry.
        findings: Vec<String>,
    },
    /// A relative mod path was empty or started with a separator.
    #[error("invalid {label} path `{value}`: must be relative")]
    InvalidRelativePath {
        /// Kind of path (`archive` or `entry`).
        label: &'static str,
        /// Rejected path string.
        value: String,
    },
    /// A relative mod path contained an empty, `.`, `..`, or drive segment.
    #[error("invalid {label} path `{value}`: escaping or empty segment `{segment}`")]
    InvalidRelativePathSegment {
        /// Kind of path (`archive` or `entry`).
        label: &'static str,
        /// Rejected path string.
        value: String,
        /// Rejected segment.
        segment: String,
    },
    /// No catalog document form handles the requested class.
    #[error("no document form reads `{class}`")]
    UnknownDocumentClass {
        /// Class name.
        class: String,
    },
    /// Deriving a `.pixels` sidecar file name failed.
    #[error("invalid pixels sidecar name")]
    InvalidPixelsName,
    /// No modified entries were provided to save in a mod bundle.
    #[error("no modified entries to save")]
    NoModifiedEntries,
    /// Pre-flight verification reported one or more errors.
    #[error("{}", .0.join("; "))]
    PreflightErrors(Vec<String>),
}

impl ModdingError {
    /// Returns each error message carried by this error, flattening [`Self::PreflightErrors`].
    #[must_use]
    pub fn messages(&self) -> Vec<String> {
        match self {
            Self::PreflightErrors(errors) => errors.clone(),
            other => vec![other.to_string()],
        }
    }
}

/// Why applying a [`super::archive::ReplaceArchivePlan`] failed.
#[derive(Debug, thiserror::Error)]
pub enum ApplyError<E> {
    /// Reading the target archive, writing the backup, or writing the patched archive failed.
    #[error("{0}")]
    Io(E),
    /// Patching or verifying the archive failed.
    #[error("{}", .0.join("; "))]
    Verify(Vec<String>),
}

impl<E: fmt::Display> ApplyError<E> {
    /// Formats the error for user display.
    pub fn into_inner_io(self) -> Option<E> {
        match self {
            Self::Io(err) => Some(err),
            Self::Verify(_) => None,
        }
    }
}
