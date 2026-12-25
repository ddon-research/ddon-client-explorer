//! rItemList (`.ipa`): the item catalogue, every item with its kind and parameters.
//!
//! `rItemList::load` (`rItemList.h`) reads, through an `MtDataReader` with no pointer: the
//! magic `ipa\0` and `DATA_VERSION` (58), then six `u32` pool sizes (`rItemParam`, `rParam`,
//! `rVsEnemyParam`, `rWeaponParam`, `rProtectorParam`, `rEquipParamS8`), then the items, each
//! by `rItemParam::load`. An item's own parameters follow it in the file: its `rParam` and
//! `rVsEnemyParam` lists, each a `u32` count and its records, then a `rWeaponParam` when
//! `isWeaponElement` holds and a `rProtectorParam` when `isProtectorElement` holds. The two
//! equipment records each end with a `u8` count of `rEquipParamS8` records, which
//! `rWeaponParam::load` and `rProtectorParam::load` take from the next free place of their
//! pool (`pUseNum`), so the pools fill in file order and no record is shared. `rItemList::save`
//! writes the six sizes and the items the same way.
//!
//! The reader keeps the items; the writer derives the six sizes from them, and the reader
//! refuses a file whose sizes are not the items' totals. No value is a pointer, so the PC and
//! PS4 layouts are the same bytes.

use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, count, resource};
use crate::parts_display::Slot;
use crate::tbl2::types::List;
use binrw::{BinRead, BinResult, binrw};
use std::borrow::Cow;

mod season1;

pub use season1::{ItemParamV47, ItemSubRecordV47, ItemsV47};

/// `ITEM_CATEGORY`'s equipment value, the `mCategory` `isWeaponElement` and
/// `isProtectorElement` require.
pub const ITEM_CATEGORY_EQUIP: u8 = 3;

/// `nWeapon::GUN`, the weapon category the parts display treats apart.
pub const WEAPON_CATEGORY_GUN: u8 = 8;

/// `nWeapon::BOW`, whose second model takes the quiver's weapon offset row.
pub const WEAPON_CATEGORY_BOW: u8 = 7;

/// `nWeapon::QUIVER`, the weapon offset row of a bow's second model.
pub const WEAPON_CATEGORY_QUIVER: u8 = 10;

/// The item catalogue: `ipa\0`, then the version that selects its layout.
#[resource(
    class = "rItemList",
    ext = "ipa",
    magic = 0x0061_7069_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rItemList")]
pub enum ItemList {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 58u32)]
    V58(Items),
    /// The version the season 1 build loads (`rItemList::load`).
    #[field(skip)]
    #[builds(from = 01010004, to = 01020003)]
    #[brw(magic = 47u32)]
    V47(ItemsV47),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// The refusal of pool sizes that are not the items' totals.
const POOL_SIZES: Error = Error::Invalid {
    what: "the pool sizes",
    why: "are not the totals of the items' records",
};

/// The refusal of an item whose equipment record does not match its category.
const EQUIPMENT_RECORD: Error = Error::Invalid {
    what: "an item's equipment record",
    why: "is present where its category has none, or absent where it has one",
};

/// The refusal of an `rEquipParamS8` value whose form names another variant.
const PARAM_FORM: Error = Error::Invalid {
    what: "an rEquipParamS8 value",
    why: "keeps as another form one of the four forms with a value",
};

