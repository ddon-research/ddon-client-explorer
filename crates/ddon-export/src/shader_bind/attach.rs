//! Pure glTF material metadata extraction, texture-slot mapping, and `.spkg` `DrawState`
//! probing across lighting, output encoding, dissolve, fog, ambient mask, color space,
//! alpha-test, and instancing dimensions.

use super::{
    ResolveSpkgError, ResolvedSpkgBinding, SpkgPassKind, SpkgTextureFormat, TechniqueSelector,
    resolve_gbuffer_pass_binding, resolve_spkg_binding_with_textures,
};
use ddon_client::material::{MaterialClass, NamedMaterial, TextureRef};
use ddon_client::shader::{Effect, PassType};
use ddon_client::shader_package::ShaderPackage;
use ddon_client::shader_package::key::{
    AlphaTest, AmbientMask, ColorSpace, DeferredLight, Dissolve, DrawState, Fog, Instancing,
    Lambert, Lighting, Placement, TextureUsage,
};
use ddon_render_api::MaterialTextureSlot;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const ENCODE_TARGETS_ORDER: [u32; 4] = [0x6, 0x0, 0x5, 0x7];
const DISSOLVE_ORDER: [Dissolve; 2] = [Dissolve::Texture, Dissolve::Own];

/// Metadata collected for one material in glTF scene-draw traversal order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrderedMaterialMeta {
    /// Index in the glTF `materials` array, or `None` for primitives without a material.
    pub gltf_idx: Option<usize>,
    /// Mesh `extras.inputlayout` handle (`0` when absent).
    pub inputlayout: u32,
    /// Explicit mesh `extras.weight_num` when present.
    pub explicit_weight_num: Option<u8>,
    /// Skinning weight count inferred from primitive vertex attributes (`0`, `4`, or `8`).
    pub attr_weights: u8,
}

/// Image indices for a material's texture slots, mapped to MFX sampler slot names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MaterialTextureSlots {
    /// Base albedo texture (`tAlbedoMap`).
    pub albedo: Option<usize>,
    /// Normal map (`tNormalMap`).
    pub normal: Option<usize>,
    /// Specular map (`tSpecularMap`).
    pub specular: Option<usize>,
    /// Emissive map (`tEmissionMap`).
    pub emissive: Option<usize>,
    /// Extended albedo map (`tDDMaterialAlbedoMapEx` / `tAlbedoMap2`).
    pub albedo_ex: Option<usize>,
    /// Extended normal map (`tDDMaterialNormalMapEx` / `tNormalMap2`).
    pub normal_ex: Option<usize>,
    /// Albedo blend mask (`tAlbedoBlendMap`).
    pub albedo_blend: Option<usize>,
    /// Lightmap texture (`tLightMap`).
    pub lightmap: Option<usize>,
}

/// Failure detail produced when a glTF material cannot be bound to a `.spkg` shader.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnresolvedMaterialBinding {
    /// MFX technique name attempted.
    pub technique: String,
    /// Draw pass index from `extras.draw.draw_pass`.
    pub draw_pass: u8,
    /// Human-readable reason resolution failed.
    pub reason: String,
}

struct ProbeContext<'a> {
    effect: &'a Effect,
    package: &'a ShaderPackage,
    tech_name: &'a str,
    named: &'a NamedMaterial,
    texture_formats: &'a BTreeMap<String, SpkgTextureFormat>,
    lighting_attempts: &'a [Lighting],
    layout_lambert_attempts: &'a [(u32, Lambert)],
}

