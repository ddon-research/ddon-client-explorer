use crate::gltf_builder::{BufferError, GltfWriteError};
use crate::gltf_read::GlbError;

/// Why a motion export, import, or distance calculation failed.
#[derive(Debug, thiserror::Error)]
pub enum MotionError {
    /// Reading a model document's buffer failed.
    #[error("the model document: {0}")]
    ModelBuffer(#[source] BufferError),
    /// Reading an imported glTF document's buffer failed.
    #[error("the document: {0}")]
    DocumentBuffer(#[source] BufferError),
    /// Splitting a model GLB or JSON glTF document failed.
    #[error("the model document: {0}")]
    ModelGlb(#[source] GlbError),
    /// Parsing a model glTF JSON document failed.
    #[error("the model document: {0}")]
    ModelJson(#[source] gltf::json::Error),
    /// Writing the glTF or GLB document failed.
    #[error("the document: {0}")]
    GltfWrite(#[source] GltfWriteError),
    /// Reading a glTF or GLB document failed.
    #[error("the document: {0}")]
    Gltf(#[source] gltf::Error),
    /// Serializing a rig document failed.
    #[error("{0}")]
    GltfJson(#[from] gltf::json::Error),
    /// Parsing or writing a motion list failed.
    #[error("{0}")]
    Schema(#[from] ddon_client::Error),
    /// Evaluating a pose or building a skeleton failed.
    #[error("{0}")]
    Pose(#[from] ddon_client::pose::Error),
    /// Parsing or writing a motion list at `path` failed.
    #[error("{path}: {source}")]
    ListSchema {
        path: String,
        #[source]
        source: ddon_client::Error,
    },
    /// The motion list uses a version without a supported layout.
    #[error("{path}: version {version} has no layout here")]
    UnsupportedListVersion { path: String, version: u16 },
    /// The PC image of a motion list lacks a version 67 layout.
    #[error("{path}: the PC image has no version 67 layout")]
    MissingPcV67Layout { path: String },
    /// A motion list track's key offset overflowed `usize`.
    #[error("{path}: key offset overflows usize")]
    KeyOffsetOverflow { path: String },
    /// The model document has no skin.
    #[error("the model document has no skin")]
    MissingSkin,
    /// The model document has more than one buffer.
    #[error("the model document: it has more than one buffer")]
    MultipleModelBuffers,
    /// A model document buffer had no URI and no GLB binary chunk.
    #[error("the model document: its buffer has no URI and no GLB chunk")]
    MissingModelBinaryChunk,
    /// A GLB document lacked its binary chunk.
    #[error("the document: its GLB file has no binary chunk")]
    MissingDocumentBinaryChunk,
    /// The skin referenced a node index that does not exist.
    #[error("the skin names node {node}, none")]
    MissingSkinNode { node: usize },
    /// A skin joint node had no name.
    #[error("the skin's node {node} has no name, which an import finds it by")]
    UnnamedSkinNode { node: usize },
    /// A joint node lacked valid `no` extras.
    #[error("{name}: its extras name no joint number")]
    MissingJointExtras { name: String },
    /// A joint node's matrix was not a TRS transform with positive scale.
    #[error("{name}: its matrix is not a rotation, translation and positive scale")]
    InvalidNodeMatrix { name: String },
    /// The rig failed to build from a model rig map.
    #[error("the rig did not build")]
    UnbuiltRig,
    /// A model document held duplicate driven node names.
    #[error("the model document has {count} nodes named `{name}`, which an import finds one by")]
    DuplicateDrivenNode { name: String, count: usize },
    /// An imported document lacked a driven node name.
    #[error("the document: it has no node named `{name}`: a node renamed or removed is refused")]
    MissingDrivenNode { name: String },
    /// An imported document held multiple nodes with the same driven name.
    #[error(
        "the document: it has {count} nodes named `{name}`: which one the export drove is not \
         known"
    )]
    DuplicateDocumentNode { name: String, count: usize },
    /// An imported animation referenced a node not driven by the export.
    #[error("the document: animation {animation} moves {node}, which the export has no joint for")]
    UnknownAnimatedNode { animation: String, node: String },
    /// The sidecar format does not match the motion sidecar format.
    #[error("the sidecar's format is {found}, not {expected}")]
    SidecarFormat {
        found: String,
        expected: &'static str,
    },
    /// Sidecar kept byte spans extend past the list length.
    #[error("{path}: the sidecar's kept bytes lie past the list")]
    SidecarKeptOutOfRange { path: String },
    /// Sidecar track key bytes failed their SHA-256 check.
    #[error("{path}: the sidecar's keys of a track do not match their hash")]
    SidecarTrackHashMismatch { path: String },
    /// Sidecar track key offset overflowed `usize`.
    #[error("{path}: the sidecar's key offset")]
    SidecarKeyOffsetOverflow { path: String },
    /// Sidecar track key bytes extend past the list length.
    #[error("{path}: the sidecar's keys lie past the list")]
    SidecarTrackKeysOutOfRange { path: String },
    /// No track in a stored motion produced a glTF channel.
    #[error("no track has a channel")]
    NoTrackChannel,
    /// A key time lies off the 1/30 s frame grid.
    #[error("a key time lies off the 1/30 s frame grid, which is not rounded")]
    OffFrameGrid,
    /// The document gives a track no value at some frame.
    #[error("the document gives the track no value at some frame")]
    MissingTrackValue,
    /// The document's values did not match the track's key count.
    #[error("the document's values are not one per key")]
    KeyCountMismatch,
    /// A track's codec could not represent edited values within one step.
    #[error("its codec does not hold the edited values within one step")]
    CodecStepExceeded,
    /// Too many joints in a rig document to fit in `u32`.
    #[error("too many joints")]
    TooManyJoints,
    /// The sidecar did not contain the requested list name.
    #[error("the sidecar holds no list `{list}`")]
    MissingSidecarList { list: String },
}
