//! rNPCEmoMyRoom (`.nem`): the emotes an NPC plays in the player's room, each a list of
//! motions.
//!
//! `rNPCEmoMyRoom::save` (`rNPCEmoMyRoom.cpp`, its types in `rNPCEmoMyRoom.h`) writes the magic
//! `nem\0`, `DATA_VERSION`, the emote count and `nSizeBinary` (`u32` each), then each
//! `InfoBinary`: `mTransOff` as one byte, `mUID`, its motion count, and each
//! `InfoBinary::MotDataBinary`'s `mMotNoM`, `mMotNoW`, `mFinger` and `mLoop`.
//! `rNPCEmoMyRoom::load` refuses another magic or version, allocates `nSizeBinary` bytes and
//! constructs the emotes and their motions in them.
//!
//! `nSizeBinary` is that block's size: the `InfoBinary`s, rounded up to 16, then each emote's
//! `MotDataBinary`s, rounded up to 16 again. An `InfoBinary` is 20 bytes in the 32-bit client
//! (its virtual table's pointer, `mpMotList`, `mMotListNum`, `mTransOff` with its padding and
//! `mUID`) and a `MotDataBinary` 12 (the pointer and four `s16`). The writer computes both
//! counts and the size, and the reader refuses another size. The PS4 build's records are 32
//! and 16 bytes, so its `nSizeBinary` is another number and the PS4 layout is refused by name.

use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, count, placed_refusal, placed_size, resource};
use crate::tbl2::types::{Bool, List};
use binrw::binrw;

/// What a PS4 file is refused for.
pub const PS4_WHAT: &str = "rNPCEmoMyRoom's PS4 layout";
/// Why a PS4 file is refused.
pub const PS4_WHY: &str = "nSizeBinary counts the emotes as the 64-bit build holds them";

/// The refusal of a PS4 file.
pub const PS4_REFUSED: Error = Error::Invalid {
    what: PS4_WHAT,
    why: PS4_WHY,
};

/// `sizeof(InfoBinary)` and `sizeof(InfoBinary::MotDataBinary)` in the 32-bit client.
const INFO_SIZE: usize = 20;
const MOT_DATA_SIZE: usize = 12;

/// A room emote file: the magic, then the version that selects its layout.
#[resource(
    class = "rNPCEmoMyRoom",
    ext = "nem",
    magic = 0x006d_656e_u32,
    ps4 = Ps4Route::Refused { what: PS4_WHAT, why: PS4_WHY },
    season2 = V2
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rNPCEmoMyRoom")]
pub enum NpcEmoMyRoom {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 2u32)]
    V2(Emotes),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 2's members: the emote count, the block's size, then the emotes.
#[derive(FieldTable)]
#[field_table(record = "rNPCEmoMyRoom")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Emotes {
    #[field(name = "mArrayNum", member_offset = 0x78)]
    #[br(temp)]
    #[bw(try_calc = count(emotes.len(), "mArrayNum"))]
    array_num: u32,
    #[field(name = "nSizeBinary")]
    #[br(temp)]
    #[bw(try_calc = binary_size(emotes))]
    size_binary: u32,
    /// `mpArray`: the emotes, in the file's order.
    #[field(
        name = "mpArray",
        kind = "InfoBinary[mArrayNum]",
        member_offset = 0x70,
        elements
    )]
    #[br(
        count = array_num,
        assert(
            binary_size(&emotes) == Ok(size_binary),
            placed_refusal("nSizeBinary", 12, size_binary, binary_size(&emotes))
        )
    )]
    pub emotes: Vec<Info>,
}

/// `nSizeBinary`: the block `load` constructs `emotes` and their motions in.
fn binary_size(emotes: &[Info]) -> Result<u32, Error> {
    let motions = emotes.iter().map(|emote| emote.motions.0.len());
    placed_size(INFO_SIZE, MOT_DATA_SIZE, motions, "nSizeBinary")
}

/// `rNPCEmoMyRoom::InfoBinary` as a file holds it.
#[derive(FieldTable)]
#[field_table(record = "rNPCEmoMyRoom::InfoBinary")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    #[field(name = "mTransOff", member_offset = 0x14)]
    pub trans_off: Bool,
    #[field(name = "mUID", member_offset = 0x18)]
    pub uid: u32,
    /// `mpMotList`: the emote's motions, `mMotListNum` of them.
    #[field(name = "mpMotList", member_offset = 0x8, elements)]
    pub motions: List<MotData>,
}

/// `rNPCEmoMyRoom::InfoBinary::MotDataBinary` as a file holds it.
#[derive(FieldTable)]
#[field_table(record = "rNPCEmoMyRoom::InfoBinary::MotDataBinary")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MotData {
    #[field(name = "mMotNoM", member_offset = 0x8)]
    pub mot_no_m: i16,
    #[field(name = "mMotNoW", member_offset = 0xa)]
    pub mot_no_w: i16,
    #[field(name = "mFinger", member_offset = 0xc)]
    pub finger: i16,
    #[field(name = "mLoop", member_offset = 0xe)]
    pub loop_count: i16,
}
