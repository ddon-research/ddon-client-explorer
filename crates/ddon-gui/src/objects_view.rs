//! The Objects pane drawn: a tab per kind of game object, the reason a kind is not named or
//! its files not found, a search over the kind's names and the list it keeps; then the object
//! chosen and its files, each opening its record in the content tabs. A stage chosen is drawn
//! whole in the 3D tab: here are its layers, its layout picker, the place picked in the view
//! with its files, and the completeness line with each part missing.

use crate::objects::{File, Kind};
use crate::pick;
use crate::stage_scene;
use crate::state::{Flat, Opening, State, Viewing};
use ddon_export::stage::Layer;
use eframe::egui::{self, ScrollArea, TextEdit, Ui};

/// The rows a list shows before it scrolls.
const LIST_ROWS: f32 = 12.0;

/// The Objects pane.
pub(crate) fn tab(state: &mut State, ui: &mut Ui) {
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
    let kind = state.game.kind();
    ui.horizontal_wrapped(|ui| {
        for each in Kind::ALL {
            let count = catalogue
                .objects
                .iter()
                .filter(|object| object.kind == each)
                .count();
            if ui
                .selectable_label(each == kind, format!("{} {count}", each.title()))
                .clicked()
            {
                state.game.kind = Some(each);
            }
        }
    });
    if let Some(reason) = kind.reason() {
        ui.label(reason);
    }
    for (unread, why) in &catalogue.unread {
        if *unread == kind {
            ui.label(format!("Not read: {why}"));
        }
    }
    ui.horizontal(|ui| {
        ui.label("Find");
        ui.add(TextEdit::singleline(&mut state.game.query).desired_width(200.0))
            .accessible_name("Find object");
    });
    let listed = state.game.listed();
    let height = ui.spacing().interact_size.y;
    let mut chosen = None;
    ScrollArea::vertical()
        .id_salt("objects")
        .max_height(height * LIST_ROWS)
        .auto_shrink([false, true])
        .show_rows(ui, height, listed.len(), |ui, range| {
            for &at in &listed[range] {
                let Some(object) = catalogue.objects.get(at) else {
                    continue;
                };
                let is_chosen = state.game.chosen == Some(at);
                if ui.selectable_label(is_chosen, object.label()).clicked() {
                    chosen = Some(at);
                }
            }
        });
    if let Some(at) = chosen {
        state.choose(at);
    }
    ui.separator();
    chosen_object(state, ui);
}

/// The object chosen: its stage's controls, and its files.
fn chosen_object(state: &mut State, ui: &mut Ui) {
    let Some(object) = state
        .game
        .chosen
        .and_then(|at| state.game.catalogue.as_ref()?.objects.get(at).cloned())
    else {
        ui.label("No object chosen");
        return;
    };
    ui.strong(object.label());
    if object.kind == Kind::Stage {
        stage_controls(state, ui);
    }
    if object.kind == Kind::Map {
        map_controls(state, ui);
    }
    let mut open = None;
    match &state.game.files {
        None => {
            ui.spinner();
        }
        Some(Err(why)) => {
            ui.label(format!("Files not found: {why}"));
        }
        Some(Ok(files)) => {
            ui.label(&files.summary);
            open = file_list(&files.files, "object files", ui);
        }
    }
    if let Some(entry) = open {
        state.reveal(entry);
        state.select(entry);
    }
}

/// `files`, each a button that opens its record; the record opened.
fn file_list(files: &[File], salt: &str, ui: &mut Ui) -> Option<usize> {
    let height = ui.spacing().interact_size.y;
    let mut open = None;
    ScrollArea::vertical()
        .id_salt(salt)
        .max_height(height * LIST_ROWS)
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

/// The stage's layers, its layout picker, the place picked and the completeness line with each
/// part missing.
fn stage_controls(state: &mut State, ui: &mut Ui) {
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
    let view_stage =
        state.game.viewing == Viewing::File && ui.button("Show the stage in 3D").clicked();
    let mut toggled = None;
    ui.horizontal_wrapped(|ui| {
        for layer in Layer::ALL {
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
    let shown = stage.showing.layout.as_deref().unwrap_or("every layout");
    let layout = pick::combo(ui, "Layout", shown, &stage.layouts);
    ui.label(format!("completeness: {}", stage.plan.completeness));
    if !stage.plan.lines.is_empty() {
        egui::CollapsingHeader::new(format!(
            "{} parts missing or not applied",
            stage.plan.lines.len()
        ))
        .id_salt("stage lines")
        .show(ui, |ui| {
            let height = ui.spacing().interact_size.y;
            ScrollArea::vertical()
                .id_salt("stage lines list")
                .max_height(height * LIST_ROWS)
                .show_rows(ui, height, stage.plan.lines.len(), |ui, range| {
                    for line in &stage.plan.lines[range] {
                        ui.label(line);
                    }
                });
        });
    }
    let open = picked(stage, ui);
    if view_stage {
        state.view_stage();
    }
    if let Some((layer, shown)) = toggled {
        state.show_layer(layer, shown);
    }
    if let Some(at) = layout {
        state.show_layout(at);
    }
    if let Some(entry) = open {
        state.reveal(entry);
        state.select(entry);
    }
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

/// The map's floors and marks, and the button that shows it in the 2D tab again.
fn map_controls(state: &mut State, ui: &mut Ui) {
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