/// Maps a material's texture image indices onto their MFX sampler slot names.
#[must_use]
pub fn collect_slot_images(slots: &MaterialTextureSlots) -> BTreeMap<String, usize> {
    let mut map = BTreeMap::new();
    let mut insert_if = |slot: MaterialTextureSlot, image: Option<usize>| {
        if let Some(idx) = image {
            map.insert(slot.as_str().to_owned(), idx);
        }
    };
    insert_if(MaterialTextureSlot::AlbedoMap, slots.albedo);
    insert_if(MaterialTextureSlot::NormalMap, slots.normal);
    insert_if(MaterialTextureSlot::SpecularMap, slots.specular);
    insert_if(MaterialTextureSlot::EmissionMap, slots.emissive);
    insert_if(MaterialTextureSlot::DdMaterialAlbedoMapEx, slots.albedo_ex);
    insert_if(MaterialTextureSlot::AlbedoMap2, slots.albedo_ex);
    insert_if(MaterialTextureSlot::DdMaterialNormalMapEx, slots.normal_ex);
    insert_if(MaterialTextureSlot::NormalMap2, slots.normal_ex);
    insert_if(MaterialTextureSlot::AlbedoBlendMap, slots.albedo_blend);
    insert_if(MaterialTextureSlot::LightMap, slots.lightmap);
    map
}

/// Parses a 16-byte `rTexture` header into a [`SpkgTextureFormat`] for shader ID hashing.
#[must_use]
pub fn spkg_texture_format_from_header(head: &[u8]) -> Option<SpkgTextureFormat> {
    let info = ddon_client::texture::header_info(head)?;
    Some(SpkgTextureFormat {
        format: info.format,
        usage: if info.render_target {
            TextureUsage::RENDER_TARGET
        } else {
            TextureUsage::DEFAULT
        },
    })
}

/// Resolves per-slot [`SpkgTextureFormat`] entries for `named` using `lookup_format`.
pub fn collect_material_texture_formats(
    named: &NamedMaterial,
    mut lookup_format: impl FnMut(&str) -> Option<SpkgTextureFormat>,
) -> BTreeMap<String, SpkgTextureFormat> {
    let mut out = BTreeMap::new();
    for (slot, tref) in &named.textures {
        let TextureRef::Path(path_text) = tref else {
            continue;
        };
        let path = String::from_utf8_lossy(path_text.as_bytes()).into_owned();
        if let Some(fmt) = lookup_format(&path) {
            out.insert(slot.clone(), fmt);
        }
    }
    out
}

/// Computes the effective skinning weight count (`0..=8`) from mesh metadata and scene skinning.
#[must_use]
pub const fn effective_skin_weights(meta: OrderedMaterialMeta, skin_weights: u8) -> u8 {
    let fallback = if skin_weights > 0 {
        skin_weights
    } else {
        meta.attr_weights
    };
    match meta.explicit_weight_num {
        Some(explicit) if explicit <= 8 => explicit,
        Some(_) => 8,
        None => fallback,
    }
}

/// Resolves a `.spkg` binding for a single glTF material entry using `extras.ddon.states`,
/// `extras.draw`, and `extras.alphatest`.
///
/// Returns `None` if the glTF material lacks DDON shader metadata or a technique name.
pub fn resolve_gltf_material_binding(
    effect: &Effect,
    package: &ShaderPackage,
    gltf_mat: &Value,
    scene_technique: Option<&str>,
    inputlayout: u32,
    weights: u8,
    lookup_format: impl FnMut(&str) -> Option<SpkgTextureFormat>,
) -> Option<Result<ResolvedSpkgBinding, UnresolvedMaterialBinding>> {
    let extras = gltf_mat.get("extras")?;
    let draw_pass = extras
        .pointer("/draw/draw_pass")
        .and_then(Value::as_u64)
        .and_then(|v| u8::try_from(v).ok())
        .unwrap_or(0);
    let states_val = extras.pointer("/ddon/states")?;
    let named = serde_json::from_value::<NamedMaterial>(states_val.clone()).ok()?;
    let technique = scene_technique
        .map(str::to_owned)
        .or_else(|| match &named.class {
            MaterialClass::Named(c) => Some(c.technique.clone()),
            MaterialClass::Unnamed(_) => None,
        });
    let tech_name = technique.as_deref()?;
    let alpha_test = match extras
        .pointer("/alphatest/alphatest_func")
        .and_then(Value::as_u64)
        .and_then(|v| u8::try_from(v).ok())
    {
        Some(func) => AlphaTest::Compare(func),
        None => AlphaTest::Off,
    };
    let lighting = if PassType(draw_pass).is_deferred() {
        Lighting::Deferred(DeferredLight::ApproximateSpecular)
    } else {
        Lighting::Forward
    };
    let mut draw_state = DrawState {
        weights,
        inputlayout,
        placement: Placement::World,
        scene_pass: u32::from(draw_pass),
        lambert: Lambert::Full,
        color: ColorSpace::Srgb,
        lighting,
        alpha_test,
        fog: Fog::Default,
        ambient_mask: AmbientMask::Off,
        instancing: Instancing::Off,
        dissolve: Dissolve::Texture,
        encode_targets: 0x6,
    };
    Some(
        probe_spkg_binding(
            effect,
            package,
            tech_name,
            &named,
            &mut draw_state,
            lookup_format,
        )
        .map_err(|err| UnresolvedMaterialBinding {
            technique: tech_name.to_owned(),
            draw_pass,
            reason: err.to_string(),
        }),
    )
}

