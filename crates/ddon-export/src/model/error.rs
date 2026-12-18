use crate::gltf_builder::{BufferError, GltfWriteError};
use ddon_client::dti::ResPathId;
use ddon_client::resolve::LookupError;
use std::sync::Arc;

/// Why a character edit texture's resource id could not be mapped to an archive path.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EditPathError {
    /// No archive index was provided to resolve the resource id.
    #[error(
        "resource id 0x{:016x} is looked up in the client's archives: name the client folder with \
         --client",
        id.0
    )]
    MissingIndex { id: ResPathId },
    /// No entry in the archive index has the requested resource id.
    #[error("no entry of the client's archives has the resource id 0x{:016x}", id.0)]
    MissingEntry { id: ResPathId },
}

/// Why reading a character edit or its palette archives failed.
#[derive(Debug, thiserror::Error)]
pub enum EditReadError {
    /// The character edit uses a version without a layout here.
    #[error("{shown}: character edit version {version} has no layout here")]
    UnsupportedEditVersion { shown: String, version: u32 },
    /// Parsing the character edit resource failed.
    #[error("{shown}: {source}")]
    EditSchema {
        shown: String,
        #[source]
        source: ddon_client::Error,
    },
    /// Initializing the archive cipher failed.
    #[error("{archive}: {source}")]
    Cipher {
        archive: String,
        #[source]
        source: ddon_client::container::ContainerError,
    },
    /// Indexing the palette archive failed.
    #[error("{archive}: {why}")]
    ArchiveIndex { archive: String, why: String },
    /// An expected palette entry was missing from the palette archive.
    #[error("{archive}: no {class} entry {name}")]
    MissingPaletteEntry {
        archive: String,
        class: &'static str,
        name: String,
    },
    /// Reading a palette entry from the archive failed.
    #[error("{archive}: {source}")]
    PaletteEntryRead {
        archive: String,
        #[source]
        source: ddon_client::index::EntryError,
    },
    /// Parsing a palette resource failed.
    #[error("{archive}: {name}: {source}")]
    PaletteSchema {
        archive: String,
        name: String,
        #[source]
        source: ddon_client::Error,
    },
    /// Building the palette tables failed.
    #[error("{archive}: {source}")]
    PaletteBuild {
        archive: String,
        #[source]
        source: ddon_client::Error,
    },
}

