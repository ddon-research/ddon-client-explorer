//! Native `.spkg` shader binding attachment for 3D glTF/GLB scenes and Inspector shader
//! diagnostics across 3D models, stage/NPC/enemy/equipment previews, and `rMaterial` records.

use crate::content::{Records, Selected};
use crate::model3d;
use crate::state::{Asked, State};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::material::{
    EffectNames, Material as ClientMaterial, MaterialClass, NamedMaterial,
};
use ddon_client::shader::{Effect, PASS_TYPES};
use ddon_client::shader_package::ShaderPackage;
use ddon_client::shader_package::key::{
    AlphaTest, AmbientMask, ColorSpace, Dissolve, DrawState, Fog, Instancing, Lambert, Lighting,
    Placement,
};
use ddon_export::shader::{
    ResolveSpkgError, TechniqueSelector, draw_state_for_material_info, resolve_spkg_binding,
};
use ddon_render::plan::{CullMode, PipelineKey, TechniqueShaderKind};
use ddon_render::{
    BlendMode, Look, Material, MatrixRegisterSlots, NativeShaderBinding, NativeShaderStatus, Scene,
    ShadingTier, TechniqueFamily, TechniqueKind,
};
use eframe::egui::{self, ScrollArea, Ui};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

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
        };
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
    }
}

/// Resolves and attaches [`NativeShaderBinding`] entries onto `scene.materials` from `gltf_bytes`
/// (`extras.ddon.states` + `extras.draw` + `extras.alphatest`) using cached `records.effect()` and
/// `records.shader_package()`.
pub fn attach_native_shaders(scene: &mut Scene, gltf_bytes: &[u8], records: &Records) {
    if scene.materials.is_empty() {
        return;
    }
    let Some(effect) = records.effect() else {
        return;
    };
    let Ok(package) = records.shader_package() else {
        return;
    };
    let Some(gltf_json) = extract_gltf_json(gltf_bytes) else {
        return;
    };
    let Some(gltf_materials) = gltf_json.get("materials").and_then(Value::as_array) else {
        return;
    };
    let ordered = collect_ordered_materials(&gltf_json, gltf_materials.len());
    for (mat_idx, scene_mat) in scene.materials.iter_mut().enumerate() {
        let Some((gltf_idx, inputlayout)) = ordered
            .get(mat_idx)
            .copied()
            .or_else(|| find_by_name(gltf_materials, scene_mat.name.as_deref()))
        else {
            continue;
        };
        let Some(gltf_mat) = gltf_materials.get(gltf_idx) else {
            continue;
        };
        attach_one_material(scene_mat, gltf_mat, inputlayout, effect, package);
    }
}

fn attach_one_material(
    scene_mat: &mut Material,
    gltf_mat: &Value,
    inputlayout: u32,
    effect: &Effect,
    package: &ShaderPackage,
) {
    let Some(extras) = gltf_mat.get("extras") else {
        return;
    };
    let draw_pass = extras
        .pointer("/draw/draw_pass")
        .and_then(Value::as_u64)
        .and_then(|v| u8::try_from(v).ok())
        .unwrap_or(0);
    let Some(states_val) = extras.pointer("/ddon/states") else {
        return;
    };
    let Ok(named) = serde_json::from_value::<NamedMaterial>(states_val.clone()) else {
        return;
    };
    let technique = scene_mat.technique.clone().or_else(|| match &named.class {
        MaterialClass::Named(c) => Some(c.technique.clone()),
        MaterialClass::Unnamed(_) => None,
    });
    let Some(tech_name) = technique.as_deref() else {
        return;
    };
    let alpha_test = match extras
        .pointer("/alphatest/alphatest_func")
        .and_then(Value::as_u64)
        .and_then(|v| u8::try_from(v).ok())
    {
        Some(func) => AlphaTest::Compare(func),
        None => AlphaTest::Off,
    };
    let mut draw_state = DrawState {
        weights: 0,
        inputlayout,
        placement: Placement::World,
        scene_pass: u32::from(draw_pass),
        lambert: Lambert::Full,
        color: ColorSpace::Srgb,
        lighting: Lighting::Forward,
        alpha_test,
        fog: Fog::Default,
        ambient_mask: AmbientMask::Off,
        instancing: Instancing::Off,
        dissolve: Dissolve::Own,
        encode_targets: 0,
    };
    let slot_images = collect_slot_images(scene_mat);
    let resolved =
        resolve_with_lambert_fallback(effect, package, tech_name, &named, &mut draw_state);
    scene_mat.native_shader = Some(match resolved {
        Ok(res) => model3d::to_native_shader_binding(&res, &slot_images),
        Err(err) => unresolved_fallback_binding(tech_name, draw_pass, err.to_string()),
    });
}

