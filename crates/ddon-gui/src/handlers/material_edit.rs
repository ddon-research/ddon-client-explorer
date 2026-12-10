//! Pure `rMaterial` (`.mrl`) mutation helpers and live `ddon_render::MaterialPatch`
//! construction for the interactive Material Inspector.

use super::material::{MaterialEntry, MaterialInspect};
use crate::content::Records;
use ddon_client::core::Resource;
use ddon_client::material::{Material, Materials, StateKind, TextureData, name_hash};
use ddon_client::shader::Effect;
use ddon_client::texture::Texture;
use ddon_client::{Layout, Text};
use ddon_export::texture::{Coverage, Pixels, image_of};
use ddon_render::{Image, MaterialPatch};
use std::collections::BTreeMap;

/// A live GPU material patch queued from the Material Inspector for open 3D viewports.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingMaterialPatch {
    /// Target material index inside the `.mrl` / uploaded scene.
    pub material_index: usize,
    /// `MATERIAL_INFO::name` CRC hash for matching materials across scenes.
    pub material_name_hash: u32,
    /// Partial material override applied via `Renderer::patch_material`.
    pub patch: MaterialPatch,
}

/// Decodes `bytes` as an editable V34 [`Materials`] table.
///
/// # Errors
///
/// Returns an explanation when parsing fails or the version lacks a layout.
pub fn parse_materials_for_edit(bytes: &[u8]) -> Result<Materials, String> {
    match Material::read(bytes, Layout::Pc).map_err(|error| error.to_string())? {
        Material::V34(mats) => Ok(mats),
        Material::Unknown { version, .. } => {
            Err(format!("material version {version:#x} has no layout here"))
        }
    }
}

/// Replaces `blend_factor` on material `mat_idx`.
///
/// # Errors
///
/// Returns an error when `mat_idx` is out of range or values are non-finite.
pub fn update_blend_factor(
    mats: &mut Materials,
    mat_idx: usize,
    rgba: [f32; 4],
) -> Result<(), String> {
    if !rgba.iter().all(|v| v.is_finite()) {
        return Err("blend factor contains non-finite value".to_owned());
    }
    let info = mats
        .materials
        .get_mut(mat_idx)
        .ok_or_else(|| format!("material index {mat_idx} out of range"))?;
    info.blend_factor = rgba;
    Ok(())
}

/// Updates a named constant-buffer member (`"<buffer>.<member>"`) inside material `mat_idx`.
///
/// # Errors
///
/// Returns an error when `effect` is absent, the member is not found, or lengths mismatch.
pub fn update_constant_member(
    mats: &mut Materials,
    mat_idx: usize,
    effect: Option<&Effect>,
    member_key: &str,
    values: &[f32],
) -> Result<(), String> {
    let effect = effect
        .ok_or_else(|| "DDOShaderPackage.mfx is required to edit named constants".to_owned())?;
    let (slot_name, member_name) = member_key
        .split_once('.')
        .ok_or_else(|| format!("invalid constant member key `{member_key}`"))?;
    let info = mats
        .materials
        .get_mut(mat_idx)
        .ok_or_else(|| format!("material index {mat_idx} out of range"))?;
    let block = &mut info.states;
    let constants_at = block.constants_at();
    for state in &block.states {
        if state.kind != StateKind::ConstantBuffer {
            continue;
        }
        let obj_idx = usize::try_from(state.handle & 0xfff).unwrap_or(usize::MAX);
        let Some(obj) = effect.object(obj_idx) else {
            continue;
        };
        let Some(slot) = obj
            .name
            .as_ref()
            .map(|t| String::from_utf8_lossy(t.as_bytes()))
        else {
            continue;
        };
        if slot != slot_name {
            continue;
        }
        let Some(cb) = obj.constant_buffer() else {
            continue;
        };
        let Some(var) = cb.variables.iter().find(|v| {
            v.name
                .as_ref()
                .is_some_and(|n| String::from_utf8_lossy(n.as_bytes()) == member_name)
        }) else {
            continue;
        };
        let start = usize::try_from(state.value)
            .ok()
            .and_then(|s| s.checked_sub(constants_at))
            .filter(|s| s.is_multiple_of(4))
            .ok_or_else(|| "constant buffer offset outside block".to_owned())?
            / 4;
        let first = start + usize::from(var.offset);
        let size = usize::from(var.size);
        if values.len() != size {
            return Err(format!(
                "{member_key}: expected {size} floats, got {}",
                values.len()
            ));
        }
        let slice = block
            .constants
            .get_mut(first..first + size)
            .ok_or_else(|| format!("{member_key}: member words exceed constant buffer"))?;
        for (dst, &val) in slice.iter_mut().zip(values) {
            *dst = val.to_bits();
        }
        return Ok(());
    }
    Err(format!(
        "constant `{member_key}` not found in material #{mat_idx}"
    ))
}

