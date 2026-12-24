//! rEffectStrip (`.efs`): the vertices an effect's strip follows over a model's joints.
//!
//! `rEffectStrip::save` (`rEffectStrip.cpp`, its types in `rEffectStrip.h`) writes `EFS_HEADER`
//! (32 bytes: `Magic` `EFS\0`, `Version` 0x20080912, `ParamBuffSize`, `EfsHeader320c`, which
//! it writes as zero, `PartsNum`, `JointNum`, `TotalVertexNum` and `TotalIndexNum`), then the
//! `ParamBuffSize` bytes of `mpParamBuff`, nothing more, so a byte after them is refused here.
//! `rEffectStrip::load` reads the whole file, refuses another magic or version, keeps the four
//! counts and copies `ParamBuffSize` bytes from byte 32. The model keeps the file's
//! `EfsHeader320c`, so the round trip gives it back.
//!
//! The parameter buffer is typed by the strip's readers ([`Parts`]); the writer computes
//! `ParamBuffSize` and `PartsNum` from the parts. `JointNum`, `TotalVertexNum` and
//! `TotalIndexNum` are kept as the header holds them. The header is fixed-width (no pointer),
//! so the two layouts are the same bytes.

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, count, resource};
use binrw::binrw;

mod parts;

pub use parts::{IndexParam, PartParam, Parts, PartsArgs, VertexParam};
/// An effect strip file: `Magic`, then the version that selects its layout.
#[resource(
    class = "rEffectStrip",
    ext = "efs",
    magic = 0x0053_4645_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "EFS_HEADER", magic = "Magic", version = "Version")]
pub enum EffectStrip {
    /// `EFS_HEADER::Version`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 0x2008_0912_u32)]
    V20080912(Strip),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 0x20080912's header after `Version`, and its parameter buffer.
#[derive(FieldTable)]
#[field_table(record = "EFS_HEADER")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Strip {
    #[field(name = "ParamBuffSize", member_offset = 0x78)]
    #[br(temp)]
    #[bw(try_calc = params.size())]
    param_buff_size: u32,
    /// `EfsHeader320c`.
    #[field(name = "EfsHeader320c")]
    pub header_320c: u32,
    /// `PartsNum`: the parts'.
    #[field(name = "PartsNum", member_offset = 0x7c)]
    #[br(temp)]
    #[bw(try_calc = count(params.0.len(), "PartsNum"))]
    parts_num: u32,
    /// `JointNum`: the joints its vertices blend over.
    #[field(name = "JointNum", member_offset = 0x80)]
    pub joint_num: u32,
    /// `TotalVertexNum`: every part's vertices.
    #[field(name = "TotalVertexNum", member_offset = 0x84)]
    pub total_vertex_num: u32,
    /// `TotalIndexNum`: every part's indices.
    #[field(name = "TotalIndexNum", member_offset = 0x88)]
    pub total_index_num: u32,
    /// `mpParamBuff`: the parts, `ParamBuffSize` bytes.
    #[field(name = "mpParamBuff", member_offset = 0x70)]
    #[br(args_raw = PartsArgs { parts_num, buff_size: param_buff_size })]
    pub params: Parts,
}
