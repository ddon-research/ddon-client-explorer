//! Pure `rMaterial` (`.mrl`) mutation helpers and live `ddon_render::MaterialPatch`
//! construction for the interactive Material Inspector.

use super::material::{MaterialEntry, MaterialInspect};
use crate::content::Records;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::material::{Material, MaterialEditError, Materials, name_hash};
use ddon_client::shader::Effect;
use ddon_client::texture::Texture;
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
    mats.set_blend_factor(mat_idx, rgba)
        .map_err(|err| err.to_string())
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
    mats.set_constant_member(mat_idx, effect, member_key, values)
        .map_err(|err| format_material_edit_error(err, mat_idx))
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
    mats.set_texture_path(tex_idx, path)
        .map_err(|err| err.to_string())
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
    mats.set_texture_slot(mat_idx, slot_name, effect, table_value)
        .map_err(|err| format_material_edit_error(err, mat_idx))
}

fn format_material_edit_error(err: MaterialEditError, mat_idx: usize) -> String {
    match err {
        MaterialEditError::ConstantNotFound { key } => {
            format!("constant `{key}` not found in material #{mat_idx}")
        }
        MaterialEditError::TextureSlotNotFound { slot } => {
            format!("texture slot `{slot}` not found on material #{mat_idx}")
        }
        other => other.to_string(),
    }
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
