//! Structured data models and loaders for Shop & Craft and Awards & Guides panels.

use super::data::{DialogMessage, read_gmd_rows};
use crate::content::Records;
use crate::objects::{
    Catalogue, Object, entries_by_ext, find_by_suffix, read_entry, read_gmd, read_gmd_keyed,
    read_gmd_messages, read_item_names,
};
use crate::picture::{self, Rgba};
use crate::tree::Tree;
use ddon_client::core::Resource;
use ddon_client::enrich::{
    ACHIEVEMENT_INFO, ACHIEVEMENT_NAMES, TUTORIAL_GUIDE, TUTORIAL_GUIDE_CATEGORY,
};
use ddon_client::framed::TutorialDialogMessage;
use ddon_client::gui_message::GuiMessage;
use ddon_client::tbl2::{
    Achievement, CraftCapPass, CraftElementExp, CraftQuality, CraftSkillCost, CraftSkillSpd,
    CraftUpGradeExp, ShopGoods,
};
use ddon_client::xfs::{Class, TblMenuComm, Values, XfsFile};
use std::collections::BTreeMap;
use std::sync::Arc;

/// One row of a `ShopGoods` table enriched with item name, icon number, and labels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShopGoodsEntry {
    /// Item identifier.
    pub item_id: u32,
    /// Resolved item display name.
    pub name: String,
    /// Optional icon number from `rItemList`.
    pub icon_no: Option<u16>,
    /// Numeric shop category code.
    pub category: u8,
    /// Human-readable category label.
    pub category_label: String,
    /// Item price.
    pub price: u64,
    /// Numeric currency type.
    pub gold_type: u8,
    /// Human-readable currency label.
    pub gold_type_label: String,
    /// Sale type code.
    pub sale_type: u8,
    /// Initial stock count.
    pub stock_num: u8,
    /// Maximum stock count.
    pub max_stock_num: u8,
}

/// All supported crafting table payloads.
#[derive(Debug, Clone, PartialEq)]
pub enum CraftTableData {
    /// `rCraftCapPass` (`.ccp`) rows.
    CapPass(Vec<CraftCapPassRow>),
    /// `rCraftElementExp` (`.cee`) rows `(lv, exp, price)`.
    ElementExp(Vec<(usize, u64, u32)>),
    /// `rCraftUpGradeExp` (`.cuex`) rows `(lv, exp_max)`.
    UpgradeExp(Vec<(usize, u64)>),
    /// `rCraftSkillCost` (`.ckc`) rows `(row, total, rates)`.
    SkillCost(Vec<(usize, u32, [f32; 4])>),
    /// `rCraftSkillSpd` (`.cks`) rows `(row, spd1, spd2)`.
    SkillSpd(Vec<(usize, u32, u32)>),
    /// `rCraftQuality` (`.cqr`) rows.
    Quality(Vec<CraftQualityRow>),
}

/// One row of `CraftCapPass`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CraftCapPassRow {
    /// Recipe id.
    pub recipe_id: u32,
    /// Starting level.
    pub start_lv: u16,
    /// Level cap.
    pub lv_cap: u16,
    /// Version number.
    pub ver: u16,
    /// Round count.
    pub round: u8,
    /// Recipe type.
    pub kind: u8,
}

/// One row of `CraftQuality`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CraftQualityRow {
    /// Item id.
    pub item_no: u32,
    /// Resolved item name.
    pub item_name: String,
    /// Optional item icon number.
    pub icon_no: Option<u16>,
    /// Quality level.
    pub lv: u8,
    /// Bonus value.
    pub bonus: u32,
    /// Rank limit.
    pub rank_limit: u16,
}