/// Version 58's pool sizes and items.
#[derive(FieldTable)]
#[field_table(record = "rItemList")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Items {
    #[field(name = "mArrayDataNum", member_offset = 0x78)]
    #[br(temp)]
    #[bw(try_calc = count(items.len(), "mArrayDataNum"))]
    item_num: u32,
    #[field(name = "mArrayParamDataNum", member_offset = 0x88)]
    #[br(temp)]
    #[bw(try_calc = Pools::of(items).size(|pools| pools.params, "mArrayParamDataNum"))]
    param_num: u32,
    #[field(name = "mArrayVsParamDataNum", member_offset = 0x98)]
    #[br(temp)]
    #[bw(try_calc = Pools::of(items).size(|pools| pools.vs_enemy, "mArrayVsParamDataNum"))]
    vs_num: u32,
    #[field(name = "mArrayWeaponParamDataNum", member_offset = 0xa8)]
    #[br(temp)]
    #[bw(try_calc = Pools::of(items).size(|pools| pools.weapons, "mArrayWeaponParamDataNum"))]
    weapon_num: u32,
    #[field(name = "mArrayProtectParamDataNum", member_offset = 0xb8)]
    #[br(temp)]
    #[bw(try_calc = Pools::of(items).size(|pools| pools.protectors, "mArrayProtectParamDataNum"))]
    protector_num: u32,
    #[field(name = "mArrayEquipParamS8DataNum", member_offset = 0xc8)]
    #[br(temp)]
    #[bw(try_calc = Pools::of(items).size(|pools| pools.equip_s8, "mArrayEquipParamS8DataNum"))]
    equip_s8_num: u32,
    /// `mpItemList`: the items in file order.
    #[field(
        skip,
        elements = "ItemParam, Param, VsEnemyParam, WeaponParam, ProtectorParam, EquipParamS8"
    )]
    #[br(
        parse_with = read_items,
        args(item_num),
        assert(
            Pools::of(&items) == Pools::sized([param_num, vs_num, weapon_num, protector_num, equip_s8_num]),
            POOL_SIZES
        )
    )]
    pub items: Vec<ItemParam>,
}

/// `count` items, each by `rItemParam::load`; a count past the file runs into its end.
#[binrw::parser(reader, endian)]
fn read_items(count: u32) -> BinResult<Vec<ItemParam>> {
    let mut items = Vec::new();
    for _ in 0..count {
        items.push(ItemParam::read_options(reader, endian, ())?);
    }
    Ok(items)
}

/// The records the items hold in each pool.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Pools {
    params: u64,
    vs_enemy: u64,
    weapons: u64,
    protectors: u64,
    equip_s8: u64,
}

impl Pools {
    /// The totals of `items`' records.
    fn of(items: &[ItemParam]) -> Self {
        let mut pools = Self::default();
        for item in items {
            pools.params += wide(item.params.0.len());
            pools.vs_enemy += wide(item.vs_enemy.0.len());
            if let Some(weapon) = &item.weapon {
                pools.weapons += 1;
                pools.equip_s8 += wide(weapon.equip_params.len());
            }
            if let Some(protector) = &item.protector {
                pools.protectors += 1;
                pools.equip_s8 += wide(protector.equip_params.len());
            }
        }
        pools
    }

    /// The pool sizes a file states, in its order.
    fn sized([params, vs_enemy, weapons, protectors, equip_s8]: [u32; 5]) -> Self {
        Self {
            params: params.into(),
            vs_enemy: vs_enemy.into(),
            weapons: weapons.into(),
            protectors: protectors.into(),
            equip_s8: equip_s8.into(),
        }
    }

    /// One pool's size as the file's `u32`, refused as an overflow of `what`.
    fn size(self, pool: fn(Self) -> u64, what: &'static str) -> Result<u32, Error> {
        u32::try_from(pool(self)).map_err(|_| Error::Overflow { what })
    }
}

