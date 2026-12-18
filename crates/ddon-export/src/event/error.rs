use crate::gltf_builder::{BufferError, GltfWriteError};
use crate::gltf_read::GlbError;
use ddon_client::index::StageTreeError;
use ddon_client::resolve::LookupError;

/// Why an event bundle export or live event load failed.
#[derive(Debug, thiserror::Error)]
pub enum EventError {
    /// Resolving the event request failed.
    #[error("{0}")]
    Resolve(#[from] ddon_client::event::EventError),
    /// Looking up a timeline or stage resource failed.
    #[error("{0}")]
    Lookup(#[from] LookupError),
    /// Parsing a scheduler timeline `.sdl` failed.
    #[error("{key}: {source}")]
    SchedulerSchema {
        /// Resource key of the timeline `.sdl`.
        key: String,
        /// Underlying schema parse error.
        #[source]
        source: ddon_client::Error,
    },
    /// A scheduler timeline `.sdl` uses an unsupported version.
    #[error("{key}: unsupported rScheduler version {version}")]
    UnsupportedSchedulerVersion {
        /// Resource key of the timeline `.sdl`.
        key: String,
        /// Version found in the file.
        version: u16,
    },
    /// Stage geometry was requested without an event name that yields a stage number.
    #[error("cannot determine stage number for --stage without event name")]
    MissingStageNumber,
    /// Stage geometry was requested without an effect file.
    #[error("stage geometry export requires an effect file")]
    MissingEffectFile,
    /// Building the stage dependency tree failed.
    #[error("{0}")]
    StageTree(#[from] StageTreeError),
    /// Exporting a stage model failed.
    #[error("{0}")]
    ModelExport(#[from] crate::model::ExportError),
    /// Assembling the stage scene failed.
    #[error("{0}")]
    Scene(#[from] crate::scene::SceneError),
    /// Parsing a client resource failed.
    #[error("{0}")]
    Schema(#[from] ddon_client::Error),
    /// A model resource uses an unsupported version.
    #[error("unsupported model version {version}")]
    UnsupportedModelVersion {
        /// Model file version.
        version: u16,
    },
    /// A camera list resource uses an unsupported version.
    #[error("unsupported rCameraList version {version}")]
    UnsupportedCameraListVersion {
        /// Camera list version.
        version: u16,
    },
    /// A GUI message package uses an unsupported version.
    #[error("unsupported rGUIMessage version {version}")]
    UnsupportedMessageVersion {
        /// Message package version.
        version: u32,
    },
    /// A stage model resource key was not a path key.
    #[error("{key}: not a path key")]
    NonPathStageModelKey {
        /// Resource key string.
        key: String,
    },
    /// Splitting a GLB or JSON glTF document failed.
    #[error("{0}")]
    Glb(#[from] GlbError),
    /// Parsing glTF JSON failed.
    #[error("{0}")]
    GltfJson(#[from] gltf::json::Error),
    /// Reading an external glTF buffer failed.
    #[error("{0}")]
    Buffer(#[from] BufferError),
    /// A GLB document lacked a binary chunk for an embedded buffer.
    #[error("GLB buffer missing binary chunk")]
    MissingBinaryChunk,
    /// Child buffer count did not match parsed glTF buffers.
    #[error("buffer count mismatch")]
    BufferCountMismatch,
    /// Writing the combined glTF or GLB document failed.
    #[error("{0}")]
    GltfWrite(#[from] GltfWriteError),
}
