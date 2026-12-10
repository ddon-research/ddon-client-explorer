//! Map, event, and audio controls rendered for selected objects in `Objects`.

use super::apply_export_result;
use crate::export_io;
use crate::objects::Kind;
use crate::state::{Flat, State};
use crate::ui::Request;
use eframe::egui::Ui;

/// Event bundle export options (`--stage`, `--audio`) and trigger for `Objects -> Events`.
pub(super) fn event_controls(
    state: &mut State,
    id: &str,
    request: &mut Option<Request>,
    ui: &mut Ui,
) {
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
    ui.horizontal_wrapped(|ui| {
        if state.game.flat == Flat::File && ui.button("Show the map in 2D").clicked() {
            show_2d = true;
        }
        ui.checkbox(&mut state.game.map_export_markers, "Markers");
        if ui.button("Export Stitched Map PNG...").clicked() {
            export_png = true;
        }
    });
    if show_2d {
        state.view_map();
    }
    if export_png {
        let res = export_io::export_stitched_map_png(state, state.game.map_export_markers);
        apply_export_result(state, request, res);
    }
}