/// A length as a total's width.
fn wide(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

/// `rItemList::rItemParam`: one item, with its parameters.
#[derive(FieldTable)]
#[field_table(record = "rItemList::rItemParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ItemParam {
    #[field(name = "mItemId", member_offset = 0x8)]
    pub item_id: u32,
    #[field(name = "mNameId", member_offset = 0xc)]
    pub name_id: u32,
    /// `mCategory2`, `SUB_CATEGORY` as one `u32`: for equipment, the equipment category in
    /// its low byte (`mEquipCategory`) and the sub-category in its high half.
    #[field(name = "mCategory2", member_offset = 0x10)]
    pub category2: u32,
    #[field(name = "mPrice", member_offset = 0x14)]
    pub price: u32,
    #[field(name = "mSortNo", member_offset = 0x18)]
    pub sort_no: u32,
    #[field(name = "mNameSortNo", member_offset = 0x1c)]
    pub name_sort_no: u32,
    #[field(name = "mAttackStatus", member_offset = 0x20)]
    pub attack_status: u32,
    #[field(name = "mIsUseJob", member_offset = 0x24)]
    pub is_use_job: u32,
    #[field(name = "mFlag", member_offset = 0x58)]
    pub flag: u16,
    #[field(name = "mIconNo", member_offset = 0x5a)]
    pub icon_no: u16,
    #[field(name = "mIsUseLv", member_offset = 0x5c)]
    pub is_use_lv: u16,
    /// `mCategory`, `ITEM_CATEGORY`.
    #[field(name = "mCategory", member_offset = 0x5e)]
    pub category: u8,
    #[field(name = "mStackMax", member_offset = 0x5f)]
    pub stack_max: u8,
    #[field(name = "mRank", member_offset = 0x60)]
    pub rank: u8,
    #[field(name = "mGrade", member_offset = 0x61)]
    pub grade: u8,
    #[field(name = "mIconColNo", member_offset = 0x62)]
    pub icon_col_no: u8,
    /// `mParamNum` and the `rParam` records `mpItemParamList` points to.
    #[field(name = "mParamNum", member_offset = 0x30)]
    pub params: List<Param>,
    /// `mVsEmNum` and the `rVsEnemyParam` records `mpVsEmList` points to.
    #[field(name = "mVsEmNum", member_offset = 0x40)]
    pub vs_enemy: List<VsEnemyParam>,
    /// `mpWeaponParam`: present exactly when `isWeaponElement` holds.
    #[field(skip)]
    #[br(if(is_weapon_element(category, category2)))]
    #[bw(assert(weapon.is_some() == is_weapon_element(*category, *category2), EQUIPMENT_RECORD))]
    pub weapon: Option<WeaponParam>,
    /// `mpProtectorParam`: present exactly when `isProtectorElement` holds.
    #[field(skip)]
    #[br(if(is_protector_element(category, category2)))]
    #[bw(assert(
        protector.is_some() == is_protector_element(*category, *category2),
        EQUIPMENT_RECORD
    ))]
    pub protector: Option<ProtectorParam>,
}

/// `mEquipCategory`, the low byte of `mCategory2`.
const fn equip_category(category2: u32) -> u8 {
    category2.to_le_bytes()[0]
}

/// `rItemParam::isWeaponElement`, inlined in `rItemParam::load`: an equipment item of
/// equipment category 1 or 2.
const fn is_weapon_element(category: u8, category2: u32) -> bool {
    category == ITEM_CATEGORY_EQUIP && equip_category(category2).wrapping_sub(1) <= 1
}

/// `rItemParam::isProtectorElement`, inlined in `rItemParam::load`: an equipment item of
/// equipment category 12 or below that is neither 1 nor 2, so 0 as well.
const fn is_protector_element(category: u8, category2: u32) -> bool {
    let equip = equip_category(category2);
    category == ITEM_CATEGORY_EQUIP && equip <= 12 && equip.wrapping_sub(1) >= 2
}

impl ItemParam {
    /// `mEquipCategory`, the low byte of `mCategory2`.
    pub const fn equip_category(&self) -> u8 {
        equip_category(self.category2)
    }
}

/// `rItemList::rParam`: an effect of a usable item, by `rParam::load`.
#[derive(FieldTable)]
#[field_table(record = "rItemList::rParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Param {
    #[field(name = "mKindType", member_offset = 0x8)]
    pub kind_type: i16,
    /// `mParam`: the union's three `u16`s, `mParam1` to `mParam3`.
    #[field(name = "mParam1", member_offset = 0xa)]
    pub param1: u16,
    #[field(name = "mParam2", member_offset = 0xc)]
    pub param2: u16,
    #[field(name = "mParam3", member_offset = 0xe)]
    pub param3: u16,
}

