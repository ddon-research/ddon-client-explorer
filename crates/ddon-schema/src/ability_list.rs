//! rAbilityList (`.abl`): the abilities' parameters, each a type, how it corrects, and its
//! value at each level.
//!
//! `rAbilityList::save` (`rAbilityList.cpp`, its types in `rAbilityList.h`) writes the magic
//! `abl0`, `DATA_VERSION`, `BufferNeedSize` and the count of `cAbilityData` (`u32` each), then
//! each `cAbilityData`: its `cAbilityParam` count, and each parameter's `mParamType` and
//! `mCorrectType` (`s32` each), its `cParamData` count, and each `mLv` and `mParam` (`s32`
//! each). `rAbilityList::load` refuses another magic or version, allocates `BufferNeedSize`
//! bytes and constructs every record in them.
//!
//! `BufferNeedSize` is the sum of the records' sizes in the memory of the build that wrote the
//! file (`getAllocateSize`). The model keeps it as the file holds it: a file with more records
//! needs a larger one. The writer computes every count. No value is a pointer, so the PC and
//! PS4 layouts are the same bytes.

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, resource};
use crate::tbl2::types::List;
use binrw::binrw;

/// An ability list file: the magic, then the version that selects its layout.
#[resource(
    class = "rAbilityList",
    ext = "abl",
    magic = 0x306c_6261_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rAbilityList")]
pub enum AbilityList {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 8u32)]
    V8(Abilities),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 8's members: the buffer's size, then the abilities behind their count.
#[derive(FieldTable)]
#[field_table(record = "rAbilityList")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Abilities {
    /// `BufferNeedSize`: the bytes `load` allocates for every record.
    #[field(name = "BufferNeedSize")]
    pub buffer_need_size: u32,
    /// `mDataList`: the abilities, in the file's order.
    #[field(name = "mDataList", member_offset = 0x70, elements)]
    pub abilities: List<AbilityData>,
}

/// `cAbilityData` as a file holds it.
#[derive(FieldTable)]
#[field_table(record = "cAbilityData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AbilityData {
    /// `mParamArray`: the ability's parameters.
    #[field(name = "mParamArray", member_offset = 0x8, elements)]
    pub params: List<AbilityParam>,
}

/// `cAbilityParam` as a file holds it.
#[derive(FieldTable)]
#[field_table(record = "cAbilityParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AbilityParam {
    #[field(name = "mParamType", member_offset = 0x8)]
    pub param_type: i32,
    #[field(name = "mCorrectType", member_offset = 0xc)]
    pub correct_type: i32,
    /// `mParamDataArray`: the parameter's value at each level.
    #[field(name = "mParamDataArray", member_offset = 0x10, elements)]
    pub data: List<ParamData>,
}

/// `cAbilityParam::cParamData` as a file holds it.
#[derive(FieldTable)]
#[field_table(record = "cAbilityParam::cParamData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParamData {
    #[field(name = "mLv", member_offset = 0x8)]
    pub lv: i32,
    #[field(name = "mParam", member_offset = 0xc)]
    pub param: i32,
}
