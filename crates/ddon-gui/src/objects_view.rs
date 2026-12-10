//! The Objects pane drawn: a tab per kind of game object, cached counts, the reason a kind is
//! not named or its files not found, a search over the kind's names with proportional sizing
//! and Up/Down/Enter navigation; then the object chosen with its stage/map/NPC/enemy controls,
//! metadata details, cross-link jump buttons, and its files.

use crate::edit::IoNotice;
use crate::export_io;
use crate::objects::{File, Kind};
use crate::pick::{self, Choices};
use crate::picture::Rgba;
use crate::stage_scene::{self, StageLayoutsState};
use crate::state::{Flat, Opening, State, Viewing};
use crate::ui::Request;
use ddon_export::enemy::ErosionState;
use ddon_export::stage::Layer;
use eframe::egui::{
    self, ColorImage, Key, ScrollArea, TextEdit, TextureHandle, TextureOptions, Ui,
};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Cached GPU texture handles for decoded item icon thumbnails.
#[derive(Default)]
pub(crate) struct IconCache {
    handles: BTreeMap<u16, (usize, TextureHandle)>,
}

impl IconCache {
    pub(crate) fn texture(&mut self, ui: &Ui, icon_no: u16, rgba: &Arc<Rgba>) -> TextureHandle {
        let addr = Arc::as_ptr(rgba).addr();
        if let Some((cached_addr, handle)) = self.handles.get(&icon_no)
            && *cached_addr == addr
        {
            return handle.clone();
        }
        let size = [
            usize::try_from(rgba.width).unwrap_or(0),
            usize::try_from(rgba.height).unwrap_or(0),
        ];
        let image = ColorImage::from_rgba_unmultiplied(size, &rgba.pixels);
        let handle = ui.ctx().load_texture(
            format!("item_icon_{icon_no}"),
            image,
            TextureOptions::LINEAR,
        );
        self.handles.insert(icon_no, (addr, handle.clone()));
        handle
    }
}

/// Computes a bounded list height from `ui.available_height()` and the widget row height.
fn list_height(ui: &Ui, share: f32, min_rows: f32) -> f32 {
    let row = ui.spacing().interact_size.y;
    (ui.available_height() * share).max(row * min_rows)
}

/// The Objects pane.
pub(crate) fn tab(
    state: &mut State,
    icon_cache: &mut IconCache,
    request: &mut Option<Request>,
    ui: &mut Ui,
) {
    if !matches!(state.opening, Opening::Open(_)) {
        ui.label("No client open");
        return;
    }
    let Some(catalogue) = state.game.catalogue.clone() else {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Reading the game objects");
        });
        return;
    };
    kind_tabs(state, &catalogue, ui);
    let kind = state.game.kind();
    if let Some(reason) = kind.reason() {
        ui.label(reason);
    }
    for (unread, why) in &catalogue.unread {
        if *unread == kind {
            ui.label(format!("Not read: {why}"));
        }
    }
    let mut export_tsv = None;
    let find_response = ui
        .horizontal_wrapped(|ui| {
            ui.label("Find");
            let resp = ui
                .add(TextEdit::singleline(&mut state.game.query).desired_width(200.0))
                .accessible_name("Find object");
            if ui.button("Export Names TSV...").clicked() {
                export_tsv = Some(export_io::export_names_tsv(state));
            }
            if ui.button("Export Catalogue TSV...").clicked() {
                export_tsv = Some(export_io::export_catalogue_tsv(state));
            }
            resp
        })
        .inner;
    if let Some(result) = export_tsv {
        apply_export_result(state, request, result);
    }
    if find_response.changed() {
        state.game.cursor = None;
    }

    let listed = state.game.listed();
    let keyboard_action = list_keyboard(
        &listed,
        state.game.cursor,
        state.game.chosen,
        find_response.has_focus(),
        ui,
    );
    if let Some(next_cursor) = keyboard_action.cursor {
        state.game.cursor = Some(next_cursor);
    }

    let height = ui.spacing().interact_size.y;
    let max_list_height = list_height(ui, 0.38, 6.0);
    let chosen = draw_object_list(
        state,
        icon_cache,
        &catalogue,
        &listed,
        keyboard_action.choose,
        keyboard_action.scroll_to,
        height,
        max_list_height,
        ui,
    );
    if let Some(at) = chosen {
        state.choose(at);
    }
    ui.separator();
    chosen_object(state, icon_cache, request, ui);
}