/// `rItemList::rVsEnemyParam`: a bonus against one enemy family, by `rVsEnemyParam::load`.
#[derive(FieldTable)]
#[field_table(record = "rItemList::rVsEnemyParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VsEnemyParam {
    /// `mKindType`, `EM_PHYLOGENY_KIND`.
    #[field(name = "mKindType", member_offset = 0x8)]
    pub kind_type: u8,
    #[field(name = "mParam", member_offset = 0xa)]
    pub param: u16,
}

/// `rItemList::rWeaponParam`: a weapon's data, by `rWeaponParam::load`.
#[derive(FieldTable)]
#[field_table(record = "rItemList::rWeaponParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct WeaponParam {
    /// `mModelTagId`: the weapon resource table's `mArcTag` the model comes from.
    #[field(name = "mModelTagId", member_offset = 0x8)]
    pub model_tag_id: u32,
    #[field(name = "mPowerRev", member_offset = 0xc)]
    pub power_rev: u32,
    #[field(name = "mChance", member_offset = 0x10)]
    pub chance: u32,
    #[field(name = "mDefense", member_offset = 0x14)]
    pub defense: u32,
    #[field(name = "mMagicDefense", member_offset = 0x18)]
    pub magic_defense: u32,
    #[field(name = "mDurability", member_offset = 0x1c)]
    pub durability: u32,
    /// `mWepCategory`, `nWeapon::WEAPON_CATEGORY`.
    #[field(name = "mWepCategory", member_offset = 0x3e)]
    pub wep_category: u8,
    #[field(name = "mAttack", member_offset = 0x20)]
    pub attack: u32,
    #[field(name = "mMagicAttack", member_offset = 0x24)]
    pub magic_attack: u32,
    #[field(name = "mShieldStagger", member_offset = 0x28)]
    pub shield_stagger: u32,
    #[field(name = "mWeight", member_offset = 0x38)]
    pub weight: u16,
    #[field(name = "mMaxHpRev", member_offset = 0x3a)]
    pub max_hp_rev: u16,
    #[field(name = "mMaxStRev", member_offset = 0x3c)]
    pub max_st_rev: u16,
    #[field(name = "mColorNo", member_offset = 0x3f)]
    pub color_no: u8,
    #[field(name = "mSex", member_offset = 0x40)]
    pub sex: u8,
    #[field(name = "mModelParts", member_offset = 0x41)]
    pub model_parts: u8,
    #[field(name = "mEleSlot", member_offset = 0x42)]
    pub ele_slot: u8,
    #[field(name = "mPhysicalType", member_offset = 0x43)]
    pub physical_type: u8,
    #[field(name = "mElementType", member_offset = 0x44)]
    pub element_type: u8,
    #[field(name = "mEquipParamS8Num", member_offset = 0x45)]
    #[br(temp)]
    #[bw(try_calc = count(equip_params.len(), "mEquipParamS8Num"))]
    equip_param_num: u8,
    /// The `rEquipParamS8` records `mpEquipParamS8List` points to.
    #[field(skip)]
    #[br(count = equip_param_num)]
    pub equip_params: Vec<EquipParamS8>,
}

