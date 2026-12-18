//! Effect file (`rShader2`, `.mfx`) parsing and technique/pass/cbuffer inspector UI.

use super::shader::ShaderState;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader::{self as mfx, Effect, ObjectBody, ObjectHandle, PassType, Shader};
use eframe::egui::{self, ScrollArea, TextEdit, Ui};
use std::collections::BTreeMap;

/// Decoded pass inside an `.mfx` technique.
#[derive(Debug, Clone)]
pub struct MfxPassInfo {
    /// Pass index within the technique.
    pub index: usize,
    /// Pass name, when present.
    pub name: String,
    /// Resolved vertex, hull, domain, geometry, pixel, compute function names.
    pub stages: [Option<String>; 6],
    /// Resolved blend state name (or index).
    pub blend: String,
    /// Resolved rasterizer state name (or index).
    pub rasterizer: String,
    /// Resolved depth-stencil state name (or index).
    pub depth_stencil: String,
    /// Pass type name from `PASS_TYPES`, when in range.
    pub pass_type: String,
}

/// Decoded technique inside an `.mfx` effect file.
#[derive(Debug, Clone)]
pub struct MfxTechniqueInfo {
    /// Object index in `Effect::objects`.
    pub object_index: usize,
    /// Technique name.
    pub name: String,
    /// Whether `segmentation` bit is set.
    pub segmentation: bool,
    /// Technique passes.
    pub passes: Vec<MfxPassInfo>,
}

/// Parsed `.mfx` inspector model.
#[derive(Debug, Clone)]
pub struct MfxInspect {
    /// Shader version word.
    pub shader_version: u32,
    /// Object kind histogram.
    pub kinds: BTreeMap<String, usize>,
    /// All techniques with their passes.
    pub techniques: Vec<MfxTechniqueInfo>,
    /// Constant buffer summaries `(name, word_count, variable_names)`.
    pub cbuffers: Vec<(String, usize, Vec<String>)>,
    /// Total non-null objects in the effect table.
    pub object_count: usize,
}

/// Parses an `rShader2` (`.mfx`) effect file into [`MfxInspect`].
///
/// # Errors
///
/// Returns an explanation if the file does not read or is an unsupported version.
pub fn parse_mfx(bytes: &[u8]) -> Result<MfxInspect, String> {
    let shader = Shader::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let Some(effect) = shader.effect() else {
        return Err("effect file version has no layout here".to_owned());
    };
    Ok(inspect_effect(effect))
}

fn inspect_effect(effect: &Effect) -> MfxInspect {
    let kinds: BTreeMap<String, usize> = effect
        .kinds()
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v))
        .collect();
    let mut techniques = Vec::new();
    let mut cbuffers = Vec::new();
    let mut object_count = 0;
    for (idx, slot) in effect.objects.iter().enumerate() {
        let Some(obj) = slot.as_ref() else {
            continue;
        };
        object_count += 1;
        let name = obj.name.as_ref().map_or_else(
            || format!("object_{idx}"),
            |t| String::from_utf8_lossy(t.as_bytes()).into_owned(),
        );
        match &obj.body {
            ObjectBody::Technique(tech) => {
                let passes = tech
                    .passes
                    .iter()
                    .enumerate()
                    .map(|(p_idx, tp)| decode_pass(effect, p_idx, tp))
                    .collect();
                techniques.push(MfxTechniqueInfo {
                    object_index: idx,
                    name,
                    segmentation: tech.segmentation,
                    passes,
                });
            }
            ObjectBody::ConstantBuffer(cb) => {
                let vars = cb
                    .variables
                    .iter()
                    .map(|v| {
                        v.name.as_ref().map_or_else(
                            || "<unnamed>".to_owned(),
                            |t| String::from_utf8_lossy(t.as_bytes()).into_owned(),
                        )
                    })
                    .collect();
                cbuffers.push((name, cb.initial_values.len(), vars));
            }
            _ if obj.kind == mfx::TECHNIQUE => {
                if let Ok(raw_passes) = obj.passes() {
                    let passes = raw_passes
                        .into_iter()
                        .enumerate()
                        .map(|(p_idx, pass)| decode_raw_pass(effect, p_idx, &pass, None))
                        .collect();
                    techniques.push(MfxTechniqueInfo {
                        object_index: idx,
                        name,
                        segmentation: false,
                        passes,
                    });
                }
            }
            _ => {}
        }
    }
    MfxInspect {
        shader_version: effect.shader_version,
        kinds,
        techniques,
        cbuffers,
        object_count,
    }
}

fn decode_pass(effect: &Effect, index: usize, tp: &mfx::TechniquePass) -> MfxPassInfo {
    let name = tp
        .name
        .as_ref()
        .map(|t| String::from_utf8_lossy(t.as_bytes()).into_owned());
    decode_raw_pass(effect, index, &tp.pass, name)
}