/// Loaded payload for `Kind::ShopCraft`.
#[derive(Debug, Clone, PartialEq)]
pub enum ShopCraftDetail {
    /// Shop goods catalog.
    Shop {
        /// Archive/table stem name.
        stem: String,
        /// Full untruncated list of goods rows.
        rows: Vec<ShopGoodsEntry>,
    },
    /// Shop `.gmd` message file.
    ShopMessages {
        /// `.gmd` stem name.
        stem: String,
        /// Message rows.
        rows: Vec<DialogMessage>,
    },
    /// Crafting parameter or quality table.
    Craft {
        /// Table file extension.
        ext: String,
        /// Table stem name.
        stem: String,
        /// Human-readable title.
        title: &'static str,
        /// Parsed table rows.
        table: CraftTableData,
    },
}

pub(crate) const fn shop_category_label(category: u8) -> &'static str {
    match category {
        0 => "Item",
        1 => "Weapon",
        2 => "Armor",
        3 => "Element",
        4 => "Job",
        _ => "Other",
    }
}

fn gold_type_label(gold_type: u8) -> String {
    match gold_type {
        0 => "Gold".to_owned(),
        1 => "Rim".to_owned(),
        other => format!("Currency {other}"),
    }
}

/// Loads [`ShopCraftDetail`] for a chosen `Kind::ShopCraft` object without row truncation.
///
/// # Errors
///
/// Returns an error if the shop or craft table cannot be found or read.
pub fn load_shop_craft(
    records: &Records,
    tree: &Tree,
    catalogue: Option<&Catalogue>,
    object: &Object,
) -> Result<ShopCraftDetail, String> {
    let item_names = read_item_names(records, tree);
    let item_icons = catalogue.map(|c| &c.item_icons);
    if let Some(stem) = object.id.strip_prefix("shop:") {
        return load_shop_goods(records, tree, &item_names, item_icons, stem);
    }
    if let Some(stem) = object.id.strip_prefix("shop_gmd:") {
        let idx = find_by_suffix(tree, &format!("/{stem}.gmd"), Some(GuiMessage::CLASS))
            .ok_or_else(|| format!("{stem}.gmd not found"))?;
        let bytes = records
            .read_held(&tree.entries[idx].held)
            .map_err(|e| e.clone())?;
        return Ok(ShopCraftDetail::ShopMessages {
            stem: stem.to_owned(),
            rows: read_gmd_rows(&bytes),
        });
    }
    if let Some(rest) = object.id.strip_prefix("craft:")
        && let Some((ext, stem)) = rest.split_once(':')
    {
        return load_craft_table(records, tree, &item_names, item_icons, ext, stem);
    }
    Err(format!("{}: unknown shop/craft id", object.id))
}

fn load_shop_goods(
    records: &Records,
    tree: &Tree,
    item_names: &BTreeMap<u32, String>,
    item_icons: Option<&BTreeMap<u32, u16>>,
    stem: &str,
) -> Result<ShopCraftDetail, String> {
    let (_, entry) = entries_by_ext(tree, "spg_tbl")
        .into_iter()
        .find(|(_, e)| e.path.rsplit('\\').next().unwrap_or(&e.path) == stem)
        .ok_or_else(|| format!("{stem}.spg_tbl not found"))?;
    let ShopGoods::V259(body) =
        read_entry(records, entry).ok_or_else(|| format!("{} failed to read", entry.slashed()))?
    else {
        return Err(format!("{}: unsupported ShopGoods", entry.slashed()));
    };
    let rows = body
        .records
        .into_iter()
        .map(|r| {
            let name = item_names
                .get(&r.id)
                .filter(|s| !s.is_empty())
                .cloned()
                .unwrap_or_else(|| format!("Item {}", r.id));
            ShopGoodsEntry {
                item_id: r.id,
                name,
                icon_no: item_icons.and_then(|m| m.get(&r.id).copied()),
                category: r.category,
                category_label: shop_category_label(r.category).to_owned(),
                price: r.price,
                gold_type: r.gold_type,
                gold_type_label: gold_type_label(r.gold_type),
                sale_type: r.sale_type,
                stock_num: r.stock_num,
                max_stock_num: r.max_stock_num,
            }
        })
        .collect();
    Ok(ShopCraftDetail::Shop {
        stem: stem.to_owned(),
        rows,
    })
}

