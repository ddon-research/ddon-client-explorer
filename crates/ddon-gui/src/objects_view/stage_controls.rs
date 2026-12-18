//! Stage layers, layout/sector pickers, skip details, and picked-instance controls for [`super`].

use super::nav::picked_summary_label;
use super::{apply_export_result, file_list, list_height};
use crate::edit::IoNotice;
use crate::export_io;
use crate::objects::File;
use crate::pick;
use crate::stage_scene::{self, SectorFilter, StageLayoutsState};
use crate::state::{State, Viewing};
use crate::ui::Request;
use ddon_export::stage::Layer;
use eframe::egui::{self, ScrollArea, Ui};

/// The stage's layers, its layout picker, the place picked and the completeness line with each
/// part missing.
pub(super) fn stage_controls(
    state: &mut State,
    id: &str,
    request: &mut Option<Request>,
    ui: &mut Ui,
) {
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
    let next_sector = stage_sectors_ui(stage, ui);
    ui.label(format!("completeness: {}", stage.plan.completeness));
    stage_skip_details_ui(stage, ui);
    let open = picked(stage, ui);
    let picked_idx = stage.picked;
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
    if let Some(filter) = next_sector {
        state.show_stage_sectors(filter);
    }
    if let Some(at) = picked_idx {
        stage_scene::draw_picked_transform_ui(state, at, ui);
    }
    if let Some(entry) = open {
        state.reveal(entry);
        state.select(entry);
    }
}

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

fn stage_sectors_ui(stage: &crate::state::StageView, ui: &mut Ui) -> Option<SectorFilter> {
    if stage.sectors.is_empty() {
        return None;
    }
    let shown = stage
        .sector_choices
        .label(stage.sector_choice_index())
        .unwrap_or("");
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        if let Some(at) = pick::combo(ui, "Sectors", shown, &stage.sector_choices) {
            picked = stage.sector_filter_for_choice(at);
        }
        let btn = if stage.sector_filter == SectorFilter::BaseOnly {
            ui.button("Load High-Res Sectors")
                .clicked()
                .then_some(SectorFilter::All)
        } else {
            ui.button("Base Stage Only")
                .clicked()
                .then_some(SectorFilter::BaseOnly)
        };
        picked = picked.or(btn);
    });
    picked
}

fn stage_skip_details_ui(stage: &crate::state::StageView, ui: &mut Ui) {
    if let Some(summary) = stage.zero_missing_summary() {
        ui.label(summary);
    } else if !stage.plan.lines.is_empty() {
        scroll_lines_header(
            &format!("{} parts missing or not applied", stage.plan.lines.len()),
            "stage lines",
            &stage.plan.lines,
            &[],
            ui,
        );
    }
    let total_other = stage.auxiliary_lines.len() + stage.deferred_lines.len();
    if total_other > 0 {
        scroll_lines_header(
            &format!("Auxiliary & deferred details ({total_other})"),
            "stage auxiliary lines",
            &stage.auxiliary_lines,
            &stage.deferred_lines,
            ui,
        );
    }
}

fn scroll_lines_header(title: &str, salt: &str, first: &[String], second: &[String], ui: &mut Ui) {
    let total = first.len() + second.len();
    egui::CollapsingHeader::new(title)
        .id_salt(salt)
        .show(ui, |ui| {
            let height = ui.spacing().interact_size.y;
            let max_height = list_height(ui, 0.35, 4.0);
            ScrollArea::vertical()
                .id_salt((salt, "list"))
                .max_height(max_height)
                .show_rows(ui, height, total, |ui, range| {
                    for idx in range {
                        if let Some(text) = first.get(idx).or_else(|| second.get(idx - first.len()))
                        {
                            ui.label(text);
                        }
                    }
                });
        });
}

fn picked(stage: &crate::state::StageView, ui: &mut Ui) -> Option<usize> {
    let placed = stage.picked.and_then(|at| stage.plan.placed.get(at))?;
    ui.label(picked_summary_label(
        &placed.name,
        placed.layout.as_deref(),
        placed.record,
    ));
    let files: Vec<File> = stage_scene::placed_with(&stage.plan, placed)
        .map(|file| File {
            label: format!("{} {}", file.layer.name(), file.key),
            entry: file.entry,
        })
        .collect();
    file_list(&files, "picked files", ui)
}
