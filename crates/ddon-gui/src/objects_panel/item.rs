//! Structured Item and Equipment details panel (`Kind::Item` and `Kind::Equipment`) for
//! `Pane::ObjectDetails`: 64x64 decoded icon, description, stats, shop/craft cross-links.

use crate::content::Records;
use crate::objects::{
    Kind, Object, entries_by_ext, find_by_suffix, read_entry, read_gmd, read_gmd_messages, read_res,
};
use crate::objects_view::IconCache;
use crate::state::{State, Viewing};
use crate::tree::Tree;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::enrich::{ITEM_INFO, ITEM_LIST, ITEM_NAMES};
use ddon_client::gui_message::GuiMessage;
use ddon_client::item_list::{ItemList, ItemParam};
use ddon_client::parts_display::Slot;
use ddon_client::tbl2::{CraftQuality, ShopGoods, WeaponResTable};
use eframe::egui::{self, ScrollArea, Ui};

const WRT_PATH: &str = "wep_res_table/etc/wepResTable.wrt";

/// Shop entry where an item is sold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemShopSource {
    /// Target `Kind::ShopCraft` object id (`shop:<stem>`).
    pub shop_id: String,
    /// Display label (`Shop <stem>`).
    pub shop_label: String,
    /// Sale price.
    pub price: u64,
    /// Currency label (`Gold`, `Rim`, etc.).
    pub currency: String,
    /// Initial stock count.
    pub stock_num: u8,
    /// Maximum stock count.
    pub max_stock_num: u8,
}

/// Craft quality entry referencing an item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemCraftQuality {
    /// Target `Kind::ShopCraft` object id (`craft:cqr:<stem>`).
    pub craft_id: String,
    /// Quality level.
    pub lv: u8,
    /// Quality bonus value.
    pub bonus: u32,
    /// Rank limit.
    pub rank_limit: u16,
}

/// Weapon parameters loaded for an item or equipment piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemWeaponStats {
    /// Weapon category name from `weapon_ctgr.gmd`.
    pub category_label: String,
    /// Numeric weapon category.
    pub wep_category: u8,
    /// Physical attack.
    pub attack: u32,
    /// Magic attack.
    pub magic_attack: u32,
    /// Physical defense.
    pub defense: u32,
    /// Magic defense.
    pub magic_defense: u32,
    /// Power revision.
    pub power_rev: u32,
    /// Critical/chance value.
    pub chance: u32,
    /// Shield stagger power.
    pub shield_stagger: u32,
    /// Durability.
    pub durability: u32,
    /// Weight.
    pub weight: u16,
    /// Max HP revision.
    pub max_hp_rev: u16,
    /// Max stamina revision.
    pub max_st_rev: u16,
    /// Element slot count.
    pub ele_slot: u8,
    /// Physical attack type.
    pub physical_type: u8,
    /// Element attack type.
    pub element_type: u8,
    /// Model tag id in `wepResTable.wrt`.
    pub model_tag_id: u32,
    /// Model parts bitmask/selector.
    pub model_parts: u8,
    /// Color index.
    pub color_no: u8,
    /// Sex restriction.
    pub sex: u8,
    /// Archive tags `(arc_tag, sex)` matched in `wepResTable.wrt`.
    pub arc_tags: Vec<(String, u32)>,
    /// Number of `rEquipParamS8` sub-parameters.
    pub equip_params_count: usize,
}

/// Armor/protector parameters loaded for an item or equipment piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemArmorStats {
    /// Equipment slot label (`Helm`, `Body Armor`, etc.).
    pub slot_label: String,
    /// Physical defense.
    pub defense: u32,
    /// Magic defense.
    pub magic_defense: u32,
    /// Physical attack.
    pub attack: u32,
    /// Magic attack.
    pub magic_attack: u32,
    /// Power revision.
    pub power_rev: u32,
    /// Chance value.
    pub chance: u32,
    /// Durability.
    pub durability: u32,
    /// Weight.
    pub weight: u16,
    /// Max HP revision.
    pub max_hp_rev: u16,
    /// Max stamina revision.
    pub max_st_rev: u16,
    /// Element slot count.
    pub ele_slot: u8,
    /// Model tag id in `wepResTable.wrt`.
    pub model_tag_id: u32,
    /// Model parts selector.
    pub model_parts: u8,
    /// Color index.
    pub color_no: u8,
    /// Sex restriction.
    pub sex: u8,
    /// Archive tags `(arc_tag, sex)` matched in `wepResTable.wrt`.
    pub arc_tags: Vec<(String, u32)>,
    /// Number of `rEquipParamS8` sub-parameters.
    pub equip_params_count: usize,
}