#[expect(
    clippy::too_many_arguments,
    reason = "virtualized list rendering parameters"
)]
fn draw_object_list(
    state: &mut State,
    icon_cache: &mut IconCache,
    catalogue: &crate::objects::Catalogue,
    listed: &[usize],
    initial_chosen: Option<usize>,
    scroll_to: Option<usize>,
    height: f32,
    max_list_height: f32,
    ui: &mut Ui,
) -> Option<usize> {
    let mut chosen = initial_chosen;
    ScrollArea::vertical()
        .id_salt("objects")
        .max_height(max_list_height)
        .auto_shrink([false, true])
        .show_rows(ui, height, listed.len(), |ui, range| {
            for &at in &listed[range] {
                let Some(object) = catalogue.objects.get(at) else {
                    continue;
                };
                let is_chosen = state.game.chosen == Some(at);
                let is_cursor = state.game.cursor == Some(at);
                let resp = if object.kind == Kind::Item {
                    draw_item_row(
                        state,
                        icon_cache,
                        catalogue,
                        object,
                        is_chosen || is_cursor,
                        height,
                        ui,
                    )
                } else {
                    ui.selectable_label(is_chosen || is_cursor, object.label())
                };
                if scroll_to == Some(at) {
                    resp.scroll_to_me(Some(egui::Align::Center));
                }
                if resp.clicked() {
                    chosen = Some(at);
                }
            }
        });
    chosen
}

fn draw_item_row(
    state: &mut State,
    icon_cache: &mut IconCache,
    catalogue: &crate::objects::Catalogue,
    object: &crate::objects::Object,
    selected: bool,
    height: f32,
    ui: &mut Ui,
) -> egui::Response {
    let icon_no = object
        .id
        .parse::<u32>()
        .ok()
        .and_then(|id| catalogue.item_icons.get(&id).copied());
    if let Some(no) = icon_no {
        state.request_item_icon(no);
    }
    ui.horizontal(|ui| {
        if let Some(no) = icon_no {
            if let Some(Some(rgba)) = state.game.item_icons.get(&no) {
                let handle = icon_cache.texture(ui, no, rgba);
                ui.image((handle.id(), egui::vec2(height, height)));
            } else {
                ui.allocate_space(egui::vec2(height, height));
            }
        }
        ui.selectable_label(selected, object.label())
    })
    .inner
}

fn kind_tabs(state: &mut State, catalogue: &crate::objects::Catalogue, ui: &mut Ui) {
    let kind = state.game.kind();
    ScrollArea::vertical()
        .id_salt("kind_tabs")
        .max_height(84.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 2.0);
                for each in Kind::ALL {
                    let count = catalogue.count(each);
                    if ui
                        .selectable_label(each == kind, format!("{} {count}", each.title()))
                        .clicked()
                    {
                        state.game.kind = Some(each);
                        state.game.cursor = None;
                    }
                }
            });
        });
}

struct KeyboardAction {
    cursor: Option<usize>,
    choose: Option<usize>,
    scroll_to: Option<usize>,
}

