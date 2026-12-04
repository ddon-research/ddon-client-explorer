//! rPartnerPawnTalk (`.ppt`): the partner pawn's talk groups, each a list of talks with their
//! types.
//!
//! `rPartnerPawnTalk::save` (`rPartnerPawnTalk.cpp`, its types in `rPartnerPawnTalk.h`) writes
//! the magic `ppt\0`, `DATA_VERSION`, the group count and `nSizeBinary` (`u32` each), then each
//! `InfoBinary`: its talk count and each `InfoBinary::TalkDataBinary`'s `mTalk` and `mType`.
//! `rPartnerPawnTalk::load` refuses another magic or version, allocates `nSizeBinary` bytes and
//! constructs the groups and their talks in them.
//!
//! `nSizeBinary` is that block's size: the `InfoBinary`s, rounded up to 16, then each group's
//! `TalkDataBinary`s, rounded up to 16 again. An `InfoBinary` is 12 bytes in the 32-bit client
//! (its virtual table's pointer, `mpTalkList` and `mTalkListNum`) and a `TalkDataBinary` 8
//! (the pointer and two `u16`). The writer computes both counts and the size, and the reader
//! refuses another size. The PS4 build's records are 24 and 16 bytes, so its `nSizeBinary` is
//! another number and the PS4 layout is refused by name.

use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, count, placed_refusal, placed_size, resource};
use crate::tbl2::types::List;
use binrw::binrw;

/// What a PS4 file is refused for.
pub const PS4_WHAT: &str = "rPartnerPawnTalk's PS4 layout";
/// Why a PS4 file is refused.
pub const PS4_WHY: &str = "nSizeBinary counts the groups as the 64-bit build holds them";

/// The refusal of a PS4 file.
pub const PS4_REFUSED: Error = Error::Invalid {
    what: PS4_WHAT,
    why: PS4_WHY,
};

/// `sizeof(InfoBinary)` and `sizeof(InfoBinary::TalkDataBinary)` in the 32-bit client.
const INFO_SIZE: usize = 12;
const TALK_DATA_SIZE: usize = 8;

/// A partner pawn talk file: the magic, then the version that selects its layout.
#[resource(
    class = "rPartnerPawnTalk",
    ext = "ppt",
    magic = 0x0074_7070_u32,
    ps4 = Ps4Route::Refused { what: PS4_WHAT, why: PS4_WHY },
    season2 = V1
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rPartnerPawnTalk")]
pub enum PartnerPawnTalk {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 1u32)]
    V1(Groups),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 1's members: the group count, the block's size, then the groups.
#[derive(FieldTable)]
#[field_table(record = "rPartnerPawnTalk")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Groups {
    #[field(name = "mArrayNum", member_offset = 0x78)]
    #[br(temp)]
    #[bw(try_calc = count(groups.len(), "mArrayNum"))]
    array_num: u32,
    #[field(name = "nSizeBinary")]
    #[br(temp)]
    #[bw(try_calc = binary_size(groups))]
    size_binary: u32,
    /// `mpArray`: the groups, in the file's order.
    #[field(
        name = "mpArray",
        kind = "InfoBinary[mArrayNum]",
        member_offset = 0x70,
        elements
    )]
    #[br(
        count = array_num,
        assert(
            binary_size(&groups) == Ok(size_binary),
            placed_refusal("nSizeBinary", 12, size_binary, binary_size(&groups))
        )
    )]
    pub groups: Vec<Info>,
}

/// `nSizeBinary`: the block `load` constructs `groups` and their talks in.
fn binary_size(groups: &[Info]) -> Result<u32, Error> {
    let talks = groups.iter().map(|group| group.talks.0.len());
    placed_size(INFO_SIZE, TALK_DATA_SIZE, talks, "nSizeBinary")
}

/// `rPartnerPawnTalk::InfoBinary` as a file holds it.
#[derive(FieldTable)]
#[field_table(record = "rPartnerPawnTalk::InfoBinary")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    /// `mpTalkList`: the group's talks, `mTalkListNum` of them.
    #[field(name = "mpTalkList", member_offset = 0x8, elements)]
    pub talks: List<TalkData>,
}

/// `rPartnerPawnTalk::InfoBinary::TalkDataBinary` as a file holds it.
#[derive(FieldTable)]
#[field_table(record = "rPartnerPawnTalk::InfoBinary::TalkDataBinary")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TalkData {
    #[field(name = "mTalk", member_offset = 0x8)]
    pub talk: u16,
    #[field(name = "mType", member_offset = 0xa)]
    pub kind: u16,
}
