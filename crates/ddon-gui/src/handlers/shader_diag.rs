//! Native `.spkg` shader binding attachment for 3D glTF/GLB scenes and Inspector shader
//! diagnostics across 3D models, stage/NPC/enemy/equipment previews, and `rMaterial` records.

use super::shader::ShaderState;
pub use super::shader_attach::attach_native_shaders;
use super::shader_attach::{
    collect_material_texture_formats, resolve_with_lambert_fallback, unresolved_fallback_binding,
};
use crate::content::{Records, Selected};
use crate::model3d;
use crate::state::{Asked, InspectorFocus, State};
use crate::tree::Tree;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::index::Held;
use ddon_client::material::{EffectNames, Material as ClientMaterial, MaterialClass};
use ddon_client::shader::PASS_TYPES;
use ddon_export::shader::draw_state_for_material_info;
use ddon_render::plan::{CullMode, PipelineKey, TechniqueShaderKind};
use ddon_render::{
    BlendMode, Look, Material, NativeOutputEncode, NativeSamplerRole, NativeShaderStatus,
    ShadingTier, TechniqueFamily, TechniqueKind,
};
use eframe::egui::{self, ScrollArea, Ui};
use std::collections::BTreeMap;

/// Pure diagnostic readout for one 3D scene material under the active [`Look`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "diagnostic readout flags for depth, culling, skinning, and light accumulation"
)]
pub struct MaterialShaderDiag {
    /// Material index inside the scene or `.mrl` table.
    pub index: usize,
    /// Material display name.
    pub name: String,
    /// Raw MFX technique name, when present.
    pub technique: Option<String>,
    /// High-level MFX technique family.
    pub technique_family: TechniqueFamily,
    /// Resolved Tier-1 WGSL shader family.
    pub technique_shader: TechniqueShaderKind,
    /// Engine draw pass index (`nDraw::PASS_TYPE`), when known.
    pub draw_pass: Option<u8>,
    /// Resolved `nDraw::PASS_TYPE` name, when in range.
    pub draw_pass_name: Option<&'static str>,
    /// Resolved hardware blend mode.
    pub blend_mode: BlendMode,
    /// Depth comparison enabled.
    pub depth_test: bool,
    /// Depth write enabled.
    pub depth_write: bool,
    /// Double-sided material or override active.
    pub double_sided: bool,
    /// Effective face culling mode.
    pub cull_mode: CullMode,
    /// Active shading tier from [`Look::shading_tier`].
    pub active_tier: ShadingTier,
    /// Resolved 64-bit `sShader2::calcShaderID` hash when known.
    pub shader_id: Option<u64>,
    /// Resolved vertex program index in `.spkg`, when known.
    pub vs_index: Option<u32>,
    /// Resolved pixel program index in `.spkg`, when known.
    pub ps_index: Option<u32>,
    /// Short execution status label (`"Active"`, `"Ready"`, `"Fallback"`, or `"Unbound"`).
    pub status_label: &'static str,
    /// Diagnostic reason whenever `NativeSpkg` falls back to Tier-1 `TechniqueMapped`.
    pub fallback_reason: Option<String>,
    /// Post-pixel-shader color target encoding mode (`Raw`, `Srgb0x5`, `SrgbRcRgb0x6`, `SrgbRrRgbI0x7`).
    pub output_encode: NativeOutputEncode,
    /// Active `SHADER::playout` co-packed vertex slot count, or `None` when using `vertex_streams` fallback.
    pub vertex_layout_slots: Option<usize>,
    /// Whether the bound shader samples `tMatrixMap` for GPU skinning.
    pub uses_matrix_map: bool,
    /// Whether the bound shader samples `tLightAccumulationTexture0` (Light Pre-Pass).
    pub uses_light_accum: bool,
    /// Resolved lighting state label when known (`Forward`, `Deferred(...)`).
    pub lighting_state: Option<String>,
    /// Resolved `encode_targets` mask when known.
    pub encode_targets: Option<u32>,
}

