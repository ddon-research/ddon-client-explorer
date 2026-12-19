//! Native `.spkg` shader binding attachment for 3D glTF/GLB scenes and Inspector shader
//! diagnostics across 3D models, stage/NPC/enemy/equipment previews, and `rMaterial` records.

use super::shader::ShaderState;
pub use super::shader_attach::attach_native_shaders;
use super::shader_attach::{cached_tex_format, unresolved_fallback_binding};
pub use super::shader_diag_ui::{draw_mrl_material_diag, draw_scene_inspector};
use crate::content::{Records, Selected};
use crate::model3d;
use crate::state::{Asked, InspectorFocus, State};
use crate::tree::Tree;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::index::Held;
use ddon_client::material::{EffectNames, Material as ClientMaterial, MaterialClass};
use ddon_client::shader::PassType;
use ddon_export::shader::{SpkgPassKind, draw_state_for_material_info, probe_spkg_binding};
use ddon_render::plan::{CullMode, PipelineKey, TechniqueShaderKind};
use ddon_render::{
    BlendMode, DepthState, Look, Material, NativeOutputEncode, NativePassKind, NativeSamplerRole,
    NativeShaderStatus, ShadingTier, TechniqueFamily, TechniqueKind,
};
use std::collections::BTreeMap;

/// Pure diagnostic readout for one 3D scene material under the active [`Look`].
#[derive(Clone, Debug, PartialEq, Eq)]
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
    /// Depth buffer comparison and write enables.
    pub depth: DepthState,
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
    /// Paired G-buffer pass 64-bit `sShader2::calcShaderID` hash for light pre-pass materials.
    pub gbuffer_shader_id: Option<u64>,
    /// Paired G-buffer pass vertex program index in `.spkg`.
    pub gbuffer_vs_index: Option<u32>,
    /// Paired G-buffer pass pixel program index in `.spkg`.
    pub gbuffer_ps_index: Option<u32>,
    /// Paired G-buffer technique pass index (`1` for 1-RT, `2` for 2-RT MRT).
    pub gbuffer_pass: Option<u8>,
    /// Structured native shader execution status.
    pub status: NativeShaderStatus,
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