/// Loaded structured payload for `Kind::Item` and `Kind::Equipment`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemDetail {
    /// Whether this was opened from `Items` or `Equipment`.
    pub kind: Kind,
    /// Item identifier (`mItemId`).
    pub item_id: u32,
    /// Resolved item display name.
    pub name: String,
    /// Item description from `item_info.gmd`.
    pub description: String,
    /// Item icon number (`mIconNo`).
    pub icon_no: u16,
    /// Item category (`mCategory`).
    pub category: u8,
    /// Equipment category (`mEquipCategory`).
    pub equip_category: u8,
    /// Base price (`mPrice`).
    pub price: u32,
    /// Required level (`mIsUseLv`).
    pub use_level: u16,
    /// Item rank (`mRank`).
    pub rank: u8,
    /// Item grade (`mGrade`).
    pub grade: u8,
    /// Maximum stack size (`mStackMax`).
    pub stack_max: u8,
    /// Usable job bitmask (`mIsUseJob`).
    pub use_job: u32,
    /// Item flags (`mFlag`).
    pub flag: u16,
    /// Attack status (`mAttackStatus`).
    pub attack_status: u32,
    /// Usable item effect parameters `(kind_type, param1, param2, param3)`.
    pub params: Vec<(i16, u16, u16, u16)>,
    /// Enemy family bonuses `(kind_type, param)`.
    pub vs_enemy: Vec<(u8, u16)>,
    /// Weapon stats when present.
    pub weapon: Option<ItemWeaponStats>,
    /// Armor stats when present.
    pub armor: Option<ItemArmorStats>,
    /// Whether the item has a weapon or protector record.
    pub has_equipment: bool,
    /// Shops selling this item.
    pub shops: Vec<ItemShopSource>,
    /// Craft quality entries referencing this item.
    pub craft_qualities: Vec<ItemCraftQuality>,
}

/// Loads [`ItemDetail`] for a chosen `Kind::Item` or `Kind::Equipment` object.
///
/// # Errors
///
/// Returns an error if the id is not numeric or `rItemList` cannot be read or does not contain it.
pub fn load_item_detail(
    records: &Records,
    tree: &Tree,
    object: &Object,
) -> Result<ItemDetail, String> {
    let item_id: u32 = object
        .id
        .parse()
        .map_err(|_| format!("{}: not a numeric item id", object.id))?;
    let bytes = records
        .file(ITEM_LIST)
        .or_else(|| {
            find_by_suffix(tree, "/itemlist", Some(ItemList::CLASS))
                .and_then(|idx| records.read_held(&tree.entries[idx].held).ok())
        })
        .ok_or_else(|| format!("{ITEM_LIST} is absent"))?;
    let list = ItemList::read(&bytes, Layout::Pc).map_err(|e| e.to_string())?;
    let item = list
        .item(item_id)
        .ok_or_else(|| format!("item {item_id} is not in rItemList"))?;

    let name = resolve_item_name(records, tree, object, item);
    let description = resolve_item_description(records, tree, item);
    let wrt = load_wrt(records, tree);
    let wep_ctgr = load_weapon_categories(records, tree);
    let weapon = item
        .weapon
        .as_ref()
        .map(|w| build_weapon_stats(w, &wep_ctgr, wrt.as_ref()));
    let armor = item
        .protector
        .as_ref()
        .map(|p| build_armor_stats(item.equip_category(), p, wrt.as_ref()));
    let has_equipment = weapon.is_some() || armor.is_some();
    let shops = find_shop_sources(records, tree, item_id);
    let craft_qualities = find_craft_qualities(records, tree, item_id);

    Ok(ItemDetail {
        kind: object.kind,
        item_id,
        name,
        description,
        icon_no: item.icon_no,
        category: item.category,
        equip_category: item.equip_category(),
        price: item.price,
        use_level: item.is_use_lv,
        rank: item.rank,
        grade: item.grade,
        stack_max: item.stack_max,
        use_job: item.is_use_job,
        flag: item.flag,
        attack_status: item.attack_status,
        params: item
            .params
            .0
            .iter()
            .map(|p| (p.kind_type, p.param1, p.param2, p.param3))
            .collect(),
        vs_enemy: item
            .vs_enemy
            .0
            .iter()
            .map(|v| (v.kind_type, v.param))
            .collect(),
        weapon,
        armor,
        has_equipment,
        shops,
        craft_qualities,
    })
}

