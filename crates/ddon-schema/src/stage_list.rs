//! rStageList (`.slt`): every stage of the game, with its type and its name's message.
//!
//! `rStageList::load` (`rStageList.cpp`) reads, through an `MtDataReader`: the magic `slt\0` and
//! `DATA_VERSION` (34, `u32` each), a `u32` count, then each `Info` by `Info::load`, its members
//! by `nDDOIO::readData` in the order [`Info`] holds them. `rStageList::save` writes the same.
//! No value is a pointer, so the PC and PS4 layouts are the same bytes.

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, resource};
use crate::tbl2::types::List;
use binrw::binrw;

/// A stage list file: the magic, then the version that selects its layout.
#[resource(
    class = "rStageList",
    ext = "slt",
    magic = 0x0074_6c73_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rStageList")]
pub enum StageList {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 34u32)]
    V34(Stages),
    /// `DATA_VERSION`, the version the season 1 build loads (`rStageList::load`).
    #[field(skip)]
    #[builds(from = 01010004, to = 01020003)]
    #[brw(magic = 26u32)]
    V26(StagesV26),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 26's header word and records.
#[derive(FieldTable)]
#[field_table(record = "rStageList")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct StagesV26 {
    #[field(name = "format_version")]
    pub format_version: u32,
    #[field(name = "mpArrayInfo", member_offset = 0x70, elements)]
    pub stages: List<InfoV26>,
}

impl StagesV26 {
    /// The record of stage `stage_no` (`mStageNo`), the first when two share it.
    pub fn by_stage_no(&self, stage_no: u32) -> Option<&InfoV26> {
        self.stages.0.iter().find(|info| info.stage_no == stage_no)
    }
}

/// `rStageList::Info` in version 26: one stage without `mVersion`.
#[derive(FieldTable)]
#[field_table(record = "rStageList::Info")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InfoV26 {
    #[field(name = "mStageNo", member_offset = 0x4)]
    pub stage_no: u32,
    /// `mType`, the stage's kind as a number.
    #[field(name = "mType", member_offset = 0x8)]
    pub stage_type: u32,
    #[field(name = "mRecommendLevel", member_offset = 0xc)]
    pub recommend_level: u8,
    /// `mMessageId`: the index of the stage's name in the stage names' message file.
    #[field(name = "mMessageId", member_offset = 0x10)]
    pub message_id: u32,
}

/// Version 34's records.
#[derive(FieldTable)]
#[field_table(record = "rStageList")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Stages {
    #[field(name = "mpArrayInfo", member_offset = 0x70, elements)]
    pub stages: List<Info>,
}

impl Stages {
    /// The record of stage `stage_no` (`mStageNo`), the first when two share it.
    pub fn by_stage_no(&self, stage_no: u32) -> Option<&Info> {
        self.stages.0.iter().find(|info| info.stage_no == stage_no)
    }
}

/// `rStageList::Info`: one stage.
#[derive(FieldTable)]
#[field_table(record = "rStageList::Info")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Info {
    #[field(name = "mStageNo", member_offset = 0x8)]
    pub stage_no: u32,
    /// `mType`, the stage's kind as a number.
    #[field(name = "mType", member_offset = 0xc)]
    pub stage_type: u32,
    #[field(name = "mRecommendLevel", member_offset = 0x10)]
    pub recommend_level: u8,
    /// `mMessageId`: the index of the stage's name in the stage names' message file.
    #[field(name = "mMessageId", member_offset = 0x14)]
    pub message_id: u32,
    #[field(name = "mVersion", member_offset = 0x18)]
    pub version: u32,
}