/// Probes [`DrawState`] combinations (lighting, output encoding, dissolve, input layout, lambert,
/// fog, ambient mask, color space, alpha test, and instancing) to find a `.spkg` shader entry,
/// looking up texture header formats through `lookup_format`.
///
/// # Errors
///
/// Returns [`ResolveSpkgError`] if the technique is missing/empty, the package version is
/// unsupported, or no probed [`DrawState`] matches a package shader.
pub fn probe_spkg_binding(
    effect: &Effect,
    package: &ShaderPackage,
    tech_name: &str,
    named: &NamedMaterial,
    draw_state: &mut DrawState,
    lookup_format: impl FnMut(&str) -> Option<SpkgTextureFormat>,
) -> Result<ResolvedSpkgBinding, ResolveSpkgError> {
    let texture_formats = collect_material_texture_formats(named, lookup_format);
    probe_spkg_binding_with_textures(
        effect,
        package,
        tech_name,
        named,
        draw_state,
        &texture_formats,
    )
}

/// Probes [`DrawState`] combinations using pre-resolved `texture_formats` (`slot_or_path -> format`).
///
/// # Errors
///
/// Returns [`ResolveSpkgError`] if the technique is missing/empty, the package version is
/// unsupported, or no probed [`DrawState`] matches a package shader.
pub fn probe_spkg_binding_with_textures(
    effect: &Effect,
    package: &ShaderPackage,
    tech_name: &str,
    named: &NamedMaterial,
    draw_state: &mut DrawState,
    texture_formats: &BTreeMap<String, SpkgTextureFormat>,
) -> Result<ResolvedSpkgBinding, ResolveSpkgError> {
    let orig = *draw_state;
    let layout_lambert_attempts: &[(u32, Lambert)] = if orig.inputlayout == 0 {
        &[(0, Lambert::Full), (0, Lambert::Half)]
    } else {
        &[
            (orig.inputlayout, Lambert::Full),
            (0, Lambert::Full),
            (orig.inputlayout, Lambert::Half),
            (0, Lambert::Half),
        ]
    };
    let lighting_attempts: &[Lighting] =
        if u8::try_from(orig.scene_pass).is_ok_and(|p| PassType(p).is_deferred()) {
            &[
                Lighting::Deferred(DeferredLight::ApproximateSpecular),
                Lighting::Deferred(DeferredLight::Monochrome),
                Lighting::Deferred(DeferredLight::SeparateSpecular),
                Lighting::Forward,
            ]
        } else {
            &[Lighting::Forward]
        };
    let ctx = ProbeContext {
        effect,
        package,
        tech_name,
        named,
        texture_formats,
        lighting_attempts,
        layout_lambert_attempts,
    };
    let mut last_not_found = None;
    let mut last_other_err = None;

    if let Some(res) = probe_env_grid(&ctx, draw_state, &mut last_not_found, &mut last_other_err)? {
        return Ok(res);
    }

    if let Some(res) = probe_secondary_grid(
        &ctx,
        orig,
        draw_state,
        &mut last_not_found,
        &mut last_other_err,
    )? {
        return Ok(res);
    }

    *draw_state = orig;
    Err(last_not_found
        .or(last_other_err)
        .unwrap_or_else(|| ResolveSpkgError::UnknownTechnique(tech_name.to_owned())))
}

