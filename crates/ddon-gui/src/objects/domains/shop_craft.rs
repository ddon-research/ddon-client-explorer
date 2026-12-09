//! Shops and crafting domain objects, parsed table summaries, and linked item entries.

use super::{entries_by_ext, find_by_suffix, read_entry, read_gmd_messages, suffix_entry};
use crate::content::Records;
use crate::objects::files::{Files, ObjectLink, file, link, summed};
use crate::objects::{Kind, Object};
use crate::tree::Tree;
use ddon_client::core::Resource;
use ddon_client::gui_message::GuiMessage;
use ddon_client::tbl2::{
    CraftCapPass, CraftElementExp, CraftQuality, CraftSkillCost, CraftSkillSpd, CraftUpGradeExp,
    ShopGoods,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

const CRAFT_EXTS: [&str; 6] = ["ccp", "cee", "cuex", "ckc", "cks", "cqr"];

pub(super) fn append(
    records: &Records,
    tree: &Tree,
    item_names: &BTreeMap<u32, String>,
    objects: &mut Vec<Object>,
    unread: &mut Vec<(Kind, String)>,
) {
    let spg_entries = entries_by_ext(tree, "spg_tbl");
    for (_, entry) in &spg_entries {
        let stem = stem_name(entry);
        let id = format!("shop:{stem}");
        match read_entry::<ShopGoods>(records, entry) {
            Some(ShopGoods::V259(body)) => {
                let sample: Vec<String> = body
                    .records
                    .iter()
                    .filter_map(|r| item_names.get(&r.id).filter(|s| !s.is_empty()).cloned())
                    .take(3)
                    .collect();
                let mut detail = format!("Shop | {} goods", body.records.len());
                if !sample.is_empty() {
                    let _ = write!(detail, " | {}", sample.join(", "));
                }
                objects.push(Object::new(
                    Kind::ShopCraft,
                    id,
                    format!("Shop {stem}"),
                    detail,
                ));
            }
            _ => unread.push((
                Kind::ShopCraft,
                format!("{} failed to read", entry.slashed()),
            )),
        }
    }
    for suffix in ["/shop.gmd", "/item_strage_box.gmd", "/shop_title.gmd"] {
        if let Some(idx) = find_by_suffix(tree, suffix, Some(GuiMessage::CLASS))
            && let Some(entry) = tree.entries.get(idx)
        {
            let stem = stem_name(entry);
            let count = read_gmd_messages(records, entry).map_or(0, |m| m.len());
            objects.push(Object::new(
                Kind::ShopCraft,
                format!("shop_gmd:{stem}"),
                format!("{stem}.gmd"),
                format!("Shop Messages | {count} lines"),
            ));
        }
    }

    for ext in CRAFT_EXTS {
        for (_, entry) in entries_by_ext(tree, ext) {
            let stem = stem_name(entry);
            let id = format!("craft:{ext}:{stem}");
            if let Some((title, detail)) = craft_summary(records, entry, ext, item_names) {
                objects.push(Object::new(Kind::ShopCraft, id, title, detail));
            } else {
                unread.push((
                    Kind::ShopCraft,
                    format!("{} failed to read", entry.slashed()),
                ));
            }
        }
    }
}

fn stem_name(entry: &crate::tree::Entry) -> String {
    entry
        .path
        .rsplit('\\')
        .next()
        .unwrap_or(&entry.path)
        .to_owned()
}

fn craft_summary(
    records: &Records,
    entry: &crate::tree::Entry,
    ext: &str,
    item_names: &BTreeMap<u32, String>,
) -> Option<(String, String)> {
    match ext {
        "ccp" => {
            let CraftCapPass::V2(body) = read_entry(records, entry)? else {
                return None;
            };
            Some((
                "Craft Cap Pass".to_owned(),
                format!("ccp | {} recipes", body.records.len()),
            ))
        }
        "cee" => {
            let CraftElementExp::V1(body) = read_entry(records, entry)? else {
                return None;
            };
            Some((
                "Craft Element Exp".to_owned(),
                format!("cee | {} levels", body.records.len()),
            ))
        }
        "cuex" => {
            let CraftUpGradeExp::V1(body) = read_entry(records, entry)? else {
                return None;
            };
            Some((
                "Craft Upgrade Exp".to_owned(),
                format!("cuex | {} levels", body.records.len()),
            ))
        }
        "ckc" => {
            let CraftSkillCost::V2(body) = read_entry(records, entry)? else {
                return None;
            };
            Some((
                "Craft Skill Cost".to_owned(),
                format!("ckc | {} entries", body.records.len()),
            ))
        }
        "cks" => {
            let CraftSkillSpd::V3(body) = read_entry(records, entry)? else {
                return None;
            };
            Some((
                "Craft Skill Speed".to_owned(),
                format!("cks | {} entries", body.records.len()),
            ))
        }
        "cqr" => {
            let CraftQuality::V1(body) = read_entry(records, entry)? else {
                return None;
            };
            let named = body
                .records
                .iter()
                .filter(|r| item_names.contains_key(&r.item_no))
                .count();
            Some((
                "Craft Quality".to_owned(),
                format!("cqr | {} items ({named} named)", body.records.len()),
            ))
        }
        _ => None,
    }
}

pub(super) fn files(
    records: &Records,
    tree: &Tree,
    item_names: &BTreeMap<u32, String>,
    id: &str,
) -> Result<Files, String> {
    if let Some(stem) = id.strip_prefix("shop:") {
        return shop_files(records, tree, item_names, stem);
    }
    if let Some(stem) = id.strip_prefix("shop_gmd:") {
        return shop_gmd_files(records, tree, stem);
    }
    if let Some(rest) = id.strip_prefix("craft:")
        && let Some((ext, stem)) = rest.split_once(':')
    {
        return craft_files(records, tree, item_names, ext, stem);
    }
    Err(format!("{id}: unknown shop/craft id"))
}

fn shop_files(
    records: &Records,
    tree: &Tree,
    item_names: &BTreeMap<u32, String>,
    stem: &str,
) -> Result<Files, String> {
    let (idx, entry) = entries_by_ext(tree, "spg_tbl")
        .into_iter()
        .find(|(_, e)| stem_name(e) == stem)
        .ok_or_else(|| format!("{stem}.spg_tbl not found"))?;
    let ShopGoods::V259(body) =
        read_entry(records, entry).ok_or_else(|| format!("{} failed to read", entry.slashed()))?
    else {
        return Err(format!(
            "{}: unsupported ShopGoods version",
            entry.slashed()
        ));
    };

    let mut files = vec![file(entry.slashed(), Some(idx))];
    for suffix in ["/shop.gmd", "/item_strage_box.gmd", "/shop_title.gmd"] {
        if let Some((lbl, gmd_idx)) = suffix_entry(tree, suffix, Some(GuiMessage::CLASS)) {
            files.push(file(lbl, Some(gmd_idx)));
        }
    }

    let mut details = vec![format!("Shop {stem}: {} goods records", body.records.len())];
    let mut links = Vec::new();
    let mut seen_items = BTreeSet::new();
    for row in body.records.iter().take(25) {
        let name = item_names
            .get(&row.id)
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| format!("Item {}", row.id));
        details.push(format!(
            "  {name} (#{}, cat {}): {} (currency {}, stock {}/{})",
            row.id, row.category, row.price, row.gold_type, row.stock_num, row.max_stock_num
        ));
        if seen_items.insert(row.id) {
            links.push(link(
                Kind::Item,
                row.id.to_string(),
                format!("Item: {name}"),
            ));
        }
    }
    if body.records.len() > 25 {
        details.push(format!("  ... and {} more goods", body.records.len() - 25));
    }

    let mut out = summed(files);
    out.details = details;
    out.links = links;
    Ok(out)
}

