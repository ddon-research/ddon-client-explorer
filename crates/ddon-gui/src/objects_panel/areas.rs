//! Area, Land, Field Area, Spot, and Warp inspector with 2D Map focus pin & 3D Stage jumps.

use super::data_areas::AreaWarpDetail;
use crate::objects::Kind;
use crate::state::{MapFocusPin, PendingTabFocus, State};
use eframe::egui::{self, ScrollArea, Ui};

/// Draws the rich Area & Warp panel inside `Pane::ObjectDetails`.
pub(crate) fn show(state: &mut State, detail: &AreaWarpDetail, ui: &mut Ui) {
    ui.heading(&detail.label);
    ui.weak(format!("{} ({})", detail.kind_label, detail.id));
    ui.separator();

    egui::Frame::group(ui.style()).show(ui, |ui| {
        if let Some(area_id) = detail.area_id {
            ui.label(format!("Area ID: {area_id}"));
        }
        if let Some(spot_id) = detail.spot_id {
            ui.label(format!("Spot ID: {spot_id}"));
        }
        if let Some(st) = detail.stage_no {
            ui.label(format!("Stage: st{st:04}"));
        }
        if let Some(map_id) = &detail.map_id {
            ui.label(format!("Field Map: {map_id}"));
        }
        if let (Some(x), Some(y)) = (detail.map_pos_x, detail.map_pos_y) {
            ui.label(format!("Map Coordinates: ({x:.1}, {y:.1})"));
        }
        for line in &detail.extra_lines {
            ui.weak(line);
        }
    });

    ui.separator();
    let (show_2d, open_3d_stage) = show_action_buttons(state, detail, ui);
    if show_2d && state.game.map.is_none() {
        ui.weak("Planning 2D field map...");
    }

    let jump = show_links(detail, ui);
    if let Some(st) = open_3d_stage {
        state.jump_to(Kind::Stage, &st.to_string());
    } else if let Some((kind, id)) = jump {
        state.jump_to(kind, &id);
    }
}

fn show_action_buttons(
    state: &mut State,
    detail: &AreaWarpDetail,
    ui: &mut Ui,
) -> (bool, Option<u32>) {
    let mut show_2d = false;
    let mut open_3d_stage = None;
    ui.horizontal_wrapped(|ui| {
        if let (Some(map_id), Some(x), Some(y)) =
            (&detail.map_id, detail.map_pos_x, detail.map_pos_y)
            && ui.button("Show on 2D Map").clicked()
        {
            let pin = MapFocusPin {
                map_pos_x: x,
                map_pos_y: y,
                label: detail.label.clone(),
            };
            state.focus_area_on_map(map_id.clone(), detail.map_stages.clone(), pin);
            state.game.pending_focus = PendingTabFocus::Picture;
            show_2d = true;
        }
        if let Some(st) = detail.stage_no
            && ui.button("Open in 3D Stage").clicked()
        {
            open_3d_stage = Some(st);
        }
    });
    (show_2d, open_3d_stage)
}

fn show_links(detail: &AreaWarpDetail, ui: &mut Ui) -> Option<(Kind, String)> {
    if detail.linked_areas.is_empty() && detail.linked_stages.is_empty() {
        return None;
    }
    let mut jump = None;
    ui.separator();
    ScrollArea::vertical()
        .id_salt("area_links_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if !detail.linked_areas.is_empty() {
                ui.strong(format!("Areas ({})", detail.linked_areas.len()));
                ui.horizontal_wrapped(|ui| {
                    for (area_id, lbl) in &detail.linked_areas {
                        if ui.button(lbl).clicked() {
                            jump = Some((Kind::Area, format!("area:{area_id}")));
                        }
                    }
                });
            }
            if !detail.linked_stages.is_empty() {
                ui.strong(format!("Stages ({})", detail.linked_stages.len()));
                ui.horizontal_wrapped(|ui| {
                    for (st, map) in &detail.linked_stages {
                        let label = match map {
                            Some(m) => format!("st{st:04} ({m})"),
                            None => format!("st{st:04}"),
                        };
                        if ui.button(label).clicked() {
                            jump = Some((Kind::Stage, st.to_string()));
                        }
                    }
                });
            }
        });
    jump
}
