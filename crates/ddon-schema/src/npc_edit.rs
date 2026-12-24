//! rNpcEditData (`.ned`): what an NPC wears, one item id per equipment slot.
//!
//! `rNpcEditData::load` (`rNpcEditData.h`) reads, through an `MtDataReader` with no pointer: the
//! magic `NED\0` and the version (`u32` each), and for version 3 a `u32` count, that many `u32`
//! item ids into `mEquip` from its first slot, then `mItem` (`u32`). `rNpcEditData::save`
//! writes the same fields with a count of 16, the slots `mEquip` holds. The count is kept as
//! the file holds it: the writer writes as many ids as the model has. No value is a pointer, so
//! the PC and PS4 layouts are the same bytes.

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, resource};
use crate::tbl2::types::List;
use binrw::binrw;

/// The slots `mEquip` holds, the count `rNpcEditData::save` writes.
pub const EQUIP_SLOTS: usize = 16;

/// An NPC's equipment file: `NED\0`, then the version that selects its layout.
#[resource(
    class = "rNpcEditData",
    ext = "ned",
    magic = 0x0044_454e_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rNpcEditData")]
pub enum NpcEditData {
    /// The version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 3u32)]
    V3(NpcEdit),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 3's members: the equipment's item ids and `mItem`.
#[derive(FieldTable)]
#[field_table(record = "rNpcEditData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct NpcEdit {
    /// `mEquip`: an item id per slot, in [`EquipSlot`]'s order, 0 for an empty slot.
    #[field(name = "mEquip", member_offset = 0x70)]
    pub equip: List<u32>,
    #[field(name = "mItem", member_offset = 0xb0)]
    pub item: u32,
}

/// The slots of `mEquip`, by the names of the union that spans it (`rNpcEditData.h`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EquipSlot {
    /// `mEquipDummy`.
    EquipDummy,
    /// `mWepMain`.
    WepMain,
    /// `mWepSub`.
    WepSub,
    /// `mArmorHelm`.
    ArmorHelm,
    /// `mArmorBody`.
    ArmorBody,
    /// `mWearBody`.
    WearBody,
    /// `mArmorArm`.
    ArmorArm,
    /// `mArmorLeg`.
    ArmorLeg,
    /// `mWearLeg`.
    WearLeg,
    /// `mAccessory`.
    Accessory,
    /// `mJewelry1`.
    Jewelry1,
    /// `mJewelry2`.
    Jewelry2,
    /// `mJewelry3`.
    Jewelry3,
    /// `mJewelry4`.
    Jewelry4,
    /// `mJewelry5`.
    Jewelry5,
    /// `mLantern`.
    Lantern,
}

impl EquipSlot {
    /// Every slot, in `mEquip`'s order.
    pub const ALL: [Self; EQUIP_SLOTS] = [
        Self::EquipDummy,
        Self::WepMain,
        Self::WepSub,
        Self::ArmorHelm,
        Self::ArmorBody,
        Self::WearBody,
        Self::ArmorArm,
        Self::ArmorLeg,
        Self::WearLeg,
        Self::Accessory,
        Self::Jewelry1,
        Self::Jewelry2,
        Self::Jewelry3,
        Self::Jewelry4,
        Self::Jewelry5,
        Self::Lantern,
    ];

    /// The slot's index in `mEquip`.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The member's name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::EquipDummy => "mEquipDummy",
            Self::WepMain => "mWepMain",
            Self::WepSub => "mWepSub",
            Self::ArmorHelm => "mArmorHelm",
            Self::ArmorBody => "mArmorBody",
            Self::WearBody => "mWearBody",
            Self::ArmorArm => "mArmorArm",
            Self::ArmorLeg => "mArmorLeg",
            Self::WearLeg => "mWearLeg",
            Self::Accessory => "mAccessory",
            Self::Jewelry1 => "mJewelry1",
            Self::Jewelry2 => "mJewelry2",
            Self::Jewelry3 => "mJewelry3",
            Self::Jewelry4 => "mJewelry4",
            Self::Jewelry5 => "mJewelry5",
            Self::Lantern => "mLantern",
        }
    }
}

impl NpcEditData {
    /// The version 3 members, `None` for a version with no layout.
    pub const fn edit(&self) -> Option<&NpcEdit> {
        match self {
            Self::V3(edit) => Some(edit),
            Self::Unknown { .. } => None,
        }
    }

    /// The item id in `slot`, `None` for a version with no layout or a file whose count stops
    /// before the slot.
    pub fn equipment(&self, slot: EquipSlot) -> Option<u32> {
        self.edit()?.equip.0.get(slot.index()).copied()
    }

    /// `mItem`, `None` for a version with no layout.
    pub fn item(&self) -> Option<u32> {
        self.edit().map(|edit| edit.item)
    }
}