fn shop_gmd_files(records: &Records, tree: &Tree, stem: &str) -> Result<Files, String> {
    let suffix = format!("/{stem}.gmd");
    let idx = find_by_suffix(tree, &suffix, Some(GuiMessage::CLASS))
        .ok_or_else(|| format!("{stem}.gmd not found"))?;
    let entry = &tree.entries[idx];
    let mut out = summed(vec![file(entry.slashed(), Some(idx))]);
    if let Some(msgs) = read_gmd_messages(records, entry) {
        out.details.push(format!("{} messages:", msgs.len()));
        for line in msgs.into_iter().filter(|s| !s.trim().is_empty()).take(15) {
            out.details.push(format!(
                "  {}",
                line.replace("\r\n", " ").replace('\n', " ")
            ));
        }
    }
    Ok(out)
}

fn craft_files(
    records: &Records,
    tree: &Tree,
    item_names: &BTreeMap<u32, String>,
    ext: &str,
    stem: &str,
) -> Result<Files, String> {
    let (idx, entry) = entries_by_ext(tree, ext)
        .into_iter()
        .find(|(_, e)| stem_name(e) == stem)
        .ok_or_else(|| format!("{stem}.{ext} not found"))?;
    let mut files = vec![file(entry.slashed(), Some(idx))];
    for other_ext in CRAFT_EXTS {
        if other_ext == ext {
            continue;
        }
        for (o_idx, o_entry) in entries_by_ext(tree, other_ext) {
            files.push(file(o_entry.slashed(), Some(o_idx)));
        }
    }
    let mut details = Vec::new();
    let mut links = Vec::new();
    collect_craft_details(records, entry, ext, item_names, &mut details, &mut links)?;

    let mut out = summed(files);
    out.details = details;
    out.links = links;
    Ok(out)
}

