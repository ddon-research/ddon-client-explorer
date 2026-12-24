//! What an NPC's look is made of, found through the client's archives.

use super::NpcError;
use super::client::Found;
use ddon_client::Layout;
use ddon_client::character_edit::textures::PaletteSet;
use ddon_client::character_edit::{CharacterEdit, EditParam};
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, ResourceKey};
use ddon_client::dti::{ResPathId, type_id_of_class};
use ddon_client::index::ArchiveIndex;
use ddon_client::item_list::{Equipment, ItemList};
use ddon_client::npc_edit::{EquipSlot, NpcEditData};
use ddon_client::npc_ledger_list::NpcLedgerList;
use ddon_client::tbl2::{CWeaponResTable, CharacterEditModelPalette, WeaponResTable};
use std::collections::BTreeSet;

const LEDGER: &str = "etc\\npc\\npc";
const ITEM_LIST: &str = "etc\\itemlist";
const WEAPON_TABLE: &str = "etc\\wepResTable";
const BODY: &str = "obj\\pl\\pl000000\\model\\pl000000_";

/// The equipment slots whose item has a model, in the order their pieces are set.
pub(super) const MODEL_SLOTS: [EquipSlot; 9] = [
    EquipSlot::WepMain,
    EquipSlot::WepSub,
    EquipSlot::WearBody,
    EquipSlot::WearLeg,
    EquipSlot::ArmorHelm,
    EquipSlot::ArmorBody,
    EquipSlot::ArmorArm,
    EquipSlot::ArmorLeg,
    EquipSlot::Accessory,
];

/// A model the look names: its slot's edge, and its resource.
pub(super) struct Named {
    pub(super) edge: Edge,
    pub(super) key: ResourceKey,
    pub(super) montage: Option<ResPathId>,
    pub(super) equipment: Option<Equipment>,
    pub(super) slot: Option<EquipSlot>,
    pub(super) weapon: Option<WeaponModel>,
}

/// One of the two models a weapon item makes (`cpEquip::setEquip`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WeaponModel {
    Primary,
    Secondary,
}

/// An NPC's look: its files, the edit's values and the models it names.
pub(super) struct Look {
    pub(super) name: String,
    pub(super) files: Vec<Found>,
    pub(super) equipment: Found,
    pub(super) edit: EditParam,
    pub(super) edit_file: Found,
    pub(super) models: Vec<Named>,
    pub(super) notes: Vec<String>,
}

/// What a look is read through: the index, and a lookup of a file by its key.
pub(super) struct Reader<'a> {
    pub(super) index: &'a ArchiveIndex,
    pub(super) fetch: &'a dyn Fn(&Edge, &ResourceKey) -> Result<Found, NpcError>,
    pub(super) layout: Layout,
}

/// The key of the resource of class `class` at `path`.
pub(super) fn key(class: &str, path: &str) -> Result<ResourceKey, NpcError> {
    ResourceKey::of_class(class, path).ok_or_else(|| NpcError::MissingDtiId {
        class: class.to_owned(),
    })
}

fn palette(kind: &str) -> Edge {
    Edge::Palette {
        kind: kind.to_owned(),
    }
}

/// `found` read as `T`, refused with the file's name.
pub(super) fn read<T: Resource>(found: &Found, layout: Layout) -> Result<T, NpcError> {
    T::read(&found.bytes, layout).map_err(|source| NpcError::Schema {
        shown: found.shown.clone(),
        source,
    })
}

pub(super) fn version(found: &Found) -> NpcError {
    NpcError::UnsupportedVersion {
        shown: found.shown.clone(),
    }
}

/// Every look number (`n<id>_<look>.ned`) held in `index` for NPC `id`, sorted.
pub fn looks(index: &ArchiveIndex, id: u32) -> Vec<u32> {
    let Some(type_id) = type_id_of_class("rNpcEditData") else {
        return Vec::new();
    };
    let prefix = format!("n{id:04}_");
    let mut found = BTreeSet::new();
    for holder in index
        .entries()
        .filter(|holder| holder.info.type_id == type_id)
    {
        let path = holder.info.path_text();
        let stem = path.rsplit('\\').next().unwrap_or(&path);
        if let Some(rest) = stem.strip_prefix(&prefix)
            && let Ok(look) = rest.parse::<u32>()
        {
            found.insert(look);
        }
    }
    found.into_iter().collect()
}

