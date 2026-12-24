//! rSwingModel (`.swm`): how a model sways in the wind: a quantization record per primitive,
//! one vertex buffer, and the swing's mode, frequency and flags.
//!
//! `rSwingModel::load` (`rSwingModel.cpp`) reads raw from the stream: `rSwingModel::HEADER`
//! (the magic `SWM\0`, `version`, which must be `DATA_VERSION` 3805, and `dummy`, which it does
//! not compare), a `u32` primitive count and that many `rSwingModel::PRIMITIVE_QUANT_INFO`
//! (64 bytes each as memory holds them) copied whole into `mpPrimQuantInfo`, a `u32` vertex
//! buffer size and that many bytes copied whole into the vertex buffer, then `mSwingMode`
//! (`u32`), `mFrequencyFactor` (`f32`) and `mHighPrecisionMode`, `mAdjustPosition`,
//! `mAdjustNormalTangent` and `mUseWorldPosition` (one byte each). The class has no save.
//!
//! The vertex buffer holds the swing streams' vertices in the shader package's input layout
//! for `mHighPrecisionMode`: `IASwing` where it is 0 (4 bytes a vertex: `SWING_ORIGIN`, three
//! `IEF_U8N` at 0, and `SWING_WEIGHT`, one `IEF_U8N` at 3), `IASwingHighPrecision` otherwise
//! (8 bytes: three `IEF_S16N` at 0 and one at 6). The load reads the buffer before the mode, so
//! the reader takes its bytes first and its vertices once the mode is read; a size that is not
//! a whole number of vertices is refused. The writer computes the buffer's size from the
//! vertices and the primitive count from the records, and refuses vertices of the layout the
//! mode does not name.
//! No value is a pointer, so the PC and PS4 layouts are the same bytes.

use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, Fill, Ps4Route, Rest, SizedPayload, count, resource};
use crate::sky::Vector3;
use crate::tbl2::types::F32;
use binrw::binrw;

/// The width of an `rSwingModel::PRIMITIVE_QUANT_INFO` in memory and in the file.
pub const QUANT_INFO_WIDTH: u32 = 0x40;

/// A swing model file: the magic, then the version that selects its layout.
#[resource(
    class = "rSwingModel",
    ext = "swm",
    magic = 0x004d_5753_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rSwingModel")]
pub enum SwingModel {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 3805u16)]
    V3805(Swing),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u16, bytes: Rest },
}

/// Version 3805's members, in the load's order.
#[derive(FieldTable)]
#[field_table(record = "rSwingModel")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Swing {
    /// `HEADER::dummy`: the half-word after the version, which the load does not compare,
    /// kept as the file holds it.
    #[field(name = "dummy")]
    pub dummy: u16,
    /// The number of primitives, each with a record in `mpPrimQuantInfo`: the records'.
    #[field(name = "prim_count")]
    #[br(temp)]
    #[bw(try_calc = count(prim_quant_info.len(), "prim_count"))]
    prim_count: u32,
    /// `mpPrimQuantInfo`: a `PRIMITIVE_QUANT_INFO` per primitive.
    #[field(
        name = "mpPrimQuantInfo",
        kind = "PRIMITIVE_QUANT_INFO[prim_count]",
        member_offset = 0x70,
        elements
    )]
    #[br(count = prim_count)]
    pub prim_quant_info: Vec<QuantInfo>,
    /// `mpVertexBuffer`'s content, after its size in bytes: the vertices' bytes.
    #[field(name = "mpVertexBuffer", member_offset = 0x78)]
    #[br(temp)]
    #[bw(try_calc = vertices.payload(*high_precision_mode))]
    vertex_buffer: SizedPayload,
    #[field(name = "mSwingMode", member_offset = 0x84)]
    pub swing_mode: u32,
    #[field(name = "mFrequencyFactor", member_offset = 0x88)]
    pub frequency_factor: F32,
    /// `mHighPrecisionMode`: the byte as the file holds it.
    #[field(name = "mHighPrecisionMode", kind = "bool", member_offset = 0x80)]
    pub high_precision_mode: u8,
    /// `mAdjustPosition`: the byte as the file holds it.
    #[field(name = "mAdjustPosition", kind = "bool", member_offset = 0x81)]
    pub adjust_position: u8,
    /// `mAdjustNormalTangent`: the byte as the file holds it.
    #[field(name = "mAdjustNormalTangent", kind = "bool", member_offset = 0x82)]
    pub adjust_normal_tangent: u8,
    /// `mUseWorldPosition`: the byte as the file holds it.
    #[field(name = "mUseWorldPosition", kind = "bool", member_offset = 0x83)]
    pub use_world_position: u8,
    /// `mpVertexBuffer`'s vertices, in the layout `mHighPrecisionMode` names.
    #[field(skip)]
    #[br(try_calc = SwingVertices::read(&vertex_buffer.0, high_precision_mode))]
    #[bw(ignore)]
    pub vertices: SwingVertices,
}

