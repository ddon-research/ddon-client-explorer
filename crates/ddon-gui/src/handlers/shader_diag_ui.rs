//! Egui rendering for 3D scene and `rMaterial` shader diagnostics ([`super::shader_diag`]).

use super::shader::ShaderState;
use super::shader_diag::{
    MaterialShaderDiag, collect_active_materials, diagnose_scene_material, find_root_spkg_entry,
    jump_to_spkg_program, shading_tier_label, spkg_vertex_count,
};
use crate::content::{Records, Selected};
use crate::state::State;
use eframe::egui::{self, ScrollArea, Ui};

/// Renders the 3D/model/stage/NPC/enemy/equipment Shader Diagnostics Inspector pane.
pub fn draw_scene_inspector(state: &mut State, shader_state: &mut ShaderState, ui: &mut Ui) {
    let package_error = match state.records.as_ref() {
        None => Some("no client folder open".to_owned()),
        Some(records) => records.shader_package().err().map(str::to_owned),
    };
    let tier_label = shading_tier_label(state.look.shading_tier);
    ui.strong("3D Material & Shader Diagnostics");
    ui.horizontal_wrapped(|ui| {
        ui.monospace(format!("tier={tier_label}"));
        ui.monospace(format!("shading={:?}", state.look.shading));
        if let Some(err) = &package_error {
            ui.weak(format!(".spkg unavailable: {err}"));
        } else {
            ui.weak("root.spkg loaded");
        }
    });
    ui.separator();

    let diags: Vec<(String, MaterialShaderDiag)> = collect_active_materials(state)
        .into_iter()
        .enumerate()
        .map(|(idx, (source_label, mat))| {
            let diag = diagnose_scene_material(idx, mat, state.look, package_error.as_deref());
            (source_label, diag)
        })
        .collect();
    if diags.is_empty() {
        ui.label("No 3D materials loaded for this view yet (open the 3D tab or wait for build).");
        return;
    }

    ScrollArea::vertical()
        .id_salt("scene_shader_diag")
        .show(ui, |ui| {
            for (idx, (source_label, diag)) in diags.iter().enumerate() {
                let header = if source_label.is_empty() {
                    format!("#{idx} {}", diag.name)
                } else {
                    format!("#{idx} {} ({source_label})", diag.name)
                };
                ui.collapsing(header, |ui| {
                    draw_diag_grid(state, shader_state, ui, idx, diag);
                });
            }
        });
}

/// Resolves and renders `.spkg` & technique diagnostics inside the `rMaterial` Inspector.
pub fn draw_mrl_material_diag(
    state: &mut State,
    shader_state: &mut ShaderState,
    selected: &Selected,
    records: &Records,
    mat_idx: usize,
    ui: &mut Ui,
) {
    let Some(diag) = shader_state
        .mrl_diag_cache
        .resolve_mrl(state.look, selected, records, mat_idx)
    else {
        return;
    };
    ui.strong("Shader Diagnostics");
    draw_diag_grid(state, shader_state, ui, mat_idx, &diag);
}

fn draw_diag_grid(
    state: &mut State,
    shader_state: &mut ShaderState,
    ui: &mut Ui,
    id_salt: usize,
    diag: &MaterialShaderDiag,
) {
    let spkg_entry = find_root_spkg_entry(&state.tree);
    let vs_count = spkg_vertex_count(state);
    let mut jump_program = None;
    egui::Grid::new(("shader_diag_grid", id_salt))
        .striped(true)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            draw_diag_base_rows(ui, diag);
            draw_diag_spkg_row(ui, diag, spkg_entry.is_some(), vs_count, &mut jump_program);
            draw_diag_runtime_rows(ui, diag);
        });
    if let (Some(entry), Some(program_index)) = (spkg_entry, jump_program) {
        jump_to_spkg_program(state, shader_state, entry, program_index);
    }
}

fn draw_diag_base_rows(ui: &mut Ui, diag: &MaterialShaderDiag) {
    ui.strong("Active Tier");
    ui.monospace(shading_tier_label(diag.active_tier));
    ui.end_row();

    ui.strong("MFX Technique");
    ui.monospace(diag.technique.as_deref().unwrap_or("<none>"));
    ui.end_row();

    ui.strong("Family / Shader");
    ui.monospace(format!(
        "{:?} / {:?}",
        diag.technique_family, diag.technique_shader
    ));
    ui.end_row();

    ui.strong("Draw Pass");
    let pass_text = match (diag.draw_pass, diag.draw_pass_name) {
        (Some(p), Some(name)) => format!("{name} ({p})"),
        (Some(p), None) => format!("pass {p}"),
        (None, _) => "<unspecified>".to_owned(),
    };
    ui.monospace(pass_text);
    ui.end_row();

    ui.strong("Blend / Depth / Cull");
    ui.monospace(format!(
        "{:?} | depth_test={} depth_write={} | double_sided={} ({:?})",
        diag.blend_mode, diag.depth.test, diag.depth.write, diag.double_sided, diag.cull_mode
    ));
    ui.end_row();
}

