//! Egui rendering for the `rMaterial` (`.mrl`) inspector pane ([`super::material`]).

use super::jump_to_key;
use super::material::{
    MaterialEditAction, MaterialEntry, MaterialInspect, MaterialState, TextureSlot,
    apply_edit_action,
};
use super::material_edit::{is_color_constant, is_integer_constant, texture_table_choices};
use crate::pick::{self, Choices};
use crate::state::State;
use crate::ux::{ErrorBanner, Severity};
use ddon_client::deps::ResourceKey;
use eframe::egui::{self, ScrollArea, Ui};
use std::collections::BTreeMap;

/// Draws the material inspector pane for `rMaterial`.
pub fn tab(
    state: &mut State,
    mat_state: &mut MaterialState,
    shader_state: &mut super::shader::ShaderState,
    ui: &mut Ui,
) {
    let (Some(selected), Some(records)) = (state.selected.clone(), state.records.clone()) else {
        ui.label("No record selected");
        return;
    };
    mat_state.ensure(&selected, &records);
    let mut parsed = match &mat_state.parsed {
        None => return drop(ui.spinner()),
        Some(Err(why)) => {
            ErrorBanner::show(ui, Severity::Error, &format!("Material refused: {why}"));
            return;
        }
        Some(Ok(parsed)) => parsed.clone(),
    };
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!(
            "rMaterial (shader_version {:#x}): {} materials, {} textures",
            parsed.shader_version,
            parsed.materials.len(),
            parsed.texture_table.len()
        ));
        if !parsed.has_effect {
            ui.weak("(no DDOShaderPackage.mfx in client — showing raw slots)");
        }
    });
    if let Some(err) = &mat_state.edit_error {
        ErrorBanner::show(ui, Severity::Error, err);
    }
    ui.separator();
    let mut jump: Option<ResourceKey> = None;
    let mut edit_action: Option<MaterialEditAction> = None;
    draw_texture_table(ui, &parsed, mat_state, &mut jump, &mut edit_action);
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        for mat in &parsed.materials {
            let label = format!(
                "#{} {} ({:#010x})",
                mat.index, mat.class_label, mat.name_hash
            );
            if ui
                .selectable_label(mat_state.selected_material == mat.index, label)
                .clicked()
            {
                mat_state.selected_material = mat.index;
            }
        }
    });
    ui.separator();
    let choices = texture_table_choices(&parsed);
    let mat_idx = mat_state.selected_material;
    let target = if mat_idx < parsed.materials.len() {
        mat_idx
    } else {
        0
    };
    if let Some(mat) = parsed.materials.get_mut(target) {
        let diag_idx = mat.index;
        ScrollArea::vertical()
            .id_salt("material_detail")
            .show(ui, |ui| {
                draw_material_entry(ui, mat, &choices, &mut jump, &mut edit_action);
                ui.separator();
                super::shader_diag::draw_mrl_material_diag(
                    state,
                    shader_state,
                    &selected,
                    &records,
                    diag_idx,
                    ui,
                );
            });
    }
    mat_state.parsed = Some(Ok(parsed));
    if let Some(action) = edit_action {
        apply_edit_action(state, mat_state, &selected, &records, mat_idx, action);
    }
    if let Some(key) = jump {
        let _ = jump_to_key(state, &key);
    }
}

fn draw_texture_table(
    ui: &mut Ui,
    parsed: &MaterialInspect,
    mat_state: &mut MaterialState,
    jump: &mut Option<ResourceKey>,
    action: &mut Option<MaterialEditAction>,
) {
    ui.collapsing(
        format!("Texture Table ({})", parsed.texture_table.len()),
        |ui| {
            for (idx, slot) in parsed.texture_table.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.monospace(&slot.slot);
                    if !slot.value.starts_with("LUT ")
                        && let Some(draft) = mat_state.texture_draft_mut(idx)
                    {
                        let resp = ui
                            .add(egui::TextEdit::singleline(draft).desired_width(240.0))
                            .accessible_name(format!("Texture path {}", slot.slot));
                        let enter =
                            resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if (enter || ui.small_button("Apply").clicked()) && *draft != slot.value {
                            *action = Some(MaterialEditAction::TextureTablePath {
                                tex_idx: idx,
                                path: draft.clone(),
                            });
                        }
                    } else {
                        ui.monospace(&slot.value);
                    }
                    if let Some(target) = &slot.jump
                        && ui.button(format!("Jump -> {}", target.label)).clicked()
                    {
                        *jump = Some(target.key.clone());
                    }
                });
            }
        },
    );
}