/// `rItemList::rProtectorParam`: an armour piece's data, by `rProtectorParam::load`.
#[derive(FieldTable)]
#[field_table(record = "rItemList::rProtectorParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ProtectorParam {
    /// `mModelTagId`: the weapon resource table's `mArcTag` the model comes from.
    #[field(name = "mModelTagId", member_offset = 0x8)]
    pub model_tag_id: u32,
    #[field(name = "mPowerRev", member_offset = 0xc)]
    pub power_rev: u32,
    #[field(name = "mChance", member_offset = 0x10)]
    pub chance: u32,
    #[field(name = "mDefense", member_offset = 0x14)]
    pub defense: u32,
    #[field(name = "mMagicDefense", member_offset = 0x18)]
    pub magic_defense: u32,
    #[field(name = "mDurability", member_offset = 0x1c)]
    pub durability: u32,
    #[field(name = "mAttack", member_offset = 0x20)]
    pub attack: u32,
    #[field(name = "mMagicAttack", member_offset = 0x24)]
    pub magic_attack: u32,
    #[field(name = "mWeight", member_offset = 0x30)]
    pub weight: u16,
    #[field(name = "mMaxHpRev", member_offset = 0x32)]
    pub max_hp_rev: u16,
    #[field(name = "mMaxStRev", member_offset = 0x34)]
    pub max_st_rev: u16,
    #[field(name = "mColorNo", member_offset = 0x36)]
    pub color_no: u8,
    #[field(name = "mSex", member_offset = 0x37)]
    pub sex: u8,
    #[field(name = "mModelParts", member_offset = 0x38)]
    pub model_parts: u8,
    #[field(name = "mEleSlot", member_offset = 0x39)]
    pub ele_slot: u8,
    #[field(name = "mEquipParamS8Num", member_offset = 0x3a)]
    #[br(temp)]
    #[bw(try_calc = count(equip_params.len(), "mEquipParamS8Num"))]
    equip_param_num: u8,
    /// The `rEquipParamS8` records `mpEquipParamS8List` points to.
    #[field(skip)]
    #[br(count = equip_param_num)]
    pub equip_params: Vec<EquipParamS8>,
}

/// `rItemList::rEquipParamS8`: a small equipment bonus, by `rEquipParamS8::load`: `mKindType`,
/// `mForm`, then the value in the form `mForm` names, none for another form.
#[derive(FieldTable)]
#[field_table(record = "rItemList::rEquipParamS8")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EquipParamS8 {
    /// `mKindType`, `KIND_TYPE`.
    #[field(name = "mKindType", member_offset = 0x8)]
    pub kind_type: u8,
    #[field(name = "mForm", member_offset = 0x9)]
    #[br(temp)]
    #[bw(calc = value.form())]
    form: u8,
    /// `mValue` in its form.
    #[field(skip)]
    #[br(args(form))]
    #[bw(assert(value.is_kept(), PARAM_FORM))]
    pub value: FormValue,
}

/// `rEquipParamS8::mValue` in the form `mForm` names (`FORM_TYPE_*`).
#[binrw]
#[brw(little)]
#[br(import(form: u8))]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormValue {
    /// `FORM_TYPE_S8` (0): `mValueS8`.
    #[br(pre_assert(form == 0))]
    S8(i8),
    /// `FORM_TYPE_U8` (1): `mValueU8`.
    #[br(pre_assert(form == 1))]
    U8(u8),
    /// `FORM_TYPE_S16` (2): `mValueS16`.
    #[br(pre_assert(form == 2))]
    S16(i16),
    /// `FORM_TYPE_U16` (3): `mValueU16`.
    #[br(pre_assert(form == 3))]
    U16(u16),
    /// Another form, which the load reads no value for.
    Other {
        #[br(calc = form)]
        #[bw(ignore)]
        form: u8,
    },
}

impl FormValue {
    /// The `mForm` that selects this value.
    pub const fn form(&self) -> u8 {
        match self {
            Self::S8(_) => 0,
            Self::U8(_) => 1,
            Self::S16(_) => 2,
            Self::U16(_) => 3,
            Self::Other { form } => *form,
        }
    }

    /// Whether the value reads back as itself: [`FormValue::Other`] keeps only a form with no
    /// value.
    pub const fn is_kept(&self) -> bool {
        !matches!(self, Self::Other { form: 0..=3 })
    }
}

