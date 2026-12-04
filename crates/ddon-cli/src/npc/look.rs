//! What an NPC's look is made of, found through the client's archives.
//!
//! - The NPC ledger (`etc\npc\npc`, rNpcLedgerList) holds the NPC by its id, with its sex.
//! - A look is the equipment file (rNpcEditData) named `n<id>_<look>` (four and two digits),
//!   the NPC's own archive (`npc\n<id>`) first; the character edit (rCharacterEdit) is the
//!   file of the same name beside it, else look 00's.
//! - Each equipment slot's item is a record of the item list (`etc\itemlist`, rItemList); its
//!   model tag is a row of the weapon resource table (`etc\wepResTable`, rWeaponResTable) of
//!   the NPC's sex, or of sex 0 for both; the row's `mpModelRes` and `mpMontageRes` are the
//!   piece's model and montage by resource id. A weapon's row makes a second model where its
//!   `mpModelRes2` is set (a bow's quiver), with the same montage (`cpEquip::setEquip`,
//!   `uWeapon::createWeaponModelCore`).
//! - The hair is the record of the unit type's hair palette (rCharacterEditModelPalette) whose
//!   `mUID` is `mHair`, its `mPath` the model's resource id; the beard likewise from `mBeard`,
//!   only for body type 0 (`cpCharacterEdit::requestArcLoad`).
//! - The body is `obj\pl\pl000000\model\pl000000_<body type>` (two digits): inferred from the
//!   human archive's two bodies and the parts' joints, which match the first's.

use super::Found;
use crate::Failure;
use ddon_client::Layout;
use ddon_client::character_edit::textures::PaletteSet;
use ddon_client::character_edit::{CharacterEdit, EditParam};
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, ResourceKey};
use ddon_client::dti::ResPathId;
use ddon_client::item_list::{Equipment, ItemList};
use ddon_client::npc_edit::{EquipSlot, NpcEditData};
use ddon_client::npc_ledger_list::NpcLedgerList;
use ddon_client::tbl2::{CWeaponResTable, CharacterEditModelPalette, WeaponResTable};
use ddon_client_fs::ArchiveIndex;

/// The NPC ledger's path.
const LEDGER: &str = "etc\\npc\\npc";
/// The item list's path.
const ITEM_LIST: &str = "etc\\itemlist";
/// The weapon resource table's path.
const WEAPON_TABLE: &str = "etc\\wepResTable";
/// The body models' path, before the body type.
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
    /// The montage the row names, `None` for the one at the model's path.
    pub(super) montage: Option<ResPathId>,
    /// The item's equipment record, for a slot's piece.
    pub(super) equipment: Option<Equipment>,
    pub(super) slot: Option<EquipSlot>,
    /// Which of a weapon item's two models it is, `None` for any other model.
    pub(super) weapon: Option<WeaponModel>,
}

/// One of the two models a weapon item makes (`cpEquip::setEquip`): the first from the row's
/// `mpModelRes`, the second from its `mpModelRes2` (`nWeapon::MODEL_TYPE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WeaponModel {
    Primary,
    Secondary,
}

/// An NPC's look: its files, the edit's values and the models it names.
pub(super) struct Look {
    pub(super) name: String,
    pub(super) files: Vec<Found>,
    /// The equipment file, the root of the look's dependency tree.
    pub(super) equipment: Found,
    pub(super) edit: EditParam,
    /// The edit file's bytes and path.
    pub(super) edit_file: Found,
    pub(super) models: Vec<Named>,
    /// What the look names and has no model for, each with why.
    pub(super) notes: Vec<String>,
}

/// What a look is read through: the index, and a lookup of a file by its key.
pub(super) struct Reader<'a> {
    pub(super) index: &'a ArchiveIndex,
    pub(super) fetch: &'a dyn Fn(&Edge, &ResourceKey) -> Result<Found, Failure>,
    pub(super) layout: Layout,
}

/// The key of the resource of class `class` at `path`.
pub(super) fn key(class: &str, path: &str) -> Result<ResourceKey, Failure> {
    ResourceKey::of_class(class, path)
        .ok_or_else(|| Failure::Refused(format!("{class} has no DTI id")))
}

fn palette(kind: &str) -> Edge {
    Edge::Palette {
        kind: kind.to_owned(),
    }
}

