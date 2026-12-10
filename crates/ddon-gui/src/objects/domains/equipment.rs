//! Equipment (armor and weapons) domain objects, files, and linked 3D model entries.

use super::{entries_by_ext, find_by_suffix, read_entry, read_gmd_messages, suffix_entry};
use crate::content::Records;
use crate::objects::files::{File, Files, file, find_entry, link, push_entry, read_res, summed};
use crate::objects::{Kind, Object, read_gmd};
use crate::tree::Tree;
use ddon_client::core::Resource;
use ddon_client::dti::ResPathId;
use ddon_client::enrich::{ITEM_INFO, ITEM_LIST};
use ddon_client::gui_message::GuiMessage;
use ddon_client::item_list::{Equipment, ItemList, ItemParam};
use ddon_client::parts_display::Slot;
use ddon_client::tbl2::{CraftCapPass, CraftQuality, WeaponResTable};
use std::collections::{BTreeMap, BTreeSet};

const WRT_PATH: &str = "wep_res_table/etc/wepResTable.wrt";

pub(super) fn append(
    records: &Records,
    tree: &Tree,
    item_names: &BTreeMap<u32, String>,
    objects: &mut Vec<Object>,
    unread: &mut Vec<(Kind, String)>,
) {
    let Some(list) = read_res::<ItemList>(records, ITEM_LIST) else {
        unread.push((
            Kind::Equipment,
            format!("{ITEM_LIST} is absent or does not read"),
        ));
        return;
    };
    let Some(items) = list.items() else {
        unread.push((
            Kind::Equipment,
            "rItemList version has no layout here".to_owned(),
        ));
        return;
    };
    let wrt_tags = wrt_arc_tags(records, tree);
    let wep_ctgr = weapon_categories(records, tree);
    for item in items {
        if item.weapon.is_none() && item.protector.is_none() {
            continue;
        }
        let name = item_names.get(&item.item_id).cloned().unwrap_or_default();
        let detail = equipment_detail(item, &wrt_tags, &wep_ctgr);
        objects.push(Object::new(
            Kind::Equipment,
            item.item_id.to_string(),
            name,
            detail,
        ));
    }
}

fn wrt_arc_tags(records: &Records, tree: &Tree) -> BTreeMap<u32, String> {
    let mut map = BTreeMap::new();
    let wrt = read_res::<WeaponResTable>(records, WRT_PATH).or_else(|| {
        entries_by_ext(tree, "wrt")
            .first()
            .and_then(|(_, e)| read_entry(records, e))
    });
    let Some(WeaponResTable::V9(body)) = wrt else {
        return map;
    };
    for row in &body.records {
        let tag = String::from_utf8_lossy(row.arc_tag.as_bytes()).into_owned();
        if !tag.is_empty() {
            map.entry(row.m_tag).or_insert(tag);
        }
    }
    map
}

fn weapon_categories(records: &Records, tree: &Tree) -> Vec<String> {
    find_by_suffix(tree, "/weapon_ctgr.gmd", Some(GuiMessage::CLASS))
        .and_then(|idx| tree.entries.get(idx))
        .and_then(|e| read_gmd_messages(records, e))
        .unwrap_or_default()
}

fn equipment_detail(
    item: &ItemParam,
    wrt_tags: &BTreeMap<u32, String>,
    wep_ctgr: &[String],
) -> String {
    if let Some(w) = &item.weapon {
        let cat = wep_ctgr
            .get(usize::from(w.wep_category))
            .filter(|s| !s.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| format!("WepCat {}", w.wep_category));
        let tag = wrt_tags
            .get(&w.model_tag_id)
            .map_or_else(String::new, |t| format!(" | {t}"));
        return format!(
            "{cat} | Lv {} | Atk {}/{}{tag}",
            item.is_use_lv, w.attack, w.magic_attack
        );
    }
    if let Some(p) = &item.protector {
        let slot = slot_label(item.equip_category());
        let tag = wrt_tags
            .get(&p.model_tag_id)
            .map_or_else(String::new, |t| format!(" | {t}"));
        return format!(
            "{slot} | Lv {} | Def {}/{}{tag}",
            item.is_use_lv, p.defense, p.magic_defense
        );
    }
    String::new()
}

