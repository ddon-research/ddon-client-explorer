//! Season 1 `rAttackParam` (version 105) record layout.

use crate::core::{FieldTable, model};
use crate::tbl2::types as t;
use binrw::binrw;

/// `cAttackParam`'s 111 unpacked reads in `rAttackParam::loadData` (version 105, stride `0x1b8`).
#[derive(FieldTable)]
#[field_table(record = "cAttackParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CAttackParamS1 {
    #[field(name = "field_004", member_offset = 0x004)]
    pub field_004: u16,
    #[field(name = "field_008", kind = "f32[2]", member_offset = 0x008)]
    pub field_008: t::Array<t::F32, 2>,
    #[field(name = "field_010", member_offset = 0x010)]
    pub field_010: u32,
    #[field(name = "field_014", member_offset = 0x014)]
    pub field_014: t::F32,
    #[field(name = "field_018", member_offset = 0x018)]
    pub field_018: t::Bool,
    #[field(name = "field_01c", kind = "f32[2]", member_offset = 0x01c)]
    pub field_01c: t::Array<t::F32, 2>,
    #[field(name = "field_024", member_offset = 0x024)]
    pub field_024: u32,
    #[field(name = "field_028", kind = "f32[3]", member_offset = 0x028)]
    pub field_028: t::Array<t::F32, 3>,
    #[field(name = "field_034", member_offset = 0x034)]
    pub field_034: u32,
    #[field(name = "field_038", kind = "f32[2]", member_offset = 0x038)]
    pub field_038: t::Array<t::F32, 2>,
    #[field(name = "field_040", member_offset = 0x040)]
    pub field_040: u32,
    #[field(name = "field_044", kind = "f32[4]", member_offset = 0x044)]
    pub field_044: t::Array<t::F32, 4>,
    #[field(name = "field_054", member_offset = 0x054)]
    pub field_054: u32,
    #[field(name = "field_058", kind = "f32[9]", member_offset = 0x058)]
    pub field_058: t::Array<t::F32, 9>,
    #[field(name = "field_07c", kind = "u32[3]", member_offset = 0x07c)]
    pub field_07c: t::Array<u32, 3>,
    #[field(name = "field_088", kind = "f32[4]", member_offset = 0x088)]
    pub field_088: t::Array<t::F32, 4>,
    #[field(name = "field_098", kind = "u16[2]", member_offset = 0x098)]
    pub field_098: t::Array<u16, 2>,
    #[field(name = "field_09c", member_offset = 0x09c)]
    pub field_09c: u32,
    #[field(name = "field_0a0", kind = "f32[2]", member_offset = 0x0a0)]
    pub field_0a0: t::Array<t::F32, 2>,
    #[field(name = "field_0a8", member_offset = 0x0a8)]
    pub field_0a8: u32,
    #[field(name = "field_0ac", member_offset = 0x0ac)]
    pub field_0ac: t::F32,
    #[field(name = "field_0b0", kind = "u32[2]", member_offset = 0x0b0)]
    pub field_0b0: t::Array<u32, 2>,
    #[field(name = "field_0b8", kind = "f32[4]", member_offset = 0x0b8)]
    pub field_0b8: t::Array<t::F32, 4>,
    #[field(name = "field_0c8", member_offset = 0x0c8)]
    pub field_0c8: u32,
    #[field(name = "field_0cc", kind = "f32[4]", member_offset = 0x0cc)]
    pub field_0cc: t::Array<t::F32, 4>,
    #[field(name = "field_0dc", member_offset = 0x0dc)]
    pub field_0dc: u32,
    #[field(name = "field_0e0", kind = "f32[4]", member_offset = 0x0e0)]
    pub field_0e0: t::Array<t::F32, 4>,
    #[field(name = "field_0f0", member_offset = 0x0f0)]
    pub field_0f0: u32,
    #[field(name = "field_0f4", kind = "f32[24]", member_offset = 0x0f4)]
    pub field_0f4: t::Array<t::F32, 24>,
    #[field(name = "field_154", kind = "u32[4]", member_offset = 0x154)]
    pub field_154: t::Array<u32, 4>,
    #[field(name = "field_164", kind = "f32[2]", member_offset = 0x164)]
    pub field_164: t::Array<t::F32, 2>,
    #[field(name = "field_16c", member_offset = 0x16c)]
    pub field_16c: u32,
    #[field(name = "field_170", member_offset = 0x170)]
    pub field_170: t::Bool,
    #[field(name = "field_174", kind = "f32[2]", member_offset = 0x174)]
    pub field_174: t::Array<t::F32, 2>,
    #[field(name = "field_17c", member_offset = 0x17c)]
    pub field_17c: u32,
    #[field(name = "field_180", kind = "u16[2]", member_offset = 0x180)]
    pub field_180: t::Array<u16, 2>,
    #[field(name = "field_184", kind = "u32[6]", member_offset = 0x184)]
    pub field_184: t::Array<u32, 6>,
    #[field(name = "field_19c", member_offset = 0x19c)]
    pub field_19c: u8,
    #[field(name = "field_1a0", member_offset = 0x1a0)]
    pub field_1a0: u32,
    #[field(name = "field_1a4", kind = "f32[2]", member_offset = 0x1a4)]
    pub field_1a4: t::Array<t::F32, 2>,
    #[field(name = "field_1ac", member_offset = 0x1ac)]
    pub field_1ac: u32,
    #[field(name = "field_1b0", member_offset = 0x1b0)]
    pub field_1b0: u8,
    #[field(name = "field_1b4", member_offset = 0x1b4)]
    pub field_1b4: t::F32,
}
