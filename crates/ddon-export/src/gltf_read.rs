//! A glTF document read as the specification allows it, and GLB binary chunk extraction.
//!
//! A scene may hold no nodes, and its `nodes` member is then absent; Blender writes such a scene
//! for each scene of the file it holds nothing of, as when a document of several scenes was
//! imported into one. The `gltf` crate takes `nodes` as required, so a JSON document it refuses
//! for that is read again with each such scene given an empty `nodes`.

use core::fmt;

const GLB_MAGIC: &[u8; 4] = b"glTF";
const CHUNK_JSON: u32 = 0x4E4F_534A;
const CHUNK_BIN: u32 = 0x004E_4942;

/// Extracted slices from a binary GLB container or raw JSON glTF document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlbChunks<'a> {
    /// UTF-8 glTF JSON payload.
    pub json: &'a [u8],
    /// Optional binary buffer chunk (`BIN\0`).
    pub bin: Option<&'a [u8]>,
}

/// Errors returned while splitting a GLB container or parsing glTF JSON.
#[derive(Debug)]
pub enum GlbError {
    /// The GLB header is shorter than the 12-byte header or first 8-byte chunk header.
    TruncatedHeader,
    /// The input does not begin with the `glTF` magic bytes.
    InvalidMagic,
    /// The GLB container version is not 2.
    UnsupportedVersion(u32),
    /// The GLB header length field does not match the input slice length.
    LengthMismatch {
        /// Byte length declared in the GLB header.
        declared: u32,
        /// Actual byte length of the input slice.
        actual: usize,
    },
    /// A chunk length is not a multiple of 4 bytes.
    UnalignedChunkLength(u32),
    /// The first GLB chunk is not a `JSON` chunk.
    FirstChunkNotJson(u32),
    /// The GLB container contains more than one `JSON` chunk.
    DuplicateJsonChunk,
    /// The GLB container contains more than one `BIN\0` chunk.
    DuplicateBinChunk,
    /// A chunk length overflows `usize` or pointer arithmetic.
    ChunkTooLarge,
    /// A declared chunk extends past the end of the byte slice.
    ChunkPastEof,
    /// The GLB container contains no `JSON` chunk.
    MissingJsonChunk,
    /// The `JSON` chunk is not valid UTF-8.
    InvalidJsonUtf8,
    /// The bytes are neither a `glTF` binary container nor an ASCII JSON object.
    UnrecognizedContainer,
    /// Parsing the glTF JSON payload failed.
    #[cfg(any(
        feature = "document",
        feature = "gui",
        feature = "font",
        feature = "model",
        feature = "shader"
    ))]
    Json(serde_json::Error),
}

impl fmt::Display for GlbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedHeader => f.write_str("GLB header truncated"),
            Self::InvalidMagic => f.write_str("GLB magic mismatch"),
            Self::UnsupportedVersion(version) => write!(f, "unsupported GLB version {version}"),
            Self::LengthMismatch { declared, actual } => write!(
                f,
                "GLB length mismatch: header declares {declared} bytes, got {actual}"
            ),
            Self::UnalignedChunkLength(len) => {
                write!(f, "GLB chunk length {len} is not 4-byte aligned")
            }
            Self::FirstChunkNotJson(kind) => {
                write!(f, "GLB first chunk is not JSON (got type {kind:#010x})")
            }
            Self::DuplicateJsonChunk => f.write_str("GLB contains duplicate JSON chunk"),
            Self::DuplicateBinChunk => f.write_str("GLB contains duplicate BIN chunk"),
            Self::ChunkTooLarge => f.write_str("GLB chunk length overflow"),
            Self::ChunkPastEof => f.write_str("GLB chunk past EOF"),
            Self::MissingJsonChunk => f.write_str("GLB contains no JSON chunk"),
            Self::InvalidJsonUtf8 => f.write_str("GLB JSON chunk is not valid UTF-8"),
            Self::UnrecognizedContainer => {
                f.write_str("document is neither a GLB container nor JSON glTF")
            }
            #[cfg(any(
                feature = "document",
                feature = "gui",
                feature = "font",
                feature = "model",
                feature = "shader"
            ))]
            Self::Json(err) => write!(f, "glTF JSON does not parse: {err}"),
        }
    }
}

impl std::error::Error for GlbError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            #[cfg(any(
                feature = "document",
                feature = "gui",
                feature = "font",
                feature = "model",
                feature = "shader"
            ))]
            Self::Json(err) => Some(err),
            _ => None,
        }
    }
}