fn probe_secondary_grid(
    ctx: &ProbeContext<'_>,
    orig: DrawState,
    draw_state: &mut DrawState,
    last_not_found: &mut Option<ResolveSpkgError>,
    last_other_err: &mut Option<ResolveSpkgError>,
) -> Result<Option<ResolvedSpkgBinding>, ResolveSpkgError> {
    let ambient_choices: &[AmbientMask] = if matches!(orig.scene_pass, 12 | 13) {
        &[AmbientMask::On, AmbientMask::Off]
    } else {
        &[AmbientMask::Off]
    };
    let alpha_choices: &[AlphaTest] = match orig.alpha_test {
        AlphaTest::Compare(func) => &[AlphaTest::Compare(func), AlphaTest::Coverage],
        other => &[other],
    };
    for instancing in [Instancing::Off, Instancing::On] {
        for &alpha_test in alpha_choices {
            for color in [ColorSpace::Srgb, ColorSpace::Linear] {
                for fog in [Fog::Default, Fog::Uber] {
                    for &ambient_mask in ambient_choices {
                        if (fog, ambient_mask, color, alpha_test, instancing)
                            == (
                                orig.fog,
                                orig.ambient_mask,
                                orig.color,
                                orig.alpha_test,
                                orig.instancing,
                            )
                        {
                            continue;
                        }
                        draw_state.fog = fog;
                        draw_state.ambient_mask = ambient_mask;
                        draw_state.color = color;
                        draw_state.alpha_test = alpha_test;
                        draw_state.instancing = instancing;
                        if let Some(res) =
                            probe_env_grid(ctx, draw_state, last_not_found, last_other_err)?
                        {
                            return Ok(Some(res));
                        }
                    }
                }
            }
        }
    }
    Ok(None)
}

