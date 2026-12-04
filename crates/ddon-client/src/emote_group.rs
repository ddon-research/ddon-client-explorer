//! rEmoteGroup (`.peg`): the emote groups, each a list of emotes.
//!
//! `rEmoteGroup::save` (`rEmoteGroup.cpp`, its types in `rEmoteGroup.h`) writes the magic
//! `peg\0`, `DATA_VERSION`, the group count and `nSizeBinary` (`u32` each), then each
//! `InfoBinary`: its emote count and each `InfoBinary::MotDataBinary`'s `mEmo`.
//! `rEmoteGroup::load` refuses another magic or version, allocates `nSizeBinary` bytes and
//! constructs the groups and their emotes in them.
//!
//! `nSizeBinary` is that block's size: the `InfoBinary`s, rounded up to 16, then each group's
//! `MotDataBinary`s, rounded up to 16 again. An `InfoBinary` is 12 bytes in the 32-bit client
//! (its virtual table's pointer, `mpMotList` and `mMotListNum`) and a `MotDataBinary` 8 (the
//! pointer and `mEmo`, aligned to 4). The writer computes both counts and the size, and the
//! reader refuses another size. The PS4 build's records are 24 and 16 bytes, so its
//! `nSizeBinary` is another number and the PS4 layout is refused by name.

use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, count, placed_refusal, placed_size, resource};
use crate::tbl2::types::List;
use binrw::binrw;

/// What a PS4 file is refused for.
pub const PS4_WHAT: &str = "rEmoteGroup's PS4 layout";
/// Why a PS4 file is refused.
pub const PS4_WHY: &str = "nSizeBinary counts the groups as the 64-bit build holds them";

/// The refusal of a PS4 file.
pub const PS4_REFUSED: Error = Error::Invalid {
    what: PS4_WHAT,
    why: PS4_WHY,
};

/// `sizeof(InfoBinary)` and `sizeof(InfoBinary::MotDataBinary)` in the 32-bit client.
const INFO_SIZE: usize = 12;
const MOT_DATA_SIZE: usize = 8;

/// An emote group file: the magic, then the version that selects its layout.
#[resource(
    class = "rEmoteGroup",
    ext = "peg",
    magic = 0x0067_6570_u32,
    ps4 = Ps4Route::Refused { what: PS4_WHAT, why: PS4_WHY },
    season2 = V1
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rEmoteGroup")]
pub enum EmoteGroup {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 1u32)]
    V1(Groups),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 1's members: the group count, the block's size, then the groups.
#[derive(FieldTable)]
#[field_table(record = "rEmoteGroup")]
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

/// `nSizeBinary`: the block `load` constructs `groups` and their emotes in.
fn binary_size(groups: &[Info]) -> Result<u32, Error> {
    let emotes = groups.iter().map(|group| group.emotes.0.len());
    placed_size(INFO_SIZE, MOT_DATA_SIZE, emotes, "nSizeBinary")
}

/// `rEmoteGroup::InfoBinary` as a file holds it.
#[derive(FieldTable)]
#[field_table(record = "rEmoteGroup::InfoBinary")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    /// `mpMotList`: the group's emotes, `mMotListNum` of them.
    #[field(name = "mpMotList", member_offset = 0x8, elements)]
    pub emotes: List<MotData>,
}

/// `rEmoteGroup::InfoBinary::MotDataBinary` as a file holds it.
#[derive(FieldTable)]
#[field_table(record = "rEmoteGroup::InfoBinary::MotDataBinary")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MotData {
    #[field(name = "mEmo", member_offset = 0x8)]
    pub emo: i16,
}