/// The refusal of a vertex buffer whose size is not a whole number of vertices.
pub const VERTEX_SIZE: Error = Error::Invalid {
    what: "mpVertexBuffer's size",
    why: "it is not a whole number of vertices of the layout mHighPrecisionMode names",
};

/// The refusal of vertices of the other layout than `mHighPrecisionMode` names.
pub const VERTEX_LAYOUT: Error = Error::Invalid {
    what: "mpVertexBuffer's vertices",
    why: "they are not of the layout mHighPrecisionMode names",
};

/// The swing streams' vertices, in one input layout for the whole buffer.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SwingVertices {
    /// `IASwing`, for `mHighPrecisionMode` 0.
    Standard(Vec<SwingVertex>),
    /// `IASwingHighPrecision`, for another `mHighPrecisionMode`.
    HighPrecision(Vec<SwingVertexHp>),
}

/// A vertex of `IASwing`: 4 bytes.
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SwingVertex {
    /// `SWING_ORIGIN`: three `IEF_U8N` at 0.
    pub origin: [U8n; 3],
    /// `SWING_WEIGHT`: one `IEF_U8N` at 3.
    pub weight: U8n,
}

/// A vertex of `IASwingHighPrecision`: 8 bytes.
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SwingVertexHp {
    /// `SWING_ORIGIN`: three `IEF_S16N` at 0.
    pub origin: [i16; 3],
    /// `SWING_WEIGHT`: one `IEF_S16N` at 6.
    pub weight: i16,
}

/// An `IEF_U8N` component: a `u8` the input assembler reads as the value over 255.
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(transparent)]
pub struct U8n(pub u8);

/// `IASwing`'s stride.
const STANDARD: usize = 4;
/// `IASwingHighPrecision`'s stride.
const HIGH_PRECISION: usize = 8;

impl SwingVertices {
    /// The vertices in `bytes`, in the layout `high_precision_mode` names.
    fn read(bytes: &[u8], high_precision_mode: u8) -> Result<Self, Error> {
        if high_precision_mode == 0 {
            let (vertices, rest) = bytes.as_chunks::<STANDARD>();
            if !rest.is_empty() {
                return Err(VERTEX_SIZE);
            }
            let vertex = |&[x, y, z, w]: &[u8; STANDARD]| SwingVertex {
                origin: [U8n(x), U8n(y), U8n(z)],
                weight: U8n(w),
            };
            return Ok(Self::Standard(vertices.iter().map(vertex).collect()));
        }
        let (vertices, rest) = bytes.as_chunks::<HIGH_PRECISION>();
        if !rest.is_empty() {
            return Err(VERTEX_SIZE);
        }
        let vertex = |&[x0, x1, y0, y1, z0, z1, w0, w1]: &[u8; HIGH_PRECISION]| SwingVertexHp {
            origin: [
                i16::from_le_bytes([x0, x1]),
                i16::from_le_bytes([y0, y1]),
                i16::from_le_bytes([z0, z1]),
            ],
            weight: i16::from_le_bytes([w0, w1]),
        };
        Ok(Self::HighPrecision(vertices.iter().map(vertex).collect()))
    }

    /// The buffer's bytes, refused where the vertices are not of the layout
    /// `high_precision_mode` names.
    fn payload(&self, high_precision_mode: u8) -> Result<SizedPayload, Error> {
        let bytes = match (self, high_precision_mode == 0) {
            (Self::Standard(vertices), true) => vertices
                .iter()
                .flat_map(|vertex| {
                    let [U8n(x), U8n(y), U8n(z)] = vertex.origin;
                    [x, y, z, vertex.weight.0]
                })
                .collect(),
            (Self::HighPrecision(vertices), false) => vertices
                .iter()
                .flat_map(|vertex| {
                    let [x, y, z] = vertex.origin;
                    [x, y, z, vertex.weight]
                        .into_iter()
                        .flat_map(i16::to_le_bytes)
                })
                .collect(),
            _ => return Err(VERTEX_LAYOUT),
        };
        Ok(SizedPayload(bytes))
    }
}