const fn encode_targets_of(encode: NativeOutputEncode) -> u32 {
    match encode {
        NativeOutputEncode::Raw => 0x0,
        NativeOutputEncode::Srgb0x5 => 0x5,
        NativeOutputEncode::SrgbRcRgb0x6 => 0x6,
        NativeOutputEncode::SrgbRrRgbI0x7 => 0x7,
    }
}

/// Computes pure [`MaterialShaderDiag`] diagnostics for a 3D [`Material`] under `look` and an
/// optional client `.spkg` package error (`package_error`).
#[must_use]
pub fn diagnose_scene_material(
    index: usize,
    material: &Material,
    look: Look,
    package_error: Option<&str>,
) -> MaterialShaderDiag {
    let key = PipelineKey::from_material(material, look.double_sided_override);
    let blend_mode = PipelineKey::resolve_blend(material);
    let draw_pass_name = material
        .draw_pass
        .and_then(|p| PASS_TYPES.get(usize::from(p)).copied());
    let (shader_id, vs_index, ps_index, status_label, fallback_reason) =
        resolve_native_status(material, look, package_error);
    let binding = material.native_shader.as_ref();
    let output_encode = binding.map_or(NativeOutputEncode::Raw, |b| b.output_encode);
    let vertex_layout_slots = binding
        .and_then(|b| b.vertex_layout.as_ref())
        .filter(|l| !l.slots.is_empty())
        .map(|l| l.slots.len());
    let uses_matrix_map = binding.is_some_and(|b| {
        b.sampler_roles
            .values()
            .any(|r| matches!(r, NativeSamplerRole::MatrixMap))
    });
    let uses_light_accum = binding.is_some_and(|b| {
        b.sampler_roles
            .values()
            .any(|r| matches!(r, NativeSamplerRole::LightAccumulation0))
    });
    let resolved_bound = shader_id.is_some();
    let encode_targets = resolved_bound.then_some(encode_targets_of(output_encode));
    let lighting_state = resolved_bound.then(|| {
        if uses_light_accum
            || fallback_reason
                .as_deref()
                .is_some_and(|r| r.contains("Deferred"))
        {
            "Deferred".to_owned()
        } else {
            "Forward".to_owned()
        }
    });
    MaterialShaderDiag {
        index,
        name: material
            .name
            .clone()
            .unwrap_or_else(|| format!("Material #{index}")),
        technique: material.technique.clone(),
        technique_family: material.technique_family,
        technique_shader: key.technique_shader,
        draw_pass: material.draw_pass,
        draw_pass_name,
        blend_mode,
        depth_test: key.depth_test,
        depth_write: key.depth_write,
        double_sided: key.is_double_sided(),
        cull_mode: key.cull_mode,
        active_tier: look.shading_tier,
        shader_id,
        vs_index,
        ps_index,
        status_label,
        fallback_reason,
        output_encode,
        vertex_layout_slots,
        uses_matrix_map,
        uses_light_accum,
        lighting_state,
        encode_targets,
    }
}

fn resolve_native_status(
    material: &Material,
    look: Look,
    package_error: Option<&str>,
) -> (
    Option<u64>,
    Option<u32>,
    Option<u32>,
    &'static str,
    Option<String>,
) {
    match material.native_shader_status() {
        NativeShaderStatus::Ready {
            shader_id,
            vs_index,
            ps_index,
        } => (
            Some(shader_id),
            Some(vs_index),
            Some(ps_index),
            if look.shading_tier == ShadingTier::NativeSpkg {
                "Active"
            } else {
                "Ready"
            },
            None,
        ),
        NativeShaderStatus::Fallback {
            shader_id,
            vs_index,
            ps_index,
            reason,
        } => {
            let resolved = (shader_id != 0).then_some(shader_id);
            let vs = resolved.map(|_| vs_index);
            let ps = resolved.map(|_| ps_index);
            (resolved, vs, ps, "Fallback", Some(reason))
        }
        NativeShaderStatus::Unbound => {
            let reason = if let Some(err) = package_error {
                err.to_owned()
            } else if material.technique.is_none() {
                "material carries no MFX technique metadata".to_owned()
            } else {
                "no native .spkg shader binding attached".to_owned()
            };
            (None, None, None, "Unbound", Some(reason))
        }
    }
}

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