fn collect_craft_details(
    records: &Records,
    entry: &crate::tree::Entry,
    ext: &str,
    item_names: &BTreeMap<u32, String>,
    details: &mut Vec<String>,
    links: &mut Vec<ObjectLink>,
) -> Result<(), String> {
    match ext {
        "ccp" => {
            let Some(CraftCapPass::V2(body)) = read_entry(records, entry) else {
                return Err(format!("{} failed to read", entry.slashed()));
            };
            details.push(format!("CraftCapPass: {} records", body.records.len()));
            for r in body.records.iter().take(20) {
                details.push(format!(
                    "  Recipe {} | Lv {}-{} | Ver {} | Round {} | Type {}",
                    r.recipe_id, r.start_lv, r.lv_cap, r.ver, r.round, r.type_
                ));
            }
        }
        "cee" => {
            let Some(CraftElementExp::V1(body)) = read_entry(records, entry) else {
                return Err(format!("{} failed to read", entry.slashed()));
            };
            details.push(format!("CraftElementExp: {} records", body.records.len()));
            for (i, r) in body.records.iter().enumerate().take(20) {
                details.push(format!("  Lv {}: exp {}, price {}", i + 1, r.exp, r.price));
            }
        }
        "cuex" => {
            let Some(CraftUpGradeExp::V1(body)) = read_entry(records, entry) else {
                return Err(format!("{} failed to read", entry.slashed()));
            };
            details.push(format!("CraftUpGradeExp: {} records", body.records.len()));
            for (i, r) in body.records.iter().enumerate().take(20) {
                details.push(format!("  Lv {}: exp_max {}", i + 1, r.exp_max));
            }
        }
        "ckc" => {
            let Some(CraftSkillCost::V2(body)) = read_entry(records, entry) else {
                return Err(format!("{} failed to read", entry.slashed()));
            };
            details.push(format!("CraftSkillCost: {} records", body.records.len()));
            for (i, r) in body.records.iter().enumerate().take(20) {
                details.push(format!(
                    "  Row {i}: total {}, rates [{}, {}, {}, {}]",
                    r.total, r.cost_rate1.0, r.cost_rate2.0, r.cost_rate3.0, r.cost_rate4.0
                ));
            }
        }
        "cks" => {
            let Some(CraftSkillSpd::V3(body)) = read_entry(records, entry) else {
                return Err(format!("{} failed to read", entry.slashed()));
            };
            details.push(format!("CraftSkillSpd: {} records", body.records.len()));
            for (i, r) in body.records.iter().enumerate().take(20) {
                details.push(format!(
                    "  Row {i}: spd1 {}, spd2 {}",
                    r.spd_rate1, r.spd_rate2
                ));
            }
        }
        "cqr" => {
            let Some(CraftQuality::V1(body)) = read_entry(records, entry) else {
                return Err(format!("{} failed to read", entry.slashed()));
            };
            details.push(format!("CraftQuality: {} records", body.records.len()));
            let mut seen = BTreeSet::new();
            for r in body.records.iter().take(25) {
                let name = item_names
                    .get(&r.item_no)
                    .filter(|s| !s.is_empty())
                    .cloned()
                    .unwrap_or_else(|| format!("Item {}", r.item_no));
                details.push(format!(
                    "  {name} (#{}): lv {}, bonus {}, rank_limit {}",
                    r.item_no, r.lv, r.bonus, r.rank_limit
                ));
                if seen.insert(r.item_no) {
                    links.push(link(
                        Kind::Item,
                        r.item_no.to_string(),
                        format!("Item: {name}"),
                    ));
                }
            }
        }
        _ => return Err(format!("{ext}: unsupported craft extension")),
    }
    Ok(())
}