/// The look `look` of NPC `id`.
pub(super) fn look(reader: &Reader<'_>, id: u32, look: u32) -> Result<Look, NpcError> {
    let fetch = reader.fetch;
    let ledger = fetch(&palette("ledger"), &key("rNpcLedgerList", LEDGER)?)?;
    let sex = ledger_sex(&ledger, id, reader.layout)?;
    let name = format!("n{id:04}_{look:02}");
    let ned_path =
        equipment_path(reader.index, id, &name).ok_or_else(|| NpcError::MissingLook {
            id,
            look,
            name: name.clone(),
        })?;
    let ned = fetch(&palette("equipment"), &key("rNpcEditData", &ned_path)?)?;
    let equipped = read::<NpcEditData>(&ned, reader.layout)?;
    if equipped.edit().is_none() {
        return Err(version(&ned));
    }
    let edit_file = read_edit_file(fetch, &ned_path)?;
    let edit = match read::<CharacterEdit>(&edit_file, reader.layout)? {
        CharacterEdit::V23(param) => param,
        CharacterEdit::Unknown { .. } => return Err(version(&edit_file)),
    };
    let items = fetch(&palette("items"), &key("rItemList", ITEM_LIST)?)?;
    let list = read::<ItemList>(&items, reader.layout)?;
    let table = fetch(
        &palette("weapon resources"),
        &key("rWeaponResTable", WEAPON_TABLE)?,
    )?;
    let rows = match read::<WeaponResTable>(&table, reader.layout)? {
        WeaponResTable::V9(table) => table.records,
        WeaponResTable::Unknown { .. } => return Err(version(&table)),
    };
    let mut models = vec![body_model(edit.body_type())?];
    let mut notes = Vec::new();
    let mut files = vec![ledger, items, table];
    edit_models(reader, &edit, &mut models, &mut notes, &mut files)?;
    let catalogue = Catalogue {
        list: &list,
        rows: &rows,
        sex,
    };
    collect_equipment_models(&catalogue, &equipped, &mut models, &mut notes)?;
    Ok(Look {
        name,
        files,
        equipment: ned,
        edit,
        edit_file,
        models,
        notes,
    })
}

fn ledger_sex(ledger: &Found, id: u32, layout: Layout) -> Result<u8, NpcError> {
    match read::<NpcLedgerList>(ledger, layout)? {
        NpcLedgerList::V6(list) | NpcLedgerList::V4(list) => list
            .items
            .0
            .iter()
            .find(|item| item.npc_id == id)
            .map(|item| item.sex)
            .ok_or_else(|| NpcError::MissingLedgerNpc {
                id,
                shown: ledger.shown.clone(),
            }),
        NpcLedgerList::Unknown { .. } => Err(version(ledger)),
    }
}

fn read_edit_file(
    fetch: &dyn Fn(&Edge, &ResourceKey) -> Result<Found, NpcError>,
    ned_path: &str,
) -> Result<Found, NpcError> {
    let edit_key = key("rCharacterEdit", ned_path)?;
    let first = format!("{}{:02}", ned_path.trim_end_matches(char::is_numeric), 0);
    fetch(&palette("edit"), &edit_key)
        .or_else(|_| fetch(&palette("edit"), &key("rCharacterEdit", &first)?))
}

fn body_model(body_type: u8) -> Result<Named, NpcError> {
    Ok(Named {
        edge: Edge::EquipModel {
            slot: "body".to_owned(),
        },
        key: key("rModel", &format!("{BODY}{body_type:02}"))?,
        montage: None,
        equipment: None,
        slot: None,
        weapon: None,
    })
}

fn collect_equipment_models(
    catalogue: &Catalogue<'_>,
    equipped: &NpcEditData,
    models: &mut Vec<Named>,
    notes: &mut Vec<String>,
) -> Result<(), NpcError> {
    for slot in MODEL_SLOTS {
        if let Some(item) = equipped.equipment(slot).filter(|item| *item != 0) {
            match catalogue.models(slot, item)? {
                Some(named) => models.extend(named),
                None => notes.push(format!(
                    "{}: item {item} has no weapon or armour record",
                    slot.name()
                )),
            }
        }
    }
    Ok(())
}

