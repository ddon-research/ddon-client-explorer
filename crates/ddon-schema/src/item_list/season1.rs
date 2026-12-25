//! `rItemList` version 47, the season 1 build's catalogue: `rItemList::load` reads the magic,
//! the version and a `u32` count, then each item by `rItemParam::load` with no pools; an
//! item's last member is a `u32` count of `rItemList::rParam` records (`mKindType`, `mParam`,
//! and a NUL-terminated `mInfo` string of at most 256 bytes).
//!
//! Only `mItemId` (`+0x04`) and `mNameId` (`+0x08`) match season 2's first fields; `+0x0c` is
//! `mCategory`, `+0x10` is `mMaterialCategory`, `+0x14` is `mPrice`, and `mSortNo` is at `+0x24`
//! (`rItemParam::createProperty`). The existing Rust field names keep the previous spelling for
//! API compatibility; each member's doc comment and `#[field]` attribute record its property name.

use super::{
    Equipment, ITEM_CATEGORY_EQUIP, ItemParam, Items, Param, ProtectorParam, VsEnemyParam,
    WeaponParam,
};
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

impl ItemsV47 {
    /// Projects version 47 items into version 58's [`Items`] representation.
    pub fn to_v58(&self) -> Items {
        Items {
            items: self.items.0.iter().map(ItemParamV47::to_v58).collect(),
        }
    }
}

