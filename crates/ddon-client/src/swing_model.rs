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
//! Both buffers are kept as bytes. The writer computes the vertex buffer's size from the
//! bytes it holds, and refuses primitive records whose length is not 64 bytes per primitive.
//! No value is a pointer, so the PC and PS4 layouts are the same bytes.

use crate::core::model;
use crate::core::{FieldTable, Payload, PayloadSize, Ps4Route, Rest, SizedPayload, resource};
use crate::tbl2::types::F32;
use binrw::binrw;

/// The width of an `rSwingModel::PRIMITIVE_QUANT_INFO` in memory and in the file.
pub const QUANT_INFO_WIDTH: u32 = 0x40;

/// The primitive records' name in a refusal.
const QUANT_INFO: &str = "the primitive quantization records";

/// A swing model file: the magic, then the version that selects its layout.
#[resource(
    class = "rSwingModel",
    ext = "swm",
    magic = 0x004d_5753_u32,
    ps4 = Ps4Route::Same,
    season2 = V3805
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rSwingModel")]
pub enum SwingModel {
    /// `DATA_VERSION`, the version the season 2 build loads.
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
    /// The number of primitives, each with a record in `mpPrimQuantInfo`.
    #[field(name = "prim_count")]
    pub prim_count: u32,
    /// `mpPrimQuantInfo`: a `PRIMITIVE_QUANT_INFO` per primitive, each `quant_scale`
    /// (`MtVector3` at 0x0), `vertex_base` (`u32` at 0x10), `quant_offset` (`MtVector3` at
    /// 0x20) and a word of bit fields at 0x30.
    #[field(name = "mpPrimQuantInfo", member_offset = 0x70)]
    #[br(args_raw = PayloadSize::records(QUANT_INFO, prim_count, QUANT_INFO_WIDTH))]
    #[bw(args_raw = PayloadSize::records(QUANT_INFO, *prim_count, QUANT_INFO_WIDTH))]
    pub prim_quant_info: Payload,
    /// `mpVertexBuffer`'s content, after its size in bytes.
    #[field(name = "mpVertexBuffer", member_offset = 0x78)]
    pub vertices: SizedPayload,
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
}
