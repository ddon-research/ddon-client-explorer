//! rQuestTextData (`.qtd`): a quest's texts, each a type and a message of its `.gmd`, 1,355
//! loose files on the PC client.
//!
//! `rQuestTextData::load` reads, through an `MtDataReader`, the magic `QTD\0` and the version 2
//! (`u32` each), then `nDDOIO::readMtArray`: a count (`u32`) and that many `cTextData`, each
//! `mType` and `mMsgGmdIdx` (`u32` each, `cTextData::load`, `rQuestTextData.h`, at 0x8 and
//! 0xc in memory); `rQuestTextData::save` writes the same. The two layouts are the same bytes.

use crate::core::{FieldTable, Ps4Route, Rest, count, resource};
use binrw::binrw;
use serde::{Deserialize, Serialize};

/// A quest text file: the magic, then the version that selects its layout.
#[resource(
    class = "rQuestTextData",
    ext = "qtd",
    magic = 0x0044_5451_u32,
    ps4 = Ps4Route::Same,
    season2 = V2
)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, FieldTable)]
#[field_table(record = "rQuestTextData")]
pub enum QuestText {
    /// The version the season 2 build loads.
    #[brw(magic = 2u32)]
    V2(Texts),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 2's texts.
#[derive(FieldTable)]
#[field_table(record = "rQuestTextData")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Texts {
    #[br(temp)]
    #[bw(try_calc = count(texts.len(), "the count"))]
    count: u32,
    /// `mTextDataArray`.
    #[field(name = "mTextDataArray", kind = "cTextData[count]", elements)]
    #[br(count = count)]
    pub texts: Vec<TextData>,
}

/// `rQuestTextData::cTextData`.
#[derive(FieldTable)]
#[field_table(record = "cTextData")]
#[binrw]
#[brw(little)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextData {
    /// `mType`.
    #[field(name = "mType", member_offset = 0x8)]
    pub kind: u32,
    /// `mMsgGmdIdx`: the message's index in the quest's `.gmd`.
    #[field(name = "mMsgGmdIdx", member_offset = 0xc)]
    pub msg_gmd_idx: u32,
}
