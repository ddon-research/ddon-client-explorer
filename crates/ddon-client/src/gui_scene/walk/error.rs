use super::super::GuiMessageError;

/// Why a GUI scene object or text node was skipped while building the draw list.
#[derive(Debug, thiserror::Error)]
pub(super) enum WalkSkipError {
    #[error("no Size")]
    MissingSize,
    #[error("the effect file's BSBlendAlpha is not read")]
    MissingBlendAlpha,
    #[error("its Texture {0} names no TEXTURE record")]
    MissingTextureRecord(i64),
    #[error("no mTextureRect")]
    MissingTextureRect,
    #[error("its MESSAGE {0} has no message package read")]
    MissingMessagePackage(u32),
    #[error("its MESSAGE {id}: {source}")]
    MessageLookup {
        id: u32,
        #[source]
        source: GuiMessageError,
    },
    #[error("no extend data")]
    MissingExtendData,
    #[error("its first vertex is past the screen's vertices")]
    VertexOffsetOutOfBounds,
    #[error("its quad {0} is past the screen's vertices")]
    QuadOutOfBounds(usize),
}