/// Extracts the `JSON` and optional `BIN\0` chunk slices from a GLB 2.0 byte stream.
///
/// # Errors
///
/// Returns [`GlbError`] if the GLB header is truncated, has an invalid magic or version, has
/// out-of-bounds chunk lengths, lacks a `JSON` chunk, or has non-UTF-8 JSON bytes.
pub fn split_glb_chunks(bytes: &[u8]) -> Result<GlbChunks<'_>, GlbError> {
    if bytes.len() < 12 {
        return Err(GlbError::TruncatedHeader);
    }
    if &bytes[..4] != GLB_MAGIC {
        return Err(GlbError::InvalidMagic);
    }
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if version != 2 {
        return Err(GlbError::UnsupportedVersion(version));
    }
    if bytes.len() < 20 {
        return Err(GlbError::TruncatedHeader);
    }
    let declared_length = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    if usize::try_from(declared_length).ok() != Some(bytes.len()) {
        return Err(GlbError::LengthMismatch {
            declared: declared_length,
            actual: bytes.len(),
        });
    }
    let mut offset = 12usize;
    let mut chunk_index = 0usize;
    let mut json = None;
    let mut bin = None;
    while let Some(header_end) = offset.checked_add(8)
        && let Some(header) = bytes.get(offset..header_end)
    {
        let raw_len = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
        if raw_len % 4 != 0 {
            return Err(GlbError::UnalignedChunkLength(raw_len));
        }
        let len = usize::try_from(raw_len).map_err(|_| GlbError::ChunkTooLarge)?;
        let kind = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
        if chunk_index == 0 && kind != CHUNK_JSON {
            return Err(GlbError::FirstChunkNotJson(kind));
        }
        let end = header_end.checked_add(len).ok_or(GlbError::ChunkTooLarge)?;
        let slice = bytes.get(header_end..end).ok_or(GlbError::ChunkPastEof)?;
        match kind {
            CHUNK_JSON => {
                if json.is_some() {
                    return Err(GlbError::DuplicateJsonChunk);
                }
                let _ = core::str::from_utf8(slice).map_err(|_| GlbError::InvalidJsonUtf8)?;
                json = Some(slice);
            }
            CHUNK_BIN => {
                if bin.is_some() {
                    return Err(GlbError::DuplicateBinChunk);
                }
                bin = Some(slice);
            }
            _ => {}
        }
        offset = end;
        chunk_index += 1;
    }
    if offset != bytes.len() {
        return Err(GlbError::TruncatedHeader);
    }
    let json = json.ok_or(GlbError::MissingJsonChunk)?;
    Ok(GlbChunks { json, bin })
}

/// Splits either a binary GLB 2.0 container or raw JSON glTF document into its JSON and
/// optional binary buffer slices.
///
/// # Errors
///
/// Returns [`GlbError`] if `bytes` is a malformed GLB or neither GLB nor JSON glTF.
pub fn split_document(bytes: &[u8]) -> Result<GlbChunks<'_>, GlbError> {
    if bytes.starts_with(GLB_MAGIC) {
        return split_glb_chunks(bytes);
    }
    if bytes.trim_ascii_start().starts_with(b"{") {
        return Ok(GlbChunks {
            json: bytes,
            bin: None,
        });
    }
    Err(GlbError::UnrecognizedContainer)
}

/// Extracts and parses the JSON root value and optional binary chunk from a `.gltf` or `.glb`
/// byte slice.
///
/// # Errors
///
/// Returns [`GlbError`] if container splitting or JSON deserialization fails.
#[cfg(any(
    feature = "document",
    feature = "gui",
    feature = "font",
    feature = "model",
    feature = "shader"
))]
pub fn extract_gltf_json(bytes: &[u8]) -> Result<(serde_json::Value, Option<&[u8]>), GlbError> {
    let chunks = split_document(bytes)?;
    let value = serde_json::from_slice(chunks.json).map_err(GlbError::Json)?;
    Ok((value, chunks.bin))
}

/// The glTF document or GLB container `bytes`.
///
/// # Errors
///
/// Returns [`gltf::Error`] if `bytes` cannot be parsed as a glTF document or GLB container.
#[cfg(feature = "model")]
pub fn from_slice(bytes: &[u8]) -> Result<gltf::Gltf, gltf::Error> {
    let error = match gltf::Gltf::from_slice(bytes) {
        Ok(gltf) => return Ok(gltf),
        Err(error) => error,
    };
    let Ok(mut json) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return Err(error);
    };
    let mut changed = false;
    for scene in json
        .get_mut("scenes")
        .and_then(serde_json::Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if let Some(scene) = scene.as_object_mut()
            && !scene.contains_key("nodes")
        {
            scene.insert("nodes".to_owned(), serde_json::Value::Array(Vec::new()));
            changed = true;
        }
    }
    if !changed {
        return Err(error);
    }
    let again = serde_json::to_vec(&json).map_err(|_| error)?;
    gltf::Gltf::from_slice(&again)
}
