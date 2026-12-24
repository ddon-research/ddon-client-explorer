//! rNPCMotionSet (`.nms`): the motion sets an NPC plays, eight types of them, each set a list
//! of motions.
//!
//! `rNPCMotionSet::save` (`rNPCMotionSet.cpp`, its types in `rNPCMotionSet.h`) writes the magic
//! `nms\0` and `DATA_VERSION` (`u32` each), then for each of the eight types its set count and
//! `nSizeBinary` (`u32` each) and its `InfoBinary`s: `mTransOff` and `mRandomOn` as one byte
//! each, `mTalkMot`, `mHeadCtrl`, `mTurnType`, the motion count, and each
//! `InfoBinary::MotDataBinary`'s eleven members in the order [`MotData`] holds them, its three
//! flags as one byte each. `rNPCMotionSet::load` refuses another magic or version, and for
//! each type allocates `nSizeBinary` bytes and constructs the sets and their motions in them.
//!
//! `nSizeBinary` is a type's block's size: its `InfoBinary`s, rounded up to 16, then each
//! set's `MotDataBinary`s, rounded up to 16 again. An `InfoBinary` is 20 bytes in the 32-bit
//! client (its virtual table's pointer, `mpMotList`, `mMotListNum`, then its members from
//! `mTransOff` to `mTurnType`) and a `MotDataBinary` 20 (the pointer, then its members from
//! `mMotionNo` to `mDisableCancel` as `rNPCMotionSet.h` orders them). The writer computes the
//! counts and the sizes, and the reader refuses another size. The PS4 build's records are 32
//! and 24 bytes, so its `nSizeBinary` is another number and the PS4 layout is refused by name.

use crate::Error;
use crate::core::model;
use crate::core::{
    FieldTable, FieldType, Ps4Route, ReadContext, Rest, at, count, placed_refusal, placed_size,
    position, refused, resource,
};
use crate::tbl2::types::{Array, Bool, List};
use binrw::{BinRead, BinResult, Endian, binrw};
use std::io::{Read, Seek};

/// What a PS4 file is refused for.
pub const PS4_WHAT: &str = "rNPCMotionSet's PS4 layout";
/// Why a PS4 file is refused.
pub const PS4_WHY: &str = "nSizeBinary counts the sets as the 64-bit build holds them";

/// The refusal of a PS4 file.
pub const PS4_REFUSED: Error = Error::Invalid {
    what: PS4_WHAT,
    why: PS4_WHY,
};

/// `sizeof(InfoBinary)` and `sizeof(InfoBinary::MotDataBinary)` in the 32-bit client.
const INFO_SIZE: usize = 20;
const MOT_DATA_SIZE: usize = 20;

/// A motion set file: the magic, then the version that selects its layout.
#[resource(
    class = "rNPCMotionSet",
    ext = "nms",
    magic = 0x0073_6d6e_u32,
    ps4 = Ps4Route::Refused { what: PS4_WHAT, why: PS4_WHY },
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rNPCMotionSet")]
pub enum NpcMotionSet {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 14u32)]
    V14(Types),
    /// Version 14 in season 1 (`01010004` to `01020003`): seven types of sets.
    #[field(skip)]
    #[brw(magic = 14u32)]
    #[builds(from = 01010004, to = 01020003)]
    V14S1(Types7),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Season 1 version 14's members: the seven types' sets (`rNPCMotionSet::load`).
#[derive(FieldTable)]
#[field_table(record = "rNPCMotionSet")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Types7 {
    /// `mpArray` and `mArrayNum`: each type's sets, in the types' order.
    #[field(
        name = "mpArray",
        kind = "InfoBinary[mArrayNum][7]",
        member_offset = 0x68,
        elements
    )]
    pub types: Array<Sets, 7>,
}

/// Version 14's members: the eight types' sets.
#[derive(FieldTable)]
#[field_table(record = "rNPCMotionSet")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Types {
    /// `mpArray` and `mArrayNum`: each type's sets, in the types' order.
    #[field(
        name = "mpArray",
        kind = "InfoBinary[mArrayNum][8]",
        member_offset = 0x70,
        elements
    )]
    pub types: Array<Sets, 8>,
}

