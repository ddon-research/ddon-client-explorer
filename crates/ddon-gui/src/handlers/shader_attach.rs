//! Native `.spkg` shader binding attachment onto `ddon_render::Scene` materials from
//! glTF `extras`, skinning weight metadata, and loaded `rTexture` headers.

use crate::content::Records;
use crate::model3d;
use ddon_client::deps::ResourceKey;
use ddon_client::dti::type_id_of_class;
use ddon_client::material::{MaterialClass, NamedMaterial, TextureRef};
use ddon_client::shader::Effect;
use ddon_client::shader_package::ShaderPackage;
use ddon_client::shader_package::key::{
    AlphaTest, AmbientMask, ColorSpace, DeferredLight, Dissolve, DrawState, Fog, Instancing,
    Lambert, Lighting, Placement, TextureUsage,
};
use ddon_export::shader::{
    ResolveSpkgError, SpkgTextureFormat, TechniqueSelector, resolve_spkg_binding_with_textures,
};
use ddon_render::{
    Material, MatrixRegisterSlots, NativeEngineUniformSlots, NativeOutputEncode,
    NativeShaderBinding, Scene,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read as _;
use std::sync::Arc;

#[derive(Clone, Copy)]
struct OrderedMaterialMeta {
    gltf_idx: Option<usize>,
    inputlayout: u32,
    explicit_weight_num: Option<u8>,
    attr_weights: u8,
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
    let mut skin_weights_by_mat = vec![0u8; scene.materials.len()];
    for (draw_idx, draw) in scene.draws.iter().enumerate() {
        if let Some(Some(skin)) = scene.draw_skins.get(draw_idx)
            && let Some(slot) = skin_weights_by_mat.get_mut(draw.material)
        {
            let max_w = skin
                .vertices
                .iter()
                .map(|v| u8::try_from(v.weights.iter().filter(|&&w| w > 0.0).count()).unwrap_or(4))
                .max()
                .unwrap_or(0);
            *slot = (*slot).max(max_w);
        }
    }
    let ordered = collect_ordered_materials(&gltf_json, gltf_materials.len());
    let mut tex_cache: BTreeMap<String, Option<SpkgTextureFormat>> = BTreeMap::new();
    for (mat_idx, scene_mat) in scene.materials.iter_mut().enumerate() {
        let Some(meta) = ordered
            .get(mat_idx)
            .copied()
            .or_else(|| find_by_name(gltf_materials, scene_mat.name.as_deref()))
        else {
            continue;
        };
        let Some(gltf_idx) = meta.gltf_idx else {
            continue;
        };
        let Some(gltf_mat) = gltf_materials.get(gltf_idx) else {
            continue;
        };
        let skin_weights = skin_weights_by_mat.get(mat_idx).copied().unwrap_or(0);
        let fallback_weights = if skin_weights > 0 {
            skin_weights
        } else {
            meta.attr_weights
        };
        let weights = meta
            .explicit_weight_num
            .map_or(fallback_weights, |w| w.min(8));
        attach_one_material(
            scene_mat,
            gltf_mat,
            meta.inputlayout,
            weights,
            effect,
            package,
            records,
            &mut tex_cache,
        );
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "resolves one glTF material against effect, package, texture cache, and weights"
)]
fn attach_one_material(
    scene_mat: &mut Material,
    gltf_mat: &Value,
    inputlayout: u32,
    weights: u8,
    effect: &Effect,
    package: &ShaderPackage,
    records: &Records,
    tex_cache: &mut BTreeMap<String, Option<SpkgTextureFormat>>,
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
    let lighting = if DEFERRED_PASSES.contains(&u32::from(draw_pass)) {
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
    let texture_formats = collect_material_texture_formats(records, None, &named, tex_cache);
    let slot_images = collect_slot_images(scene_mat);
    let resolved = resolve_with_lambert_fallback(
        effect,
        package,
        tech_name,
        &named,
        &mut draw_state,
        &texture_formats,
    );
    scene_mat.native_shader = Some(match resolved {
        Ok(res) => model3d::to_native_shader_binding(&res, &slot_images),
        Err(err) => unresolved_fallback_binding(tech_name, draw_pass, err.to_string()),
    });
}

const DEFERRED_PASSES: [u32; 4] = [12, 13, 15, 17];
const ENCODE_TARGETS_ORDER: [u32; 4] = [0x6, 0x0, 0x5, 0x7];
const DISSOLVE_ORDER: [Dissolve; 2] = [Dissolve::Texture, Dissolve::Own];

struct ProbeContext<'a> {
    effect: &'a Effect,
    package: &'a ShaderPackage,
    tech_name: &'a str,
    named: &'a NamedMaterial,
    texture_formats: &'a BTreeMap<String, SpkgTextureFormat>,
    lighting_attempts: &'a [Lighting],
    layout_lambert_attempts: &'a [(u32, Lambert)],
}

fn probe_env_grid(
    ctx: &ProbeContext<'_>,
    ds: &mut DrawState,
    last_not_found: &mut Option<ResolveSpkgError>,
    last_other_err: &mut Option<ResolveSpkgError>,
) -> Result<Option<ddon_export::shader::ResolvedSpkgBinding>, ResolveSpkgError> {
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
                        Ok(res) => return Ok(Some(res)),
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

pub(super) fn resolve_with_lambert_fallback(
    effect: &Effect,
    package: &ShaderPackage,
    tech_name: &str,
    named: &NamedMaterial,
    draw_state: &mut DrawState,
    texture_formats: &BTreeMap<String, SpkgTextureFormat>,
) -> Result<ddon_export::shader::ResolvedSpkgBinding, ResolveSpkgError> {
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
    let lighting_attempts: &[Lighting] = if DEFERRED_PASSES.contains(&orig.scene_pass) {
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
                        if let Some(res) = probe_env_grid(
                            &ctx,
                            draw_state,
                            &mut last_not_found,
                            &mut last_other_err,
                        )? {
                            return Ok(res);
                        }
                    }
                }
            }
        }
    }

    *draw_state = orig;
    Err(last_not_found
        .or(last_other_err)
        .unwrap_or_else(|| ResolveSpkgError::UnknownTechnique(tech_name.to_owned())))
}