fn load_craft_table(
    records: &Records,
    tree: &Tree,
    item_names: &BTreeMap<u32, String>,
    item_icons: Option<&BTreeMap<u32, u16>>,
    ext: &str,
    stem: &str,
) -> Result<ShopCraftDetail, String> {
    let (_, entry) = entries_by_ext(tree, ext)
        .into_iter()
        .find(|(_, e)| e.path.rsplit('\\').next().unwrap_or(&e.path) == stem)
        .ok_or_else(|| format!("{stem}.{ext} not found"))?;
    let (title, table) = match ext {
        "ccp" => load_craft_cap_pass(records, entry)?,
        "cee" => {
            let Some(CraftElementExp::V1(body)) = read_entry(records, entry) else {
                return Err(format!("{} failed to read", entry.slashed()));
            };
            let rows = body
                .records
                .into_iter()
                .enumerate()
                .map(|(i, r)| (i + 1, r.exp, r.price))
                .collect();
            ("Craft Element Exp", CraftTableData::ElementExp(rows))
        }
        "cuex" => {
            let Some(CraftUpGradeExp::V1(body)) = read_entry(records, entry) else {
                return Err(format!("{} failed to read", entry.slashed()));
            };
            let rows = body
                .records
                .into_iter()
                .enumerate()
                .map(|(i, r)| (i + 1, r.exp_max))
                .collect();
            ("Craft Upgrade Exp", CraftTableData::UpgradeExp(rows))
        }
        "ckc" => load_craft_skill_cost(records, entry)?,
        "cks" => {
            let Some(CraftSkillSpd::V3(body)) = read_entry(records, entry) else {
                return Err(format!("{} failed to read", entry.slashed()));
            };
            let rows = body
                .records
                .into_iter()
                .enumerate()
                .map(|(i, r)| (i, r.spd_rate1, r.spd_rate2))
                .collect();
            ("Craft Skill Speed", CraftTableData::SkillSpd(rows))
        }
        "cqr" => load_craft_quality(records, entry, item_names, item_icons)?,
        _ => return Err(format!("{ext}: unsupported craft extension")),
    };
    Ok(ShopCraftDetail::Craft {
        ext: ext.to_owned(),
        stem: stem.to_owned(),
        title,
        table,
    })
}

fn load_craft_cap_pass(
    records: &Records,
    entry: &crate::tree::Entry,
) -> Result<(&'static str, CraftTableData), String> {
    let Some(CraftCapPass::V2(body)) = read_entry(records, entry) else {
        return Err(format!("{} failed to read", entry.slashed()));
    };
    let rows = body
        .records
        .into_iter()
        .map(|r| CraftCapPassRow {
            recipe_id: r.recipe_id,
            start_lv: r.start_lv,
            lv_cap: r.lv_cap,
            ver: r.ver,
            round: r.round,
            kind: r.type_,
        })
        .collect();
    Ok(("Craft Cap Pass", CraftTableData::CapPass(rows)))
}

fn load_craft_skill_cost(
    records: &Records,
    entry: &crate::tree::Entry,
) -> Result<(&'static str, CraftTableData), String> {
    let Some(CraftSkillCost::V2(body)) = read_entry(records, entry) else {
        return Err(format!("{} failed to read", entry.slashed()));
    };
    let rows = body
        .records
        .into_iter()
        .enumerate()
        .map(|(i, r)| {
            (
                i,
                r.total,
                [
                    r.cost_rate1.0,
                    r.cost_rate2.0,
                    r.cost_rate3.0,
                    r.cost_rate4.0,
                ],
            )
        })
        .collect();
    Ok(("Craft Skill Cost", CraftTableData::SkillCost(rows)))
}