fn resolve_with_lambert_fallback(
    effect: &Effect,
    package: &ShaderPackage,
    tech_name: &str,
    named: &NamedMaterial,
    draw_state: &mut DrawState,
) -> Result<ddon_export::shader::ResolvedSpkgBinding, ResolveSpkgError> {
    let orig_layout = draw_state.inputlayout;
    let attempts: &[(u32, Lambert)] = if orig_layout == 0 {
        &[(0, Lambert::Full), (0, Lambert::Half)]
    } else {
        &[
            (orig_layout, Lambert::Full),
            (0, Lambert::Full),
            (orig_layout, Lambert::Half),
            (0, Lambert::Half),
        ]
    };
    let mut last_err = None;
    for &(layout, lambert) in attempts {
        draw_state.inputlayout = layout;
        draw_state.lambert = lambert;
        match resolve_spkg_binding(
            effect,
            package,
            TechniqueSelector::Name(tech_name),
            named,
            draw_state,
        ) {
            Ok(res) => return Ok(res),
            Err(err @ ResolveSpkgError::ShaderNotFound { .. }) => {
                if last_err.is_none() {
                    last_err = Some(err);
                }
            }
            Err(err) if lambert == Lambert::Half => {
                if last_err.is_none() {
                    last_err = Some(err);
                }
            }
            Err(err) => return Err(err),
        }
    }
    Err(last_err.unwrap_or_else(|| ResolveSpkgError::UnknownTechnique(tech_name.to_owned())))
}

fn unresolved_fallback_binding(
    tech_name: &str,
    draw_pass: u8,
    reason: String,
) -> NativeShaderBinding {
    NativeShaderBinding {
        shader_id: 0,
        vs_index: 0,
        ps_index: 0,
        technique_name: Some(tech_name.to_owned()),
        draw_pass: Some(draw_pass),
        vs_wgsl: Arc::from(""),
        ps_wgsl: Arc::from(""),
        float_constants: Vec::new(),
        int_constants: Vec::new(),
        bool_constants: Vec::new(),
        matrix_slots: MatrixRegisterSlots::default(),
        sampler_slots: BTreeMap::new(),
        vertex_streams: Vec::new(),
        forward_compatible: false,
        fallback_reason: Some(reason),
    }
}

fn collect_slot_images(mat: &Material) -> BTreeMap<String, usize> {
    let mut slots = BTreeMap::new();
    let mut insert_if = |name: &str, tex: Option<ddon_render::Texture>| {
        if let Some(tex) = tex {
            slots.insert(name.to_owned(), tex.image);
        }
    };
    insert_if("tAlbedoMap", mat.texture);
    insert_if("tNormalMap", mat.normal_texture);
    insert_if("tSpecularMap", mat.specular_texture);
    insert_if("tEmissionMap", mat.emissive_texture);
    insert_if("tDDMaterialAlbedoMapEx", mat.extended.albedo_ex_texture);
    insert_if("tAlbedoMap2", mat.extended.albedo_ex_texture);
    insert_if("tDDMaterialNormalMapEx", mat.extended.normal_ex_texture);
    insert_if("tNormalMap2", mat.extended.normal_ex_texture);
    insert_if("tAlbedoBlendMap", mat.extended.albedo_blend_texture);
    insert_if("tLightMap", mat.extended.lightmap_texture);
    slots
}

fn extract_gltf_json(doc_bytes: &[u8]) -> Option<Value> {
    let json_slice = if doc_bytes.starts_with(b"glTF") && doc_bytes.len() >= 20 {
        let len_bytes: [u8; 4] = doc_bytes.get(12..16)?.try_into().ok()?;
        let chunk_len = usize::try_from(u32::from_le_bytes(len_bytes)).ok()?;
        if doc_bytes.get(16..20)? != b"JSON" {
            return None;
        }
        doc_bytes.get(20..20usize.checked_add(chunk_len)?)?
    } else {
        doc_bytes
    };
    serde_json::from_slice(json_slice).ok()
}

fn collect_ordered_materials(gltf_json: &Value, mat_count: usize) -> Vec<(usize, u32)> {
    let mut seen = BTreeSet::new();
    let mut ordered = Vec::new();
    let scenes = gltf_json.get("scenes").and_then(Value::as_array);
    let default_scene = gltf_json
        .get("scene")
        .and_then(Value::as_u64)
        .and_then(|v| usize::try_from(v).ok())
        .unwrap_or(0);
    let nodes = gltf_json.get("nodes").and_then(Value::as_array);
    let meshes = gltf_json.get("meshes").and_then(Value::as_array);
    if let (Some(scenes), Some(nodes), Some(meshes)) = (scenes, nodes, meshes)
        && let Some(scene) = scenes.get(default_scene).or_else(|| scenes.first())
        && let Some(roots) = scene.get("nodes").and_then(Value::as_array)
    {
        for root in roots {
            if let Some(node_idx) = root.as_u64().and_then(|v| usize::try_from(v).ok()) {
                visit_gltf_node(node_idx, nodes, meshes, mat_count, &mut seen, &mut ordered);
            }
        }
    }
    ordered
}