fn collect_active_materials(state: &State) -> Vec<(String, &Material)> {
    if let Some(stage) = state.game.stage_shown() {
        if let Some(instanced) = &stage.instanced {
            let mut out = Vec::new();
            for (proto_idx, proto) in instanced.prototypes.iter().enumerate() {
                if let Some(scene) = proto {
                    let prefix = format!("proto {proto_idx}");
                    for mat in &scene.materials {
                        out.push((prefix.clone(), mat));
                    }
                }
            }
            if !out.is_empty() {
                return out;
            }
        }
        if let Some(Ok(mesh)) = &stage.mesh {
            return mesh
                .scene
                .materials
                .iter()
                .map(|m| (String::new(), m))
                .collect();
        }
        return Vec::new();
    }
    if let Asked::Built(Some(Ok(mesh))) = &state.mesh {
        return mesh
            .scene
            .materials
            .iter()
            .map(|m| (String::new(), m))
            .collect();
    }
    Vec::new()
}

/// Cached `rMaterial` shader diagnostics scoped by `(SelectionKey, spkg_id, effect_gen)`
/// and keyed per `(mat_idx, shading_tier, double_sided_override)`.
#[derive(Default)]
pub struct ShaderDiagCache {
    scope: Option<(super::SelectionKey, Option<u64>, Option<u64>)>,
    entries: BTreeMap<(usize, &'static str, bool), MaterialShaderDiag>,
}

impl ShaderDiagCache {
    /// Clears any cached material diagnostics.
    pub fn clear(&mut self) {
        self.scope = None;
        self.entries.clear();
    }

