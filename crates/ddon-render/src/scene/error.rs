/// Why a document could not be read at all, or why a scene element or resource failed.
#[derive(Debug, thiserror::Error)]
pub enum SceneError {
    /// The bytes are not a glTF document.
    #[error("not a glTF document: {0}")]
    Document(#[from] gltf::Error),
    /// A buffer the document names could not be had.
    #[error("buffer {index}: {source}")]
    Buffer {
        index: usize,
        #[source]
        source: Box<SceneError>,
    },
    /// A glTF binary buffer was referenced, but the document has no binary chunk.
    #[error("the document has no binary chunk")]
    MissingBinaryChunk,
    /// A buffer held fewer bytes than the document declared.
    #[error("{actual} bytes where the document names {expected}")]
    ShortBuffer { actual: usize, expected: usize },
    /// A resource the document names by URI could not be read.
    #[error("{uri}: {reason}")]
    Resource { uri: String, reason: String },
    /// Decoding an image failed.
    #[error("{0}")]
    ImageDecode(String),
    /// An image had neither a URI nor a buffer view.
    #[error("the image has neither URI nor buffer view")]
    MissingImageSource,
    /// An image's buffer view named an absent buffer.
    #[error("its buffer is missing")]
    MissingImageBuffer,
    /// An image's buffer view extended past its buffer.
    #[error("its buffer view is past its buffer")]
    ImageBufferViewOutOfBounds,
    /// A primitive had no `POSITION` attribute.
    #[error("no POSITION attribute")]
    MissingPositionAttribute,
    /// A primitive's index exceeded its vertex count.
    #[error("index {index} past its {count} vertices")]
    IndexOutOfRange { index: u32, count: usize },
    /// A primitive's drawing mode produces no triangles.
    #[error("drawn as {0:?}, which has no triangle")]
    UnsupportedPrimitiveMode(gltf::mesh::Mode),
    /// A primitive's vertex count exceeded `u32::MAX`.
    #[error("too many vertices")]
    TooManyVertices,
    /// A caller-provided resource or image decoder returned an error.
    #[error(transparent)]
    External(#[from] Box<dyn std::error::Error + Send + Sync>),
}
