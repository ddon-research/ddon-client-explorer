//! rEffect2D (`.e2d`): a 2D effect's units and their parameters.
//!
//! `rEffect2D::save` (`rEffect2D.cpp`, its types in `rEffect2D.h`) writes `E2D_HEADER` (32
//! bytes: `Magic` 0x00443245, `Version` 0x20120306, `ParamBuffSize`, `ListNum`, `BaseFps` and
//! three words it writes as zero, `E2DHeader3214`, `E2DHeader3218` and `E2DHeader321c`), then
//! the `ParamBuffSize` bytes of `mpParamBuff`, nothing more, so a byte after them is refused
//! here. `rEffect2D::load` reads the whole file, refuses another magic or version, keeps
//! `BaseFps` and `ListNum` and copies `ParamBuffSize` bytes from after the header. The model
//! keeps the file's three words, so the round trip gives them back.
//!
//! The parameter buffer is kept as its bytes, and `ListNum` as the header holds it: the load
//! copies the buffer whole, and its records are the `E2D_*` structs of `rEffect2D.h`, chosen
//! per unit by type codes and linked by offsets that the effect's run-time code follows;
//! decoding them by fields needs those readers. The header is fixed-width (no pointer), so the
//! two layouts are the same bytes.

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, count, resource};
use crate::tbl2::types::F32;
use binrw::binrw;

/// A 2D effect file: `Magic`, then the version that selects its layout.
#[resource(
    class = "rEffect2D",
    ext = "e2d",
    magic = 0x0044_3245_u32,
    ps4 = Ps4Route::Same,
    season2 = V20120306
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "E2D_HEADER", magic = "Magic", version = "Version")]
pub enum Effect2D {
    /// `E2D_HEADER::Version`, the version the season 2 build loads.
    #[brw(magic = 0x2012_0306_u32)]
    V20120306(Header),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 0x20120306's header after `Version`, and its parameter buffer.
#[derive(FieldTable)]
#[field_table(record = "E2D_HEADER")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Header {
    #[field(name = "ParamBuffSize", member_offset = 0x80)]
    #[br(temp)]
    #[bw(try_calc = count(params.len(), "ParamBuffSize"))]
    param_buff_size: u32,
    /// `ListNum`: the effect's units.
    #[field(name = "ListNum", member_offset = 0x84)]
    pub list_num: u32,
    /// `BaseFps`.
    #[field(name = "BaseFps", member_offset = 0x70)]
    pub base_fps: F32,
    /// `E2DHeader3214`.
    #[field(name = "E2DHeader3214")]
    pub header_3214: u32,
    /// `E2DHeader3218`.
    #[field(name = "E2DHeader3218")]
    pub header_3218: u32,
    /// `E2DHeader321c`.
    #[field(name = "E2DHeader321c")]
    pub header_321c: u32,
    /// `mpParamBuff`, `ParamBuffSize` bytes.
    #[field(name = "mpParamBuff", kind = "u8[ParamBuffSize]", member_offset = 0x78)]
    #[br(count = param_buff_size)]
    #[serde(with = "crate::bytes")]
    pub params: Vec<u8>,
}
