//! Season 1 craft resource tables and recipes (`01010004` to `01020003`).
//!
//! Five `rTbl2<T>` subclasses (`rCraftArmQualityParam`, `rCraftSkillBurst`, `rCraftSkillGain`,
//! `rCraftSkillStr`, `rCraftWepQualityParam`) follow the generic `rTbl2::loadData` layout: a
//! `u32` version, a `u32` count, and the records in order. `rCraftRecipe` (`RCP\0`) reads its
//! magic, `u32` version `6`, record count, and each recipe with its material list
//! (`rCraftRecipe::load`, `rCraftRecipe::save`).

use crate::core::{Family, FieldTable, Ps4Route, Rest, model, resource};
use crate::tbl2::types::{self as t, Tbl2Body, table_rows};
use binrw::binrw;

/// `cCraftArmQualityParamData`'s reads, in `rCraftArmQualityParam::loadData`'s order.
#[derive(FieldTable)]
#[field_table(record = "cCraftArmQualityParamData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CraftArmQualityParamData {
    #[field(name = "mItemRank", member_offset = 0x4)]
    pub item_rank: u32,
    #[field(name = "mEquip", member_offset = 0x8)]
    pub equip: u32,
    #[field(name = "mDefense", member_offset = 0xc)]
    pub defense: u32,
    #[field(name = "mMagicDefense", member_offset = 0x10)]
    pub magic_defense: u32,
    #[field(name = "mDurability", member_offset = 0x14)]
    pub durability: u32,
    #[field(name = "mLv", member_offset = 0x18)]
    pub lv: u8,
}

/// `rCraftArmQualityParam` (`.cqa`): armor craft quality parameters.
#[resource(
    class = "rCraftArmQualityParam",
    ext = "cqa",
    ps4 = Ps4Route::Same,
    family = Family::Tbl2
)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum CraftArmQualityParam {
    /// `getDataVersion()` in season 1.
    #[brw(magic = 3u32)]
    #[builds(from = 01010004, to = 01020003)]
    V3(Tbl2Body<(), CraftArmQualityParamData>),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl FieldTable for CraftArmQualityParam {
    fn field_table(layout: crate::Layout) -> Vec<crate::FieldRow> {
        table_rows::<(), CraftArmQualityParamData>(layout)
    }
}

/// `cCraftSkillBurstData`'s reads, in `rCraftSkillBurst::loadData`'s order.
#[derive(FieldTable)]
#[field_table(record = "cCraftSkillBurstData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CraftSkillBurstData {
    #[field(name = "mTotal", member_offset = 0x4)]
    pub total: u32,
    #[field(name = "mSpdRate1", member_offset = 0x8)]
    pub spd_rate1: t::F32,
    #[field(name = "mSpdRate2", member_offset = 0xc)]
    pub spd_rate2: t::F32,
    #[field(name = "mSpdRate3", member_offset = 0x10)]
    pub spd_rate3: t::F32,
    #[field(name = "mSpdRate4", member_offset = 0x14)]
    pub spd_rate4: t::F32,
}

/// `rCraftSkillBurst` (`.ckb`): craft skill burst speed parameters.
#[resource(
    class = "rCraftSkillBurst",
    ext = "ckb",
    ps4 = Ps4Route::Same,
    family = Family::Tbl2
)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum CraftSkillBurst {
    /// `getDataVersion()` in season 1.
    #[brw(magic = 2u32)]
    #[builds(from = 01010004, to = 01020003)]
    V2(Tbl2Body<(), CraftSkillBurstData>),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl FieldTable for CraftSkillBurst {
    fn field_table(layout: crate::Layout) -> Vec<crate::FieldRow> {
        table_rows::<(), CraftSkillBurstData>(layout)
    }
}

/// `cCraftSkillGainData`'s reads, in `rCraftSkillGain::loadData`'s order.
#[derive(FieldTable)]
#[field_table(record = "cCraftSkillGainData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CraftSkillGainData {
    #[field(name = "mMainPoint", member_offset = 0x4)]
    pub main_point: u32,
    #[field(name = "mSubPoint", member_offset = 0x8)]
    pub sub_point: u32,
    #[field(name = "mRate", member_offset = 0xc)]
    pub rate: u32,
}

/// `rCraftSkillGain` (`.ckg`): craft skill gain parameters.
#[resource(
    class = "rCraftSkillGain",
    ext = "ckg",
    ps4 = Ps4Route::Same,
    family = Family::Tbl2
)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum CraftSkillGain {
    /// `getDataVersion()` in season 1.
    #[brw(magic = 2u32)]
    #[builds(from = 01010004, to = 01020003)]
    V2(Tbl2Body<(), CraftSkillGainData>),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl FieldTable for CraftSkillGain {
    fn field_table(layout: crate::Layout) -> Vec<crate::FieldRow> {
        table_rows::<(), CraftSkillGainData>(layout)
    }
}

/// `cCraftSkillStrData`'s reads, in `rCraftSkillStr::loadData`'s order.
#[derive(FieldTable)]
#[field_table(record = "cCraftSkillStrData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CraftSkillStrData {
    #[field(name = "mMainRate", member_offset = 0x4)]
    pub main_rate: u32,
    #[field(name = "mSubRate", member_offset = 0x8)]
    pub sub_rate: u32,
    #[field(name = "mMainGreatRate", member_offset = 0xc)]
    pub main_great_rate: u32,
    #[field(name = "mSubGreatRate", member_offset = 0x10)]
    pub sub_great_rate: u32,
}

