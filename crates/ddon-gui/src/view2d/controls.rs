//! Egui controls, node visibility, font sample preview, and export/import bar for [`super`].

use super::Upload;
use super::logic::{
    advance_screen_playback, coverage_for_choice, format_glyph, language_choices,
    language_for_choice, node_matches_filter, normalize_node_filter, screen_level_count,
    screen_uses_custom_render,
};
use crate::edit::IoNotice;
use crate::export_io::{self, Coverage};
use crate::handlers::View2dExtra;
use crate::pick::{self, Choices};
use crate::picture::{Filtering, Page, Picture, Rgba, ScreenView};
use crate::state::State;
use crate::ui::Request;
use eframe::egui::{self, Key, ScrollArea, Ui};

pub(super) fn controls(
    state: &mut State,
    picture: &Picture,
    extra: &mut View2dExtra,
    layers: usize,
    images: Option<&Vec<Rgba>>,
    request: &mut Option<Request>,
    ui: &mut Ui,
) -> bool {
    let mut level = state.view.level;
    let mut fit = false;
    let screen_levels = tick_screen_playback(state, picture, extra, &mut level, ui);
    ui.horizontal_wrapped(|ui| {
        draw_level_controls(state, picture, extra, screen_levels, &mut level, ui);
        if layers > 1 {
            let view = &mut state.view;
            let names = Choices::new((0..layers).map(|at| picture.layer_name(at)).collect());
            if let Some(at) = pick::combo(ui, "Layer", &picture.layer_name(view.layer), &names) {
                view.layer = at;
                extra.selected_glyph = None;
            }
        }
        let view = &mut state.view;
        ui.selectable_value(&mut view.filtering, Filtering::Nearest, "Nearest");
        ui.selectable_value(&mut view.filtering, Filtering::Linear, "Linear");
        ui.separator();
        ui.checkbox(&mut view.channels.red, "R");
        ui.checkbox(&mut view.channels.green, "G");
        ui.checkbox(&mut view.channels.blue, "B");
        ui.checkbox(&mut view.channels.alpha, "A");
        if matches!(picture, Picture::Font(_)) {
            ui.checkbox(&mut view.glyph_boxes, "Glyph boxes");
        }
        if matches!(picture, Picture::Screen(_)) {
            ui.checkbox(&mut extra.show_gui_boxes, "Widget boxes");
        }
        ui.separator();
        if ui.button("1:1").clicked() {
            view.zoom = 1.0;
            view.pan = [0.0; 2];
        }
        fit = images.is_some() && ui.button("Fit").clicked();
        ui.label(format!("{:.0}%", view.zoom * 100.0));
    });
    if let Picture::Screen(screen) = picture
        && !screen.nodes.is_empty()
    {
        draw_gui_nodes(ui, screen, extra);
    }
    if level != state.view.level {
        if matches!(picture, Picture::Screen(screen) if screen_uses_custom_render(screen, extra)) {
            state.view.level = level;
        } else {
            state.show_level(level);
        }
    }
    export_controls(state, picture, extra, request, ui);
    fit
}

fn tick_screen_playback(
    state: &mut State,
    picture: &Picture,
    extra: &View2dExtra,
    level: &mut u32,
    ui: &Ui,
) -> u32 {
    let screen_levels = screen_level_count(picture, &extra.gui_sequence);
    if matches!(picture, Picture::Screen(_)) && screen_levels > 1 {
        if !ui.ctx().text_edit_focused()
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Space))
        {
            state.view_state.screen_playing = !state.view_state.screen_playing;
            state.view_state.screen_elapsed = 0.0;
        }
        if state.view_state.screen_playing {
            let dt = ui.input(|input| input.stable_dt);
            advance_screen_playback(
                &mut state.view_state.screen_playing,
                &mut state.view_state.screen_elapsed,
                level,
                screen_levels,
                extra.gui_loop,
                dt,
            );
            ui.ctx().request_repaint();
        }
    }
    screen_levels
}

fn draw_level_controls(
    state: &mut State,
    picture: &Picture,
    extra: &mut View2dExtra,
    screen_levels: u32,
    level: &mut u32,
    ui: &mut Ui,
) {
    if let Picture::Screen(screen) = picture {
        if !screen.sequences.is_empty() {
            let names = Choices::new(
                screen
                    .sequences
                    .iter()
                    .map(|(n, f)| format!("{n} ({f}f)"))
                    .collect(),
            );
            if let Some(at) = pick::combo(ui, "Sequence", &extra.gui_sequence, &names)
                && let Some((seq_name, _)) = screen.sequences.get(at)
            {
                extra.gui_sequence.clone_from(seq_name);
                *level = 0;
            }
        }
        let lang_choices = Choices::new(language_choices());
        let shown_lang = extra.gui_language.as_deref().unwrap_or("default");
        if let Some(at) = pick::combo(ui, "Language", shown_lang, &lang_choices) {
            extra.gui_language = language_for_choice(at);
        }
        let last = screen_levels.saturating_sub(1);
        *level = (*level).min(last);
        if screen_levels > 1 {
            let button = if state.view_state.screen_playing {
                "Pause"
            } else {
                "Play"
            };
            if ui.button(button).clicked() {
                state.view_state.screen_playing = !state.view_state.screen_playing;
                state.view_state.screen_elapsed = 0.0;
            }
            ui.checkbox(&mut extra.gui_loop, "Loop");
        }
        ui.add(egui::Slider::new(level, 0..=last).text("Frame"));
    } else if picture.levels() > 1 {
        let levels = Choices::new((0..picture.levels()).map(|at| at.to_string()).collect());
        if let Some(at) = pick::combo(ui, "Level", &level.to_string(), &levels) {
            *level = u32::try_from(at).unwrap_or(*level);
        }
    }
}