/// `rSwingModel::PRIMITIVE_QUANT_INFO`, 64 bytes as memory holds it: a primitive's swing
/// stream and the dequantization its vertex shader takes.
///
/// The draw (`0x1592390`, `0x15928E0`, `0x1593140` in the PC client) reads: `quant_scale`'s and
/// `quant_offset`'s x, y and z into vertex shader constants; `vertex_base` as the swing
/// stream's offset in the vertex buffer; the word at 0x30's byte 2 as that stream's vertex
/// stride, 0 leaving the primitive unswung; and bits 24, 25 and 27 of the word to pick the
/// shader states and constants. Bits 0 to 15, 26 and 28 to 31 are read by no code of the draw
/// and are kept as the file holds them. The bytes after `vertex_base` and after the word hold
/// the fill 0xCD in all 412 swm files of the client (206 loose, 206 archive entries): the writer
/// writes it and a file with another byte is refused. Each vector's w is zero in all 412.
#[derive(FieldTable)]
#[field_table(record = "rSwingModel::PRIMITIVE_QUANT_INFO")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one bit of the word at 0x30 that the draw reads"
)]
pub struct QuantInfo {
    #[field(name = "quant_scale", kind = "MtVector3", member_offset = 0)]
    pub quant_scale: Vector3,
    /// The swing stream's offset in the vertex buffer, in bytes.
    #[field(name = "vertex_base", member_offset = 0x10)]
    pub vertex_base: u32,
    #[field(name = "padding", member_offset = 0x14)]
    #[br(temp)]
    #[bw(calc = Fill)]
    padding: Fill<12, 0xCD>,
    #[field(name = "quant_offset", kind = "MtVector3", member_offset = 0x20)]
    pub quant_offset: Vector3,
    #[field(
        bits = "low:16, stride:8, default_constants:1, swing_shader:1, bit26:1, shader_variant:1, high:4",
        member_offset = 0x30
    )]
    #[br(temp)]
    #[bw(try_calc = pack_word(*low, *stride, [*default_constants, *swing_shader, *bit26, *shader_variant], *high))]
    word: u32,
    /// Bits 0 to 15 of the word, which the draw does not read.
    #[field(skip)]
    #[br(calc = u16::from_le_bytes([word.to_le_bytes()[0], word.to_le_bytes()[1]]))]
    #[bw(ignore)]
    pub low: u16,
    /// Bits 16 to 23: the swing stream's vertex stride in bytes; 0 draws the primitive unswung.
    #[field(skip)]
    #[br(calc = word.to_le_bytes()[2])]
    #[bw(ignore)]
    pub stride: u8,
    /// Bit 24: the swing's vertex shader constants are the fixed defaults rather than the
    /// model's transform and `mFrequencyFactor` (`0x15928E0`).
    #[field(skip)]
    #[br(calc = word & (1 << 24) != 0)]
    #[bw(ignore)]
    pub default_constants: bool,
    /// Bit 25: the swing's shader states are set; clear, the unswung ones (`0x1593140`).
    #[field(skip)]
    #[br(calc = word & (1 << 25) != 0)]
    #[bw(ignore)]
    pub swing_shader: bool,
    /// Bit 26, passed to the shader state choice (`0x1593140`), which does not read it.
    #[field(skip)]
    #[br(calc = word & (1 << 26) != 0)]
    #[bw(ignore)]
    pub bit26: bool,
    /// Bit 27: with `swing_shader`, the second of the swing's two shader states
    /// (`0x1593140`).
    #[field(skip)]
    #[br(calc = word & (1 << 27) != 0)]
    #[bw(ignore)]
    pub shader_variant: bool,
    /// Bits 28 to 31, which the draw does not read: 0xC in all 412 files of the client.
    #[field(skip)]
    #[br(calc = word.to_le_bytes()[3] >> 4)]
    #[bw(ignore)]
    pub high: u8,
    #[field(name = "tail", member_offset = 0x34)]
    #[br(temp)]
    #[bw(calc = Fill)]
    tail: Fill<12, 0xCD>,
}

/// The word at 0x30 from its bit fields: `low`, `stride`, bits 24 to 27 in order, then `high`,
/// refused when it does not fit its 4 bits.
fn pack_word(low: u16, stride: u8, bits: [bool; 4], high: u8) -> Result<u32, Error> {
    if high > 0xf {
        return Err(Error::Overflow {
            what: "PRIMITIVE_QUANT_INFO's high bits",
        });
    }
    let flags = bits
        .iter()
        .rev()
        .fold(high, |flags, bit| flags << 1 | u8::from(*bit));
    let [low0, low1] = low.to_le_bytes();
    Ok(u32::from_le_bytes([low0, low1, stride, flags]))
}