fn probe_env_grid(
    ctx: &ProbeContext<'_>,
    ds: &mut DrawState,
    last_not_found: &mut Option<ResolveSpkgError>,
    last_other_err: &mut Option<ResolveSpkgError>,
) -> Result<Option<ResolvedSpkgBinding>, ResolveSpkgError> {
    for &lighting in ctx.lighting_attempts {
        ds.lighting = lighting;
        for &encode_targets in &ENCODE_TARGETS_ORDER {
            ds.encode_targets = encode_targets;
            for &dissolve in &DISSOLVE_ORDER {
                ds.dissolve = dissolve;
                for &(layout, lambert) in ctx.layout_lambert_attempts {
                    ds.inputlayout = layout;
                    ds.lambert = lambert;
                    match resolve_spkg_binding_with_textures(
                        ctx.effect,
                        ctx.package,
                        TechniqueSelector::Name(ctx.tech_name),
                        ctx.named,
                        ds,
                        ctx.texture_formats,
                    ) {
                        Ok(mut res) => {
                            if matches!(ds.lighting, Lighting::Deferred(_))
                                && res.forward_compatible
                            {
                                let gbuffer_pass_num =
                                    u8::try_from(ds.technique_pass()).unwrap_or(1);
                                let mut gb_state = *ds;
                                gb_state.encode_targets = 0x0;
                                if let Ok(gb) = resolve_gbuffer_pass_binding(
                                    ctx.effect,
                                    ctx.package,
                                    TechniqueSelector::Name(ctx.tech_name),
                                    ctx.named,
                                    &gb_state,
                                    ctx.texture_formats,
                                    gbuffer_pass_num,
                                ) && gb.binding.forward_compatible
                                    && !gb.binding.vs_wgsl.is_empty()
                                    && !gb.binding.ps_wgsl.is_empty()
                                {
                                    res.pass_kind = SpkgPassKind::LightPrePass {
                                        gbuffer_pass: gbuffer_pass_num,
                                        mrt: gb.ps_writes_mrt,
                                    };
                                    res.gbuffer_pass = Some(Box::new(gb.binding));
                                }
                            }
                            return Ok(Some(res));
                        }
                        Err(
                            err @ (ResolveSpkgError::UnknownTechnique(_)
                            | ResolveSpkgError::NoPasses(_)
                            | ResolveSpkgError::UnsupportedPackageVersion),
                        ) => return Err(err),
                        Err(err @ ResolveSpkgError::ShaderNotFound { .. }) => {
                            if last_not_found.is_none() {
                                *last_not_found = Some(err);
                            }
                        }
                        Err(err) => {
                            if last_other_err.is_none() {
                                *last_other_err = Some(err);
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(None)
}

/// Traverses the default scene of `gltf_json` in draw order and returns metadata for each
/// distinct referenced material (including `KHR_materials_variants` mappings).
#[must_use]
pub fn collect_ordered_materials(gltf_json: &Value, mat_count: usize) -> Vec<OrderedMaterialMeta> {
    let scenes = gltf_json.get("scenes").and_then(Value::as_array);
    let default_scene = gltf_json
        .get("scene")
        .and_then(Value::as_u64)
        .and_then(|v| usize::try_from(v).ok())
        .unwrap_or(0);
    let nodes = gltf_json.get("nodes").and_then(Value::as_array);
    let meshes = gltf_json.get("meshes").and_then(Value::as_array);
    let accessors = gltf_json
        .get("accessors")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let Some((scenes, nodes, meshes)) = scenes.zip(nodes).zip(meshes).map(|((s, n), m)| (s, n, m))
    else {
        return Vec::new();
    };
    let mut walk = MaterialWalk {
        nodes,
        meshes,
        accessors,
        mat_count,
        visited: vec![false; nodes.len()],
        seen: BTreeSet::new(),
        ordered: Vec::new(),
    };
    if let Some(scene) = scenes.get(default_scene).or_else(|| scenes.first())
        && let Some(roots) = scene.get("nodes").and_then(Value::as_array)
    {
        for root in roots {
            if let Some(node_idx) = root.as_u64().and_then(|v| usize::try_from(v).ok()) {
                walk.visit_gltf_node(node_idx);
            }
        }
    }
    walk.ordered
}

/// Fallback material lookup by `name` when scene traversal did not encounter a material slot.
#[must_use]
pub fn find_material_by_name(
    gltf_materials: &[Value],
    name: Option<&str>,
) -> Option<OrderedMaterialMeta> {
    let target = name?;
    gltf_materials
        .iter()
        .position(|m| m.get("name").and_then(Value::as_str) == Some(target))
        .map(|gltf_idx| OrderedMaterialMeta {
            gltf_idx: Some(gltf_idx),
            inputlayout: 0,
            explicit_weight_num: None,
            attr_weights: 0,
        })
}

fn accessor_count(accessors: &[Value], idx_val: Option<&Value>) -> Option<usize> {
    let idx = idx_val?.as_u64().and_then(|v| usize::try_from(v).ok())?;
    accessors
        .get(idx)?
        .get("count")
        .and_then(Value::as_u64)
        .and_then(|v| usize::try_from(v).ok())
}

fn primitive_has_triangles(prim: &Value, accessors: &[Value]) -> bool {
    let Some(attrs) = prim.get("attributes").and_then(Value::as_object) else {
        return false;
    };
    let Some(pos_count) = accessor_count(accessors, attrs.get("POSITION")) else {
        return false;
    };
    if pos_count == 0 {
        return false;
    }
    let mode = prim.get("mode").and_then(Value::as_u64).unwrap_or(4);
    if !matches!(mode, 4..=6) {
        return false;
    }
    let raw_count = if let Some(idx_val) = prim.get("indices") {
        let Some(count) = accessor_count(accessors, Some(idx_val)) else {
            return false;
        };
        count
    } else {
        pos_count
    };
    raw_count >= 3
}

fn weights_from_prim_attrs(prim: &Value) -> u8 {
    let Some(attrs) = prim.get("attributes").and_then(Value::as_object) else {
        return 0;
    };
    if attrs.contains_key("WEIGHTS_1") || attrs.contains_key("JOINTS_1") {
        8
    } else if attrs.contains_key("WEIGHTS_0") || attrs.contains_key("JOINTS_0") {
        4
    } else {
        0
    }
}

struct MaterialWalk<'a> {
    nodes: &'a [Value],
    meshes: &'a [Value],
    accessors: &'a [Value],
    mat_count: usize,
    visited: Vec<bool>,
    seen: BTreeSet<Option<usize>>,
    ordered: Vec<OrderedMaterialMeta>,
}

impl MaterialWalk<'_> {
    fn visit_gltf_node(&mut self, node_idx: usize) {
        let Some(slot) = self.visited.get_mut(node_idx) else {
            return;
        };
        if *slot {
            return;
        }
        *slot = true;
        let Some(node) = self.nodes.get(node_idx) else {
            return;
        };
        if let Some(mesh_idx) = node
            .get("mesh")
            .and_then(Value::as_u64)
            .and_then(|v| usize::try_from(v).ok())
            && let Some(mesh) = self.meshes.get(mesh_idx)
        {
            collect_mesh_materials(
                mesh,
                self.accessors,
                self.mat_count,
                &mut self.seen,
                &mut self.ordered,
            );
        }
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            for child in children {
                if let Some(idx) = child.as_u64().and_then(|v| usize::try_from(v).ok()) {
                    self.visit_gltf_node(idx);
                }
            }
        }
    }
}

fn collect_mesh_materials(
    mesh: &Value,
    accessors: &[Value],
    mat_count: usize,
    seen: &mut BTreeSet<Option<usize>>,
    ordered: &mut Vec<OrderedMaterialMeta>,
) {
    let inputlayout = mesh
        .pointer("/extras/inputlayout")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(0);
    let explicit_weight_num = mesh
        .pointer("/extras/weight_num")
        .and_then(Value::as_u64)
        .and_then(|v| u8::try_from(v).ok());
    let Some(primitives) = mesh.get("primitives").and_then(Value::as_array) else {
        return;
    };
    for prim in primitives {
        if !primitive_has_triangles(prim, accessors) {
            continue;
        }
        let attr_weights = weights_from_prim_attrs(prim);
        let prim_mat = prim
            .get("material")
            .and_then(Value::as_u64)
            .and_then(|v| usize::try_from(v).ok());
        match prim_mat {
            Some(mat_idx) if mat_idx < mat_count => {
                if seen.insert(Some(mat_idx)) {
                    ordered.push(OrderedMaterialMeta {
                        gltf_idx: Some(mat_idx),
                        inputlayout,
                        explicit_weight_num,
                        attr_weights,
                    });
                }
            }
            None if prim.get("material").is_none() => {
                if seen.insert(None) {
                    ordered.push(OrderedMaterialMeta {
                        gltf_idx: None,
                        inputlayout,
                        explicit_weight_num,
                        attr_weights,
                    });
                }
            }
            _ => {}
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
                    && seen.insert(Some(mat_idx))
                {
                    ordered.push(OrderedMaterialMeta {
                        gltf_idx: Some(mat_idx),
                        inputlayout,
                        explicit_weight_num,
                        attr_weights,
                    });
                }
            }
        }
    }
}
