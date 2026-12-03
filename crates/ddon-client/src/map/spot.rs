//! The map spots: rMapSpotData (`.msd`), the spots a map marks, and rMapSpotStageList (`.msl`),
//! the stages whose maps show them.
//!
//! Both loads read, through an `MtDataReader`, the magic and the version (`u32` each; the
//! season 2 build loads version 0 of each and refuses another), then a `u32` count and that
//! many records by their `Data::load`:
//!
//! - `rMapSpotData::load` (`rMapSpotData.cpp`), magic `msd\0`: each `rMapSpotData::Data`
//!   (`rMapSpotData.h`) is `mPos` by `readV3`, `mMessId` (`u32`), `mFloorNo` and `mGroupNo`
//!   (`s32`) and `mFloorCheck` (`readU8`, a bool);
//! - `rMapSpotStageList::load` (`rMapSpotStageList.cpp`), magic `msl\0`: each
//!   `rMapSpotStageList::Data` (`rMapSpotStageList.h`) is `mStageNo` (`s32`).
//!
//! Neither class has a save; the writers write the loads' reads in their order and compute the
//! count from the records they hold. No value is a pointer, so the PC and PS4 layouts are the
//! same bytes.

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, resource};
use crate::tbl2::types::{Array, Bool, F32, List};
use binrw::binrw;

/// A map spot file: the magic, then the version that selects its layout.
#[resource(
    class = "rMapSpotData",
    ext = "msd",
    magic = 0x0064_736d_u32,
    ps4 = Ps4Route::Same,
    season2 = V0
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rMapSpotData")]
pub enum MapSpotData {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 0u32)]
    V0(Spots),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// A map spot stage list file: the magic, then the version that selects its layout.
#[resource(
    class = "rMapSpotStageList",
    ext = "msl",
    magic = 0x006c_736d_u32,
    ps4 = Ps4Route::Same,
    season2 = V0
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rMapSpotStageList")]
pub enum MapSpotStageList {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 0u32)]
    V0(SpotStages),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// rMapSpotData's members after the version: the spots.
#[derive(FieldTable)]
#[field_table(record = "rMapSpotData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Spots {
    #[field(name = "mpArray", kind = "Data[count]", member_offset = 0x70, elements)]
    pub data: List<Spot>,
}

/// rMapSpotStageList's members after the version: the stages.
#[derive(FieldTable)]
#[field_table(record = "rMapSpotStageList")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct SpotStages {
    #[field(name = "mpArray", kind = "Data[count]", member_offset = 0x70, elements)]
    pub data: List<SpotStage>,
}

/// `rMapSpotData::Data`: one spot.
#[derive(FieldTable)]
#[field_table(record = "rMapSpotData::Data")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    #[field(name = "mPos", kind = "vector3", member_offset = 0x10)]
    pub pos: Array<F32, 3>,
    #[field(name = "mMessId", member_offset = 0x20)]
    pub mess_id: u32,
    #[field(name = "mFloorNo", member_offset = 0x24)]
    pub floor_no: i32,
    #[field(name = "mGroupNo", member_offset = 0x28)]
    pub group_no: i32,
    #[field(name = "mFloorCheck", member_offset = 0x2c)]
    pub floor_check: Bool,
}

/// `rMapSpotStageList::Data`: one stage.
#[derive(FieldTable)]
#[field_table(record = "rMapSpotStageList::Data")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct SpotStage {
    #[field(name = "mStageNo", member_offset = 0x8)]
    pub stage_no: i32,
}