/// One type's sets: their count, the block's size, then the sets.
#[derive(FieldTable)]
#[field_table(record = "rNPCMotionSet (a type)")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sets {
    #[field(name = "mArrayNum", member_offset = 0xb0)]
    #[br(temp)]
    #[bw(try_calc = count(sets.len(), "mArrayNum"))]
    array_num: u32,
    #[field(name = "nSizeBinary")]
    #[br(temp)]
    #[bw(try_calc = binary_size(sets))]
    size_binary: u32,
    /// The type's sets, in the file's order.
    #[field(name = "mpArray", kind = "InfoBinary[mArrayNum]", elements)]
    #[br(parse_with = read_sets, args(array_num, size_binary))]
    pub sets: Vec<Info>,
}

impl FieldType for Sets {
    fn kind(_: ReadContext) -> &'static str {
        "InfoBinary[mArrayNum]"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}

/// `nSizeBinary`: the block `load` constructs `sets` and their motions in.
fn binary_size(sets: &[Info]) -> Result<u32, Error> {
    let motions = sets.iter().map(|set| set.motions.0.len());
    placed_size(INFO_SIZE, MOT_DATA_SIZE, motions, "nSizeBinary")
}

/// `count` sets, refused where the `size` read before them is not the one they give.
fn read_sets<R: Read + Seek>(
    reader: &mut R,
    endian: Endian,
    (count, size): (u32, u32),
) -> BinResult<Vec<Info>> {
    let size_at = position(reader)?.saturating_sub(4);
    let sets = (0..count)
        .map(|_| Info::read_options(reader, endian, ()))
        .collect::<BinResult<Vec<_>>>()?;
    let computed = binary_size(&sets);
    if computed == Ok(size) {
        Ok(sets)
    } else {
        let error = placed_refusal("nSizeBinary", at(size_at), size, computed);
        Err(refused(size_at, error))
    }
}

/// `rNPCMotionSet::InfoBinary` as a file holds it.
#[derive(FieldTable)]
#[field_table(record = "rNPCMotionSet::InfoBinary")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    #[field(name = "mTransOff", member_offset = 0x14)]
    pub trans_off: Bool,
    #[field(name = "mRandomOn", member_offset = 0x15)]
    pub random_on: Bool,
    #[field(name = "mTalkMot", member_offset = 0x16)]
    pub talk_mot: i16,
    #[field(name = "mHeadCtrl", member_offset = 0x18)]
    pub head_ctrl: i16,
    #[field(name = "mTurnType", member_offset = 0x1a)]
    pub turn_type: u8,
    /// `mpMotList`: the set's motions, `mMotListNum` of them.
    #[field(name = "mpMotList", member_offset = 0x8, elements)]
    pub motions: List<MotData>,
}

/// `rNPCMotionSet::InfoBinary::MotDataBinary` as a file holds it, in the save's order.
#[derive(FieldTable)]
#[field_table(record = "rNPCMotionSet::InfoBinary::MotDataBinary")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MotData {
    #[field(name = "mBankNo", member_offset = 0x10)]
    pub bank_no: u8,
    #[field(name = "mMotionNo", member_offset = 0x8)]
    pub motion_no: i16,
    #[field(name = "mWait", member_offset = 0xa)]
    pub wait: i16,
    #[field(name = "mRandWait", member_offset = 0xc)]
    pub rand_wait: i16,
    #[field(name = "mStartFrame", member_offset = 0xe)]
    pub start_frame: i16,
    #[field(name = "mProbability", member_offset = 0x11)]
    pub probability: u8,
    #[field(name = "mNext", member_offset = 0x12)]
    pub next: i8,
    #[field(name = "mFrame", member_offset = 0x13)]
    pub frame: i8,
    #[field(name = "mDispItem", member_offset = 0x14)]
    pub disp_item: Bool,
    #[field(name = "mPlayMusic", member_offset = 0x15)]
    pub play_music: Bool,
    #[field(name = "mDisableCancel", member_offset = 0x16)]
    pub disable_cancel: Bool,
}