/// `rCraftSkillStr` (`.ckst`): craft skill strength parameters.
#[resource(
    class = "rCraftSkillStr",
    ext = "ckst",
    ps4 = Ps4Route::Same,
    family = Family::Tbl2
)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum CraftSkillStr {
    /// `getDataVersion()` in season 1.
    #[brw(magic = 4u32)]
    #[builds(from = 01010004, to = 01020003)]
    V4(Tbl2Body<(), CraftSkillStrData>),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl FieldTable for CraftSkillStr {
    fn field_table(layout: crate::Layout) -> Vec<crate::FieldRow> {
        table_rows::<(), CraftSkillStrData>(layout)
    }
}

/// `cCraftWepQualityParamData`'s reads, in `rCraftWepQualityParam::loadData`'s order.
#[derive(FieldTable)]
#[field_table(record = "cCraftWepQualityParamData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CraftWepQualityParamData {
    #[field(name = "mItemRank", member_offset = 0x4)]
    pub item_rank: u32,
    #[field(name = "mWepCategory", member_offset = 0x8)]
    pub wep_category: u32,
    #[field(name = "mAttack", member_offset = 0xc)]
    pub attack: u32,
    #[field(name = "mMagicAttack", member_offset = 0x10)]
    pub magic_attack: u32,
    #[field(name = "mPowerRev", member_offset = 0x14)]
    pub power_rev: u32,
    #[field(name = "mStanSav", member_offset = 0x18)]
    pub stan_sav: u32,
    #[field(name = "mChance", member_offset = 0x1c)]
    pub chance: u32,
    #[field(name = "mShieldStagger", member_offset = 0x20)]
    pub shield_stagger: u32,
    #[field(name = "mShieldStamina", member_offset = 0x24)]
    pub shield_stamina: u32,
    #[field(name = "mTShieldStorage", member_offset = 0x28)]
    pub t_shield_storage: u32,
    #[field(name = "mLv", member_offset = 0x2c)]
    pub lv: u8,
}

/// `rCraftWepQualityParam` (`.cqw`): weapon craft quality parameters.
#[resource(
    class = "rCraftWepQualityParam",
    ext = "cqw",
    ps4 = Ps4Route::Same,
    family = Family::Tbl2
)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum CraftWepQualityParam {
    /// `getDataVersion()` in season 1.
    #[brw(magic = 2u32)]
    #[builds(from = 01010004, to = 01020003)]
    V2(Tbl2Body<(), CraftWepQualityParamData>),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl FieldTable for CraftWepQualityParam {
    fn field_table(layout: crate::Layout) -> Vec<crate::FieldRow> {
        table_rows::<(), CraftWepQualityParamData>(layout)
    }
}

/// `rCraftRecipe::cMaterialData`'s reads, in `rCraftRecipe::load`'s order.
#[derive(FieldTable)]
#[field_table(record = "rCraftRecipe::cMaterialData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CraftMaterialData {
    #[field(name = "mItemId", member_offset = 0x4)]
    pub item_id: u32,
    #[field(name = "mNum", member_offset = 0x8)]
    pub num: u32,
    #[field(name = "mIsSp", member_offset = 0xc)]
    pub is_sp: t::Bool,
}

/// `rCraftRecipe::cCraftRecipe`'s reads, in `rCraftRecipe::load`'s order.
#[derive(FieldTable)]
#[field_table(record = "rCraftRecipe::cCraftRecipe")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CraftRecipeEntry {
    #[field(name = "mRecipeId", member_offset = 0x4)]
    pub recipe_id: u32,
    #[field(name = "mItemId", member_offset = 0x8)]
    pub item_id: u32,
    #[field(name = "mCreateTime", member_offset = 0xc)]
    pub create_time: u32,
    #[field(name = "mCreateNum", member_offset = 0x10)]
    pub create_num: u8,
    #[field(name = "mGold", member_offset = 0x14)]
    pub gold: u32,
    #[field(name = "mExp", member_offset = 0x18)]
    pub exp: u32,
    #[field(name = "mRank", member_offset = 0x1c)]
    pub rank: u32,
    #[field(name = "mNpcAction", member_offset = 0x20)]
    pub npc_action: i32,
    #[field(name = "mMaterialDataList", member_offset = 0x28, elements)]
    pub materials: t::List<CraftMaterialData>,
}

/// `rCraftRecipe` version 6's members.
#[derive(FieldTable)]
#[field_table(record = "rCraftRecipe")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CraftRecipeV6 {
    #[field(name = "mpArrayData", member_offset = 0x6c, elements)]
    pub recipes: t::List<CraftRecipeEntry>,
}

/// `rCraftRecipe` (`.rcp`): craft recipes and their materials (`RCP\0`).
#[resource(
    class = "rCraftRecipe",
    ext = "rcp",
    magic = 0x0050_4352_u32,
    ps4 = Ps4Route::Same,
    family = Family::Class
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rCraftRecipe")]
pub enum CraftRecipe {
    /// Version 6 in season 1 (`rCraftRecipe::load`).
    #[brw(magic = 6u32)]
    #[builds(from = 01010004, to = 01020003)]
    V6(CraftRecipeV6),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}