fn build_weapon_stats(
    w: &ddon_client::item_list::WeaponParam,
    wep_ctgr: &[String],
    wrt: Option<&WeaponResTable>,
) -> ItemWeaponStats {
    ItemWeaponStats {
        category_label: wep_ctgr
            .get(usize::from(w.wep_category))
            .filter(|s| !s.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| format!("Category {}", w.wep_category)),
        wep_category: w.wep_category,
        attack: w.attack,
        magic_attack: w.magic_attack,
        defense: w.defense,
        magic_defense: w.magic_defense,
        power_rev: w.power_rev,
        chance: w.chance,
        shield_stagger: w.shield_stagger,
        durability: w.durability,
        weight: w.weight,
        max_hp_rev: w.max_hp_rev,
        max_st_rev: w.max_st_rev,
        ele_slot: w.ele_slot,
        physical_type: w.physical_type,
        element_type: w.element_type,
        model_tag_id: w.model_tag_id,
        model_parts: w.model_parts,
        color_no: w.color_no,
        sex: w.sex,
        arc_tags: arc_tags_for(wrt, w.model_tag_id),
        equip_params_count: w.equip_params.len(),
    }
}

fn build_armor_stats(
    equip_category: u8,
    p: &ddon_client::item_list::ProtectorParam,
    wrt: Option<&WeaponResTable>,
) -> ItemArmorStats {
    ItemArmorStats {
        slot_label: slot_label(equip_category),
        defense: p.defense,
        magic_defense: p.magic_defense,
        attack: p.attack,
        magic_attack: p.magic_attack,
        power_rev: p.power_rev,
        chance: p.chance,
        durability: p.durability,
        weight: p.weight,
        max_hp_rev: p.max_hp_rev,
        max_st_rev: p.max_st_rev,
        ele_slot: p.ele_slot,
        model_tag_id: p.model_tag_id,
        model_parts: p.model_parts,
        color_no: p.color_no,
        sex: p.sex,
        arc_tags: arc_tags_for(wrt, p.model_tag_id),
        equip_params_count: p.equip_params.len(),
    }
}

fn resolve_item_name(records: &Records, tree: &Tree, object: &Object, item: &ItemParam) -> String {
    if !object.name.trim().is_empty() {
        return object.name.clone();
    }
    let msgs = records
        .file(ITEM_NAMES)
        .and_then(|b| read_gmd(&b))
        .or_else(|| {
            find_by_suffix(tree, "/item_name.gmd", Some(GuiMessage::CLASS))
                .and_then(|idx| read_gmd_messages(records, &tree.entries[idx]))
        })
        .unwrap_or_default();
    usize::try_from(item.name_id)
        .ok()
        .and_then(|i| msgs.get(i))
        .filter(|s| !s.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| format!("Item {}", item.item_id))
}

