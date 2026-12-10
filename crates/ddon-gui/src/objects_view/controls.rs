//! Map, event, and audio controls rendered for selected objects in `Objects`.

use super::apply_export_result;
use crate::export_io;
use crate::objects::Kind;
use crate::objects::archived::same_archive;
use crate::state::{Flat, State};
use crate::tree::Tree;
use crate::ui::Request;
use ddon_client::event_list::EventName;
use eframe::egui::{self, Ui};

/// Finds every `rScheduler` (`.sdl`) tree entry belonging to event `id` (`stNNNNevMMM`).
pub(super) fn event_scheduler_entries(tree: &Tree, id: &str) -> Vec<usize> {
    let Some(event) = EventName::parse(id) else {
        return Vec::new();
    };
    let archive = event.archive();
    let archive_indices: Vec<usize> = tree
        .archives
        .iter()
        .enumerate()
        .filter(|(_, name)| same_archive(name, &archive))
        .map(|(idx, _)| idx)
        .collect();
    let mut entries: Vec<usize> = tree
        .entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            entry.class == "rScheduler"
                && entry
                    .archive
                    .is_some_and(|arc| archive_indices.contains(&arc))
        })
        .map(|(idx, _)| idx)
        .collect();
    if entries.is_empty() {
        let id_lower = id.to_ascii_lowercase();
        entries = tree
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                entry.class == "rScheduler"
                    && entry.slashed().to_ascii_lowercase().contains(&id_lower)
            })
            .map(|(idx, _)| idx)
            .collect();
    }
    entries
}

/// Event timeline preview trigger and bundle export options (`--stage`, `--audio`) for
/// `Objects -> Events`.
pub(super) fn event_controls(
    state: &mut State,
    id: &str,
    request: &mut Option<Request>,
    ui: &mut Ui,
) {
    let sdl_entries = event_scheduler_entries(&state.tree, id);
    let mut open_timeline: Option<usize> = None;
    let mut do_export = false;
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(
                !sdl_entries.is_empty(),
                egui::Button::new("Open Cutscene Timeline"),
            )
            .on_hover_text("Preview Cutscene in Inspector")
            .clicked()
        {
            open_timeline = sdl_entries.first().copied();
        }
        ui.checkbox(&mut state.game.event_stage, "Include stage geometry");
        ui.checkbox(&mut state.game.event_audio, "Decode audio to WAV");
        if ui.button("Export Event...").clicked() {
            do_export = true;
        }
    });
    if sdl_entries.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            ui.weak("Timelines:");
            for entry in sdl_entries {
                if let Some(item) = state.tree.entry(entry)
                    && ui.small_button(item.name()).clicked()
                {
                    open_timeline = Some(entry);
                }
            }
        });
    }
    if let Some(entry) = open_timeline {
        state.reveal(entry);
        state.select(entry);
        state.game.open_inspector = crate::state::InspectorFocus::Activate;
    }
    if do_export {
        let result =
            export_io::export_event(state, id, state.game.event_stage, state.game.event_audio);
        apply_export_result(state, request, result);
    }
}

/// Button to open the first playable stream, wave, or bank in the Sound tab.
pub(super) fn audio_controls(state: &mut State, id: &str, ui: &mut Ui) {
    let Some(entry) = crate::objects::first_audio_entry(&state.tree, id) else {
        return;
    };
    if ui.button("Preview in Sound").clicked() {
        state.reveal(entry);
        state.select(entry);
    }
}

/// The map's floors and marks, stage jump buttons, and stitched PNG export.
pub(super) fn map_controls(
    state: &mut State,
    map_id: &str,
    request: &mut Option<Request>,
    ui: &mut Ui,
) {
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
    let mut export_png = false;
    let mut show_2d = false;
    let mut markers_changed = false;
    ui.horizontal_wrapped(|ui| {
        if state.game.flat == Flat::File && ui.button("Show the map in 2D").clicked() {
            show_2d = true;
        }
        if ui
            .checkbox(&mut state.game.map_export_markers, "Markers")
            .on_hover_text("Include markers in PNG export and 2D view")
            .changed()
        {
            markers_changed = true;
        }
        if ui.button("Export Stitched Map PNG...").clicked() {
            export_png = true;
        }
    });
    if markers_changed && let Some(map) = &mut state.game.map {
        map.show_markers = state.game.map_export_markers;
    }
    if show_2d {
        state.view_map();
    }
    if export_png {
        let res = export_io::export_stitched_map_png(state, state.game.map_export_markers);
        apply_export_result(state, request, res);
    }
}
