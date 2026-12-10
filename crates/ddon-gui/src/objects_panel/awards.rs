//! Achievement cards, Emote cards, and paginated Tutorial Guide viewer with illustrations
//! for `Kind::Achievement`.

use super::data_more::{AwardDetail, TutorialPageDetail};
use super::{RichPanelState, draw_rgba};
use eframe::egui::{self, ScrollArea, Ui};

/// Draws the rich Awards & Guides panel inside `Pane::ObjectDetails`.
pub(crate) fn show(detail: &AwardDetail, panel: &mut RichPanelState, ui: &mut Ui) {
    match detail {
        AwardDetail::Achievement {
            id,
            name,
            description,
            category_id,
            category_name,
            trophy,
            target_num,
        } => {
            show_achievement(
                *id,
                name,
                description,
                *category_id,
                category_name,
                *trophy,
                *target_num,
                ui,
            );
        }
        AwardDetail::Emote {
            index,
            name,
            tmc_strings,
        } => show_emote(*index, name, tmc_strings, ui),
        AwardDetail::Tutorial {
            stem,
            title,
            category,
            pages,
        } => show_tutorial(stem, title, category, pages, panel, ui),
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "achievement card rendering fields"
)]
fn show_achievement(
    id: u32,
    name: &str,
    description: &str,
    category_id: u8,
    category_name: &str,
    trophy: u8,
    target_num: u32,
    ui: &mut Ui,
) {
    ui.heading(name);
    ui.weak(format!("Achievement #{id}"));
    ui.separator();
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.label(format!("Category: {category_name} ({category_id})"));
        ui.label(format!("Trophy Tier: {trophy}"));
        ui.label(format!("Target Count: {target_num}"));
        if !description.trim().is_empty() {
            ui.separator();
            ui.label(description);
        }
    });
}

fn show_emote(index: usize, name: &str, tmc_strings: &[String], ui: &mut Ui) {
    ui.heading(name);
    ui.weak(format!("Emote #{index}"));
    if !tmc_strings.is_empty() {
        ui.separator();
        ui.strong("Menu Command Strings");
        ScrollArea::vertical()
            .id_salt(("emote_tmc", index))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for line in tmc_strings {
                    ui.label(line);
                }
            });
    }
}

fn show_tutorial(
    stem: &str,
    title: &str,
    category: &str,
    pages: &[TutorialPageDetail],
    panel: &mut RichPanelState,
    ui: &mut Ui,
) {
    ui.heading(title);
    ui.weak(format!("Category: {category} | {stem}.tdm"));
    ui.separator();
    if pages.is_empty() {
        ui.label("This tutorial has no pages.");
        return;
    }
    if panel.tutorial_page >= pages.len() {
        panel.tutorial_page = 0;
    }
    ui.horizontal(|ui| {
        let can_prev = panel.tutorial_page > 0;
        if ui
            .add_enabled(can_prev, egui::Button::new("Prev"))
            .clicked()
        {
            panel.tutorial_page = panel.tutorial_page.saturating_sub(1);
        }
        ui.strong(format!(
            "Page {} / {}",
            panel.tutorial_page + 1,
            pages.len()
        ));
        let can_next = panel.tutorial_page + 1 < pages.len();
        if ui
            .add_enabled(can_next, egui::Button::new("Next"))
            .clicked()
        {
            panel.tutorial_page += 1;
        }
    });
    ui.separator();
    if let Some(page) = pages.get(panel.tutorial_page) {
        ScrollArea::vertical()
            .id_salt(("tutorial_page_body", stem, page.page_number))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some(img) = &page.image {
                    let max_w = ui.available_width().clamp(160.0, 480.0);
                    let w = f32::from(u16::try_from(img.width).unwrap_or(256)).max(1.0);
                    let h = f32::from(u16::try_from(img.height).unwrap_or(256)).max(1.0);
                    let scale = (max_w / w).min(1.0);
                    draw_rgba(
                        ui,
                        &mut panel.textures,
                        &format!("tut_{}", page.image_id),
                        img,
                        egui::vec2(w * scale, h * scale),
                    );
                    ui.separator();
                } else if page.image_id != 0 {
                    ui.weak(format!("Image ID: {} (no .tex resolved)", page.image_id));
                }
                if page.text.trim().is_empty() {
                    ui.weak("No body text for this page.");
                } else {
                    ui.label(&page.text);
                }
            });
    }
}