/// `rItemList::rItemParam` in version 47, by `rItemParam::load`.
#[derive(FieldTable)]
#[field_table(record = "rItemList::rItemParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ItemParamV47 {
    /// `mItemId` (`+0x04`).
    #[field(name = "mItemId", member_offset = 0x04)]
    pub item_id: u32,
    /// `mNameId` (`+0x08`).
    #[field(name = "mNameId", member_offset = 0x08)]
    pub name_id: u32,
    /// `mCategory` (`+0x0c`, `ITEM_CATEGORY`).
    #[field(name = "mCategory", member_offset = 0x0c)]
    pub category2: u32,
    /// `mMaterialCategory` (`+0x10`).
    #[field(name = "mMaterialCategory", member_offset = 0x10)]
    pub price: u32,
    /// `mPrice` (`+0x14`).
    #[field(name = "mPrice", member_offset = 0x14)]
    pub sort_no: u32,
    /// `mIsSell` (`+0x18`).
    #[field(name = "mIsSell", member_offset = 0x18)]
    pub field_18: Bool,
    /// `mIsBazaar` (`+0x19`).
    #[field(name = "mIsBazaar", member_offset = 0x19)]
    pub field_19: Bool,
    /// `mStackMax`, `mRank`, `mGrade`, `mIconColNo` (`+0x1a..=+0x1d`).
    #[field(name = "mStackMax..mIconColNo", kind = "u8[4]", member_offset = 0x1a)]
    #[serde(with = "crate::small_ints::four")]
    pub field_1a: [u8; 4],
    /// `mIconNo` (`+0x1e`).
    #[field(name = "mIconNo", member_offset = 0x1e)]
    pub field_1e: u16,
    /// `mArrowNum`, `mTShieldStorage` (`+0x20..=+0x21`).
    #[field(
        name = "mArrowNum..mTShieldStorage",
        kind = "u8[2]",
        member_offset = 0x20
    )]
    #[serde(with = "crate::small_ints::two")]
    pub field_20: [u8; 2],
    /// `mSortNo`, `mNameSortNo`, `mUseType`, `mAttackStatus` (`+0x24..=+0x30`).
    #[field(name = "mSortNo..mAttackStatus", kind = "u32[4]", member_offset = 0x24)]
    pub field_24: Array<u32, 4>,
    /// `mIsUnUseLobby` (`+0x34`).
    #[field(name = "mIsUnUseLobby", member_offset = 0x34)]
    pub field_34: Bool,
    /// `mWepCategory` (`+0x38`, `nWeapon::WEAPON_CATEGORY`).
    #[field(name = "mWepCategory", member_offset = 0x38)]
    pub field_38: u32,
    /// `mEquip`, `mPhysicalType`, `mElementType`, `mEleSlot` (`+0x47..=+0x4a`).
    #[field(name = "mEquip..mEleSlot", kind = "u8[4]", member_offset = 0x47)]
    #[serde(with = "crate::small_ints::four")]
    pub field_47: [u8; 4],
    /// `mIsUseJob` (`+0x4c`, job bitmask with bits `1..=9`).
    #[field(name = "mIsUseJob", member_offset = 0x4c)]
    pub field_4c: u32,
    /// `mIsUseLv`, `mWeight` (`+0x5a..=+0x5c`).
    #[field(name = "mIsUseLv..mWeight", kind = "u16[2]", member_offset = 0x5a)]
    pub field_5a: Array<u16, 2>,
    /// `mIsUseNpc` (`+0x5e`).
    #[field(name = "mIsUseNpc", member_offset = 0x5e)]
    pub field_5e: Bool,
    /// `mColorNo`, `mSex`, `mModelParts`, `mShieldStamina` (`+0x5f..=+0x62`).
    #[field(
        name = "mColorNo..mShieldStamina",
        kind = "u8[4]",
        member_offset = 0x5f
    )]
    #[serde(with = "crate::small_ints::four")]
    pub field_5f: [u8; 4],
    /// `mModelTagId`, `mAttack`, `mMagicAttack`, `mPowerRev`, `mShieldStagger` (`+0x64..=+0x74`).
    #[field(
        name = "mModelTagId..mShieldStagger",
        kind = "u32[5]",
        member_offset = 0x64
    )]
    pub field_64: Array<u32, 5>,
    /// `mVsEm00..mVsEm0e` (`+0x78..=+0x94`).
    #[field(name = "mVsEm00..mVsEm0e", kind = "u16[15]", member_offset = 0x78)]
    pub field_78: Array<u16, 15>,
    /// `mSpirit` (`+0x96`).
    #[field(name = "mSpirit", member_offset = 0x96)]
    pub field_96: u8,
    /// `mPoisonSav..mStanSav` (`+0x98..=+0xb4`).
    #[field(name = "mPoisonSav..mStanSav", kind = "u16[15]", member_offset = 0x98)]
    pub field_98: Array<u16, 15>,
    /// Duplicate serialization of `mFallFireDef..mFallBlindDef` (`+0xf6..=+0xfa`, `s8[5]`)
    /// read by `rItemParam::load` immediately after `mStanSav` and overwritten by the trailing
    /// `mPoisonDef..mFallMagicDefenceDef` block (`+0xe6..=+0xfe`).
    #[field(name = "mFallFireDef..mFallBlindDef (duplicate)", kind = "u8[5]")]
    #[serde(with = "crate::small_ints::five")]
    pub bytes_after_u16_runs: [u8; 5],
    /// `mFallAttackSav..mFallMagicDefSav` (`+0xc0..=+0xc6`).
    #[field(
        name = "mFallAttackSav..mFallMagicDefSav",
        kind = "u16[4]",
        member_offset = 0xc0
    )]
    pub field_c0: Array<u16, 4>,
    /// `mChance`, `mDefense`, `mMagicDefense`, `mDurability` (`+0xc8..=+0xd4`).
    #[field(name = "mChance..mDurability", kind = "u32[4]", member_offset = 0xc8)]
    pub field_c8: Array<u32, 4>,
    /// `mMaxHpRev`, `mMaxStRev` (`+0xd8..=+0xda`).
    #[field(name = "mMaxHpRev..mMaxStRev", kind = "u16[2]", member_offset = 0xd8)]
    pub field_d8: Array<u16, 2>,
    /// `mFireEleDef..mDarkEleDef` (`+0xdc..=+0xe4`).
    #[field(
        name = "mFireEleDef..mDarkEleDef",
        kind = "s16[5]",
        member_offset = 0xdc
    )]
    pub field_dc: Array<i16, 5>,
    /// `mPoisonDef..mFallMagicAttackDef` (`+0xe6..=+0xfd`, stored as signed `s8` in memory).
    #[field(
        name = "mPoisonDef..mFallMagicAttackDef",
        kind = "u8[24]",
        member_offset = 0xe6
    )]
    #[serde(with = "crate::small_ints::twenty_four")]
    pub field_e6: [u8; 24],
    /// `mFallMagicDefenceDef` (`+0xfe`, stored as signed `s8` in memory).
    #[field(name = "mFallMagicDefenceDef", member_offset = 0xfe)]
    pub field_fe: u8,
    /// `mParamNum` and `mItemParamList` (`+0x104`).
    #[field(name = "mParamNum", member_offset = 0x104, elements)]
    pub field_104: List<ItemSubRecordV47>,
}

impl ItemParamV47 {
    /// `rItemParam::getEquipCategory`: returns `13` when not equipment (`mCategory != 3` or
    /// `mEquip >= 13`), remaps `mEquip == 12` to `4`, and otherwise returns `mEquip`.
    pub const fn equip_category(&self) -> u8 {
        if self.category2 != ITEM_CATEGORY_EQUIP as u32 || self.field_47[0] >= 13 {
            return 13;
        }
        if self.field_47[0] == 12 {
            return 4;
        }
        self.field_47[0]
    }

    /// `rItemParam::isWeaponElement`: effective equipment category `1` or `2`.
    pub const fn is_weapon_element(&self) -> bool {
        matches!(self.equip_category(), 1 | 2)
    }

    /// `rItemParam::isProtectorElement`: effective equipment category `3..=11`.
    pub const fn is_protector_element(&self) -> bool {
        matches!(self.equip_category(), 3..=11)
    }