fn load_craft_quality(
    records: &Records,
    entry: &crate::tree::Entry,
    item_names: &BTreeMap<u32, String>,
    item_icons: Option<&BTreeMap<u32, u16>>,
) -> Result<(&'static str, CraftTableData), String> {
    let Some(CraftQuality::V1(body)) = read_entry(records, entry) else {
        return Err(format!("{} failed to read", entry.slashed()));
    };
    let rows = body
        .records
        .into_iter()
        .map(|r| CraftQualityRow {
            item_no: r.item_no,
            item_name: item_names
                .get(&r.item_no)
                .filter(|s| !s.is_empty())
                .cloned()
                .unwrap_or_else(|| format!("Item {}", r.item_no)),
            icon_no: item_icons.and_then(|m| m.get(&r.item_no).copied()),
            lv: r.lv,
            bonus: r.bonus,
            rank_limit: r.rank_limit,
        })
        .collect();
    Ok(("Craft Quality", CraftTableData::Quality(rows)))
}

/// One resolved page of a tutorial guide, with optional decoded illustration.
#[derive(Debug, Clone)]
pub struct TutorialPageDetail {
    /// One-based page number.
    pub page_number: usize,
    /// Resolved page body text.
    pub text: String,
    /// Texture image id referenced by the page.
    pub image_id: u32,
    /// Decoded tutorial illustration, if resolved.
    pub image: Option<Arc<Rgba>>,
}

/// Loaded payload for `Kind::Achievement`.
#[derive(Debug, Clone)]
pub enum AwardDetail {
    /// Achievement record with resolved name, description, category, trophy, and target.
    Achievement {
        /// Achievement id.
        id: u32,
        /// Achievement name.
        name: String,
        /// Achievement description from `achievement_info.gmd`.
        description: String,
        /// Numeric category id.
        category_id: u8,
        /// Resolved category name.
        category_name: String,
        /// Trophy tier value.
        trophy: u8,
        /// Target completion count.
        target_num: u32,
    },
    /// Emote entry.
    Emote {
        /// Emote index.
        index: usize,
        /// Emote display name.
        name: String,
        /// Menu command strings from `emotion_text.tmc`.
        tmc_strings: Vec<String>,
    },
    /// Paginated tutorial guide with title, category, and pages.
    Tutorial {
        /// Tutorial `.tdm` stem name.
        stem: String,
        /// Resolved tutorial title.
        title: String,
        /// Resolved category from `tutorial_guide_category.gmd`.
        category: String,
        /// Tutorial pages.
        pages: Vec<TutorialPageDetail>,
    },
}

fn load_tutorial_image(records: &Records, tree: &Tree, image_id: u32) -> Option<Arc<Rgba>> {
    if image_id == 0 {
        return None;
    }
    let direct = format!(
        "ui/02_tutorial/image/tu{image_id:06}_ID/ui/02_tutorial/image/tu{image_id:06}_ID.tex"
    );
    if let Some(raw) = records.file(&direct)
        && let Ok(rgba) = picture::texture_rgba(&raw)
    {
        return Some(Arc::new(rgba));
    }
    let suffix = format!("/tu{image_id:06}_id");
    if let Some(idx) = find_by_suffix(tree, &suffix, Some("rTexture"))
        && let Ok(raw) = records.read_held(&tree.entries[idx].held)
        && let Ok(rgba) = picture::texture_rgba(&raw)
    {
        return Some(Arc::new(rgba));
    }
    let id_text = image_id.to_string();
    for entry in &tree.entries {
        if entry.class != "rTexture" {
            continue;
        }
        let lower = entry.slashed().to_ascii_lowercase();
        if (lower.contains("tutorial") || lower.contains("/tu"))
            && entry.name().contains(&id_text)
            && let Ok(raw) = records.read_held(&entry.held)
            && let Ok(rgba) = picture::texture_rgba(&raw)
        {
            return Some(Arc::new(rgba));
        }
    }
    None
}

