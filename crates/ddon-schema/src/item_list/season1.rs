//! `rItemList` version 47, the season 1 build's catalogue: `rItemList::load` reads the magic,
//! the version and a `u32` count, then each item by `rItemParam::load` with no pools; an
//! item's last member is a `u32` count of sub-records, each two `u32`s and a NUL-terminated
//! string of at most 256 bytes.
//!
//! The first five members match the first five of season 2's `rItemList::rItemParam` in order,
//! width and place; the others are named by their offset in memory.

use crate::Text;
use crate::core::FieldTable;
use crate::core::model;
use crate::tbl2::types::{Array, Bool, List};
use binrw::binrw;

/// Version 47's items.
#[derive(FieldTable)]
#[field_table(record = "rItemList")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ItemsV47 {
    /// `mpItemList`: the items in file order.
    #[field(name = "mArrayDataNum", elements)]
    pub items: List<ItemParamV47>,
}

/// `rItemList::rItemParam` in version 47, by `rItemParam::load`.
#[derive(FieldTable)]
#[field_table(record = "rItemList::rItemParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ItemParamV47 {
    #[field(name = "mItemId", member_offset = 0x04)]
    pub item_id: u32,
    #[field(name = "mNameId", member_offset = 0x08)]
    pub name_id: u32,
    #[field(name = "mCategory2", member_offset = 0x0c)]
    pub category2: u32,
    #[field(name = "mPrice", member_offset = 0x10)]
    pub price: u32,
    #[field(name = "mSortNo", member_offset = 0x14)]
    pub sort_no: u32,
    #[field(name = "field_18", member_offset = 0x18)]
    pub field_18: Bool,
    #[field(name = "field_19", member_offset = 0x19)]
    pub field_19: Bool,
    #[field(name = "field_1a", kind = "u8[4]", member_offset = 0x1a)]
    #[serde(with = "crate::small_ints::four")]
    pub field_1a: [u8; 4],
    #[field(name = "field_1e", member_offset = 0x1e)]
    pub field_1e: u16,
    #[field(name = "field_20", kind = "u8[2]", member_offset = 0x20)]
    #[serde(with = "crate::small_ints::two")]
    pub field_20: [u8; 2],
    #[field(name = "field_24", kind = "u32[4]", member_offset = 0x24)]
    pub field_24: Array<u32, 4>,
    #[field(name = "field_34", member_offset = 0x34)]
    pub field_34: Bool,
    #[field(name = "field_38", member_offset = 0x38)]
    pub field_38: u32,
    #[field(name = "field_47", kind = "u8[4]", member_offset = 0x47)]
    #[serde(with = "crate::small_ints::four")]
    pub field_47: [u8; 4],
    #[field(name = "field_4c", member_offset = 0x4c)]
    pub field_4c: u32,
    #[field(name = "field_5a", kind = "u16[2]", member_offset = 0x5a)]
    pub field_5a: Array<u16, 2>,
    #[field(name = "field_5e", member_offset = 0x5e)]
    pub field_5e: Bool,
    #[field(name = "field_5f", kind = "u8[4]", member_offset = 0x5f)]
    #[serde(with = "crate::small_ints::four")]
    pub field_5f: [u8; 4],
    #[field(name = "field_64", kind = "u32[5]", member_offset = 0x64)]
    pub field_64: Array<u32, 5>,
    #[field(name = "field_78", kind = "u16[15]", member_offset = 0x78)]
    pub field_78: Array<u16, 15>,
    #[field(name = "field_96", member_offset = 0x96)]
    pub field_96: u8,
    #[field(name = "field_98", kind = "u16[15]", member_offset = 0x98)]
    pub field_98: Array<u16, 15>,
    /// Five `u8`s read after the second run of fifteen `u16`s.
    #[field(name = "bytes_after_u16_runs", kind = "u8[5]")]
    #[serde(with = "crate::small_ints::five")]
    pub bytes_after_u16_runs: [u8; 5],
    #[field(name = "field_c0", kind = "u16[4]", member_offset = 0xc0)]
    pub field_c0: Array<u16, 4>,
    #[field(name = "field_c8", kind = "u32[4]", member_offset = 0xc8)]
    pub field_c8: Array<u32, 4>,
    #[field(name = "field_d8", kind = "u16[2]", member_offset = 0xd8)]
    pub field_d8: Array<u16, 2>,
    #[field(name = "field_dc", kind = "s16[5]", member_offset = 0xdc)]
    pub field_dc: Array<i16, 5>,
    #[field(name = "field_e6", kind = "u8[24]", member_offset = 0xe6)]
    #[serde(with = "crate::small_ints::twenty_four")]
    pub field_e6: [u8; 24],
    #[field(name = "field_fe", member_offset = 0xfe)]
    pub field_fe: u8,
    #[field(name = "field_104", member_offset = 0x104, elements)]
    pub field_104: List<ItemSubRecordV47>,
}

/// One sub-record of an item in version 47: two `u32`s and a string.
#[derive(FieldTable)]
#[field_table(record = "rItemList::rItemParam sub-record")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ItemSubRecordV47 {
    #[field(name = "field_04", member_offset = 0x04)]
    pub field_04: u32,
    #[field(name = "field_08", member_offset = 0x08)]
    pub field_08: u32,
    #[field(name = "text")]
    pub text: Text,
}