fn list_keyboard(
    listed: &[usize],
    cursor: Option<usize>,
    chosen: Option<usize>,
    find_focused: bool,
    ui: &Ui,
) -> KeyboardAction {
    if listed.is_empty() {
        return KeyboardAction {
            cursor: None,
            choose: None,
            scroll_to: None,
        };
    }
    let allow_nav = find_focused || ui.memory(|m| m.focused().is_none());
    if !allow_nav {
        return KeyboardAction {
            cursor: None,
            choose: None,
            scroll_to: None,
        };
    }
    let current = cursor
        .or(chosen)
        .and_then(|at| listed.iter().position(|&x| x == at));
    let (down, up, enter) = ui.input(|i| {
        (
            i.key_pressed(Key::ArrowDown),
            i.key_pressed(Key::ArrowUp),
            i.key_pressed(Key::Enter),
        )
    });
    let mut next_cursor = None;
    let mut scroll_to = None;
    if down {
        let next = current.map_or(0, |idx| (idx + 1).min(listed.len() - 1));
        next_cursor = Some(listed[next]);
        scroll_to = next_cursor;
    } else if up {
        let next = current.map_or(0, |idx| idx.saturating_sub(1));
        next_cursor = Some(listed[next]);
        scroll_to = next_cursor;
    }
    let target = next_cursor
        .or(cursor)
        .or(chosen)
        .filter(|at| listed.contains(at));
    let choose = if enter {
        target.or_else(|| listed.first().copied())
    } else {
        None
    };
    KeyboardAction {
        cursor: next_cursor,
        choose,
        scroll_to,
    }
}

/// The object chosen: its controls, metadata, cross-links, and its files.
fn chosen_object(
    state: &mut State,
    icon_cache: &mut IconCache,
    request: &mut Option<Request>,
    ui: &mut Ui,
) {
    let Some((object, icon_no)) = state.game.chosen.and_then(|at| {
        let cat = state.game.catalogue.as_ref()?;
        let obj = cat.objects.get(at)?.clone();
        let icon_no = matches!(obj.kind, Kind::Item | Kind::Equipment)
            .then(|| obj.id.parse::<u32>().ok())
            .flatten()
            .and_then(|id| cat.item_icons.get(&id).copied());
        Some((obj, icon_no))
    }) else {
        ui.label("No object chosen");
        return;
    };
    if let Some(no) = icon_no {
        state.request_item_icon(no);
    }
    ui.horizontal(|ui| {
        if let Some(no) = icon_no
            && let Some(Some(rgba)) = state.game.item_icons.get(&no)
        {
            let handle = icon_cache.texture(ui, no, rgba);
            ui.image((handle.id(), egui::vec2(32.0, 32.0)));
        }
        ui.strong(object.label());
    });
    match object.kind {
        Kind::Stage => stage_controls(state, &object.id, request, ui),
        Kind::Map => map_controls(state, &object.id, ui),
        Kind::Npc => npc_controls(state, &object.id, request, ui),
        Kind::Enemy => enemy_controls(state, &object.id, request, ui),
        Kind::Equipment => equipment_controls(state, ui),
        Kind::Event => event_controls(state, &object.id, request, ui),
        Kind::Audio => audio_controls(state, &object.id, ui),
        _ => {}
    }
    let mut open = None;
    let mut jump: Option<(Kind, String)> = None;
    match &state.game.files {
        None => {
            ui.spinner();
        }
        Some(Err(why)) => {
            ui.label(format!("Files not found: {why}"));
        }
        Some(Ok(files)) => {
            ui.label(&files.summary);
            if !files.links.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for link in &files.links {
                        if ui.button(&link.label).clicked() {
                            jump = Some((link.kind, link.id.clone()));
                        }
                    }
                });
            }
            for detail in &files.details {
                ui.label(detail);
            }
            open = file_list(&files.files, "object files", ui);
        }
    }
    if let Some((kind, id)) = jump {
        state.jump_to(kind, &id);
    }
    if let Some(entry) = open {
        state.reveal(entry);
        state.select(entry);
    }
}

/// `files`, each a button that opens its record; the record opened.
fn file_list(files: &[File], salt: &str, ui: &mut Ui) -> Option<usize> {
    let height = ui.spacing().interact_size.y;
    let max_height = list_height(ui, 0.7, 6.0);
    let mut open = None;
    ScrollArea::vertical()
        .id_salt(salt)
        .max_height(max_height)
        .auto_shrink([false, true])
        .show_rows(ui, height, files.len(), |ui, range| {
            for file in &files[range] {
                match file.entry {
                    Some(entry) => {
                        if ui.button(&file.label).clicked() {
                            open = Some(entry);
                        }
                    }
                    None => {
                        ui.label(format!("missing: {}", file.label));
                    }
                }
            }
        });
    open
}