/// Updates texture table entry `tex_idx`'s path string (must fit in 63 bytes + NUL).
///
/// # Errors
///
/// Returns an error when `tex_idx` is out of range, is a LUT, or `path` is >= 64 bytes.
pub fn update_texture_table_path(
    mats: &mut Materials,
    tex_idx: usize,
    path: &str,
) -> Result<(), String> {
    let trimmed = path.trim();
    if trimmed.len() >= 64 {
        return Err("texture path must be under 64 bytes".to_owned());
    }
    let tex = mats
        .textures
        .get_mut(tex_idx)
        .ok_or_else(|| format!("texture index #{tex_idx} out of range"))?;
    match &mut tex.data {
        TextureData::Path { path: slot } => {
            *slot = Text::from(trimmed.as_bytes());
            Ok(())
        }
        TextureData::Lut(_) => Err(format!("texture #{tex_idx} is a LUT, not a path")),
    }
}

/// Binds texture slot `slot_name` on material `mat_idx` to 1-based texture table value
/// `table_value` (`0` = shader default).
///
/// # Errors
///
/// Returns an error when `mat_idx` is out of range or `slot_name` is not found.
pub fn update_material_texture_slot(
    mats: &mut Materials,
    mat_idx: usize,
    slot_name: &str,
    effect: Option<&Effect>,
    table_value: u32,
) -> Result<(), String> {
    if table_value > 0 {
        let idx = usize::try_from(table_value - 1).unwrap_or(usize::MAX);
        if idx >= mats.textures.len() {
            return Err(format!("texture table index #{idx} out of range"));
        }
    }
    let info = mats
        .materials
        .get_mut(mat_idx)
        .ok_or_else(|| format!("material index {mat_idx} out of range"))?;
    for state in &mut info.states.states {
        if state.kind != StateKind::Texture {
            continue;
        }
        let resolved = effect
            .and_then(|e| e.object(usize::try_from(state.handle & 0xfff).unwrap_or(usize::MAX)))
            .and_then(|obj| obj.name.as_ref())
            .map_or_else(
                || format!("slot 0x{:08x}", state.handle),
                |t| String::from_utf8_lossy(t.as_bytes()).into_owned(),
            );
        if resolved == slot_name {
            state.value = table_value;
            return Ok(());
        }
    }
    Err(format!(
        "texture slot `{slot_name}` not found on material #{mat_idx}"
    ))
}

/// Returns `true` when `values` represents an RGBA colour parameter.
#[must_use]
pub fn is_color_constant(name: &str, values: &[f32]) -> bool {
    values.len() == 4
        && (name.contains("Color")
            || name.contains("Albedo")
            || name.contains("Emission")
            || name.contains("Specular")
            || values
                .iter()
                .all(|v| v.is_finite() && (0.0..=1.0).contains(v)))
}

/// Returns `true` when a scalar parameter represents an integer mode/flag/count.
#[must_use]
pub fn is_integer_constant(name: &str, values: &[f32]) -> bool {
    values.len() == 1
        && (name.contains("Mode")
            || name.contains("Flag")
            || name.contains("Type")
            || name.contains("Num")
            || name.contains("Index"))
}

