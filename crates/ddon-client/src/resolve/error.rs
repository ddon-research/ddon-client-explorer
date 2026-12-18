use crate::deps::{ReferenceError, ResourceKey};
use crate::index::EntryError;
use std::io;

/// Why a resource lookup did not yield the file's bytes.
#[derive(Debug, thiserror::Error)]
pub enum LookupError {
    /// The lookup mode asked only for the resource's location without reading bytes.
    #[error("not read")]
    NotRead,
    /// Reading a loose file failed.
    #[error("{path}: {source}")]
    LooseIo {
        /// Display path of the loose file.
        path: String,
        /// Underlying I/O error.
        #[source]
        source: io::Error,
    },
    /// Reading an indexed archive entry failed.
    #[error("{0}")]
    Entry(#[from] EntryError),
    /// The resource is a runtime render target with no stored file bytes.
    #[error("{path} is a render target in {holder}, drawn at run time: no file holds it")]
    RunTimeOnly {
        /// Resource path.
        path: String,
        /// Archive or loose file holding the render target record.
        holder: String,
    },
    /// No route found the resource.
    #[error("no {key} in {routes}{held}")]
    Absent {
        /// Missing resource key.
        key: ResourceKey,
        /// Routes searched.
        routes: String,
        /// Alternate classes holding the path, if any.
        held: String,
    },
    /// A resource class lacked a registered DTI id.
    #[error("{class} has no DTI id")]
    MissingDtiId {
        /// Class name.
        class: &'static str,
    },
    /// A caller-supplied or synthetic lookup refused the resource.
    #[error("{0}")]
    Missing(String),
}

/// Why resolving a resource's direct references failed.
#[derive(Debug, thiserror::Error)]
pub enum ReferencesError {
    /// Looking up the resource file failed.
    #[error("{0}")]
    Lookup(#[from] LookupError),
    /// Reading references from the resource or record failed.
    #[error("{0}")]
    Reference(#[from] ReferenceError),
    /// A record key's row id was not present in its table.
    #[error("no record {id} in {table}")]
    MissingRecord {
        /// Table resource key.
        table: ResourceKey,
        /// Record id.
        id: i64,
    },
}