fn slot_label(category: u8) -> String {
    match Slot::of_equip_category(category) {
        Some(Slot::ArmorHelm) => "Helm".to_owned(),
        Some(Slot::ArmorBody) => "Body Armor".to_owned(),
        Some(Slot::WearBody) => "Body Wear".to_owned(),
        Some(Slot::ArmorArm) => "Arms".to_owned(),
        Some(Slot::ArmorLeg) => "Legs".to_owned(),
        Some(Slot::WearLeg) => "Leg Wear".to_owned(),
        Some(Slot::ArmorAccessory) => "Accessory".to_owned(),
        None => format!("Slot {category}"),
    }
}

pub(super) fn files(records: &Records, tree: &Tree, id: &str) -> Result<Files, String> {
    let item_id: u32 = id
        .parse()
        .map_err(|_| format!("{id}: not an equipment item's numeric id"))?;
    let bytes = records
        .file(ITEM_LIST)
        .ok_or_else(|| format!("{ITEM_LIST} is absent"))?;
    let list = ItemList::read(&bytes, ddon_client::Layout::Pc).map_err(|e| e.to_string())?;
    let item = list
        .item(item_id)
        .ok_or_else(|| format!("item {item_id} is not in rItemList"))?;
    let equip = list
        .equipment(item_id)
        .ok_or_else(|| format!("item {item_id} has no weapon or protector record"))?;

    let mut files = Vec::new();
    let mut details = Vec::new();
    let mut seen_entries = BTreeSet::new();

    if let Some(entry) =
        crate::objects::files::find_entry(tree, "etc/itemlist", Some(ItemList::CLASS))
    {
        seen_entries.insert(entry);
        files.push(file(ITEM_LIST, Some(entry)));
    } else {
        files.push(file(ITEM_LIST, None));
    }
    if let Some((lbl, idx)) = suffix_entry(tree, "/item_name.gmd", Some(GuiMessage::CLASS))
        && seen_entries.insert(idx)
    {
        files.push(file(lbl, Some(idx)));
    }
    if let Some((lbl, idx)) = suffix_entry(tree, "/weapon_ctgr.gmd", Some(GuiMessage::CLASS))
        && seen_entries.insert(idx)
    {
        files.push(file(lbl, Some(idx)));
    }
    item_icon_and_info(records, tree, item, &mut files, &mut details);
    details.push(format!(
        "Equipment: {}, model tag {}, parts {}, color {}",
        slot_label(equip.category),
        equip.model_tag,
        equip.model_parts,
        equip.color_no
    ));
    if let Some(w) = &item.weapon {
        details.push(format!(
            "Weapon: cat {}, atk {}/{}, def {}/{}, stagger {}, durability {}",
            w.wep_category,
            w.attack,
            w.magic_attack,
            w.defense,
            w.magic_defense,
            w.shield_stagger,
            w.durability
        ));
    } else if let Some(p) = &item.protector {
        details.push(format!(
            "Armor: def {}/{}, atk {}/{}, weight {}, durability {}",
            p.defense, p.magic_defense, p.attack, p.magic_attack, p.weight, p.durability
        ));
    }

    append_wrt_and_archives(
        records,
        tree,
        equip.model_tag,
        &mut files,
        &mut details,
        &mut seen_entries,
    );
    item_craft(records, tree, item_id, &mut files, &mut details);

    let mut out = summed(files);
    out.details = details;
    out.links.push(link(
        Kind::Item,
        item_id.to_string(),
        format!("Item {item_id}"),
    ));
    Ok(out)
}