/// NPC look selector and 3D preview toggle.
fn npc_controls(state: &mut State, id: &str, request: &mut Option<Request>, ui: &mut Ui) {
    if let Some(why) = &state.game.stage_refused {
        ui.label(format!("Not drawn: {why}"));
        return;
    }
    let mut export_npc = false;
    let mut view_npc = false;
    ui.horizontal_wrapped(|ui| {
        if state.game.viewing == Viewing::File
            && state.game.stage.is_some()
            && ui.button("Show NPC in 3D").clicked()
        {
            view_npc = true;
        }
        if ui.button("Export NPC glTF...").clicked() {
            export_npc = true;
        }
    });
    let picked = if let (Some(npc), Some(stage)) = (&state.game.npc, &state.game.stage) {
        let shown = npc
            .looks
            .get(npc.selected)
            .map_or_else(String::new, |look| format!("n{:04}_{look:02}.ned", npc.id));
        pick::combo(ui, "Look", &shown, &stage.layouts)
    } else {
        None
    };
    if export_npc {
        let look = state
            .game
            .npc
            .as_ref()
            .and_then(|npc| npc.looks.get(npc.selected).copied())
            .unwrap_or(0);
        let result = id
            .trim()
            .trim_start_matches(['n', 'N'])
            .parse::<u32>()
            .map_err(|error| format!("invalid NPC id `{id}`: {error}"))
            .and_then(|num| export_io::export_npc(state, num, look));
        apply_export_result(state, request, result);
    }
    if view_npc {
        state.view_stage();
    }
    if let Some(at) = picked {
        state.select_npc_look(at);
    }
}

/// Enemy spawn montage selector, motion summary, and 3D preview toggle.
fn enemy_controls(state: &mut State, id: &str, request: &mut Option<Request>, ui: &mut Ui) {
    if let Some(why) = &state.game.stage_refused {
        ui.label(format!("Not drawn: {why}"));
        return;
    }
    let Some(stage) = &state.game.stage else {
        return;
    };
    if !stage.plan.completeness.is_empty() {
        ui.label(&stage.plan.completeness);
    }
    for line in &stage.plan.lines {
        ui.label(line);
    }
    let mut view_enemy = false;
    let mut export_enemy = false;
    ui.horizontal_wrapped(|ui| {
        if state.game.viewing == Viewing::File && ui.button("Show enemy in 3D").clicked() {
            view_enemy = true;
        }
        if ui.button("Export Enemy glTF...").clicked() {
            export_enemy = true;
        }
    });
    let shown = format!("Montage {}", state.game.enemy_montage);
    let montage = if stage.layouts.is_empty() {
        None
    } else {
        pick::combo(ui, "Spawn montage", &shown, &stage.layouts)
    };
    let erosion_choices = Choices::new(vec!["Idle".to_owned(), "Active".to_owned()]);
    let erosion_label = match state.game.enemy_erosion {
        ErosionState::Idle => "Idle",
        ErosionState::Active => "Active",
    };
    let picked_erosion = pick::combo(ui, "Erosion", erosion_label, &erosion_choices).map(|at| {
        if at == 1 {
            ErosionState::Active
        } else {
            ErosionState::Idle
        }
    });
    if export_enemy {
        let lower = id.trim().to_ascii_lowercase();
        let parsed = match lower
            .strip_prefix("0x")
            .or_else(|| lower.strip_prefix("em"))
        {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => lower.parse(),
        };
        let montage_idx = u32::try_from(state.game.enemy_montage).unwrap_or(0);
        let result = parsed
            .map_err(|error| format!("invalid enemy id `{id}`: {error}"))
            .and_then(|num| {
                export_io::export_enemy_with_erosion(
                    state,
                    num,
                    montage_idx,
                    state.game.enemy_erosion,
                )
            });
        apply_export_result(state, request, result);
    }
    if view_enemy {
        state.view_stage();
    }
    if let Some(at) = montage {
        state.select_enemy_montage(at);
    }
    if let Some(erosion) = picked_erosion {
        state.select_enemy_erosion(erosion);
    }
}