fn collect_tmc_strings(xfs: &XfsFile) -> Vec<String> {
    let XfsFile::V15(graph) = xfs else {
        return Vec::new();
    };
    let mut out = Vec::new();
    walk_xfs_strings(&graph.root, &mut out);
    out
}

fn walk_xfs_strings(class: &Class, out: &mut Vec<String>) {
    let Class::Instance { properties, .. } = class else {
        return;
    };
    for prop in properties {
        match prop {
            Values::Strings(strs) => {
                for s in strs {
                    let text = String::from_utf8_lossy(s.as_bytes()).into_owned();
                    if !text.trim().is_empty() {
                        out.push(text);
                    }
                }
            }
            Values::Classes(children) => {
                for child in children {
                    walk_xfs_strings(child, out);
                }
            }
            _ => {}
        }
    }
}

/// Loads [`AwardDetail`] for a chosen `Kind::Achievement` object.
///
/// # Errors
///
/// Returns an error if the award, emote, or tutorial entry cannot be found or read.
pub fn load_award(records: &Records, tree: &Tree, object: &Object) -> Result<AwardDetail, String> {
    if let Some(id_str) = object.id.strip_prefix("acv:") {
        return load_achievement_detail(records, tree, id_str);
    }
    if let Some(id_str) = object.id.strip_prefix("emote:") {
        return load_emote_detail(records, tree, object, id_str);
    }
    if let Some(stem) = object.id.strip_prefix("tut:") {
        return load_tutorial_detail(records, tree, stem);
    }
    Err(format!("{}: unknown award/tutorial id", object.id))
}

fn load_achievement_detail(
    records: &Records,
    tree: &Tree,
    id_str: &str,
) -> Result<AwardDetail, String> {
    let target_id: u32 = id_str
        .parse()
        .map_err(|_| format!("{id_str}: invalid achievement id"))?;
    let mut found = None;
    for (_, entry) in entries_by_ext(tree, "acv") {
        if let Some(Achievement::V2(body)) = read_entry(records, entry)
            && let Some(row) = body.records.into_iter().find(|r| r.id == target_id)
        {
            found = Some(row);
            break;
        }
    }
    let row = found.ok_or_else(|| format!("achievement {target_id} not found"))?;
    let names = records
        .file(ACHIEVEMENT_NAMES)
        .and_then(|b| read_gmd(&b))
        .or_else(|| {
            find_by_suffix(tree, "/achievement_name.gmd", Some(GuiMessage::CLASS))
                .and_then(|idx| read_gmd_messages(records, &tree.entries[idx]))
        })
        .unwrap_or_default();
    let infos = records
        .file(ACHIEVEMENT_INFO)
        .and_then(|b| read_gmd(&b))
        .or_else(|| {
            find_by_suffix(tree, "/achievement_info.gmd", Some(GuiMessage::CLASS))
                .and_then(|idx| read_gmd_messages(records, &tree.entries[idx]))
        })
        .unwrap_or_default();
    let categories = find_by_suffix(tree, "/achievement_category.gmd", Some(GuiMessage::CLASS))
        .and_then(|idx| read_gmd_messages(records, &tree.entries[idx]))
        .unwrap_or_default();
    let idx = usize::try_from(row.message_index).ok();
    let name = idx
        .and_then(|i| names.get(i))
        .filter(|s| !s.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| format!("Achievement {target_id}"));
    let description = idx.and_then(|i| infos.get(i)).cloned().unwrap_or_default();
    let category_name = categories
        .get(usize::from(row.category))
        .filter(|s| !s.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| format!("Category {}", row.category));
    Ok(AwardDetail::Achievement {
        id: row.id,
        name,
        description,
        category_id: row.category,
        category_name,
        trophy: row.trophy,
        target_num: row.target_num,
    })
}