fn resolve_item_description(records: &Records, tree: &Tree, item: &ItemParam) -> String {
    let msgs = records
        .file(ITEM_INFO)
        .and_then(|b| read_gmd(&b))
        .or_else(|| {
            find_by_suffix(tree, "/item_info.gmd", Some(GuiMessage::CLASS))
                .and_then(|idx| read_gmd_messages(records, &tree.entries[idx]))
        })
        .unwrap_or_default();
    usize::try_from(item.name_id)
        .ok()
        .and_then(|i| msgs.get(i))
        .map_or_else(String::new, |s| s.replace("\r\n", "\n").trim().to_owned())
}

fn load_wrt(records: &Records, tree: &Tree) -> Option<WeaponResTable> {
    read_res::<WeaponResTable>(records, WRT_PATH).or_else(|| {
        entries_by_ext(tree, "wrt")
            .first()
            .and_then(|(_, e)| read_entry(records, e))
    })
}

fn load_weapon_categories(records: &Records, tree: &Tree) -> Vec<String> {
    find_by_suffix(tree, "/weapon_ctgr.gmd", Some(GuiMessage::CLASS))
        .and_then(|idx| tree.entries.get(idx))
        .and_then(|e| read_gmd_messages(records, e))
        .unwrap_or_default()
}

fn arc_tags_for(wrt: Option<&WeaponResTable>, model_tag_id: u32) -> Vec<(String, u32)> {
    let Some(WeaponResTable::V9(body)) = wrt else {
        return Vec::new();
    };
    body.records
        .iter()
        .filter(|r| r.m_tag == model_tag_id)
        .map(|r| {
            (
                String::from_utf8_lossy(r.arc_tag.as_bytes()).into_owned(),
                r.sex,
            )
        })
        .collect()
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

fn currency_label(gold_type: u8) -> String {
    match gold_type {
        0 => "Gold".to_owned(),
        1 => "Rim".to_owned(),
        other => format!("Currency {other}"),
    }
}

fn find_shop_sources(records: &Records, tree: &Tree, item_id: u32) -> Vec<ItemShopSource> {
    let mut sources = Vec::new();
    for (_, entry) in entries_by_ext(tree, "spg_tbl") {
        let Some(ShopGoods::V259(body)) = read_entry(records, entry) else {
            continue;
        };
        let stem = entry.path.rsplit('\\').next().unwrap_or(&entry.path);
        for row in body.records.iter().filter(|r| r.id == item_id) {
            sources.push(ItemShopSource {
                shop_id: format!("shop:{stem}"),
                shop_label: format!("Shop {stem}"),
                price: row.price,
                currency: currency_label(row.gold_type),
                stock_num: row.stock_num,
                max_stock_num: row.max_stock_num,
            });
        }
    }
    sources
}

fn find_craft_qualities(records: &Records, tree: &Tree, item_id: u32) -> Vec<ItemCraftQuality> {
    let mut rows = Vec::new();
    for (_, entry) in entries_by_ext(tree, "cqr") {
        let Some(CraftQuality::V1(body)) = read_entry(records, entry) else {
            continue;
        };
        let stem = entry.path.rsplit('\\').next().unwrap_or(&entry.path);
        for row in body.records.iter().filter(|r| r.item_no == item_id) {
            rows.push(ItemCraftQuality {
                craft_id: format!("craft:cqr:{stem}"),
                lv: row.lv,
                bonus: row.bonus,
                rank_limit: row.rank_limit,
            });
        }
    }
    rows
}

/// Draws the rich Item / Equipment panel inside `Pane::ObjectDetails`.
pub(crate) fn show(
    state: &mut State,
    detail: &ItemDetail,
    icon_cache: &mut IconCache,
    ui: &mut Ui,
) {
    state.request_item_icon(detail.icon_no);
    let mut jump: Option<(Kind, String)> = None;
    let mut show_3d = false;

    ui.horizontal(|ui| {
        if let Some(Some(rgba)) = state.game.item_icons.get(&detail.icon_no) {
            let handle = icon_cache.texture(ui, detail.icon_no, rgba);
            ui.image((handle.id(), egui::vec2(64.0, 64.0)));
        }
        ui.vertical(|ui| {
            ui.heading(&detail.name);
            let kind_tag = if detail.kind == Kind::Equipment {
                "Equipment"
            } else {
                "Item"
            };
            ui.weak(format!(
                "{kind_tag} #{} | Lv {} | Price {} | Rank {} | Grade {} | Stack {}",
                detail.item_id,
                detail.use_level,
                detail.price,
                detail.rank,
                detail.grade,
                detail.stack_max
            ));
            ui.horizontal_wrapped(|ui| {
                if detail.kind == Kind::Item
                    && detail.has_equipment
                    && ui.button("Open in Equipment").clicked()
                {
                    jump = Some((Kind::Equipment, detail.item_id.to_string()));
                }
                if detail.kind == Kind::Equipment && ui.button("Open in Items").clicked() {
                    jump = Some((Kind::Item, detail.item_id.to_string()));
                }
                if state.game.stage.is_some()
                    && state.game.viewing == Viewing::File
                    && ui.button("Show in 3D").clicked()
                {
                    show_3d = true;
                }
            });
        });
    });
    ui.separator();

    ScrollArea::vertical()
        .id_salt(("item_detail_scroll", detail.kind, detail.item_id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if !detail.description.is_empty() {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.strong("Description");
                    ui.label(&detail.description);
                });
                ui.separator();
            }
            if let Some(weapon) = &detail.weapon {
                show_weapon_section(weapon, ui);
                ui.separator();
            }
            if let Some(armor) = &detail.armor {
                show_armor_section(armor, ui);
                ui.separator();
            }
            show_general_params(detail, ui);
            if !detail.craft_qualities.is_empty() {
                ui.separator();
                if let Some(id) = show_craft_section(&detail.craft_qualities, ui) {
                    jump = Some((Kind::ShopCraft, id));
                }
            }
            if !detail.shops.is_empty() {
                ui.separator();
                if let Some(id) = show_shops_section(&detail.shops, ui) {
                    jump = Some((Kind::ShopCraft, id));
                }
            }
        });

    if show_3d {
        state.view_stage();
    } else if let Some((kind, id)) = jump {
        state.jump_to(kind, &id);
    }
}

