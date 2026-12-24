#![expect(
    clippy::manual_range_patterns,
    reason = "resource macro expands consecutive magic variants into an OR pattern"
)]
//! rStageAdjoinList (`.sal`): a stage's routes to every other stage, one file per stage.
//!
//! `rStageAdjoinList::load` (`rStageAdjoinList.h`) reads, through an `MtDataReader` with no
//! pointer: the magic `SAL\0` and the version (`u32` each), then the version's layout.
//!
//! - Version 4, the version the season 2 build loads: `mStageNo` (`u16`), `mAdjoinInfo` by
//!   `nDDOIO::readMtArray` (a `u32` count, then per `cAdjoinInfo` its `mIndex` list, a `u32`
//!   count of `u16` indices into `mJumpPosition`, then `mDestinationStageNo` and `mNextStageNo`
//!   (`u16`) and `mPriority` (one byte)), then `mJumpPosition` (a `u32` count, then per
//!   `cJumpPosition` `mPos` by `readV3`, `mQuestId` and `mFlagId`).
//! - Version 3: the stage as an `s32`, then the adjoins, each its destination and next stage
//!   (`s32` each), its own jump positions (a `u32` count of the same 20-byte positions), two
//!   `u32`s and the priority; no list follows them. Its layout is `rStageAdjoinList::load` of
//!   the build 02000004 (0x6A7C80, the positions by
//!   `nDDOIO::readMtArray<rStageAdjoinList::cAdjoinInfo::cVector3>` at 0x19DD2E0), which
//!   reads version 3: a lead, not the season 2 build's code, and its member names are version
//!   4's for the same values.
//!
//! The writer computes every count from the lists it holds. No value is a pointer, so the PC
//! and PS4 layouts are the same bytes.

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, resource};
use crate::tbl2::types::{Array, F32, List};
use binrw::binrw;

/// An adjoin list file: the magic, then the version that selects its layout.
#[resource(
    class = "rStageAdjoinList",
    ext = "sal",
    magic = 0x004c_4153_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rStageAdjoinList")]
pub enum StageAdjoinList {
    /// The version the season 2 build loads.
    #[brw(magic = 4u32)]
    V4(AdjoinList),
    /// Version 3: each adjoin holds its own positions.
    #[brw(magic = 3u32)]
    V3(AdjoinListV3),
    /// Version 2, the version the season 1 build loads (`rStageAdjoinList::load`).
    #[field(skip)]
    #[builds(from = 01010004, to = 01020003)]
    #[brw(magic = 2u32)]
    V2(AdjoinListV2),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 2's members: the stage and its adjoins.
#[derive(FieldTable)]
#[field_table(record = "rStageAdjoinList version 2")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct AdjoinListV2 {
    #[field(name = "mStageNo")]
    pub stage_no: i32,
    #[field(name = "mAdjoinInfo", elements)]
    pub adjoins: List<AdjoinInfoV2>,
}

/// Version 2's adjoin: destination and next stage, and jump positions as vectors only.
#[derive(FieldTable)]
#[field_table(record = "rStageAdjoinList::cAdjoinInfo version 2")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct AdjoinInfoV2 {
    #[field(name = "mDestinationStageNo")]
    pub destination_stage_no: i32,
    #[field(name = "mNextStageNo")]
    pub next_stage_no: i32,
    #[field(name = "mJumpPosition", kind = "vector3[count]")]
    pub jump_positions: List<Array<F32, 3>>,
}

/// Version 4's members: the stage, its adjoins and the jump positions they index.
#[derive(FieldTable)]
#[field_table(record = "rStageAdjoinList")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct AdjoinList {
    #[field(name = "mStageNo", member_offset = 0xb0)]
    pub stage_no: u16,
    #[field(name = "mAdjoinInfo", member_offset = 0x70, elements)]
    pub adjoins: List<AdjoinInfo>,
    #[field(name = "mJumpPosition", member_offset = 0x90, elements)]
    pub jump_positions: List<JumpPosition>,
}

/// `rStageAdjoinList::cAdjoinInfo`: a route to a stage.
#[derive(FieldTable)]
#[field_table(record = "rStageAdjoinList::cAdjoinInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct AdjoinInfo {
    /// `mIndex`: each `cIndex::mIndex`, an index into `mJumpPosition`.
    #[field(name = "mIndex", member_offset = 0x8)]
    pub indices: List<u16>,
    #[field(name = "mDestinationStageNo", member_offset = 0x28)]
    pub destination_stage_no: u16,
    #[field(name = "mNextStageNo", member_offset = 0x2a)]
    pub next_stage_no: u16,
    #[field(name = "mPriority", member_offset = 0x2c)]
    pub priority: u8,
}

/// `rStageAdjoinList::cJumpPosition`: where a player crossing in is put.
#[derive(FieldTable)]
#[field_table(record = "rStageAdjoinList::cJumpPosition")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct JumpPosition {
    #[field(name = "mPos", kind = "vector3", member_offset = 0x10)]
    pub pos: Array<F32, 3>,
    #[field(name = "mQuestId", member_offset = 0x20)]
    pub quest_id: u32,
    #[field(name = "mFlagId", member_offset = 0x24)]
    pub flag_id: u32,
}

/// Version 3's members: the stage and its adjoins.
#[derive(FieldTable)]
#[field_table(record = "rStageAdjoinList version 3")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct AdjoinListV3 {
    #[field(name = "mStageNo")]
    pub stage_no: i32,
    #[field(name = "mAdjoinInfo", elements)]
    pub adjoins: List<AdjoinInfoV3>,
}

/// Version 3's adjoin: its stages, its own jump positions, two words and the priority.
#[derive(FieldTable)]
#[field_table(record = "rStageAdjoinList::cAdjoinInfo version 3")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct AdjoinInfoV3 {
    #[field(name = "mDestinationStageNo")]
    pub destination_stage_no: i32,
    #[field(name = "mNextStageNo")]
    pub next_stage_no: i32,
    #[field(name = "mJumpPosition", elements)]
    pub jump_positions: List<JumpPosition>,
    /// The first of the two words before the priority, kept as the file holds it.
    #[field(name = "mQuestId")]
    pub quest_id: u32,
    /// The second word before the priority, kept as the file holds it.
    #[field(name = "mFlagId")]
    pub flag_id: u32,
    #[field(name = "mPriority")]
    pub priority: u8,
}
