//! rNPCMotMyRoom (`.nmm`): the motion sets an NPC plays in the player's room, each a list of
//! motions.
//!
//! `rNPCMotMyRoom::save` (`rNPCMotMyRoom.cpp`, its types in `rNPCMotMyRoom.h`) writes the magic
//! `nmm\0`, `DATA_VERSION`, the set count and `nSizeBinary` (`u32` each), then each
//! `InfoBinary`: `mTransOff` as one byte, its motion count, and each
//! `InfoBinary::MotDataBinary`'s twelve members in the order [`MotData`] holds them.
//! `rNPCMotMyRoom::load` refuses another magic or version, allocates `nSizeBinary` bytes and
//! constructs the sets and their motions in them.
//!
//! `nSizeBinary` is that block's size: the `InfoBinary`s, rounded up to 16, then each set's
//! `MotDataBinary`s, rounded up to 16 again. An `InfoBinary` is 16 bytes in the 32-bit client
//! (its virtual table's pointer, `mpMotList`, `mMotListNum` and `mTransOff` with its padding)
//! and a `MotDataBinary` 24 (the pointer, then its members from `mMotNoM` to `mMessage` as
//! `rNPCMotMyRoom.h` orders them, `mHaveItem` aligned to 2). The writer computes both counts
//! and the size, and the reader refuses another size. The PS4 build's records are 24 and 32
//! bytes, so its `nSizeBinary` is another number and the PS4 layout is refused by name.

use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, count, placed_refusal, placed_size, resource};
use crate::tbl2::types::{Bool, List};
use binrw::binrw;

/// What a PS4 file is refused for.
pub const PS4_WHAT: &str = "rNPCMotMyRoom's PS4 layout";
/// Why a PS4 file is refused.
pub const PS4_WHY: &str = "nSizeBinary counts the sets as the 64-bit build holds them";

/// The refusal of a PS4 file.
pub const PS4_REFUSED: Error = Error::Invalid {
    what: PS4_WHAT,
    why: PS4_WHY,
};

/// `sizeof(InfoBinary)` and `sizeof(InfoBinary::MotDataBinary)` in the 32-bit client.
const INFO_SIZE: usize = 16;
const MOT_DATA_SIZE: usize = 24;

/// A room motion file: the magic, then the version that selects its layout.
#[resource(
    class = "rNPCMotMyRoom",
    ext = "nmm",
    magic = 0x006d_6d6e_u32,
    ps4 = Ps4Route::Refused { what: PS4_WHAT, why: PS4_WHY },
    season2 = V4
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rNPCMotMyRoom")]
pub enum NpcMotMyRoom {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 4u32)]
    V4(Sets),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 4's members: the set count, the block's size, then the sets.
#[derive(FieldTable)]
#[field_table(record = "rNPCMotMyRoom")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sets {
    #[field(name = "mArrayNum", member_offset = 0x78)]
    #[br(temp)]
    #[bw(try_calc = count(sets.len(), "mArrayNum"))]
    array_num: u32,
    #[field(name = "nSizeBinary")]
    #[br(temp)]
    #[bw(try_calc = binary_size(sets))]
    size_binary: u32,
    /// `mpArray`: the sets, in the file's order.
    #[field(
        name = "mpArray",
        kind = "InfoBinary[mArrayNum]",
        member_offset = 0x70,
        elements
    )]
    #[br(
        count = array_num,
        assert(
            binary_size(&sets) == Ok(size_binary),
            placed_refusal("nSizeBinary", 12, size_binary, binary_size(&sets))
        )
    )]
    pub sets: Vec<Info>,
}

/// `nSizeBinary`: the block `load` constructs `sets` and their motions in.
fn binary_size(sets: &[Info]) -> Result<u32, Error> {
    let motions = sets.iter().map(|set| set.motions.0.len());
    placed_size(INFO_SIZE, MOT_DATA_SIZE, motions, "nSizeBinary")
}

/// `rNPCMotMyRoom::InfoBinary` as a file holds it.
#[derive(FieldTable)]
#[field_table(record = "rNPCMotMyRoom::InfoBinary")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    #[field(name = "mTransOff", member_offset = 0x14)]
    pub trans_off: Bool,
    /// `mpMotList`: the set's motions, `mMotListNum` of them.
    #[field(name = "mpMotList", member_offset = 0x8, elements)]
    pub motions: List<MotData>,
}

/// `rNPCMotMyRoom::InfoBinary::MotDataBinary` as a file holds it, in the save's order.
#[derive(FieldTable)]
#[field_table(record = "rNPCMotMyRoom::InfoBinary::MotDataBinary")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MotData {
    #[field(name = "mBankNo", member_offset = 0x10)]
    pub bank_no: u8,
    #[field(name = "mMotNoM", member_offset = 0x8)]
    pub mot_no_m: i16,
    #[field(name = "mMotNoW", member_offset = 0xa)]
    pub mot_no_w: i16,
    #[field(name = "mWait", member_offset = 0xc)]
    pub wait: i16,
    #[field(name = "mRandWait", member_offset = 0xe)]
    pub rand_wait: i16,
    #[field(name = "mProbability", member_offset = 0x11)]
    pub probability: u8,
    #[field(name = "mNext", member_offset = 0x12)]
    pub next: i8,
    #[field(name = "mCancel", member_offset = 0x13)]
    pub cancel: i8,
    #[field(name = "mFrame", member_offset = 0x14)]
    pub frame: i8,
    #[field(name = "mHaveItem", member_offset = 0x16)]
    pub have_item: u16,
    #[field(name = "mItemMotNo", member_offset = 0x18)]
    pub item_mot_no: i16,
    #[field(name = "mMessage", member_offset = 0x1a)]
    pub message: i16,
}