fn draw_material_entry(
    ui: &mut Ui,
    mat: &mut MaterialEntry,
    table_choices: &[String],
    jump: &mut Option<ResourceKey>,
    action: &mut Option<MaterialEditAction>,
) {
    ui.strong(format!(
        "Material #{}: {} (id={}, hash={:#010x})",
        mat.index, mat.class_label, mat.id, mat.name_hash
    ));
    ui.horizontal_wrapped(|ui| {
        ui.monospace(format!("pass={}", mat.draw_pass));
        ui.monospace(format!("layer={}", mat.layer_id));
        if !mat.flags.is_empty() {
            ui.label(format!("flags: {}", mat.flags.join(", ")));
        }
    });
    ui.separator();
    draw_render_states(ui, mat, action);
    ui.separator();
    draw_texture_slots(ui, &mat.textures, table_choices, jump, action);
    ui.separator();
    draw_constants(ui, &mut mat.constants, action);
    if !mat.functions.is_empty() {
        ui.separator();
        ui.collapsing(
            format!("Function Switches ({})", mat.functions.len()),
            |ui| {
                for (k, v) in &mat.functions {
                    ui.monospace(format!("{k} = {v}"));
                }
            },
        );
    }
    if !mat.samplers.is_empty() {
        ui.collapsing(format!("Samplers ({})", mat.samplers.len()), |ui| {
            for (k, v) in &mat.samplers {
                ui.monospace(format!("{k} = {v}"));
            }
        });
    }
}

fn draw_render_states(
    ui: &mut Ui,
    mat: &mut MaterialEntry,
    action: &mut Option<MaterialEditAction>,
) {
    ui.strong("Render States");
    egui::Grid::new("mat_render_states")
        .striped(true)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            ui.strong("Blend");
            ui.monospace(&mat.blend.name);
            ui.label(&mat.blend.summary);
            ui.end_row();
            ui.strong("Rasterizer / Cull");
            ui.monospace(&mat.rasterizer.name);
            ui.label(&mat.rasterizer.summary);
            ui.end_row();
            ui.strong("Depth / Stencil");
            ui.monospace(&mat.depth_stencil.name);
            ui.label(&mat.depth_stencil.summary);
            ui.end_row();
            ui.strong("Blend Factor");
            let mut changed = false;
            let mut stopped = false;
            ui.horizontal(|ui| {
                if ui
                    .color_edit_button_rgba_unmultiplied(&mut mat.blend_factor)
                    .changed()
                {
                    changed = true;
                    stopped = true;
                }
                for channel in &mut mat.blend_factor {
                    let resp = ui.add(egui::DragValue::new(channel).speed(0.01).range(0.0..=1.0));
                    if resp.changed() {
                        changed = true;
                    }
                    if resp.drag_stopped() || resp.lost_focus() {
                        stopped = true;
                    }
                }
            });
            ui.end_row();
            if changed {
                *action = Some(MaterialEditAction::BlendFactor {
                    rgba: mat.blend_factor,
                    stage: stopped,
                });
            }
        });
}

fn draw_texture_slots(
    ui: &mut Ui,
    textures: &[TextureSlot],
    table_choices: &[String],
    jump: &mut Option<ResourceKey>,
    action: &mut Option<MaterialEditAction>,
) {
    ui.strong(format!("Texture Slots ({})", textures.len()));
    if textures.is_empty() {
        ui.weak("No texture slots bound");
        return;
    }
    let choices = Choices::new(table_choices.to_vec());
    egui::Grid::new("mat_textures")
        .striped(true)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            for slot in textures {
                ui.monospace(&slot.slot);
                if let Some(at) = pick::combo(ui, &slot.slot, &slot.value, &choices) {
                    *action = Some(MaterialEditAction::TextureSlot {
                        slot_name: slot.slot.clone(),
                        table_value: u32::try_from(at).unwrap_or(0),
                        stage: true,
                    });
                }
                if let Some(target) = &slot.jump
                    && ui.button(format!("Jump -> {}", target.label)).clicked()
                {
                    *jump = Some(target.key.clone());
                }
                ui.end_row();
            }
        });
}

fn draw_constants(
    ui: &mut Ui,
    constants: &mut BTreeMap<String, Vec<f32>>,
    action: &mut Option<MaterialEditAction>,
) {
    ui.strong(format!("Scalar & Vector Parameters ({})", constants.len()));
    if constants.is_empty() {
        ui.weak("No constant buffer parameters");
        return;
    }
    egui::Grid::new("mat_constants")
        .striped(true)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            for (name, values) in constants {
                ui.monospace(name.as_str());
                let mut changed = false;
                let mut stopped = false;
                let is_color = is_color_constant(name, values);
                let is_int = is_integer_constant(name, values);
                ui.horizontal(|ui| {
                    if is_color {
                        let mut rgba = [values[0], values[1], values[2], values[3]];
                        if ui.color_edit_button_rgba_unmultiplied(&mut rgba).changed() {
                            values.copy_from_slice(&rgba);
                            changed = true;
                            stopped = true;
                        }
                    }
                    for v in values.iter_mut() {
                        let speed = if is_int { 1.0 } else { 0.01 };
                        let resp = ui.add(egui::DragValue::new(v).speed(speed));
                        if is_int && resp.changed() {
                            *v = v.round();
                        }
                        if resp.changed() {
                            changed = true;
                        }
                        if resp.drag_stopped() || resp.lost_focus() {
                            stopped = true;
                        }
                    }
                });
                ui.end_row();
                if changed {
                    *action = Some(MaterialEditAction::Constant {
                        name: name.clone(),
                        values: values.clone(),
                        stage: stopped,
                    });
                }
            }
        });
}