fn load_emote_detail(
    records: &Records,
    tree: &Tree,
    object: &Object,
    id_str: &str,
) -> Result<AwardDetail, String> {
    let idx: usize = id_str
        .parse()
        .map_err(|_| format!("{id_str}: invalid emote index"))?;
    let name = find_by_suffix(tree, "/emote_text.gmd", Some(GuiMessage::CLASS))
        .and_then(|i| read_gmd_messages(records, &tree.entries[i]))
        .and_then(|msgs| msgs.get(idx).cloned())
        .unwrap_or_else(|| object.name.clone());
    let tmc_strings = find_by_suffix(tree, "/emotion_text.tmc", None)
        .or_else(|| entries_by_ext(tree, "tmc").first().map(|(i, _)| *i))
        .and_then(|i| read_entry::<TblMenuComm>(records, &tree.entries[i]))
        .map_or_default(|tmc| collect_tmc_strings(&tmc.0));
    Ok(AwardDetail::Emote {
        index: idx,
        name,
        tmc_strings,
    })
}

fn load_tutorial_detail(records: &Records, tree: &Tree, stem: &str) -> Result<AwardDetail, String> {
    let (_, entry) = entries_by_ext(tree, "tdm")
        .into_iter()
        .find(|(_, e)| e.path.rsplit('\\').next().unwrap_or(&e.path) == stem)
        .ok_or_else(|| format!("{stem}.tdm not found"))?;
    let TutorialDialogMessage::V2(body) =
        read_entry(records, entry).ok_or_else(|| format!("{} failed to read", entry.slashed()))?
    else {
        return Err(format!(
            "{}: unsupported TutorialDialogMessage",
            entry.slashed()
        ));
    };
    let (title_msgs, title_keys) = records
        .file(TUTORIAL_GUIDE)
        .and_then(|b| read_gmd_keyed(&b))
        .or_else(|| {
            find_by_suffix(tree, "/tutorial_guide.gmd", Some(GuiMessage::CLASS))
                .and_then(|idx| records.read_held(&tree.entries[idx].held).ok())
                .and_then(|b| read_gmd_keyed(&b))
        })
        .unwrap_or_default();
    let key = format!("TUTORIAL_{}", body.title_gmd_idx);
    let title = title_keys
        .get(&key)
        .or_else(|| {
            usize::try_from(body.title_gmd_idx)
                .ok()
                .and_then(|i| title_msgs.get(i))
        })
        .filter(|s| !s.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| stem.to_owned());
    let categories = records
        .file(TUTORIAL_GUIDE_CATEGORY)
        .and_then(|b| read_gmd(&b))
        .or_else(|| {
            find_by_suffix(
                tree,
                "/tutorial_guide_category.gmd",
                Some(GuiMessage::CLASS),
            )
            .and_then(|idx| read_gmd_messages(records, &tree.entries[idx]))
        })
        .unwrap_or_default();
    let category = usize::try_from(body.category_gmd_idx)
        .ok()
        .and_then(|i| categories.get(i))
        .filter(|s| !s.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| format!("Category {}", body.category_gmd_idx));
    let step_msgs = stem
        .strip_prefix("tutorial_guide_")
        .and_then(|num| {
            find_by_suffix(
                tree,
                &format!("/tutorial_guide_step{num}.gmd"),
                Some(GuiMessage::CLASS),
            )
        })
        .and_then(|idx| read_gmd_messages(records, &tree.entries[idx]))
        .unwrap_or_default();
    let pages = body
        .page_info
        .0
        .into_iter()
        .enumerate()
        .map(|(i, page)| TutorialPageDetail {
            page_number: i + 1,
            text: usize::try_from(page.text_gmd_idx)
                .ok()
                .and_then(|idx| step_msgs.get(idx))
                .cloned()
                .unwrap_or_default(),
            image_id: page.image_id,
            image: load_tutorial_image(records, tree, page.image_id),
        })
        .collect();
    Ok(AwardDetail::Tutorial {
        stem: stem.to_owned(),
        title,
        category,
        pages,
    })
}
