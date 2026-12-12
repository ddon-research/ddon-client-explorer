//! rLinkageEnemy (`.lae`): the enemies an enemy links to, each with its operate parameters, and
//! the parameter ids.
//!
//! The layout is `rLinkageEnemy::load` and `rLinkageEnemy::save` in the 03.04 PC client's
//! executable (`load` at 0xAAA0A0, `save` at 0xAAA340). The season 2 PC client's `load` (at
//! 0x951260 in its 02.03 executable, with the list readers at 0x950390, 0x950550 and 0x950690)
//! reads the same sequence; its archives name the class by its DTI id alone, with no
//! extension. `load` reads, as `u32`s, the
//! magic `lae\0` and `DATA_VERSION` 1, refusing another of either; then the `cEmInfo` list
//! (its reader at 0xAA91D0): a `u32` count, and per entry a `u8`, two `s32`s and its
//! `cEmOperateParam` list (its reader at 0xAA9390): a `u32` count, and per entry a `u8` and an
//! `s32`; last the `cEmParamInfo` list (its reader at 0xAA94D0): a `u32` count, and per entry
//! only `mParamID`, a `u8`. `save` writes the same sequence.
//!
//! `cEmInfo` and `cEmOperateParam` register no properties, so their members have no names; each
//! is named here by its type and its offset in the 32-bit client's object (`cEmInfo` is 0x24
//! bytes, `cEmOperateParam` and `cEmParamInfo` 0xC). The season 2 PS4 build has no such class,
//! so the PS4 layout is refused by name.

use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, resource};
use crate::tbl2::types::List;
use binrw::binrw;

/// What a PS4 file is refused for.
pub const PS4_WHAT: &str = "rLinkageEnemy's PS4 layout";
/// Why a PS4 file is refused.
pub const PS4_WHY: &str = "the season 2 PS4 build has no such class";

/// The refusal of a PS4 file.
pub const PS4_REFUSED: Error = Error::Invalid {
    what: PS4_WHAT,
    why: PS4_WHY,
};

/// A linkage file: the magic, then the version that selects its layout.
#[resource(
    class = "rLinkageEnemy",
    ext = "lae",
    magic = 0x0065_616c_u32,
    ps4 = Ps4Route::Refused { what: PS4_WHAT, why: PS4_WHY },
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rLinkageEnemy")]
pub enum LinkageEnemy {
    /// `DATA_VERSION`, the version the season 2 client's files carry.
    #[brw(magic = 1u32)]
    V1(Lists),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 1's members: the enemies, then the parameter ids.
#[derive(FieldTable)]
#[field_table(record = "rLinkageEnemy")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lists {
    /// `mLinkageEnemyInfoList`: the enemies, in the file's order.
    #[field(name = "mLinkageEnemyInfoList", kind = "cEmInfo[]", elements)]
    pub infos: List<EmInfo>,
    /// `mEmParamInfoList`: the parameter ids, in the file's order.
    #[field(name = "mEmParamInfoList", kind = "cEmParamInfo[]", elements)]
    pub params: List<EmParamInfo>,
}

/// `rLinkageEnemy::cEmInfo` as a file holds it.
#[derive(FieldTable)]
#[field_table(record = "rLinkageEnemy::cEmInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EmInfo {
    /// The `u8` at +0x4.
    #[field(name = "u8_04")]
    pub u8_04: u8,
    /// The `s32` at +0x8.
    #[field(name = "s32_08")]
    pub s32_08: i32,
    /// The `s32` at +0xC.
    #[field(name = "s32_0c")]
    pub s32_0c: i32,
    /// The list at +0x10: the enemy's operate parameters.
    #[field(name = "list_10", kind = "cEmOperateParam[]", elements)]
    pub operates: List<EmOperateParam>,
}

/// `rLinkageEnemy::cEmOperateParam` as a file holds it.
#[derive(FieldTable)]
#[field_table(record = "rLinkageEnemy::cEmOperateParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmOperateParam {
    /// The `u8` at +0x4.
    #[field(name = "u8_04")]
    pub u8_04: u8,
    /// The `s32` at +0x8.
    #[field(name = "s32_08")]
    pub s32_08: i32,
}

/// `rLinkageEnemy::cEmParamInfo` as a file holds it: `load` reads only `mParamID`, and `mParam`
/// keeps its constructed value.
#[derive(FieldTable)]
#[field_table(record = "rLinkageEnemy::cEmParamInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmParamInfo {
    #[field(name = "mParamID")]
    pub param_id: u8,
}