/// Equipment 3D preview toggle and linked `.mod` variant selector.
fn equipment_controls(state: &mut State, ui: &mut Ui) {
    if let Some(why) = &state.game.stage_refused {
        ui.label(format!("Not drawn: {why}"));
        return;
    }
    let Some(stage) = &state.game.stage else {
        return;
    };
    let view_model =
        state.game.viewing == Viewing::File && ui.button("Show equipment in 3D").clicked();
    let model = if state.game.equipment_models.len() > 1 {
        let shown = state
            .game
            .equipment_models
            .get(state.game.equipment_selected)
            .map_or_else(String::new, |(lbl, _)| lbl.clone());
        pick::combo(ui, "Model", &shown, &stage.layouts)
    } else {
        None
    };
    if view_model {
        state.view_stage();
    }
    if let Some(at) = model {
        state.select_equipment_model(at);
    }
}

/// Event bundle export options (`--stage`, `--audio`) and trigger for `Objects -> Events`.
fn event_controls(state: &mut State, id: &str, request: &mut Option<Request>, ui: &mut Ui) {
    let mut do_export = false;
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut state.game.event_stage, "Include stage geometry");
        ui.checkbox(&mut state.game.event_audio, "Decode audio to WAV");
        if ui.button("Export Event...").clicked() {
            do_export = true;
        }
    });
    if do_export {
        let result =
            export_io::export_event(state, id, state.game.event_stage, state.game.event_audio);
        apply_export_result(state, request, result);
    }
}

/// Button to open the first playable stream, wave, or bank in the Sound tab.
fn audio_controls(state: &mut State, id: &str, ui: &mut Ui) {
    let Some(entry) = crate::objects::first_audio_entry(&state.tree, id) else {
        return;
    };
    if ui.button("Preview in Sound").clicked() {
        state.reveal(entry);
        state.select(entry);
    }
}

/// The stage's layers, its layout picker, the place picked and the completeness line with each
/// part missing.
fn stage_controls(state: &mut State, id: &str, request: &mut Option<Request>, ui: &mut Ui) {
    if let Some(why) = &state.game.stage_refused {
        ui.label(format!("Not drawn: {why}"));
        return;
    }
    let Some(stage) = &state.game.stage else {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Planning the stage");
        });
        return;
    };
    let mut view_stage = false;
    let mut export_stage = false;
    let mut import_stage = false;
    ui.horizontal_wrapped(|ui| {
        if state.game.viewing == Viewing::File && ui.button("Show the stage in 3D").clicked() {
            view_stage = true;
        }
        if ui.button("Export Stage glTF...").clicked() {
            export_stage = true;
        }
        if ui.button("Import Stage glTF...").clicked() {
            import_stage = true;
        }
    });
    let toggled = stage_layers_ui(stage, ui);
    let (layout, load_layouts) = stage_layouts_ui(stage, ui);
    ui.label(format!("completeness: {}", stage.plan.completeness));
    if !stage.plan.lines.is_empty() {
        egui::CollapsingHeader::new(format!(
            "{} parts missing or not applied",
            stage.plan.lines.len()
        ))
        .id_salt("stage lines")
        .show(ui, |ui| {
            let height = ui.spacing().interact_size.y;
            let max_height = list_height(ui, 0.35, 5.0);
            ScrollArea::vertical()
                .id_salt("stage lines list")
                .max_height(max_height)
                .show_rows(ui, height, stage.plan.lines.len(), |ui, range| {
                    for line in &stage.plan.lines[range] {
                        ui.label(line);
                    }
                });
        });
    }
    let open = picked(stage, ui);
    if export_stage {
        let result = export_io::export_stage(state, id);
        apply_export_result(state, request, result);
    }
    if import_stage {
        match export_io::prepare_stage_import(state) {
            Ok(req) => *request = Some(Request::Import(req)),
            Err(message) => {
                state.edits.last_io_notice = Some(IoNotice {
                    is_error: true,
                    message,
                });
            }
        }
    }
    if view_stage {
        state.view_stage();
    }
    if let Some((layer, shown)) = toggled {
        state.show_layer(layer, shown);
    }
    if let Some(at) = layout {
        state.show_layout(at);
    }
    if load_layouts {
        state.load_stage_layouts();
    }
    if let Some(entry) = open {
        state.reveal(entry);
        state.select(entry);
    }
}