fn append_wrt_and_archives(
    records: &Records,
    tree: &Tree,
    model_tag: u32,
    files: &mut Vec<File>,
    details: &mut Vec<String>,
    seen_entries: &mut BTreeSet<usize>,
) {
    push_entry(
        files,
        tree,
        WRT_PATH.to_owned(),
        "etc/wepResTable",
        Some(WeaponResTable::CLASS),
    );
    let wrt = read_res::<WeaponResTable>(records, WRT_PATH).or_else(|| {
        entries_by_ext(tree, "wrt")
            .first()
            .and_then(|(_, e)| read_entry(records, e))
    });
    let Some(WeaponResTable::V9(wrt)) = wrt else {
        return;
    };
    let mut arc_tags = Vec::new();
    for row in wrt.records.iter().filter(|r| r.m_tag == model_tag) {
        let tag = String::from_utf8_lossy(row.arc_tag.as_bytes()).into_owned();
        if !tag.is_empty() {
            arc_tags.push(tag.clone());
        }
        details.push(format!("Model archive tag: {tag} (sex {})", row.sex));
        for (k, id) in [
            ("model", row.mp_model_res),
            ("model2", row.mp_model_res2),
            ("montage", row.mp_montage_res),
            ("montage2", row.mp_montage_res2),
            ("deform", row.mp_deform_weight_map_res),
            ("effect", row.mp_eff_res),
            ("sound", row.mp_snd_res),
        ] {
            if id != 0 {
                for h in records.index.holders_of_key(ResPathId(id)) {
                    let e = tree.record(records.index.archive_of(h), h.record);
                    if let Some(idx) = e {
                        seen_entries.insert(idx);
                    }
                    files.push(file(format!("{k} {}", h.info.path_text()), e));
                }
            }
        }
    }
    append_tag_archive_entries(tree, &arc_tags, files, seen_entries);
}

fn append_tag_archive_entries(
    tree: &Tree,
    arc_tags: &[String],
    files: &mut Vec<File>,
    seen_entries: &mut BTreeSet<usize>,
) {
    if arc_tags.is_empty() {
        return;
    }
    let matching_arcs: BTreeSet<usize> = tree
        .archives
        .iter()
        .enumerate()
        .filter(|(_, name)| {
            let lower = name.to_ascii_lowercase();
            (lower.starts_with("armor/") || lower.starts_with("wp/"))
                && arc_tags
                    .iter()
                    .any(|tag| lower.contains(&tag.to_ascii_lowercase()))
        })
        .map(|(idx, _)| idx)
        .collect();
    for (idx, entry) in tree.entries.iter().enumerate() {
        if entry
            .archive
            .is_some_and(|arc| matching_arcs.contains(&arc))
            && seen_entries.insert(idx)
        {
            files.push(file(entry.slashed(), Some(idx)));
        }
    }
}

pub(crate) fn item_icon_and_info(
    records: &Records,
    tree: &Tree,
    item: &ItemParam,
    files: &mut Vec<File>,
    details: &mut Vec<String>,
) {
    if let Some(info_bytes) = records.file(ITEM_INFO) {
        let idx = find_entry(
            tree,
            "ui/00_message/common/item_info",
            Some(GuiMessage::CLASS),
        );
        files.push(file(ITEM_INFO, idx));
        if let Some(msgs) = read_gmd(&info_bytes)
            && let Some(desc) = usize::try_from(item.name_id).ok().and_then(|i| msgs.get(i))
        {
            let clean = desc.replace("\r\n", " ").replace('\n', " ");
            if !clean.is_empty() {
                details.push(format!("Description: {clean}"));
            }
        }
    }
    let icon_path = format!("ui/00_common/Item/icon_item{:06}_ID", item.icon_no);
    let icon_entry =
        find_entry(tree, &icon_path, None).or_else(|| find_icon_archive_entry(tree, item.icon_no));
    let label = icon_entry
        .and_then(|idx| tree.entries.get(idx))
        .map_or_else(
            || format!("icon {icon_path}.tex"),
            |e| format!("icon {}", e.slashed()),
        );
    files.push(file(label, icon_entry));
}

fn find_icon_archive_entry(tree: &Tree, icon_no: u16) -> Option<usize> {
    let arc_path = format!("ui/00_common/item/ii{icon_no:06}.arc");
    if let Some(arc_idx) = tree
        .archives
        .iter()
        .position(|arc| arc.replace('\\', "/").eq_ignore_ascii_case(&arc_path))
    {
        return tree
            .entries
            .iter()
            .position(|e| e.archive == Some(arc_idx) && e.class == "rTexture")
            .or_else(|| tree.entries.iter().position(|e| e.archive == Some(arc_idx)));
    }
    let loose_prefix = format!("ui/00_common/item/ii{icon_no:06}/");
    tree.entries.iter().position(|e| {
        e.archive.is_none()
            && e.class == "rTexture"
            && e.slashed().to_ascii_lowercase().starts_with(&loose_prefix)
    })
}

