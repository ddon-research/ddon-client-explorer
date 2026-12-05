//! The item catalogue: what `itemlist.ipa` holds (its pool sizes), the data checks an NPC's
//! equipment relies on (reported as warnings with their counts), and one NPC's items read by
//! id.

use crate::support::{FamilyInfo, walked};
use ddon_schema::Layout;
use ddon_schema::core::Resource;
use ddon_schema::item_list::{Equipment, ItemList, WEAPON_CATEGORY_GUN};
use ddon_schema::npc_edit::{EquipSlot, NpcEditData};
use ddon_schema::tbl2::WeaponResTable;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

// The catalogue, counted by version status and crossed to the PS4 layout and back.
pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &["rItemList"],
    same_crossed: &["rItemList"],
    ..FamilyInfo::NONE
};

/// The catalogue and the weapon resource table, under `rom`.
const ITEM_LIST: &str = "base/etc/itemlist.ipa";
const WEAPON_RES_TABLE: &str = "wep_res_table/etc/wepResTable.wrt";

/// n0005's look 00 equipment: each item with its tag, `ModelParts` and `ColorNo`.
const LEO: [(u32, u32, u8, u8); 8] = [
    (10104, 309, 0, 29),
    (10107, 326, 0, 29),
    (10119, 1, 2, 20),
    (10120, 12, 2, 20),
    (10121, 43, 1, 20),
    (10122, 54, 0, 20),
    (10123, 65, 0, 20),
    (10124, 25, 0, 20),
];

fn read_list(rom: &Path) -> ItemList {
    let bytes = crate::support::read(rom.join(ITEM_LIST)).expect("itemlist.ipa reads");
    eprintln!(
        "conformance: itemlist.ipa: {} bytes; pool sizes {:?}",
        bytes.len(),
        (8..32)
            .step_by(4)
            .filter_map(|at| bytes.get(at..at + 4))
            .filter_map(|word| word.try_into().ok().map(u32::from_le_bytes))
            .collect::<Vec<_>>()
    );
    ItemList::read(&bytes, Layout::Pc).expect("itemlist.ipa reads")
}

#[test]
#[ignore = "milestone: every NPC item of the catalogue"]
fn the_catalogue_gives_each_npc_item_its_model() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let list = read_list(&rom);
    let items = list.items().expect("version 58");
    let table = crate::support::read(rom.join(WEAPON_RES_TABLE)).expect("wepResTable.wrt reads");
    let table = match WeaponResTable::read(&table, Layout::Pc).expect("wepResTable.wrt reads") {
        WeaponResTable::V9(table) => Some(table),
        WeaponResTable::Unknown { .. } => None,
    }
    .expect("wepResTable.wrt is version 9");
    let tags: BTreeSet<u32> = table.records.iter().map(|row| row.m_tag).collect();
    let equipment: Vec<Equipment> = items
        .iter()
        .filter_map(|item| list.equipment(item.item_id))
        .collect();
    let untabled = equipment
        .iter()
        .filter(|equipment| !tags.contains(&equipment.model_tag))
        .count();
    let guns = equipment
        .iter()
        .filter(|equipment| equipment.weapon_category == Some(WEAPON_CATEGORY_GUN))
        .count();
    eprintln!(
        "conformance: rItemList: {} items, {} with a weapon or armour record ({} weapons)",
        items.len(),
        equipment.len(),
        equipment
            .iter()
            .filter(|equipment| equipment.weapon_category.is_some())
            .count()
    );
    eprintln!(
        "conformance: warning: {untabled} weapon and armour items whose model tag has no \
         wepResTable.wrt row"
    );
    eprintln!("conformance: warning: {guns} weapon items of category 8 (nWeapon::GUN)");

    let mut missing = BTreeMap::<&str, usize>::new();
    let mut named = 0;
    for path in paths
        .iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "ned"))
    {
        let bytes = crate::support::read(path).expect("the file reads");
        let ned = NpcEditData::read(&bytes, Layout::Pc).expect("the file reads");
        for slot in EquipSlot::ALL {
            let Some(id) = ned.equipment(slot).filter(|id| *id != 0) else {
                continue;
            };
            named += 1;
            if list.equipment(id).is_none() {
                *missing.entry(slot.name()).or_default() += 1;
            }
        }
    }
    eprintln!(
        "conformance: warning: of {named} items the .ned files name, {} have no weapon or armour \
         record, by slot: {missing:?}",
        missing.values().sum::<usize>()
    );

    for (id, tag, parts, color) in LEO {
        let found = list.equipment(id);
        eprintln!("conformance: n0005_00 item {id}: {found:?}");
        assert_eq!(
            found.map(|equipment| (equipment.model_tag, equipment.model_parts, equipment.color_no)),
            Some((tag, parts, color)),
            "item {id}"
        );
    }
}