    /// Number of cached material diagnostics for the active selection/records scope.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no material diagnostics are currently cached.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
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
    let scope = (
        super::SelectionKey::of(selected),
        records.spkg_id(),
        records.effect_id(),
    );
    if shader_state.mrl_diag_cache.scope.as_ref() != Some(&scope) {
        shader_state.mrl_diag_cache.scope = Some(scope);
        shader_state.mrl_diag_cache.entries.clear();
    }
    let entry_key = (
        mat_idx,
        shading_tier_label(state.look.shading_tier),
        state.look.double_sided_override,
    );
    let diag = if let Some(cached) = shader_state.mrl_diag_cache.entries.get(&entry_key) {
        cached.clone()
    } else {
        let Some(computed) = build_mrl_material_diag(state.look, selected, records, mat_idx) else {
            return;
        };
        shader_state
            .mrl_diag_cache
            .entries
            .insert(entry_key, computed.clone());
        computed
    };
    ui.strong("Shader Diagnostics");
    draw_diag_grid(state, shader_state, ui, mat_idx, &diag);
}

fn build_mrl_material_diag(
    look: Look,
    selected: &Selected,
    records: &Records,
    mat_idx: usize,
) -> Option<MaterialShaderDiag> {
    let Ok(bytes) = &selected.bytes else {
        return None;
    };
    let Ok(ClientMaterial::V34(mats)) = ClientMaterial::read(bytes, Layout::Pc) else {
        return None;
    };
    let info = mats.materials.get(mat_idx)?;
    let effect = records.effect();
    let names = effect.map(EffectNames::new);
    let named = names.as_ref().and_then(|n| mats.named(mat_idx, n).ok());
    let technique = named.as_ref().and_then(|n| match &n.class {
        MaterialClass::Named(c) => Some(c.technique.clone()),
        MaterialClass::Unnamed(_) => None,
    });
    let technique_kind = technique
        .as_deref()
        .map_or(TechniqueKind::Unknown, TechniqueKind::of);
    let technique_family = technique_kind.family();
    let mut render_mat = Material {
        name: Some(format!("Material #{mat_idx}")),
        technique: technique.clone(),
        technique_kind,
        technique_family,
        draw_pass: Some(info.draw_pass),
        ..Material::default()
    };
    let package_error = records.shader_package().err().map(str::to_owned);
    let mut resolved_lighting = None;
    let mut resolved_encode = None;
    if let (Some(fx), Ok(pkg), Some(named_mat), Some(tech)) = (
        effect,
        records.shader_package(),
        named.as_ref(),
        technique.as_deref(),
    ) {
        let mut tex_cache = BTreeMap::new();
        let texture_formats = collect_material_texture_formats(
            records,
            selected.own_archive(),
            named_mat,
            &mut tex_cache,
        );
        let mut draw_state = draw_state_for_material_info(info, 0, 0x6);
        match resolve_with_lambert_fallback(
            fx,
            pkg,
            tech,
            named_mat,
            &mut draw_state,
            &texture_formats,
        ) {
            Ok(resolved) => {
                resolved_lighting = Some(format!("{:?}", draw_state.lighting));
                resolved_encode = Some(draw_state.encode_targets);
                render_mat.native_shader = Some(model3d::to_native_shader_binding(
                    &resolved,
                    &BTreeMap::new(),
                ));
            }
            Err(err) => {
                render_mat.native_shader = Some(unresolved_fallback_binding(
                    tech,
                    info.draw_pass,
                    err.to_string(),
                ));
            }
        }
    }
    let mut diag = diagnose_scene_material(mat_idx, &render_mat, look, package_error.as_deref());
    if let Some(lighting) = resolved_lighting {
        diag.lighting_state = Some(lighting);
    }
    if let Some(enc) = resolved_encode {
        diag.encode_targets = Some(enc);
    }
    Some(diag)
}

fn find_root_spkg_entry(tree: &Tree) -> Option<usize> {
    let is_spkg = |e: &crate::tree::Entry| e.class == "rShaderPackage";
    let is_root_loose = |e: &crate::tree::Entry, suffix: &str| matches!(&e.held, Held::Loose(name) if name.replace('\\', "/").eq_ignore_ascii_case(suffix));
    tree.entries
        .iter()
        .position(|e| {
            is_spkg(e)
                && (is_root_loose(e, "sa/dx9/root/sc/dx9/root.spkg")
                    || is_root_loose(e, "sc/dx9/root.spkg")
                    || e.path
                        .replace('\\', "/")
                        .eq_ignore_ascii_case("sc/dx9/root"))
        })
        .or_else(|| {
            tree.entries
                .iter()
                .position(|e| is_spkg(e) && e.path.to_ascii_lowercase().contains("root"))
        })
        .or_else(|| tree.entries.iter().position(is_spkg))
}

fn spkg_vertex_count(state: &State) -> usize {
    state
        .records
        .as_ref()
        .and_then(|r| r.shader_package().ok())
        .and_then(|p| p.package())
        .map_or(0, |p| p.vertex.len())
}

fn jump_to_spkg_program(
    state: &mut State,
    shader_state: &mut ShaderState,
    spkg_entry: usize,
    program_index: usize,
) {
    let target = state.tree.entry(spkg_entry).map(|entry| {
        let archive = entry.archive.map_or_else(
            || crate::state::LOOSE.to_owned(),
            |idx| state.tree.archives.get(idx).cloned().unwrap_or_default(),
        );
        (archive, entry.path.clone())
    });
    shader_state.open_program_in_spkg(target, program_index);
    state.game.open_inspector = InspectorFocus::Activate;
    state.reveal(spkg_entry);
    state.select(spkg_entry);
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
        diag.blend_mode, diag.depth_test, diag.depth_write, diag.double_sided, diag.cull_mode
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
    ui.strong(".spkg Shader");
    match (diag.shader_id, diag.vs_index, diag.ps_index) {
        (Some(id), Some(vs), Some(ps)) => {
            ui.horizontal_wrapped(|ui| {
                ui.monospace(format!("{} — id={id:#018x}", diag.status_label));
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
            });
        }
        _ => {
            ui.monospace(format!("{} — unresolved", diag.status_label));
        }
    }
    ui.end_row();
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

/// Display label for [`ShadingTier`].
#[must_use]
pub const fn shading_tier_label(tier: ShadingTier) -> &'static str {
    match tier {
        ShadingTier::Standard => "Standard",
        ShadingTier::TechniqueMapped => "Technique-Mapped",
        ShadingTier::NativeSpkg => "Native SPKG",
    }
}