/// Why decoding, baking, or reading a model material's texture or state failed.
#[derive(Debug, Clone, thiserror::Error)]
pub(super) enum ModelTextureError {
    #[error("{0}")]
    Lookup(#[from] Arc<LookupError>),
    #[error("{0}")]
    Convert(#[from] crate::texture::ConvertError),
    #[error("{0}")]
    Schema(#[from] Arc<ddon_client::Error>),
    #[error("texture version 0x{0:x} has no layout here")]
    UnsupportedTextureVersion(u16),
    #[error("the texture has no image")]
    EmptyTexture,
    #[error("{file}: {source}")]
    ImageDecode {
        file: String,
        #[source]
        source: Arc<image::ImageError>,
    },
    #[error("{file}: invalid RGBA buffer dimensions")]
    InvalidRgbaDimensions { file: String },
    #[error("{file}: image bytes unavailable")]
    UnavailableImageBytes { file: String },
    #[error("{slot} holds no texture path")]
    MissingTexturePath { slot: String },
    #[error("{slot} {path}: {source}")]
    TextureAt {
        slot: String,
        path: String,
        #[source]
        source: Arc<ModelTextureError>,
    },
    #[error(
        "{program}: tDetailNormalMap is read at {detail_uv:?}, tNormalMap at {normal_uv:?}, so \
         the detail normal map is not baked"
    )]
    DetailNormalUvMismatch {
        program: &'static str,
        detail_uv: Option<String>,
        normal_uv: Option<String>,
    },
    #[error(
        "{ex_slot} is read at {ex_uv:?}, {base_slot} at {base_uv:?}, so {ex_slot} is not baked"
    )]
    ExUvMismatch {
        ex_slot: &'static str,
        base_slot: &'static str,
        ex_uv: Option<String>,
        base_uv: Option<String>,
    },
    #[error(
        "{slot}: read at the view-space normal ({view_normal_uv}), so it depends on the view and \
         is not baked"
    )]
    ExViewNormal {
        slot: String,
        view_normal_uv: &'static str,
    },
    #[error(
        "{program}: tAlbedoBlendMap is read at {blend_uv:?}, not at the view-space normal, so the \
         albedo is not baked"
    )]
    BurnBlendViewNormal {
        program: &'static str,
        blend_uv: Option<String>,
    },
    #[error(
        "{program}: {detail_slot} is read at {detail_uv:?}, {base_slot} at {base_uv:?}, so the \
         {carries} is not baked"
    )]
    SecondMapPlacement {
        program: &'static str,
        detail_slot: &'static str,
        detail_uv: Option<String>,
        base_slot: &'static str,
        base_uv: Option<String>,
        carries: &'static str,
    },
    #[error("{palette} row {row}: {source}")]
    PaletteRow {
        palette: &'static str,
        row: usize,
        #[source]
        source: Arc<ModelTextureError>,
    },
    #[error("{field} {handle:#010x}: {source}")]
    EffectObjectLookup {
        field: &'static str,
        handle: u32,
        #[source]
        source: Arc<ddon_client::Error>,
    },
    #[error("{field} {handle:#010x}: its object {object} is no {kind} state read field by field")]
    WrongEffectObjectKind {
        field: &'static str,
        handle: u32,
        object: String,
        kind: &'static str,
    },
}