fn draw_diag_spkg_row(
    ui: &mut Ui,
    diag: &MaterialShaderDiag,
    has_spkg: bool,
    vs_count: usize,
    jump_program: &mut Option<usize>,
) {
    if let (Some(gb_vs), Some(gb_ps)) = (diag.gbuffer_vs_index, diag.gbuffer_ps_index) {
        let gb_pass = diag.gbuffer_pass.unwrap_or(1);
        ui.strong(format!("G-Buffer (pass={gb_pass})"));
        ui.push_id("gbuffer_pass", |ui| {
            ui.horizontal_wrapped(|ui| {
                if let Some(gb_id) = diag.gbuffer_shader_id {
                    ui.monospace(format!("{} — id={gb_id:#018x}", diag.status_label()));
                } else {
                    ui.monospace(diag.status_label());
                }
                draw_program_jump_controls(ui, gb_vs, gb_ps, has_spkg, vs_count, jump_program);
            });
        });
        ui.end_row();

        ui.strong("Shading (pass=0)");
        ui.push_id("shading_pass", |ui| {
            match (diag.shader_id, diag.vs_index, diag.ps_index) {
                (Some(id), Some(vs), Some(ps)) => {
                    ui.horizontal_wrapped(|ui| {
                        ui.monospace(format!("{} — id={id:#018x}", diag.status_label()));
                        draw_program_jump_controls(ui, vs, ps, has_spkg, vs_count, jump_program);
                    });
                }
                _ => {
                    ui.monospace(format!("{} — unresolved", diag.status_label()));
                }
            }
        });
        ui.end_row();
        return;
    }

    ui.strong(".spkg Shader");
    match (diag.shader_id, diag.vs_index, diag.ps_index) {
        (Some(id), Some(vs), Some(ps)) => {
            ui.horizontal_wrapped(|ui| {
                ui.monospace(format!("{} — id={id:#018x}", diag.status_label()));
                draw_program_jump_controls(ui, vs, ps, has_spkg, vs_count, jump_program);
            });
        }
        _ => {
            ui.monospace(format!("{} — unresolved", diag.status_label()));
        }
    }
    ui.end_row();
}

fn draw_program_jump_controls(
    ui: &mut Ui,
    vs: u32,
    ps: u32,
    has_spkg: bool,
    vs_count: usize,
    jump_program: &mut Option<usize>,
) {
    if has_spkg {
        if ui
            .button(format!("VS #{vs}"))
            .on_hover_text("Open vertex program in Shader Inspector")
            .clicked()
            && let Ok(vs_idx) = usize::try_from(vs)
        {
            *jump_program = Some(vs_idx);
        }
        if ui
            .button(format!("PS #{ps}"))
            .on_hover_text("Open pixel program in Shader Inspector")
            .clicked()
            && let Ok(ps_idx) = usize::try_from(ps)
        {
            *jump_program = Some(vs_count.saturating_add(ps_idx));
        }
    } else {
        ui.monospace(format!("VS #{vs} / PS #{ps}"));
    }
}

fn draw_diag_runtime_rows(ui: &mut Ui, diag: &MaterialShaderDiag) {
    ui.strong("Output Encode");
    let encode_text = match diag.encode_targets {
        Some(et) => format!("{:?} (encode_targets={et:#x})", diag.output_encode),
        None => format!("{:?}", diag.output_encode),
    };
    ui.monospace(encode_text);
    ui.end_row();

    ui.strong("Vertex Layout");
    let layout_text = match diag.vertex_layout_slots {
        Some(slots) => format!("playout active ({slots} slots)"),
        None => "fallback (vertex_streams)".to_owned(),
    };
    ui.monospace(layout_text);
    ui.end_row();

    ui.strong("Lighting / Samplers");
    let mut tags = Vec::new();
    if let Some(lighting) = &diag.lighting_state {
        tags.push(format!("lighting={lighting}"));
    }
    if diag.uses_matrix_map {
        tags.push("tMatrixMap".to_owned());
    }
    if diag.uses_light_accum {
        tags.push("tLightAccumulationTexture0".to_owned());
    }
    ui.monospace(if tags.is_empty() {
        "none".to_owned()
    } else {
        tags.join(" | ")
    });
    ui.end_row();

    if let Some(reason) = &diag.fallback_reason {
        ui.strong("Fallback Reason");
        ui.label(reason);
        ui.end_row();
    }
}