fn draw_gui_nodes(ui: &mut Ui, screen: &ScreenView, extra: &mut View2dExtra) {
    ui.collapsing(
        format!(
            "GUI Nodes ({} total, {} hidden)",
            screen.nodes.len(),
            extra.gui_hidden.len()
        ),
        |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut extra.gui_node_filter)
                        .hint_text("Filter nodes")
                        .desired_width(160.0),
                );
                if !extra.gui_hidden.is_empty() && ui.small_button("Show all").clicked() {
                    extra.gui_hidden.clear();
                }
            });
            ScrollArea::vertical()
                .id_salt("gui_nodes_scroll")
                .max_height(120.0)
                .show(ui, |ui| {
                    let query = normalize_node_filter(&extra.gui_node_filter);
                    for node in &screen.nodes {
                        if !node_matches_filter(node, &query) {
                            continue;
                        }
                        let mut visible = !extra.gui_hidden.contains(node);
                        if ui.checkbox(&mut visible, node).changed() {
                            if visible {
                                extra.gui_hidden.remove(node);
                            } else {
                                extra.gui_hidden.insert(node.clone());
                            }
                        }
                    }
                });
        },
    );
}

pub(super) fn draw_font_inspector(
    ui: &mut Ui,
    upload: &mut Upload,
    pic_addr: usize,
    pages: &[Page],
    layer: usize,
    extra: &mut View2dExtra,
) {
    if let Some(glyph) = extra
        .selected_glyph
        .and_then(|idx| pages.get(layer)?.glyphs.get(idx))
    {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Selected glyph:");
            ui.monospace(format_glyph(glyph));
        });
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Sample text");
        ui.add(egui::TextEdit::singleline(&mut extra.sample_text).desired_width(220.0))
            .accessible_name("Sample text");
        if let Some((handle, size)) = upload.font_sample(ui, pic_addr, pages, &extra.sample_text) {
            let scaled = if size.y > 36.0 {
                size * (36.0 / size.y)
            } else {
                size
            };
            ui.image((handle.id(), scaled));
        }
    });
}

fn export_controls(
    state: &mut State,
    picture: &Picture,
    extra: &mut View2dExtra,
    request: &mut Option<Request>,
    ui: &mut Ui,
) {
    let mut export = None;
    let mut import = None;
    ui.horizontal_wrapped(|ui| match picture {
        Picture::Texture(layered) => {
            if layered.format.starts_with("BCX_YCCA") {
                let choices = Choices::new(vec!["Colour".to_owned(), "Alpha".to_owned()]);
                let shown = match extra.texture_coverage {
                    Coverage::Colour => "Colour",
                    Coverage::Alpha => "Alpha",
                };
                if let Some(at) = pick::combo(ui, "Coverage", shown, &choices) {
                    extra.texture_coverage = coverage_for_choice(at);
                }
            }
            if ui.button("Export PNG...").clicked() {
                export = Some(export_io::export_texture_png_with(
                    state,
                    extra.texture_coverage,
                ));
            }
            if ui.button("Export DDS...").clicked() {
                export = Some(export_io::export_texture_dds(state));
            }
            if ui.button("Import PNG / DDS...").clicked() {
                import = Some(export_io::prepare_texture_import_with(
                    state,
                    extra.texture_coverage,
                ));
            }
        }
        Picture::Font(_) => {
            if ui.button("Export BMFont + PNG Pages...").clicked() {
                export = Some(export_io::export_font_bmfont(state));
            }
            if ui.button("Import BMFont...").clicked() {
                import = Some(export_io::prepare_font_import(state));
            }
        }
        Picture::Screen(_) => {
            screen_export_controls(state, extra, &mut export, &mut import, ui);
        }
    });
    if let Some(result) = export {
        match result {
            Ok(payload) => *request = Some(Request::Export(payload)),
            Err(message) => {
                state.edits.last_io_notice = Some(IoNotice {
                    is_error: true,
                    message,
                });
            }
        }
    }
    if let Some(result) = import {
        match result {
            Ok(req) => *request = Some(Request::Import(req)),
            Err(message) => {
                state.edits.last_io_notice = Some(IoNotice {
                    is_error: true,
                    message,
                });
            }
        }
    }
}

fn screen_export_controls(
    state: &State,
    extra: &mut View2dExtra,
    export: &mut Option<Result<export_io::ExportPayload, String>>,
    import: &mut Option<Result<export_io::ImportRequest, String>>,
    ui: &mut Ui,
) {
    if ui.button("Export Screen PNG...").clicked() {
        *export = Some(export_io::export_screen_png_with(state, extra));
    }
    if ui.button("Export GUI JSON...").clicked() {
        *export = Some(export_io::export_gui_document(
            state,
            ddon_export::document::TextForm::Json,
            extra.gui_export_sprites,
        ));
    }
    if ui.button("Export GUI YAML...").clicked() {
        *export = Some(export_io::export_gui_document(
            state,
            ddon_export::document::TextForm::Yaml,
            extra.gui_export_sprites,
        ));
    }
    ui.checkbox(&mut extra.gui_export_sprites, "Cut Sprites");
    if ui.button("Import GUI Document...").clicked() {
        *import = Some(export_io::prepare_gui_import(state));
    }
}