fn show_weapon_section(weapon: &ItemWeaponStats, ui: &mut Ui) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.strong(format!(
            "Weapon ({}, cat {})",
            weapon.category_label, weapon.wep_category
        ));
        egui::Grid::new("item_weapon_stats")
            .striped(true)
            .show(ui, |ui| {
                stat_row(
                    ui,
                    "Attack / Magic",
                    format!("{} / {}", weapon.attack, weapon.magic_attack),
                );
                stat_row(
                    ui,
                    "Defense / Magic",
                    format!("{} / {}", weapon.defense, weapon.magic_defense),
                );
                stat_row(ui, "Shield Stagger", weapon.shield_stagger.to_string());
                stat_row(
                    ui,
                    "Power Rev / Chance",
                    format!("{} / {}", weapon.power_rev, weapon.chance),
                );
                stat_row(
                    ui,
                    "Durability / Weight",
                    format!("{} / {}", weapon.durability, weapon.weight),
                );
                stat_row(
                    ui,
                    "HP / ST Rev",
                    format!("{} / {}", weapon.max_hp_rev, weapon.max_st_rev),
                );
                stat_row(
                    ui,
                    "Element / Physical / Slots",
                    format!(
                        "{} / {} / {}",
                        weapon.element_type, weapon.physical_type, weapon.ele_slot
                    ),
                );
                stat_row(
                    ui,
                    "Model Tag / Parts / Color / Sex",
                    format!(
                        "{} / {} / {} / {}",
                        weapon.model_tag_id, weapon.model_parts, weapon.color_no, weapon.sex
                    ),
                );
            });
        show_arc_tags(&weapon.arc_tags, weapon.equip_params_count, ui);
    });
}