pub(super) fn collect_material_texture_formats(
    records: &Records,
    own_archive: Option<&str>,
    named: &NamedMaterial,
    tex_cache: &mut BTreeMap<String, Option<SpkgTextureFormat>>,
) -> BTreeMap<String, SpkgTextureFormat> {
    let mut out = BTreeMap::new();
    for (slot, tref) in &named.textures {
        let TextureRef::Path(path_text) = tref else {
            continue;
        };
        let path = String::from_utf8_lossy(path_text.as_bytes()).into_owned();
        let fmt = *tex_cache
            .entry(path.clone())
            .or_insert_with(|| read_tex_format(records, own_archive, &path));
        if let Some(fmt) = fmt {
            out.insert(slot.clone(), fmt);
        }
    }
    out
}

fn read_tex_format(
    records: &Records,
    own_archive: Option<&str>,
    path: &str,
) -> Option<SpkgTextureFormat> {
    let type_id = type_id_of_class("rTexture")?;
    let mut head = [0u8; 0x10];
    if let Some(holder) = records.index.resolve(path, type_id, own_archive) {
        let mut reader = records
            .index
            .open_entry(holder, records.source.as_ref(), &records.cipher)
            .ok()?;
        reader.read_exact(&mut head).ok()?;
    } else {
        let key = ResourceKey::of_class("rTexture", path)?;
        let bytes = records.resolver_for(own_archive).lookup(&key).bytes.ok()?;
        head.copy_from_slice(bytes.get(..0x10)?);
    }
    if &head[..4] != b"TEX\0" {
        return None;
    }
    let version = u16::from_le_bytes([head[4], head[5]]);
    if version != 0x209d && version != 0xa09d {
        return None;
    }
    let render_target = version == 0xa09d || (head[0x0f] & 0x40) != 0;
    Some(SpkgTextureFormat {
        format: head[0x0d],
        usage: if render_target {
            TextureUsage::RENDER_TARGET
        } else {
            TextureUsage::DEFAULT
        },
    })
}

pub(super) fn unresolved_fallback_binding(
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
        engine_slots: NativeEngineUniformSlots::default(),
        sampler_slots: BTreeMap::new(),
        sampler_roles: BTreeMap::new(),
        output_encode: NativeOutputEncode::Raw,
        vertex_streams: Vec::new(),
        vertex_layout: None,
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

fn collect_ordered_materials(gltf_json: &Value, mat_count: usize) -> Vec<OrderedMaterialMeta> {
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
    let accessors = gltf_json
        .get("accessors")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    if let (Some(scenes), Some(nodes), Some(meshes)) = (scenes, nodes, meshes)
        && let Some(scene) = scenes.get(default_scene).or_else(|| scenes.first())
        && let Some(roots) = scene.get("nodes").and_then(Value::as_array)
    {
        for root in roots {
            if let Some(node_idx) = root.as_u64().and_then(|v| usize::try_from(v).ok()) {
                visit_gltf_node(
                    node_idx,
                    nodes,
                    meshes,
                    accessors,
                    mat_count,
                    &mut seen,
                    &mut ordered,
                );
            }
        }
    }
    ordered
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

fn visit_gltf_node(
    node_idx: usize,
    nodes: &[Value],
    meshes: &[Value],
    accessors: &[Value],
    mat_count: usize,
    seen: &mut BTreeSet<Option<usize>>,
    ordered: &mut Vec<OrderedMaterialMeta>,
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
        collect_mesh_materials(mesh, accessors, mat_count, seen, ordered);
    }
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            if let Some(idx) = child.as_u64().and_then(|v| usize::try_from(v).ok()) {
                visit_gltf_node(idx, nodes, meshes, accessors, mat_count, seen, ordered);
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

fn find_by_name(gltf_materials: &[Value], name: Option<&str>) -> Option<OrderedMaterialMeta> {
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
