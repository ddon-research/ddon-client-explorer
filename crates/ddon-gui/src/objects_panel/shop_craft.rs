//! In-game style Shop catalog (search, category filter pills, decoded icons, stock, price) and
//! full Craft parameter/quality table viewer for `Kind::ShopCraft`.

use super::RichPanelState;
use super::data_more::{
    CraftCapPassRow, CraftQualityRow, CraftTableData, ShopCraftDetail, ShopGoodsEntry,
    shop_category_label,
};
use crate::objects::Kind;
use crate::objects_view::IconCache;
use crate::state::State;
use eframe::egui::{self, ScrollArea, TextEdit, Ui};
use std::collections::BTreeSet;

/// Draws the rich Shop & Craft panel inside `Pane::ObjectDetails`.
pub(crate) fn show(
    state: &mut State,
    detail: &ShopCraftDetail,
    panel: &mut RichPanelState,
    icon_cache: &mut IconCache,
    ui: &mut Ui,
) {
    match detail {
        ShopCraftDetail::Shop { stem, rows } => {
            show_shop(state, stem, rows, panel, icon_cache, ui);
        }
        ShopCraftDetail::ShopMessages { stem, rows } => {
            ui.heading(format!("{stem}.gmd"));
            ui.weak(format!("{} messages", rows.len()));
            ui.separator();
            ScrollArea::vertical()
                .id_salt(("shop_gmd_rows", stem))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for row in rows {
                        if row.text.trim().is_empty() {
                            continue;
                        }
                        ui.horizontal(|ui| {
                            ui.strong(format!("#{}", row.index));
                            if !row.key.is_empty() {
                                ui.monospace(&row.key);
                            }
                            ui.label(&row.text);
                        });
                    }
                });
        }
        ShopCraftDetail::Craft {
            ext,
            stem,
            title,
            table,
        } => {
            show_craft(state, ext, stem, title, table, panel, icon_cache, ui);
        }
    }
}

fn show_shop(
    state: &mut State,
    stem: &str,
    rows: &[ShopGoodsEntry],
    panel: &mut RichPanelState,
    icon_cache: &mut IconCache,
    ui: &mut Ui,
) {
    ui.heading(format!("Shop {stem}"));
    ui.horizontal(|ui| {
        ui.label("Search goods:");
        ui.add(TextEdit::singleline(&mut panel.shop_query).desired_width(200.0))
            .accessible_name("Search goods");
        if !panel.shop_query.is_empty() && ui.small_button("Clear").clicked() {
            panel.shop_query.clear();
        }
    });

    let present_cats: BTreeSet<u8> = rows.iter().map(|r| r.category).collect();
    ui.horizontal_wrapped(|ui| {
        if ui
            .selectable_label(
                panel.shop_category.is_none(),
                format!("All ({})", rows.len()),
            )
            .clicked()
        {
            panel.shop_category = None;
        }
        for cat in present_cats {
            let count = rows.iter().filter(|r| r.category == cat).count();
            let label = format!("{} ({count})", shop_category_label(cat));
            if ui
                .selectable_label(panel.shop_category == Some(cat), label)
                .clicked()
            {
                panel.shop_category = Some(cat);
            }
        }
    });

    let q = panel.shop_query.trim().to_ascii_lowercase();
    let filtered: Vec<&ShopGoodsEntry> = rows
        .iter()
        .filter(|r| {
            panel.shop_category.is_none_or(|cat| r.category == cat)
                && (q.is_empty()
                    || r.name.to_ascii_lowercase().contains(&q)
                    || r.item_id.to_string().contains(&q)
                    || r.category_label.to_ascii_lowercase().contains(&q))
        })
        .collect();

    ui.weak(format!(
        "Showing {} of {} goods",
        filtered.len(),
        rows.len()
    ));
    ui.separator();

    if let Some(id) = show_shop_rows(state, stem, &filtered, icon_cache, ui) {
        state.jump_to(Kind::Item, &id.to_string());
    }
}

fn show_shop_rows(
    state: &mut State,
    stem: &str,
    filtered: &[&ShopGoodsEntry],
    icon_cache: &mut IconCache,
    ui: &mut Ui,
) -> Option<u32> {
    let mut jump_item = None;
    ScrollArea::vertical()
        .id_salt(("shop_goods_scroll", stem))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for row in filtered {
                if let Some(icon_no) = row.icon_no {
                    state.request_item_icon(icon_no);
                }
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if let Some(icon_no) = row.icon_no {
                            if let Some(Some(rgba)) = state.game.item_icons.get_lru(&icon_no) {
                                let handle = icon_cache.texture(ui, icon_no, rgba);
                                ui.image((handle.id(), egui::vec2(32.0, 32.0)));
                            } else {
                                ui.allocate_space(egui::vec2(32.0, 32.0));
                            }
                        }
                        ui.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                if ui.button(&row.name).clicked() {
                                    jump_item = Some(row.item_id);
                                }
                                ui.weak(format!("#{} | {}", row.item_id, row.category_label));
                            });
                            ui.label(format!(
                                "{} {} | Stock {}/{}",
                                row.price, row.gold_type_label, row.stock_num, row.max_stock_num
                            ));
                        });
                    });
                });
            }
        });
    jump_item
}