/// What an equipment item's model is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Equipment {
    /// `mEquipCategory`.
    pub category: u8,
    /// `mModelTagId`.
    pub model_tag: u32,
    /// `mModelParts`.
    pub model_parts: u8,
    /// `mColorNo`.
    pub color_no: u8,
    /// A weapon's `rWeaponParam::mWepCategory`, `None` for armour.
    pub weapon_category: Option<u8>,
}

impl ItemList {
    /// The items, `None` for a version without the version 58 layout.
    pub fn items(&self) -> Option<&[ItemParam]> {
        match self {
            Self::V58(items) => Some(&items.items),
            Self::V47(_) | Self::Unknown { .. } => None,
        }
    }

    /// All items projected into version 58's canonical [`ItemParam`] representation; `None` for
    /// an unknown version.
    pub fn to_items(&self) -> Option<Cow<'_, [ItemParam]>> {
        match self {
            Self::V58(items) => Some(Cow::Borrowed(&items.items)),
            Self::V47(items) => Some(Cow::Owned(items.to_v58().items)),
            Self::Unknown { .. } => None,
        }
    }

    /// The item `rItemList::getItemList(id)` returns: `createIndexTable` writes each item's
    /// index, a `u16`, at its id, so the last item with the id is the one found, through its
    /// index as a `u16`; an id no item has, or past `mMaxId`, finds none.
    pub fn item(&self, id: u32) -> Option<&ItemParam> {
        let items = self.items()?;
        let last = items.iter().rposition(|item| item.item_id == id)?;
        items.get(last % 0x1_0000)
    }

    /// Item `id` projected into version 58's canonical [`ItemParam`] representation, following
    /// `rItemList::createIndexTable`'s last-wins semantics (wrapping `u16` index for V58 and
    /// keeping the full `u32` index for V47); `None` if absent or unknown version.
    pub fn to_item(&self, id: u32) -> Option<Cow<'_, ItemParam>> {
        match self {
            Self::V58(_) => self.item(id).map(Cow::Borrowed),
            Self::V47(items) => {
                let last = items.items.0.iter().rposition(|item| item.item_id == id)?;
                items
                    .items
                    .0
                    .get(last)
                    .map(|item| Cow::Owned(item.to_v58()))
            }
            Self::Unknown { .. } => None,
        }
    }

    /// The equipment item `id`'s model: its weapon or armour record's tag, parts and colour,
    /// `None` for an item with neither.
    pub fn equipment(&self, id: u32) -> Option<Equipment> {
        match self {
            Self::V58(_) => {
                let item = self.item(id)?;
                let category = item.equip_category();
                if let Some(weapon) = &item.weapon {
                    return Some(Equipment {
                        category,
                        model_tag: weapon.model_tag_id,
                        model_parts: weapon.model_parts,
                        color_no: weapon.color_no,
                        weapon_category: Some(weapon.wep_category),
                    });
                }
                item.protector.as_ref().map(|protector| Equipment {
                    category,
                    model_tag: protector.model_tag_id,
                    model_parts: protector.model_parts,
                    color_no: protector.color_no,
                    weapon_category: None,
                })
            }
            Self::V47(items) => {
                let last = items.items.0.iter().rposition(|item| item.item_id == id)?;
                items.items.0.get(last)?.equipment()
            }
            Self::Unknown { .. } => None,
        }
    }
}

impl Slot {
    /// The armour slot an equipment category fills, by cpEquip's category-to-slot table:
    /// helm 3, body armour 4, body wear 5, arms 6, legs 7, leg wear 8 and accessory 9; `None`
    /// for another category.
    pub const fn of_equip_category(category: u8) -> Option<Self> {
        match category {
            3 => Some(Self::ArmorHelm),
            4 => Some(Self::ArmorBody),
            5 => Some(Self::WearBody),
            6 => Some(Self::ArmorArm),
            7 => Some(Self::ArmorLeg),
            8 => Some(Self::WearLeg),
            9 => Some(Self::ArmorAccessory),
            _ => None,
        }
    }
}