/// Why a model could not be exported at all.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    /// Serializing the glTF or GLB document failed.
    #[error("{0}")]
    GltfWrite(#[from] GltfWriteError),
    /// Reading model vertex data or input layout failed.
    #[error("{0}")]
    Schema(#[from] ddon_client::Error),
    /// The primitive's topology has no glTF mode.
    #[error("topology {topology} has no glTF mode")]
    UnsupportedTopology { topology: u8 },
    /// A primitive's vertex range lies past the vertex buffer.
    #[error("its vertices lie past the vertex buffer")]
    VerticesOutOfBounds,
    /// A primitive's index range lies past the index buffer.
    #[error("its indices lie past the index buffer")]
    IndicesOutOfBounds,
    /// An index value lies outside the primitive's vertices.
    #[error("index {stored} names no vertex of the primitive's {count}")]
    IndexOutOfRange { stored: i64, count: i64 },
    /// A local vertex index exceeded `u32`.
    #[error("an index past u32")]
    IndexOverflow,
    /// A vertex attribute was missing values for a vertex.
    #[error("vertex {vertex} has no {semantic} values")]
    MissingVertexAttribute { vertex: usize, semantic: String },
    /// A vertex had no colour values.
    #[error("vertex {vertex} has no colour values")]
    MissingVertexColor { vertex: usize },
    /// Reading a vertex's skin influences failed.
    #[error("vertex {vertex}: {source}")]
    VertexInfluences {
        vertex: usize,
        #[source]
        source: ddon_client::Error,
    },
    /// A vertex weighted more joints than the export limit supports.
    #[error("vertex {vertex} has {count} weighted joints, past {max}")]
    TooManyInfluences {
        vertex: usize,
        count: usize,
        max: usize,
    },
}

/// Why a model could not be imported.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// The sidecar format does not match the model sidecar format.
    #[error("the sidecar's format is {found:?}, not {expected:?}")]
    SidecarFormat {
        found: String,
        expected: &'static str,
    },
    /// The sidecar belongs to a different model.
    #[error("the sidecar is another model's: its model's digest is not the one the document names")]
    DigestMismatch,
    /// Parsing the glTF or GLB document failed.
    #[error("the glTF document does not read: {0}")]
    Gltf(#[from] gltf::Error),
    /// The document named a binary chunk it does not have.
    #[error("the document names a binary chunk it does not have")]
    MissingBinaryChunk,
    /// Decoding an embedded `data:` buffer URI failed.
    #[error("a data URI does not decode: {0}")]
    DataUriDecode(#[from] base64::DecodeError),
    /// Reading an external `.bin` buffer URI failed.
    #[error("{0}")]
    Buffer(#[from] BufferError),
    /// A joint node in the document is not one of the sidecar's joints.
    #[error(
        "node joint_{joint} is none of the sidecar's {joints} joints: a joint added is refused"
    )]
    UnexpectedJointNode { joint: usize, joints: usize },
    /// A sidecar joint node was missing from the document.
    #[error("the document has no node joint_{joint}: a joint removed is refused")]
    MissingJointNode { joint: usize },
    /// A skin joint did not reference a `joint_<n>` node.
    #[error("the skin's joint {name} is no node joint_<n>")]
    UnknownSkinJoint { name: String },
    /// A mesh node did not name a primitive of the sidecar.
    #[error("node {node} holds a mesh but names no primitive of the sidecar")]
    UnnamedPrimitiveNode { node: String },
    /// A mesh node named a primitive index outside the sidecar.
    #[error(
        "the sidecar is another model's: the document names primitive {index}, past its {count}"
    )]
    PrimitiveOutOfRange { index: usize, count: usize },
    /// Two mesh nodes named the same primitive.
    #[error("two meshes are primitive {index}")]
    DuplicatePrimitive { index: usize },
    /// A mesh's `inputlayout` extra disagreed with the sidecar.
    #[error(
        "the sidecar is another model's: primitive {index}'s input layout is not the one its mesh \
         names"
    )]
    PrimitiveInputLayoutMismatch { index: usize },
    /// A primitive was not exported and cannot be imported.
    #[error("primitive {index} was not exported ({why}), so its vertices are in neither file")]
    RefusedPrimitive { index: usize, why: String },
    /// A primitive mesh did not have exactly one glTF primitive.
    #[error("the mesh of primitive {index} has {count} primitives: a primitive's has one")]
    PrimitivePartCount { index: usize, count: usize },
    /// A primitive's glTF mode disagreed with its stored topology.
    #[error("primitive {index}'s mode is {mode:?}, not its topology {topology}")]
    PrimitiveModeMismatch {
        index: usize,
        mode: gltf::mesh::Mode,
        topology: u8,
    },
    /// A primitive exceeded the maximum vertex count for `u16` indices.
    #[error("primitive {index} has {count} vertices, past the {max} a u16 index names")]
    TooManyVertices {
        index: usize,
        count: usize,
        max: usize,
    },
    /// A primitive's index exceeded its vertex count.
    #[error("primitive {index}'s index {index_value} names none of its {count} vertices")]
    IndexOutOfRange {
        index: usize,
        index_value: u32,
        count: usize,
    },
    /// A primitive's material name was not in the model's material table.
    #[error("primitive {index}'s material {name} is none of the model's")]
    UnknownMaterial { index: usize, name: String },
    /// An edited model contains recalculated-normal data that forbids buffer relayout.
    #[error(
        "the model has recalculated-normal data, which names its triangles: an edit of its \
         vertex, index or primitive counts is refused"
    )]
    RcnRelayoutRefused,
    /// A primitive's attribute or vertex encoding failed.
    #[error("primitive {index}: {source}")]
    Primitive {
        index: usize,
        #[source]
        source: Box<ImportError>,
    },
    /// `JOINTS_n` named a joint index past the skin's joints.
    #[error("JOINTS_{set} names joint {joint}, past the skin's")]
    SkinJointOutOfRange { set: u32, joint: u16 },
    /// A custom attribute accessor did not hold `f32` values.
    #[error("attribute {name} is not of floats")]
    NonFloatCustomAttribute { name: String },
    /// An attribute's buffer data was missing.
    #[error("an attribute's buffer is missing")]
    MissingAttributeBuffer,
    /// A custom attribute had an unsupported accessor dimension.
    #[error("an attribute of {dimensions:?} values has no element")]
    UnsupportedAttributeDimensions {
        dimensions: gltf::accessor::Dimensions,
    },
    /// Reading or decoding vertex/model schema data failed.
    #[error("{0}")]
    Schema(#[from] ddon_client::Error),
    /// A vertex weighted more than 4 joints but the glTF lacked `JOINTS_1`.
    #[error(
        "vertex {vertex} weights {stored} joints as stored and the document has no JOINTS_1 \
         attribute: Blender's glTF export writes every joint with export_all_influences \
         (Include All Bone Influences); to weight four joints a vertex on purpose, remove the \
         mesh's _JOINT attributes"
    )]
    MissingSecondJointSet { vertex: usize, stored: usize },
    /// The sidecar's elements did not match the input layout's elements.
    #[error("the sidecar's elements are not the input layout's")]
    ElementLayoutMismatch,
    /// An input element format had no codec.
    #[error("input element format {format} has no codec")]
    UnknownElementFormat { format: u8 },
    /// A required vertex attribute was missing from the glTF mesh.
    #[error("no {name} attribute, which the input layout needs{option}")]
    MissingAttribute { name: String, option: String },
    /// A vertex attribute lacked a row for `vertex`.
    #[error("{name} has no vertex {vertex}")]
    MissingAttributeVertex { name: String, vertex: usize },
    /// The input layout needs `JOINTS_0` or `_JOINT` for a skinned model.
    #[error("no JOINTS_0 or _JOINT attribute, which the input layout's Joint element needs")]
    MissingJointsAttribute,
    /// A vertex weighted more joints than the input layout supports.
    #[error("vertex {vertex} has {count} weighted joints, past the input layout's {slots}")]
    TooManyWeightedJoints {
        vertex: usize,
        count: usize,
        slots: usize,
    },
    /// No weighted joint slots existed for a vertex.
    #[error("no weighted joints for vertex {vertex}")]
    MissingWeightedJoints { vertex: usize },
    /// Encoding the primitive's vertices failed.
    #[error("the vertices do not encode: {0}")]
    VertexEncode(#[source] ddon_client::Error),
    /// A hidden primitive lacked stored bytes in the sidecar.
    #[error(
        "primitive {index} ({why}, which the normal view does not draw) has no mesh in the \
         document, and the sidecar holds no bytes of it: export the model again and import with \
         that sidecar"
    )]
    MissingHiddenBytes { index: usize, why: &'static str },
    /// A hidden primitive's stored byte counts disagreed with its vertex/index counts.
    #[error("the sidecar's bytes of it are not its {count} vertices and {indices} indices")]
    HiddenBytesLength { count: usize, indices: usize },
    /// A hidden primitive's stored index was out of bounds.
    #[error("the sidecar's index {stored} names none of its vertices")]
    HiddenIndexOutOfRange { stored: u32 },
    /// An index plus `vertex_ofs` overflowed `u16`.
    #[error("primitive {index}'s index {local} plus vertex_ofs passes a u16")]
    IndexPastU16 { index: usize, local: u32 },
    /// A primitive buffer field overflowed `u32`.
    #[error("primitive {index}'s {field} passes a u32")]
    BufferFieldPastU32 { index: usize, field: &'static str },
    /// Parsing a built model during distance comparison failed.
    #[error("model version {version} has no layout here")]
    UnsupportedModelVersion { version: u16 },
    /// Exporting the built model during distance comparison failed.
    #[error("{0}")]
    Export(#[from] ExportError),
    /// A primitive present in the document was missing in the built model.
    #[error("primitive {index} of the document is not in the model")]
    MissingBuiltPrimitive { index: usize },
    /// A primitive's vertex count differed between the document and built model.
    #[error("primitive {index} has {document} vertices in the document and {built} in the model")]
    PrimitiveVertexCountMismatch {
        index: usize,
        document: usize,
        built: usize,
    },
}