#[expect(
    clippy::too_many_arguments,
    reason = "craft table rendering parameters"
)]
fn show_craft(
    state: &mut State,
    ext: &str,
    stem: &str,
    title: &str,
    table: &CraftTableData,
    panel: &mut RichPanelState,
    icon_cache: &mut IconCache,
    ui: &mut Ui,
) {
    ui.heading(format!("{title} ({stem}.{ext})"));
    ui.horizontal(|ui| {
        ui.label("Filter:");
        ui.add(TextEdit::singleline(&mut panel.shop_query).desired_width(200.0))
            .accessible_name("Filter craft rows");
    });
    let q = panel.shop_query.trim().to_ascii_lowercase();
    ui.separator();

    let mut jump_item = None;
    ScrollArea::vertical()
        .id_salt(("craft_table_scroll", ext, stem))
        .auto_shrink([false, false])
        .show(ui, |ui| match table {
            CraftTableData::CapPass(rows) => show_cap_pass(rows, &q, ui),
            CraftTableData::ElementExp(rows) => show_element_exp(rows, ui),
            CraftTableData::UpgradeExp(rows) => show_upgrade_exp(rows, ui),
            CraftTableData::SkillCost(rows) => show_skill_cost(rows, ui),
            CraftTableData::SkillSpd(rows) => show_skill_spd(rows, ui),
            CraftTableData::Quality(rows) => {
                jump_item = show_craft_quality(state, rows, &q, icon_cache, ui);
            }
        });

    if let Some(id) = jump_item {
        state.jump_to(Kind::Item, &id.to_string());
    }
}

fn show_cap_pass(rows: &[CraftCapPassRow], q: &str, ui: &mut Ui) {
    ui.weak(format!("{} recipes", rows.len()));
    egui::Grid::new("craft_ccp").striped(true).show(ui, |ui| {
        for hdr in ["Recipe", "Start Lv", "Lv Cap", "Ver", "Round", "Type"] {
            ui.strong(hdr);
        }
        ui.end_row();
        for r in rows {
            if !q.is_empty() && !r.recipe_id.to_string().contains(q) {
                continue;
            }
            ui.label(r.recipe_id.to_string());
            ui.label(r.start_lv.to_string());
            ui.label(r.lv_cap.to_string());
            ui.label(r.ver.to_string());
            ui.label(r.round.to_string());
            ui.label(r.kind.to_string());
            ui.end_row();
        }
    });
}

fn show_element_exp(rows: &[(usize, u64, u32)], ui: &mut Ui) {
    ui.weak(format!("{} levels", rows.len()));
    egui::Grid::new("craft_cee").striped(true).show(ui, |ui| {
        for hdr in ["Lv", "Exp", "Price"] {
            ui.strong(hdr);
        }
        ui.end_row();
        for &(lv, exp, price) in rows {
            ui.label(lv.to_string());
            ui.label(exp.to_string());
            ui.label(price.to_string());
            ui.end_row();
        }
    });
}

fn show_upgrade_exp(rows: &[(usize, u64)], ui: &mut Ui) {
    ui.weak(format!("{} levels", rows.len()));
    egui::Grid::new("craft_cuex").striped(true).show(ui, |ui| {
        ui.strong("Lv");
        ui.strong("Exp Max");
        ui.end_row();
        for &(lv, exp_max) in rows {
            ui.label(lv.to_string());
            ui.label(exp_max.to_string());
            ui.end_row();
        }
    });
}

fn show_skill_cost(rows: &[(usize, u32, [f32; 4])], ui: &mut Ui) {
    ui.weak(format!("{} entries", rows.len()));
    egui::Grid::new("craft_ckc").striped(true).show(ui, |ui| {
        for hdr in ["Row", "Total", "Rate 1", "Rate 2", "Rate 3", "Rate 4"] {
            ui.strong(hdr);
        }
        ui.end_row();
        for &(idx, total, rates) in rows {
            ui.label(idx.to_string());
            ui.label(total.to_string());
            for rate in rates {
                ui.label(format!("{rate:.2}"));
            }
            ui.end_row();
        }
    });
}

fn show_skill_spd(rows: &[(usize, u32, u32)], ui: &mut Ui) {
    ui.weak(format!("{} entries", rows.len()));
    egui::Grid::new("craft_cks").striped(true).show(ui, |ui| {
        for hdr in ["Row", "Speed 1", "Speed 2"] {
            ui.strong(hdr);
        }
        ui.end_row();
        for &(idx, s1, s2) in rows {
            ui.label(idx.to_string());
            ui.label(s1.to_string());
            ui.label(s2.to_string());
            ui.end_row();
        }
    });
}

fn show_craft_quality(
    state: &mut State,
    rows: &[CraftQualityRow],
    q: &str,
    icon_cache: &mut IconCache,
    ui: &mut Ui,
) -> Option<u32> {
    let mut jump_item = None;
    ui.weak(format!("{} items", rows.len()));
    for r in rows {
        if !q.is_empty()
            && !r.item_name.to_ascii_lowercase().contains(q)
            && !r.item_no.to_string().contains(q)
        {
            continue;
        }
        if let Some(icon_no) = r.icon_no {
            state.request_item_icon(icon_no);
        }
        ui.horizontal(|ui| {
            if let Some(icon_no) = r.icon_no
                && let Some(Some(rgba)) = state.game.item_icons.get_lru(&icon_no)
            {
                let handle = icon_cache.texture(ui, icon_no, rgba);
                ui.image((handle.id(), egui::vec2(24.0, 24.0)));
            }
            if ui.button(&r.item_name).clicked() {
                jump_item = Some(r.item_no);
            }
            ui.weak(format!(
                "#{} | Lv {} | Bonus {} | Rank Limit {}",
                r.item_no, r.lv, r.bonus, r.rank_limit
            ));
        });
    }
    jump_item
}
