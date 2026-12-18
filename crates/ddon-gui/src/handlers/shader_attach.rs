//! Thin adapter attaching `.spkg` shader bindings onto `ddon_render::Scene` materials using
//! `ddon_export::shader` and cached `Records` lookups.

use crate::content::Records;
use crate::model3d;
use ddon_client::deps::ResourceKey;
use ddon_client::dti::type_id_of_class;
use ddon_export::gltf_read::extract_gltf_json;
use ddon_export::shader::{
    MaterialTextureSlots, SpkgTextureFormat, collect_ordered_materials, collect_slot_images,
    effective_skin_weights, find_material_by_name, resolve_gltf_material_binding,
    spkg_texture_format_from_header,
};
use ddon_render::{
    Material, MatrixRegisterSlots, NativeEngineUniformSlots, NativeOutputEncode,
    NativeShaderBinding, Scene,
};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Read as _;
use std::sync::Arc;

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
    let Ok((gltf_json, _)) = extract_gltf_json(gltf_bytes) else {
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
            .or_else(|| find_material_by_name(gltf_materials, scene_mat.name.as_deref()))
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
        let weights = effective_skin_weights(meta, skin_weights);
        let Some(outcome) = resolve_gltf_material_binding(
            effect,
            package,
            gltf_mat,
            scene_mat.technique.as_deref(),
            meta.inputlayout,
            weights,
            |path| cached_tex_format(records, None, path, &mut tex_cache),
        ) else {
            continue;
        };
        let slot_images = collect_slot_images(&material_texture_slots(scene_mat));
        scene_mat.native_shader = Some(match outcome {
            Ok(res) => model3d::to_native_shader_binding(&res, &slot_images),
            Err(unresolved) => unresolved_fallback_binding(
                &unresolved.technique,
                unresolved.draw_pass,
                unresolved.reason,
            ),
        });
    }
}

pub(super) fn cached_tex_format(
    records: &Records,
    own_archive: Option<&str>,
    path: &str,
    tex_cache: &mut BTreeMap<String, Option<SpkgTextureFormat>>,
) -> Option<SpkgTextureFormat> {
    *tex_cache
        .entry(path.to_owned())
        .or_insert_with(|| read_tex_format(records, own_archive, path))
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
    spkg_texture_format_from_header(&head)
}

fn material_texture_slots(mat: &Material) -> MaterialTextureSlots {
    MaterialTextureSlots {
        albedo: mat.texture.map(|t| t.image),
        normal: mat.normal_texture.map(|t| t.image),
        specular: mat.specular_texture.map(|t| t.image),
        emissive: mat.emissive_texture.map(|t| t.image),
        albedo_ex: mat.extended.albedo_ex_texture.map(|t| t.image),
        normal_ex: mat.extended.normal_ex_texture.map(|t| t.image),
        albedo_blend: mat.extended.albedo_blend_texture.map(|t| t.image),
        lightmap: mat.extended.lightmap_texture.map(|t| t.image),
    }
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