/// `bytes` read as `T`, refused with the file's name.
pub(super) fn read<T: Resource>(found: &Found, layout: Layout) -> Result<T, Failure> {
    T::read(&found.bytes, layout)
        .map_err(|error| Failure::Refused(format!("{}: {error}", found.shown)))
}

pub(super) fn version(found: &Found) -> Failure {
    Failure::Refused(format!("{}: a version with no layout here", found.shown))
}

/// The look `look` of NPC `id`.
pub(super) fn look(reader: &Reader<'_>, id: u32, look: u32) -> Result<Look, Failure> {
    let fetch = reader.fetch;
    let ledger = fetch(&palette("ledger"), &key("rNpcLedgerList", LEDGER)?)?;
    let sex = match read::<NpcLedgerList>(&ledger, reader.layout)? {
        NpcLedgerList::V6(list) => list
            .items
            .0
            .iter()
            .find(|item| item.npc_id == id)
            .map(|item| item.sex)
            .ok_or_else(|| {
                Failure::Refused(format!(
                    "NPC {id}: the NPC ledger {} has no NPC {id}",
                    ledger.shown
                ))
            })?,
        NpcLedgerList::Unknown { .. } => return Err(version(&ledger)),
    };
    let name = format!("n{id:04}_{look:02}");
    let ned_path = equipment_path(reader.index, id, &name).ok_or_else(|| {
        Failure::Refused(format!(
            "NPC {id}: no look {look:02} ({name}.ned) in the client's archives"
        ))
    })?;
    let ned = fetch(&palette("equipment"), &key("rNpcEditData", &ned_path)?)?;
    let equipped = read::<NpcEditData>(&ned, reader.layout)?;
    if equipped.edit().is_none() {
        return Err(version(&ned));
    }
    let edit_key = key("rCharacterEdit", &ned_path)?;
    let first = format!("{}{:02}", ned_path.trim_end_matches(char::is_numeric), 0);
    let edit_file = fetch(&palette("edit"), &edit_key)
        .or_else(|_| fetch(&palette("edit"), &key("rCharacterEdit", &first)?))?;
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
    let mut models = Vec::new();
    let mut notes = Vec::new();
    models.push(Named {
        edge: Edge::EquipModel {
            slot: "body".to_owned(),
        },
        key: key("rModel", &format!("{BODY}{:02}", edit.body_type()))?,
        montage: None,
        equipment: None,
        slot: None,
        weapon: None,
    });
    let mut files = vec![ledger, items, table];
    edit_models(reader, &edit, &mut models, &mut notes, &mut files)?;
    let catalogue = Catalogue {
        list: &list,
        rows: &rows,
        sex,
    };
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

/// What an item's model is found through: the item list, the weapon resource table's rows and
/// the NPC's sex.
struct Catalogue<'a> {
    list: &'a ItemList,
    rows: &'a [CWeaponResTable],
    sex: u8,
}

impl Catalogue<'_> {
    /// The models of `item` in `slot`: its row's model and, for a weapon whose row names a
    /// second model, that one; `None` for an item with no weapon or armour record, and refused
    /// where its model tag has no row.
    fn models(&self, slot: EquipSlot, item: u32) -> Result<Option<Vec<Named>>, Failure> {
        let Some(equipment) = self.list.equipment(item) else {
            return Ok(None);
        };
        let sex = self.sex;
        let row = row(self.rows, equipment.model_tag, sex).ok_or_else(|| {
            Failure::Refused(format!(
                "{}: item {item}'s model tag {} has no weapon resource row of sex {sex} or 0",
                slot.name(),
                equipment.model_tag
            ))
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

/// The path of the equipment file `name`, the NPC's own archive first.
fn equipment_path(index: &ArchiveIndex, id: u32, name: &str) -> Option<String> {
    let type_id = ddon_client::dti::type_id_of_class("rNpcEditData")?;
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

/// The weapon resource row of `tag` for `sex`, or for both.
fn row(rows: &[CWeaponResTable], tag: u32, sex: u8) -> Option<&CWeaponResTable> {
    rows.iter()
        .filter(|row| row.m_tag == tag)
        .find(|row| row.sex == u32::from(sex) || row.sex == 0)
}

/// The hair and beard the edit names, through its unit type's palettes.
fn edit_models(
    reader: &Reader<'_>,
    edit: &EditParam,
    models: &mut Vec<Named>,
    notes: &mut Vec<String>,
    files: &mut Vec<Found>,
) -> Result<(), Failure> {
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