/// Builds a live [`MaterialPatch`] from an inspected [`MaterialEntry`] and optional decoded
/// replacement textures keyed by slot name (`tAlbedoMap`, `tNormalMap`, `tEmissionMap`,
/// `tSpecularMap`).
#[must_use]
pub fn build_material_patch(
    entry: &MaterialEntry,
    texture_images: &BTreeMap<String, Image>,
) -> MaterialPatch {
    let mut patch = MaterialPatch::default();
    let albedo_rgb = first_vec(
        &entry.constants,
        &["$Globals.fAlbedoColor", "CBMaterial.fAlbedoColor"],
    );
    let transparency = first_scalar(
        &entry.constants,
        &["CBMaterial.fTransparency", "$Globals.fTransparency"],
    );
    if albedo_rgb.is_some() || transparency.is_some() {
        let rgb = albedo_rgb.unwrap_or([1.0, 1.0, 1.0]);
        let alpha = transparency.unwrap_or(1.0).clamp(0.0, 1.0);
        patch.base_color_factor = Some([rgb[0], rgb[1], rgb[2], alpha]);
    }
    if let Some(emissive) = first_vec(
        &entry.constants,
        &[
            "CBMaterial.fEmissionColor",
            "CBBurnCommon.fBEmissiveColor",
            "$Globals.fEmissionColor",
        ],
    ) {
        let power = first_scalar(
            &entry.constants,
            &[
                "CBMaterial.fEmissionPower",
                "CBMaterial.fEmissivePower",
                "$Globals.fEmissionPower",
            ],
        )
        .unwrap_or(1.0)
        .max(0.0);
        patch.emissive_factor = Some([
            emissive[0] * power,
            emissive[1] * power,
            emissive[2] * power,
        ]);
    }
    if let Some(spec) = first_vec(
        &entry.constants,
        &["$Globals.fSpecularColor", "CBMaterial.fSpecularColor"],
    ) {
        patch.specular_color = Some(spec);
    }
    if let Some(shininess) = first_scalar(
        &entry.constants,
        &["$Globals.fShininess", "CBMaterial.fShininess"],
    ) {
        let n = shininess.max(0.0);
        let alpha_sq = 2.0 / (n + 2.0);
        patch.roughness = Some(alpha_sq.powf(0.25).clamp(0.0, 1.0));
    }
    if let Some(normal_scale) = first_scalar(
        &entry.constants,
        &["CBMaterial.fNormalScale", "$Globals.fNormalScale"],
    ) {
        patch.normal_scale = Some(normal_scale);
    }
    patch.base_texture = texture_images.get("tAlbedoMap").cloned();
    patch.normal_texture = texture_images.get("tNormalMap").cloned();
    patch.emissive_texture = texture_images.get("tEmissionMap").cloned();
    patch.specular_texture = texture_images.get("tSpecularMap").cloned();
    patch
}

/// Decodes a client `rTexture` path into an RGBA [`Image`] suitable for [`MaterialPatch`].
pub fn decode_patch_texture(
    records: &Records,
    own_archive: Option<&str>,
    tex_path: &str,
) -> Option<Image> {
    let key = super::resource_key_of("rTexture", tex_path)?;
    let lookup = records.resolver_for(own_archive).lookup(&key);
    let bytes = lookup.bytes.ok()?;
    let tex = Texture::read(&bytes, Layout::Pc).ok()?;
    let img = image_of(&tex).ok()?;
    let (_, mut layers) = Pixels::decode_mip(img, Layout::Pc, 0, Coverage::Colour).ok()?;
    let rgba = layers.drain(..).next()?;
    Some(Image {
        width: rgba.width(),
        height: rgba.height(),
        pixels: rgba.into_raw(),
    })
}

/// Computes `rMaterial` name hash matching `Uploaded::material(idx).name`.
#[must_use]
pub fn material_name_matches(name: Option<&str>, hash: u32) -> bool {
    name.is_some_and(|n| name_hash(n.as_bytes()) == hash)
}

/// Collects editable texture table labels `"#idx: <path>"` from `inspect`.
#[must_use]
pub fn texture_table_choices(inspect: &MaterialInspect) -> Vec<String> {
    let mut choices = vec!["<shader default>".to_owned()];
    for slot in &inspect.texture_table {
        choices.push(format!("{}: {}", slot.slot, slot.value));
    }
    choices
}

fn first_vec(constants: &BTreeMap<String, Vec<f32>>, keys: &[&str]) -> Option<[f32; 3]> {
    for key in keys {
        if let Some(vals) = constants.get(*key)
            && vals.len() >= 3
        {
            return Some([vals[0], vals[1], vals[2]]);
        }
    }
    None
}

fn first_scalar(constants: &BTreeMap<String, Vec<f32>>, keys: &[&str]) -> Option<f32> {
    for key in keys {
        if let Some(vals) = constants.get(*key)
            && let Some(&first) = vals.first()
        {
            return Some(first);
        }
    }
    None
}
