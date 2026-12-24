//! rAreaInfo (`.ari`): the game's area list, its magic, its version, and the areas `load` reads.
//!
//! `rAreaInfo::load` (`rAreaInfo.cpp`, its type in `rAreaInfo.h`) compares the magic `ARI\0`
//! and version `2`, then reads the `cAreaInfo` count and each entry. In season 1 (`01010004` to
//! `01020003`) each entry holds `mAreaId` (`u32`) alone; in season 2 (`02030004` to `02030010`)
//! each entry holds `mAreaId` (`u32`), `mPosX` (`i32`), and `mPosY` (`i32`).

use crate::core::{Family, FieldTable, Ps4Route, Rest, model, resource};
use crate::tbl2::types as t;
use binrw::binrw;

/// `rAreaInfo::cAreaInfo` as season 1 files hold it.
#[derive(FieldTable)]
#[field_table(record = "rAreaInfo::cAreaInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct AreaInfoEntryS1 {
    #[field(name = "mAreaId", member_offset = 0x4)]
    pub area_id: u32,
}

/// `rAreaInfo`'s season 1 reads, in the load's order.
#[derive(FieldTable)]
#[field_table(record = "rAreaInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct AreaInfoV2S1 {
    #[field(name = "mAreaInfo", member_offset = 0x70, elements)]
    pub area_info: t::List<AreaInfoEntryS1>,
}

/// `rAreaInfo::cAreaInfo`'s reads, in the load's order.
#[derive(FieldTable)]
#[field_table(record = "rAreaInfo::cAreaInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct RAreaInfoCAreaInfo {
    #[field(name = "mAreaId", member_offset = 0x8)]
    pub area_id: u32,
    #[field(name = "mPosX", member_offset = 0xc)]
    pub pos_x: i32,
    #[field(name = "mPosY", member_offset = 0x10)]
    pub pos_y: i32,
}

/// `rAreaInfo`'s reads, in the load's order.
#[derive(FieldTable)]
#[field_table(record = "rAreaInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct AreaInfoV2 {
    #[field(name = "mAreaInfo", member_offset = 0x70, elements)]
    pub area_info: t::List<RAreaInfoCAreaInfo>,
}

// DD_ONLINE/prog/rAreaInfo.cpp, DD_ONLINE/prog/rAreaInfo.h
/// `rAreaInfo` (`.ari`): its magic, its version, then the members `load` reads.
#[resource(
    class = "rAreaInfo",
    ext = "ari",
    magic = 0x0049_5241_u32,
    ps4 = Ps4Route::Same,
    family = Family::Class,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rAreaInfo")]
pub enum AreaInfo {
    /// The version `load` compares, the one the season 2 build loads.
    #[brw(magic = 2u32)]
    V2(Box<AreaInfoV2>),
    /// Version 2 in season 1 (`01010004` to `01020003`): `mAreaId` per entry.
    #[field(skip)]
    #[brw(magic = 2u32)]
    #[builds(from = 01010004, to = 01020003)]
    V2S1(Box<AreaInfoV2S1>),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}