fn decode_raw_pass(
    effect: &Effect,
    index: usize,
    pass: &mfx::Pass,
    name: Option<String>,
) -> MfxPassInfo {
    let stage_names = pass.stages().map(|handle| {
        if handle == 0 {
            None
        } else {
            Some(resolve_handle_name(effect, handle))
        }
    });
    let indices = pass.state_indices();
    let blend_idx = usize::from(indices.blend);
    let rast_idx = usize::from(indices.rasterizer);
    let ds_idx = usize::from(indices.depth_stencil);
    let name_or = |slot: usize, label: &str| {
        effect
            .object(slot)
            .and_then(|o| o.name.as_ref())
            .map_or_else(
                || format!("{label} #{slot}"),
                |t| String::from_utf8_lossy(t.as_bytes()).into_owned(),
            )
    };
    let pass_type = u8::try_from(pass.technique).map_or_else(
        |_| format!("pass {}", pass.technique),
        |p| PassType(p).to_string(),
    );
    MfxPassInfo {
        index,
        name: name.unwrap_or_else(|| format!("Pass {index}")),
        stages: stage_names,
        blend: name_or(blend_idx, "blend"),
        rasterizer: name_or(rast_idx, "rasterizer"),
        depth_stencil: name_or(ds_idx, "depth_stencil"),
        pass_type,
    }
}

fn resolve_handle_name(effect: &Effect, handle: u32) -> String {
    let obj = effect
        .object_by_handle(handle)
        .ok()
        .or_else(|| effect.object(ObjectHandle(handle).index_usize()));
    obj.and_then(|o| o.name.as_ref()).map_or_else(
        || format!("0x{handle:08x}"),
        |t| String::from_utf8_lossy(t.as_bytes()).into_owned(),
    )
}

/// Renders the `rShader2` (`.mfx`) technique, pass, state, and constant-buffer browser.
pub(super) fn draw_mfx(ui: &mut Ui, mfx: &MfxInspect, shader_state: &mut ShaderState) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!(
            "rShader2 (version {:#x}): {} objects, {} techniques, {} cbuffers",
            mfx.shader_version,
            mfx.object_count,
            mfx.techniques.len(),
            mfx.cbuffers.len()
        ));
        ui.separator();
        ui.label("Filter");
        ui.add(TextEdit::singleline(&mut shader_state.filter).desired_width(180.0))
            .accessible_name("Technique filter");
    });
    ui.horizontal_wrapped(|ui| {
        for (kind, count) in &mfx.kinds {
            ui.weak(format!("{kind}: {count}"));
        }
    });
    ui.separator();
    let q = shader_state.filter.trim().to_lowercase();
    let matching: Vec<(usize, &MfxTechniqueInfo)> = mfx
        .techniques
        .iter()
        .enumerate()
        .filter(|(_, tech)| q.is_empty() || tech.name.to_lowercase().contains(&q))
        .collect();
    ScrollArea::vertical()
        .id_salt("mfx_techniques")
        .max_height(180.0)
        .show(ui, |ui| {
            for &(idx, tech) in &matching {
                let label = format!(
                    "{} ({} passes{})",
                    tech.name,
                    tech.passes.len(),
                    if tech.segmentation { ", segmented" } else { "" }
                );
                if ui
                    .selectable_label(shader_state.selected_technique == idx, label)
                    .clicked()
                {
                    shader_state.selected_technique = idx;
                }
            }
        });
    ui.separator();
    if let Some(tech) = mfx
        .techniques
        .get(shader_state.selected_technique)
        .or_else(|| matching.first().map(|(_, t)| *t))
    {
        draw_mfx_technique_passes(ui, tech);
    }
    if !mfx.cbuffers.is_empty() {
        ui.separator();
        ui.collapsing(format!("Constant Buffers ({})", mfx.cbuffers.len()), |ui| {
            for (name, words, vars) in &mfx.cbuffers {
                ui.label(format!("{name} ({words} words): {}", vars.join(", ")));
            }
        });
    }
}

fn draw_mfx_technique_passes(ui: &mut Ui, tech: &MfxTechniqueInfo) {
    ui.strong(format!(
        "Technique: {} (object #{})",
        tech.name, tech.object_index
    ));
    ScrollArea::both().id_salt("mfx_passes").show(ui, |ui| {
        egui::Grid::new("mfx_pass_grid")
            .striped(true)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                for head in [
                    "Pass",
                    "Type",
                    "VS",
                    "PS",
                    "Blend",
                    "Rasterizer",
                    "DepthStencil",
                ] {
                    ui.strong(head);
                }
                ui.end_row();
                for pass in &tech.passes {
                    ui.monospace(&pass.name);
                    ui.monospace(&pass.pass_type);
                    ui.monospace(pass.stages[0].as_deref().unwrap_or("-"));
                    ui.monospace(pass.stages[4].as_deref().unwrap_or("-"));
                    ui.monospace(&pass.blend);
                    ui.monospace(&pass.rasterizer);
                    ui.monospace(&pass.depth_stencil);
                    ui.end_row();
                }
            });
    });
}