impl MaterialShaderDiag {
    /// Short execution status label (`"Active"`, `"Ready"`, `"Fallback"`, or `"Unbound"`).
    #[must_use]
    pub const fn status_label(&self) -> &'static str {
        self.status.tier_label(self.active_tier)
    }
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
    let draw_pass_name = material.draw_pass.and_then(|p| PassType(p).name());
    let (shader_id, vs_index, ps_index, status, fallback_reason) =
        resolve_native_status(material, package_error);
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
    let is_lpp =
        binding.is_some_and(|b| matches!(b.pass_kind, NativePassKind::LightPrePass { .. }));
    let lighting_state = resolved_bound.then(|| {
        if is_lpp
            || uses_light_accum
            || fallback_reason
                .as_deref()
                .is_some_and(|r| r.contains("Deferred"))
        {
            "Deferred".to_owned()
        } else {
            "Forward".to_owned()
        }
    });
    let (gbuffer_shader_id, gbuffer_vs_index, gbuffer_ps_index, gbuffer_pass) =
        binding.map_or((None, None, None, None), |b| {
            let pass_num = match b.pass_kind {
                NativePassKind::LightPrePass { gbuffer_pass, .. } => Some(gbuffer_pass),
                NativePassKind::Forward => None,
            };
            match b.gbuffer_pass.as_deref() {
                Some(gb) => (
                    Some(gb.shader_id),
                    Some(gb.vs_index),
                    Some(gb.ps_index),
                    pass_num.or(gb.draw_pass),
                ),
                None => (None, None, None, None),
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
        depth: key.depth,
        double_sided: key.is_double_sided(),
        cull_mode: key.cull_mode,
        active_tier: look.shading_tier,
        shader_id,
        vs_index,
        ps_index,
        gbuffer_shader_id,
        gbuffer_vs_index,
        gbuffer_ps_index,
        gbuffer_pass,
        status,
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
    package_error: Option<&str>,
) -> (
    Option<u64>,
    Option<u32>,
    Option<u32>,
    NativeShaderStatus,
    Option<String>,
) {
    let status = material.native_shader_status();
    match &status {
        NativeShaderStatus::Ready {
            shader_id,
            vs_index,
            ps_index,
        } => (
            Some(*shader_id),
            Some(*vs_index),
            Some(*ps_index),
            status,
            None,
        ),
        NativeShaderStatus::Fallback {
            shader_id,
            vs_index,
            ps_index,
            reason,
        } => {
            let resolved = (*shader_id != 0).then_some(*shader_id);
            let vs = resolved.map(|_| *vs_index);
            let ps = resolved.map(|_| *ps_index);
            let reason = reason.clone();
            (resolved, vs, ps, status, Some(reason))
        }
        NativeShaderStatus::Unbound => {
            let reason = if let Some(err) = package_error {
                err.to_owned()
            } else if material.technique.is_none() {
                "material carries no MFX technique metadata".to_owned()
            } else {
                "no native .spkg shader binding attached".to_owned()
            };
            (None, None, None, status, Some(reason))
        }
    }
}

pub(super) fn collect_active_materials(state: &State) -> Vec<(String, &Material)> {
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

    pub(super) fn resolve_mrl(
        &mut self,
        look: Look,
        selected: &Selected,
        records: &Records,
        mat_idx: usize,
    ) -> Option<MaterialShaderDiag> {
        let scope = (
            super::SelectionKey::of(selected),
            records.spkg_id(),
            records.effect_id(),
        );
        if self.scope.as_ref() != Some(&scope) {
            self.scope = Some(scope);
            self.entries.clear();
        }
        let entry_key = (
            mat_idx,
            shading_tier_label(look.shading_tier),
            look.double_sided_override,
        );
        if let Some(cached) = self.entries.get(&entry_key) {
            return Some(cached.clone());
        }
        let computed = build_mrl_material_diag(look, selected, records, mat_idx)?;
        self.entries.insert(entry_key, computed.clone());
        Some(computed)
    }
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
    let mut resolved_gbuffer = None;
    if let (Some(fx), Ok(pkg), Some(named_mat), Some(tech)) = (
        effect,
        records.shader_package(),
        named.as_ref(),
        technique.as_deref(),
    ) {
        let mut tex_cache = BTreeMap::new();
        let mut draw_state = draw_state_for_material_info(info, 0, 0x6);
        let own_archive = selected.own_archive();
        match probe_spkg_binding(fx, pkg, tech, named_mat, &mut draw_state, |path| {
            cached_tex_format(records, own_archive, path, &mut tex_cache)
        }) {
            Ok(resolved) => {
                resolved_lighting = Some(format!("{:?}", draw_state.lighting));
                resolved_encode = Some(draw_state.encode_targets);
                if let Some(gb) = resolved.gbuffer_pass.as_deref() {
                    let pass_num = match resolved.pass_kind {
                        SpkgPassKind::LightPrePass { gbuffer_pass, .. } => Some(gbuffer_pass),
                        SpkgPassKind::Forward => Some(gb.draw_pass),
                    };
                    resolved_gbuffer = Some((gb.shader_id, gb.vs_index, gb.ps_index, pass_num));
                }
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
    if let Some((gb_id, gb_vs, gb_ps, gb_pass)) = resolved_gbuffer {
        diag.gbuffer_shader_id = Some(gb_id);
        diag.gbuffer_vs_index = Some(gb_vs);
        diag.gbuffer_ps_index = Some(gb_ps);
        diag.gbuffer_pass = gb_pass;
    }
    Some(diag)
}

pub(super) fn find_root_spkg_entry(tree: &Tree) -> Option<usize> {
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

pub(super) fn spkg_vertex_count(state: &State) -> usize {
    state
        .records
        .as_ref()
        .and_then(|r| r.shader_package().ok())
        .and_then(|p| p.package())
        .map_or(0, |p| p.vertex.len())
}

pub(super) fn jump_to_spkg_program(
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

/// Display label for [`ShadingTier`].
#[must_use]
pub const fn shading_tier_label(tier: ShadingTier) -> &'static str {
    match tier {
        ShadingTier::Standard => "Standard",
        ShadingTier::TechniqueMapped => "Technique-Mapped",
        ShadingTier::NativeSpkg => "Native SPKG",
    }
}