    /// The equipment item's model parameters, or `None` for non-equipment items.
    pub fn equipment(&self) -> Option<Equipment> {
        if self.is_weapon_element() {
            return Some(Equipment {
                category: self.equip_category(),
                model_tag: self.field_64.0[0],
                model_parts: self.field_5f[2],
                color_no: self.field_5f[0],
                weapon_category: Some(u8::try_from(self.field_38).unwrap_or(u8::MAX)),
            });
        }
        self.is_protector_element().then(|| Equipment {
            category: self.equip_category(),
            model_tag: self.field_64.0[0],
            model_parts: self.field_5f[2],
            color_no: self.field_5f[0],
            weapon_category: None,
        })
    }

    /// Projects this version 47 item into version 58's canonical [`ItemParam`].
    pub fn to_v58(&self) -> ItemParam {
        let equip = self.equip_category();
        let category2 = if self.category2 == u32::from(ITEM_CATEGORY_EQUIP) && self.field_47[0] == 0
        {
            13
        } else {
            u32::from(equip)
        };
        let params = self
            .field_104
            .0
            .iter()
            .map(|p| Param {
                kind_type: i16::try_from(p.field_04).unwrap_or(i16::MAX),
                param1: u16::try_from(p.field_08).unwrap_or(u16::MAX),
                param2: 0,
                param3: 0,
            })
            .collect();
        let vs_enemy = self
            .field_78
            .0
            .iter()
            .enumerate()
            .filter(|&(_, &param)| param != 0)
            .map(|(index, &param)| VsEnemyParam {
                kind_type: u8::try_from(index + 1).unwrap_or(u8::MAX),
                param,
            })
            .collect();
        let flag = u16::from(self.field_18.0)
            | (u16::from(self.field_19.0) << 1)
            | (u16::from(self.field_34.0) << 2)
            | (u16::from(self.field_5e.0) << 3);
        ItemParam {
            item_id: self.item_id,
            name_id: self.name_id,
            category: u8::try_from(self.category2).unwrap_or(u8::MAX),
            category2,
            price: self.sort_no,
            sort_no: self.field_24.0[0],
            name_sort_no: self.field_24.0[1],
            attack_status: self.field_24.0[3],
            is_use_job: self.field_4c,
            flag,
            icon_no: self.field_1e,
            is_use_lv: self.field_5a.0[0],
            stack_max: self.field_1a[0],
            rank: self.field_1a[1],
            grade: self.field_1a[2],
            icon_col_no: self.field_1a[3],
            params: List(params),
            vs_enemy: List(vs_enemy),
            weapon: self.is_weapon_element().then(|| self.weapon_v58()),
            protector: self.is_protector_element().then(|| self.protector_v58()),
        }
    }

    fn weapon_v58(&self) -> WeaponParam {
        WeaponParam {
            model_tag_id: self.field_64.0[0],
            power_rev: self.field_64.0[3],
            chance: self.field_c8.0[0],
            defense: self.field_c8.0[1],
            magic_defense: self.field_c8.0[2],
            durability: self.field_c8.0[3],
            wep_category: u8::try_from(self.field_38).unwrap_or(u8::MAX),
            attack: self.field_64.0[1],
            magic_attack: self.field_64.0[2],
            shield_stagger: self.field_64.0[4],
            weight: self.field_5a.0[1],
            max_hp_rev: self.field_d8.0[0],
            max_st_rev: self.field_d8.0[1],
            color_no: self.field_5f[0],
            sex: self.field_5f[1],
            model_parts: self.field_5f[2],
            ele_slot: self.field_47[3],
            physical_type: self.field_47[1],
            element_type: self.field_47[2],
            equip_params: Vec::new(),
        }
    }

    fn protector_v58(&self) -> ProtectorParam {
        ProtectorParam {
            model_tag_id: self.field_64.0[0],
            power_rev: self.field_64.0[3],
            chance: self.field_c8.0[0],
            defense: self.field_c8.0[1],
            magic_defense: self.field_c8.0[2],
            durability: self.field_c8.0[3],
            attack: self.field_64.0[1],
            magic_attack: self.field_64.0[2],
            weight: self.field_5a.0[1],
            max_hp_rev: self.field_d8.0[0],
            max_st_rev: self.field_d8.0[1],
            color_no: self.field_5f[0],
            sex: self.field_5f[1],
            model_parts: self.field_5f[2],
            ele_slot: self.field_47[3],
            equip_params: Vec::new(),
        }
    }
}

/// `rItemList::rParam` in version 47: `mKindType`, `mParam`, and `mInfo`.
#[derive(FieldTable)]
#[field_table(record = "rItemList::rParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ItemSubRecordV47 {
    /// `mKindType` (`+0x04`).
    #[field(name = "mKindType", member_offset = 0x04)]
    pub field_04: u32,
    /// `mParam` (`+0x08`).
    #[field(name = "mParam", member_offset = 0x08)]
    pub field_08: u32,
    /// `mInfo` (`+0x0c`).
    #[field(name = "mInfo", member_offset = 0x0c)]
    pub text: Text,
}