pub(crate) fn item_craft(
    records: &Records,
    tree: &Tree,
    item_id: u32,
    files: &mut Vec<File>,
    details: &mut Vec<String>,
) {
    let cqr_path = "game_common/craft/craft_quality.cqr";
    let Some(CraftQuality::V1(cqr)) = read_res(records, cqr_path) else {
        return;
    };
    let mut any = false;
    for row in cqr.records.iter().filter(|r| r.item_no == item_id) {
        any = true;
        details.push(format!(
            "Craft quality: lv {}, bonus {}, rank limit {}",
            row.lv, row.bonus, row.rank_limit
        ));
    }
    if any {
        files.push(file(
            cqr_path,
            find_entry(tree, "craft/craft_quality", Some(CraftQuality::CLASS)),
        ));
        files.push(file(
            "craft_common/craft/craf_cap.ccp",
            find_entry(tree, "craft/craf_cap", Some(CraftCapPass::CLASS)),
        ));
    }
}

/// A linked `rModel` entry for an equipment item, paired with its optional montage `ResPathId`.
#[derive(Debug, Clone)]
pub(crate) struct EquipModelEntry {
    /// Display label (`<stem>.mod`).
    pub(crate) label: String,
    /// Index in `Tree::entries`.
    pub(crate) entry_idx: usize,
    /// Paired `rDDOModelMontage` `ResPathId` from `rWeaponResTable`, if non-zero.
    pub(crate) montage_id: Option<u64>,
}

/// Reads `rItemList::equipment(item_id)` from `records`.
pub(crate) fn equipment_item(records: &Records, item_id: u32) -> Option<Equipment> {
    let list = read_res::<ItemList>(records, ITEM_LIST)?;
    list.equipment(item_id)
}

/// Returns the equipment record and linked `rModel` + montage entries for item `item_id`.
pub(crate) fn model_entries_with_montages(
    records: &Records,
    tree: &Tree,
    item_id: u32,
) -> (Option<Equipment>, Vec<EquipModelEntry>) {
    let Some(equip) = equipment_item(records, item_id) else {
        return (None, Vec::new());
    };
    let wrt = read_res::<WeaponResTable>(records, WRT_PATH).or_else(|| {
        entries_by_ext(tree, "wrt")
            .first()
            .and_then(|(_, e)| read_entry(records, e))
    });
    let Some(WeaponResTable::V9(wrt)) = wrt else {
        return (Some(equip), Vec::new());
    };
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut tags = Vec::new();
    for row in wrt.records.iter().filter(|r| r.m_tag == equip.model_tag) {
        let tag = String::from_utf8_lossy(row.arc_tag.as_bytes()).into_owned();
        if !tag.is_empty() {
            tags.push(tag);
        }
        for (res_id, montage_id) in [
            (row.mp_model_res, row.mp_montage_res),
            (row.mp_model_res2, row.mp_montage_res2),
        ] {
            if res_id == 0 {
                continue;
            }
            for h in records.index.holders_of_key(ResPathId(res_id)) {
                if let Some(idx) = tree.record(records.index.archive_of(h), h.record)
                    && tree.entries.get(idx).is_some_and(|e| e.class == "rModel")
                    && seen.insert(idx)
                {
                    out.push(EquipModelEntry {
                        label: tree.entries[idx].name(),
                        entry_idx: idx,
                        montage_id: (montage_id != 0).then_some(montage_id),
                    });
                }
            }
        }
    }
    for (idx, entry) in tree.entries.iter().enumerate() {
        if entry.class != "rModel" || seen.contains(&idx) {
            continue;
        }
        let Some(arc) = entry.archive.and_then(|a| tree.archives.get(a)) else {
            continue;
        };
        let lower = arc.to_ascii_lowercase();
        if (lower.starts_with("armor/") || lower.starts_with("wp/"))
            && tags
                .iter()
                .any(|tag| lower.contains(&tag.to_ascii_lowercase()))
            && seen.insert(idx)
        {
            out.push(EquipModelEntry {
                label: entry.name(),
                entry_idx: idx,
                montage_id: None,
            });
        }
    }
    (Some(equip), out)
}

/// Returns `(label, tree_entry_index)` pairs of linked `rModel` resources for equipment `id`.
pub(crate) fn model_entries(records: &Records, tree: &Tree, id: &str) -> Vec<(String, usize)> {
    let Ok(item_id) = id.parse::<u32>() else {
        return Vec::new();
    };
    model_entries_with_montages(records, tree, item_id)
        .1
        .into_iter()
        .map(|entry| (entry.label, entry.entry_idx))
        .collect()
}