struct Catalogue<'a> {
    list: &'a ItemList,
    rows: &'a [CWeaponResTable],
    sex: u8,
}

impl Catalogue<'_> {
    fn models(&self, slot: EquipSlot, item: u32) -> Result<Option<Vec<Named>>, NpcError> {
        let Some(equipment) = self.list.equipment(item) else {
            return Ok(None);
        };
        let sex = self.sex;
        let row = row(self.rows, equipment.model_tag, sex).ok_or(NpcError::MissingWeaponRow {
            slot: slot.name(),
            item,
            tag: equipment.model_tag,
            sex,
        })?;
        let montage = ResPathId(row.mp_montage_res);
        let named = |model: u64, weapon: Option<WeaponModel>| Named {
            edge: Edge::EquipModel {
                slot: slot.name().to_owned(),
            },
            key: ResourceKey::Id(ResPathId(model)),
            montage: (!montage.is_none()).then_some(montage),
            equipment: Some(equipment),
            slot: Some(slot),
            weapon,
        };
        if equipment.weapon_category.is_none() {
            return Ok(Some(vec![named(row.mp_model_res, None)]));
        }
        let mut models = vec![named(row.mp_model_res, Some(WeaponModel::Primary))];
        if !ResPathId(row.mp_model_res2).is_none() {
            models.push(named(row.mp_model_res2, Some(WeaponModel::Secondary)));
        }
        Ok(Some(models))
    }
}

fn equipment_path(index: &ArchiveIndex, id: u32, name: &str) -> Option<String> {
    let type_id = type_id_of_class("rNpcEditData")?;
    let own = format!("n{id:04}");
    let tail = format!("\\{name}");
    let mut found: Vec<(bool, String)> = index
        .entries()
        .filter(|holder| holder.info.type_id == type_id)
        .filter_map(|holder| {
            let path = holder.info.path_text();
            let ends = path.ends_with(&tail) || path == name;
            let archive = index.archive_of(holder);
            let stem = archive.rsplit('/').next().unwrap_or(archive);
            let stem = stem.rsplit_once('.').map_or(stem, |(stem, _)| stem);
            let theirs = stem == own;
            ends.then_some((!theirs, path))
        })
        .collect();
    found.sort();
    found.into_iter().next().map(|(_, path)| path)
}

fn row(rows: &[CWeaponResTable], tag: u32, sex: u8) -> Option<&CWeaponResTable> {
    rows.iter()
        .filter(|row| row.m_tag == tag)
        .find(|row| row.sex == u32::from(sex) || row.sex == 0)
}

fn edit_models(
    reader: &Reader<'_>,
    edit: &EditParam,
    models: &mut Vec<Named>,
    notes: &mut Vec<String>,
    files: &mut Vec<Found>,
) -> Result<(), NpcError> {
    let Some(set) = PaletteSet::of(edit.unit_type()) else {
        notes.push(format!(
            "unit type {}: no hair or beard palette",
            edit.unit_type
        ));
        return Ok(());
    };
    let mut wanted = vec![("hair", set.hair_palette(), edit.hair)];
    if edit.body_type() == 0 {
        wanted.push(("beard", set.beard_palette(), edit.beard));
    }
    for (kind, path, value) in wanted {
        let found = (reader.fetch)(&palette(kind), &key("rCharacterEditModelPalette", path)?)?;
        let records = match read::<CharacterEditModelPalette>(&found, reader.layout)? {
            CharacterEditModelPalette::V34(palette) => palette.records,
            CharacterEditModelPalette::Unknown { .. } => return Err(version(&found)),
        };
        let picked = u32::try_from(value)
            .ok()
            .and_then(|uid| records.iter().find(|record| record.uid == uid))
            .map(|record| ResPathId(record.path))
            .filter(|path| !path.is_none());
        match picked {
            Some(path) => models.push(Named {
                edge: Edge::EquipModel {
                    slot: kind.to_owned(),
                },
                key: ResourceKey::Id(path),
                montage: None,
                equipment: None,
                slot: None,
                weapon: None,
            }),
            None => notes.push(format!(
                "{kind}: no record of {} has the mUID {value}",
                found.shown
            )),
        }
        files.push(found);
    }
    Ok(())
}