fn visit_gltf_node(
    node_idx: usize,
    nodes: &[Value],
    meshes: &[Value],
    mat_count: usize,
    seen: &mut BTreeSet<usize>,
    ordered: &mut Vec<(usize, u32)>,
) {
    let Some(node) = nodes.get(node_idx) else {
        return;
    };
    if let Some(mesh_idx) = node
        .get("mesh")
        .and_then(Value::as_u64)
        .and_then(|v| usize::try_from(v).ok())
        && let Some(mesh) = meshes.get(mesh_idx)
    {
        let inputlayout = mesh
            .pointer("/extras/inputlayout")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
            .unwrap_or(0);
        if let Some(primitives) = mesh.get("primitives").and_then(Value::as_array) {
            for prim in primitives {
                if let Some(mat_idx) = prim
                    .get("material")
                    .and_then(Value::as_u64)
                    .and_then(|v| usize::try_from(v).ok())
                    && mat_idx < mat_count
                    && seen.insert(mat_idx)
                {
                    ordered.push((mat_idx, inputlayout));
                }
                if let Some(mappings) = prim
                    .pointer("/extensions/KHR_materials_variants/mappings")
                    .and_then(Value::as_array)
                {
                    for mapping in mappings {
                        if let Some(mat_idx) = mapping
                            .get("material")
                            .and_then(Value::as_u64)
                            .and_then(|v| usize::try_from(v).ok())
                            && mat_idx < mat_count
                            && seen.insert(mat_idx)
                        {
                            ordered.push((mat_idx, inputlayout));
                        }
                    }
                }
            }
        }
    }
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            if let Some(idx) = child.as_u64().and_then(|v| usize::try_from(v).ok()) {
                visit_gltf_node(idx, nodes, meshes, mat_count, seen, ordered);
            }
        }
    }
}

fn find_by_name(gltf_materials: &[Value], name: Option<&str>) -> Option<(usize, u32)> {
    let target = name?;
    gltf_materials
        .iter()
        .position(|m| m.get("name").and_then(Value::as_str) == Some(target))
        .map(|idx| (idx, 0))
}

/// Renders the 3D/model/stage/NPC/enemy/equipment Shader Diagnostics Inspector pane.
pub fn draw_scene_inspector(state: &State, ui: &mut Ui) {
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

    let materials: Vec<(String, &Material)> = collect_active_materials(state);
    if materials.is_empty() {
        ui.label("No 3D materials loaded for this view yet (open the 3D tab or wait for build).");
        return;
    }

    ScrollArea::vertical()
        .id_salt("scene_shader_diag")
        .show(ui, |ui| {
            for (idx, (source_label, mat)) in materials.iter().enumerate() {
                let diag = diagnose_scene_material(idx, mat, state.look, package_error.as_deref());
                let header = if source_label.is_empty() {
                    format!("#{idx} {}", diag.name)
                } else {
                    format!("#{idx} {} ({source_label})", diag.name)
                };
                ui.collapsing(header, |ui| draw_diag_grid(ui, idx, &diag));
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

/// Resolves and renders `.spkg` & technique diagnostics inside the `rMaterial` Inspector.
pub fn draw_mrl_material_diag(
    state: &State,
    selected: &Selected,
    records: &Records,
    mat_idx: usize,
    ui: &mut Ui,
) {
    let Ok(bytes) = &selected.bytes else {
        return;
    };
    let Ok(ClientMaterial::V34(mats)) = ClientMaterial::read(bytes, Layout::Pc) else {
        return;
    };
    let Some(info) = mats.materials.get(mat_idx) else {
        return;
    };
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
    if let (Some(fx), Ok(pkg), Some(named_mat), Some(tech)) = (
        effect,
        records.shader_package(),
        named.as_ref(),
        technique.as_deref(),
    ) {
        let draw_state = draw_state_for_material_info(info, 0, 0);
        match resolve_spkg_binding(
            fx,
            pkg,
            TechniqueSelector::Name(tech),
            named_mat,
            &draw_state,
        ) {
            Ok(resolved) => {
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
    let diag = diagnose_scene_material(mat_idx, &render_mat, state.look, package_error.as_deref());
    ui.strong("Shader Diagnostics");
    draw_diag_grid(ui, mat_idx, &diag);
}

fn draw_diag_grid(ui: &mut Ui, id_salt: usize, diag: &MaterialShaderDiag) {
    egui::Grid::new(("shader_diag_grid", id_salt))
        .striped(true)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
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
                diag.blend_mode,
                diag.depth_test,
                diag.depth_write,
                diag.double_sided,
                diag.cull_mode
            ));
            ui.end_row();

            ui.strong(".spkg Shader");
            let spkg_text = match (diag.shader_id, diag.vs_index, diag.ps_index) {
                (Some(id), Some(vs), Some(ps)) => {
                    format!("{} — id={id:#018x} VS #{vs} / PS #{ps}", diag.status_label)
                }
                _ => format!("{} — unresolved", diag.status_label),
            };
            ui.monospace(spkg_text);
            ui.end_row();

            if let Some(reason) = &diag.fallback_reason {
                ui.strong("Fallback Reason");
                ui.label(reason);
                ui.end_row();
            }
        });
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
