//! The field area classes: rFieldAreaAdjoinList (`.faa`), a field area's routes to its
//! neighbouring stages, and rFieldAreaList (`.fal`), the field areas with their stages.
//!
//! `rFieldAreaAdjoinList::load` (`rFieldAreaAdjoinList.cpp`) reads, through an `MtDataReader`:
//! the magic `FAA\0` and the version (`u32` each; the season 2 build loads version 2 and
//! refuses another), `mFieldAreaId` (`s16`) and a `u32` count of `cAdjoinInfo`, each
//! `mDestinationStageNo` and `mNextStageNo` (`s16`), `mPositions` by `nDDOIO::readMtArray` (a
//! `u32` count, then each `cVector3::load`, `rFieldAreaAdjoinList.h`: `mPos` by `readV3`,
//! `mQuestId` and `mFlagId`) and `mPriority` (one byte).
//!
//! `rFieldAreaList::load` (`rFieldAreaList.cpp`) reads the magic `FAl\0` and the version (2),
//! then a `u32` count of `cFieldAreaInfo`, each `mFieldAreaId` and `mGmdIdx` (`u32`),
//! `mLandId` and `mAreaId` (`u16`), then `mStageNoList` and `mBelongStageNoList` by
//! `nDDOIO::readMtArray` (each a `u32` count of `cStageNo::load`, `rFieldAreaList.h`: one
//! `s32`).
//!
//! Each class's `save` writes the same values in the same order; the writers compute every
//! count from the records they hold. No value is a pointer, so the PC and PS4 layouts are the
//! same bytes.

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, resource};
use crate::tbl2::types::{Array, F32, List};
use binrw::binrw;

/// A field area adjoin list file: the magic, then the version that selects its layout.
#[resource(
    class = "rFieldAreaAdjoinList",
    ext = "faa",
    magic = 0x0041_4146_u32,
    ps4 = Ps4Route::Same,
    season2 = V2
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rFieldAreaAdjoinList")]
pub enum FieldAreaAdjoinList {
    /// The version the season 2 build loads.
    #[brw(magic = 2u32)]
    V2(AdjoinList),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 2's members: the field area and its adjoins.
#[derive(FieldTable)]
#[field_table(record = "rFieldAreaAdjoinList")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct AdjoinList {
    #[field(name = "mFieldAreaId", member_offset = 0x7c)]
    pub field_area_id: i16,
    #[field(
        name = "mpArray",
        kind = "cAdjoinInfo[count]",
        member_offset = 0x70,
        elements
    )]
    pub adjoins: List<AdjoinInfo>,
}

/// `rFieldAreaAdjoinList::cAdjoinInfo`: a route to a stage.
#[derive(FieldTable)]
#[field_table(record = "rFieldAreaAdjoinList::cAdjoinInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct AdjoinInfo {
    #[field(name = "mDestinationStageNo", member_offset = 0x28)]
    pub destination_stage_no: i16,
    #[field(name = "mNextStageNo", member_offset = 0x2a)]
    pub next_stage_no: i16,
    #[field(
        name = "mPositions",
        kind = "cVector3[count]",
        member_offset = 0x8,
        elements
    )]
    pub positions: List<Position>,
    #[field(name = "mPriority", member_offset = 0x2c)]
    pub priority: u8,
}

/// `rFieldAreaAdjoinList::cAdjoinInfo::cVector3`: where a player crossing in is put.
#[derive(FieldTable)]
#[field_table(record = "rFieldAreaAdjoinList::cAdjoinInfo::cVector3")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Position {
    #[field(name = "mPos", kind = "vector3", member_offset = 0x10)]
    pub pos: Array<F32, 3>,
    #[field(name = "mQuestId", member_offset = 0x20)]
    pub quest_id: u32,
    #[field(name = "mFlagId", member_offset = 0x24)]
    pub flag_id: u32,
}

/// A field area list file: the magic, then the version that selects its layout.
#[resource(
    class = "rFieldAreaList",
    ext = "fal",
    magic = 0x006c_4146_u32,
    ps4 = Ps4Route::Same,
    season2 = V2
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rFieldAreaList")]
pub enum FieldAreaList {
    /// The version the season 2 build loads.
    #[brw(magic = 2u32)]
    V2(FieldAreas),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 2's members: the field areas.
#[derive(FieldTable)]
#[field_table(record = "rFieldAreaList")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct FieldAreas {
    #[field(
        name = "mpArray",
        kind = "cFieldAreaInfo[count]",
        member_offset = 0x70,
        elements
    )]
    pub areas: List<FieldAreaInfo>,
}

/// `rFieldAreaList::cFieldAreaInfo`: a field area, its land and area, and its stages.
#[derive(FieldTable)]
#[field_table(record = "rFieldAreaList::cFieldAreaInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct FieldAreaInfo {
    #[field(name = "mFieldAreaId", member_offset = 0x48)]
    pub field_area_id: u32,
    #[field(name = "mGmdIdx", member_offset = 0x4c)]
    pub gmd_idx: u32,
    #[field(name = "mLandId", member_offset = 0x54)]
    pub land_id: u16,
    #[field(name = "mAreaId", member_offset = 0x56)]
    pub area_id: u16,
    /// `mStageNoList`: each `cStageNo::mStageNo`.
    #[field(name = "mStageNoList", kind = "s32[count]", member_offset = 0x8)]
    pub stage_no_list: List<i32>,
    /// `mBelongStageNoList`: each `cStageNo::mStageNo`.
    #[field(name = "mBelongStageNoList", kind = "s32[count]", member_offset = 0x28)]
    pub belong_stage_no_list: List<i32>,
}