/// Layout filter combo box and on-demand deferred layout loading trigger.
fn stage_layers_ui(stage: &crate::state::StageView, ui: &mut Ui) -> Option<(Layer, bool)> {
    let mut toggled = None;
    ui.horizontal_wrapped(|ui| {
        for layer in Layer::ALL_WITH_PROXIES {
            let places = stage
                .plan
                .placed
                .iter()
                .filter(|placed| placed.layer == layer)
                .count();
            let mut shown = stage.showing.layers.contains(&layer);
            if ui
                .checkbox(&mut shown, format!("{} {places}", layer.name()))
                .changed()
            {
                toggled = Some((layer, shown));
            }
        }
    });
    toggled
}

fn stage_layouts_ui(stage: &crate::state::StageView, ui: &mut Ui) -> (Option<usize>, bool) {
    let shown = stage.showing.layout.as_deref().unwrap_or("every layout");
    let layout = pick::combo(ui, "Layout", shown, &stage.layouts);
    let mut load_layouts = false;
    if let StageLayoutsState::Deferred { available } = stage.plan.layouts_state {
        let loading = stage.layouts_loading;
        ui.horizontal_wrapped(|ui| {
            if loading {
                ui.spinner();
                ui.label(format!("Loading {available} object layouts..."));
            } else if ui
                .button(format!("Load object layouts ({available})"))
                .clicked()
            {
                load_layouts = true;
            }
        });
    }
    (layout, load_layouts)
}

/// The place picked in the view: its name and layout record, and the files drawn at it; the
/// record of the file opened.
fn picked(stage: &crate::state::StageView, ui: &mut Ui) -> Option<usize> {
    let placed = stage.picked.and_then(|at| stage.plan.placed.get(at))?;
    let record = placed
        .record
        .map_or_else(String::new, |record| format!(", record {record}"));
    let layout = placed.layout.as_deref().unwrap_or("the stage");
    ui.label(format!("Picked: {} ({layout}{record})", placed.name));
    let files: Vec<File> = stage_scene::placed_with(&stage.plan, placed)
        .map(|file| File {
            label: format!("{} {}", file.layer.name(), file.key),
            entry: file.entry,
        })
        .collect();
    file_list(&files, "picked files", ui)
}

/// The map's floors and marks, stage jump buttons, and the button that shows it in the 2D tab.
fn map_controls(state: &mut State, map_id: &str, ui: &mut Ui) {
    let stages = state
        .game
        .catalogue
        .as_ref()
        .and_then(|c| c.map_stages.get(map_id).cloned())
        .unwrap_or_default();
    if !stages.is_empty() {
        let mut jump = None;
        ui.horizontal_wrapped(|ui| {
            for stage in &stages {
                if ui.button(format!("Jump to Stage st{stage:04}")).clicked() {
                    jump = Some(*stage);
                }
            }
        });
        if let Some(stage) = jump {
            state.jump_to(Kind::Stage, &stage.to_string());
            return;
        }
    }
    if let Some(why) = &state.game.map_refused {
        ui.label(format!("Not drawn: {why}"));
        return;
    }
    let Some(map) = &state.game.map else {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Planning the map");
        });
        return;
    };
    ui.label(format!(
        "{}, {}; drawn in the 2D tab",
        crate::field_map::counted(map.plan.floors.len(), "floor"),
        crate::field_map::counted(map.plan.marks.len(), "mark")
    ));
    if state.game.flat == Flat::File && ui.button("Show the map in 2D").clicked() {
        state.view_map();
    }
}

fn apply_export_result(
    state: &mut State,
    request: &mut Option<Request>,
    result: Result<export_io::ExportPayload, String>,
) {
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