fn show_armor_section(armor: &ItemArmorStats, ui: &mut Ui) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.strong(format!("Armor ({})", armor.slot_label));
        egui::Grid::new("item_armor_stats")
            .striped(true)
            .show(ui, |ui| {
                stat_row(
                    ui,
                    "Defense / Magic",
                    format!("{} / {}", armor.defense, armor.magic_defense),
                );
                stat_row(
                    ui,
                    "Attack / Magic",
                    format!("{} / {}", armor.attack, armor.magic_attack),
                );
                stat_row(
                    ui,
                    "Power Rev / Chance",
                    format!("{} / {}", armor.power_rev, armor.chance),
                );
                stat_row(
                    ui,
                    "Durability / Weight",
                    format!("{} / {}", armor.durability, armor.weight),
                );
                stat_row(
                    ui,
                    "HP / ST Rev",
                    format!("{} / {}", armor.max_hp_rev, armor.max_st_rev),
                );
                stat_row(ui, "Element Slots", armor.ele_slot.to_string());
                stat_row(
                    ui,
                    "Model Tag / Parts / Color / Sex",
                    format!(
                        "{} / {} / {} / {}",
                        armor.model_tag_id, armor.model_parts, armor.color_no, armor.sex
                    ),
                );
            });
        show_arc_tags(&armor.arc_tags, armor.equip_params_count, ui);
    });
}

fn show_arc_tags(arc_tags: &[(String, u32)], equip_params_count: usize, ui: &mut Ui) {
    if !arc_tags.is_empty() {
        let formatted: Vec<String> = arc_tags
            .iter()
            .map(|(tag, sex)| format!("{tag} (sex {sex})"))
            .collect();
        ui.weak(format!("Model archives: {}", formatted.join(", ")));
    }
    if equip_params_count > 0 {
        ui.weak(format!("Equip bonus entries: {equip_params_count}"));
    }
}

fn show_general_params(detail: &ItemDetail, ui: &mut Ui) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.strong("Parameters");
        egui::Grid::new("item_general_params")
            .striped(true)
            .show(ui, |ui| {
                stat_row(
                    ui,
                    "Category / Equip Cat",
                    format!("{} / {}", detail.category, detail.equip_category),
                );
                stat_row(ui, "Icon No", detail.icon_no.to_string());
                stat_row(ui, "Use Job Mask", format!("{:#x}", detail.use_job));
                stat_row(
                    ui,
                    "Flag / Attack Status",
                    format!("{:#x} / {:#x}", detail.flag, detail.attack_status),
                );
            });
        if !detail.params.is_empty() {
            ui.separator();
            ui.strong(format!("Item Effects ({})", detail.params.len()));
            for (kind, p1, p2, p3) in &detail.params {
                ui.label(format!("kind {kind}: ({p1}, {p2}, {p3})"));
            }
        }
        if !detail.vs_enemy.is_empty() {
            ui.separator();
            ui.strong(format!("Vs Enemy Bonuses ({})", detail.vs_enemy.len()));
            for (kind, param) in &detail.vs_enemy {
                ui.label(format!("enemy kind {kind}: +{param}"));
            }
        }
    });
}

fn show_craft_section(qualities: &[ItemCraftQuality], ui: &mut Ui) -> Option<String> {
    let mut jump_id = None;
    ui.strong(format!("Craft Quality ({})", qualities.len()));
    for q in qualities {
        ui.horizontal(|ui| {
            if ui.button("Craft Quality").clicked() {
                jump_id = Some(q.craft_id.clone());
            }
            ui.label(format!(
                "Lv {} | Bonus {} | Rank Limit {}",
                q.lv, q.bonus, q.rank_limit
            ));
        });
    }
    jump_id
}

fn show_shops_section(shops: &[ItemShopSource], ui: &mut Ui) -> Option<String> {
    let mut jump_id = None;
    ui.strong(format!("Sold In Shops ({})", shops.len()));
    for s in shops {
        ui.horizontal(|ui| {
            if ui.button(&s.shop_label).clicked() {
                jump_id = Some(s.shop_id.clone());
            }
            ui.label(format!(
                "{} {} | Stock {}/{}",
                s.price, s.currency, s.stock_num, s.max_stock_num
            ));
        });
    }
    jump_id
}

fn stat_row(ui: &mut Ui, label: &str, value: String) {
    ui.weak(label);
    ui.label(value);
    ui.end_row();
}
