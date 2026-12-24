//! rStaminaDecTbl (`.sdt`): a job's stamina table: one list per action, each saying which
//! stamina it changes, whether by a real amount or a rate, once or continuously, as a
//! decrease or a recovery, and the amounts.
//!
//! `rStaminaDecTbl::save` (`rStaminaDecTbl.cpp`) writes, through an `MtDataWriter`: the magic
//! `sdt\0` and the version 5 (`u32` each), the length of `mDecTbl` (`u32`), then each
//! `cStaminaDecList` by its `exportBinary` (`rStaminaDecTbl.h`): the length of
//! `mStaminaDecList` and `mStaminaType` (`u32` each), `mValueType`
//! (`nStamina::VALUE_TYPE`), `mCType` (`nStamina::CONTINUATION_TYPE`) and `mExecuteType`
//! (`nStamina::UPDATE_TYPE`), an `s32` each, then each `cStaminaDecParam` by its
//! `exportBinary`: `mStamina` (`f32`). `rStaminaDecTbl::load` and the two `importBinary`s
//! read the same values in the same order.
//!
//! The writer computes both lengths from what it holds. No value is a pointer, so the PC
//! and PS4 layouts are the same bytes.

use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, count, resource};
use crate::core::{at, position, refused, stream_end};
use crate::tbl2::types::{F32, List};
use binrw::{BinRead, BinResult, binrw};

/// A list's length, in a refusal.
const PARAM_COUNT: &str = "mStaminaDecList's length";

/// A stamina table file: the magic, then the version that selects its layout.
#[resource(
    class = "rStaminaDecTbl",
    ext = "sdt",
    magic = 0x0074_6473_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rStaminaDecTbl", magic = "Magic", version = "Version")]
pub enum StaminaDecTbl {
    /// The version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 5u32)]
    V5(StaminaDecLists),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 5's lists.
#[derive(FieldTable)]
#[field_table(record = "rStaminaDecTbl")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct StaminaDecLists {
    /// `mDecTbl`: the lists, after their count. `rStaminaDecTbl::getStaminaDecList` picks
    /// one by its index.
    #[field(name = "mDecTbl", member_offset = 0x70, elements)]
    pub lists: List<StaminaDecList>,
}

/// `cStaminaDecList`: one action's stamina change, in `exportBinary`'s order.
#[derive(FieldTable)]
#[field_table(record = "cStaminaDecList")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct StaminaDecList {
    /// The length of `mStaminaDecList`.
    #[field(name = "mStaminaDecList.mLength", member_offset = 0x8)]
    #[br(temp)]
    #[bw(try_calc = count(params.len(), PARAM_COUNT))]
    size: u32,
    #[field(name = "mStaminaType", member_offset = 0x28)]
    pub stamina_type: u32,
    /// `mValueType`, `nStamina::VALUE_TYPE`: 0 a real amount, 1 a rate.
    #[field(name = "mValueType", member_offset = 0x2c)]
    pub value_type: i32,
    /// `mCType`, `nStamina::CONTINUATION_TYPE`: 0 always, 1 one time.
    #[field(name = "mCType", member_offset = 0x30)]
    pub c_type: i32,
    /// `mExecuteType`, `nStamina::UPDATE_TYPE`: 0 a decrease, 1 a recovery.
    #[field(name = "mExecuteType", member_offset = 0x34)]
    pub execute_type: i32,
    /// `mStaminaDecList`: the amounts.
    #[field(
        name = "mStaminaDecList",
        kind = "cStaminaDecParam[]",
        member_offset = 0x8,
        elements
    )]
    #[br(parse_with = params, args(size))]
    pub params: Vec<StaminaDecParam>,
}

/// The width of the four values between a list's length and its amounts.
const TYPES: u64 = 16;

/// `size` amounts; a length the rest of the file could not hold is refused at the length's
/// own offset.
#[binrw::parser(reader, endian)]
fn params(size: u32) -> BinResult<Vec<StaminaDecParam>> {
    let pos = position(reader)?;
    let room = stream_end(reader)?.saturating_sub(pos);
    if u64::from(size).saturating_mul(4) > room {
        let length_at = pos.saturating_sub(TYPES + 4);
        let (what, at) = (PARAM_COUNT, at(length_at));
        return Err(refused(length_at, Error::Truncated { what, at }));
    }
    (0..size)
        .map(|_| StaminaDecParam::read_options(reader, endian, ()))
        .collect()
}

/// `cStaminaDecParam`: one amount.
#[derive(FieldTable)]
#[field_table(record = "cStaminaDecParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaminaDecParam {
    #[field(name = "mStamina", member_offset = 0x8)]
    pub stamina: F32,
}
