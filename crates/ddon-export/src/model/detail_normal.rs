//! The detail normal map baked into the normal map, where a material's `FBump` is
//! `FBumpDetailNormalMap` and/or where `tDDMaterialNormalMapEx` is modulated by
//! `CBDDMaterialParam.fDDMaterialFactor`.
//!
//! The program reads the normal map's texel `n` and the detail normal map's texel `d` at the
//! normal map's place times `$Globals.fDetailNormalUVScale`, X from alpha and Y from green,
//! each byte `b` as `2 · (b / 255 − 127 / 255)`, and with `p = $Globals.fDetailNormalPower`:
//! `x = n.x + p · d.x`, `y = n.y + p · d.y`, `z = sqrt(max(1 − x² − y², 0))`; the normal it
//! lights with is `(x, y, z)` in the tangent frame, scaled to unit length. A converted normal
//! map holds X in red and Y in green, so the bake reads those, and writes the unit normal as
//! the converted normal maps are written: each axis `v` as `(v + 1) · 127.5`, opaque.
//!
//! When `tDDMaterialNormalMapEx` is present with a positive `CBDDMaterialParam.fDDMaterialFactor`,
//! it is sampled with any material UV scale/offset transform on the slot and blended the same way.
//! At a power/factor of 0 the detail map adds nothing and the normal map is the material's own.
//! The bake is refused where a detail map is read at another set of coordinates than the normal
//! map.

use super::Source;
use super::error::ModelTextureError;
use super::material_ctrl::{self, UvTransform};
use super::textures::{Images, rgba};
use crate::gltf_builder::Builder;
use ddon_client::character_edit::colors::{DETAIL_NORMAL_POWER, EditConstant};
use ddon_client::material::{NamedMaterial, TextureRef};
use gltf::json::{Index, Texture};
use std::sync::Arc;

/// The `FBump` choice that adds the detail normal map.
const DETAIL_BUMP: &str = "FBumpDetailNormalMap";
/// The byte a normal map's zero is stored as, over 255.
const ZERO: f32 = 127.0 / 255.0;

/// An axis of a normal map's texel byte as the program reads it.
fn axis(byte: u8) -> f32 {
    2.0 * (f32::from(byte) / 255.0 - ZERO)
}

/// A unit axis back as the byte a converted normal map holds.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is clamped to 0..=255 before the cast"
)]
fn byte(value: f32) -> u8 {
    ((value + 1.0) * 127.5).round().clamp(0.0, 255.0) as u8
}

/// The texel the program lights with, of normal map texel `normal` and detail normal map texel
/// `detail` (converted: X in red, Y in green) at detail power `power`.
pub fn detail_normal(normal: [u8; 4], detail: [u8; 4], power: f32) -> [u8; 4] {
    let x = axis(normal[0]) + power * axis(detail[0]);
    let y = axis(normal[1]) + power * axis(detail[1]);
    let z = (1.0 - x * x - y * y).max(0.0).sqrt();
    let length = (x * x + y * y + z * z).sqrt();
    if length == 0.0 || !length.is_finite() {
        return [byte(0.0), byte(0.0), byte(1.0), u8::MAX];
    }
    [
        byte(x / length),
        byte(y / length),
        byte(z / length),
        u8::MAX,
    ]
}

/// Whether a material of states `named` bakes edit constant `constant`: the detail normal
/// power under `FBumpDetailNormalMap`.
pub(super) fn bakes(named: &NamedMaterial, constant: &EditConstant) -> bool {
    constant.value.target == DETAIL_NORMAL_POWER
        && named.functions.get("FBump").map(String::as_str) == Some(DETAIL_BUMP)
}

/// The first word of constant `name`, `default` where the material holds none.
fn word(named: &NamedMaterial, name: &str, default: f32) -> f32 {
    named
        .constants
        .get(name)
        .and_then(|values| values.first())
        .copied()
        .unwrap_or(default)
}

/// The path of the texture in `slot`.
fn path(named: &NamedMaterial, slot: &str) -> Result<String, ModelTextureError> {
    match named.textures.get(slot) {
        Some(TextureRef::Path(path)) => Ok(String::from_utf8_lossy(path.as_bytes()).into_owned()),
        _ => Err(ModelTextureError::MissingTexturePath {
            slot: slot.to_owned(),
        }),
    }
}

struct StandardDetail {
    detail_path: String,
    power: f32,
    scale: f32,
}

struct ExDetail {
    ex_path: String,
    factor: f32,
    uv: UvTransform,
}

fn standard_detail(named: &NamedMaterial) -> Result<Option<StandardDetail>, ModelTextureError> {
    if named.functions.get("FBump").map(String::as_str) != Some(DETAIL_BUMP) {
        return Ok(None);
    }
    let power = word(named, "$Globals.fDetailNormalPower", 1.0);
    if power == 0.0 {
        return Ok(None);
    }
    let uv = |name: &str| named.functions.get(name);
    if uv("FUVDetailNormalMap") != uv("FUVNormalMap") {
        return Err(ModelTextureError::DetailNormalUvMismatch {
            program: DETAIL_BUMP,
            detail_uv: uv("FUVDetailNormalMap").cloned(),
            normal_uv: uv("FUVNormalMap").cloned(),
        });
    }
    Ok(Some(StandardDetail {
        detail_path: path(named, "tDetailNormalMap")?,
        power,
        scale: word(named, "$Globals.fDetailNormalUVScale", 1.0),
    }))
}

fn ex_detail(named: &NamedMaterial) -> Result<Option<ExDetail>, ModelTextureError> {
    let factor = material_ctrl::dd_normal_factor(named);
    if factor <= 0.0 {
        return Ok(None);
    }
    let Some(TextureRef::Path(ex_path)) = named.textures.get("tDDMaterialNormalMapEx") else {
        return Ok(None);
    };
    material_ctrl::check_ex_uv(
        named,
        "FUVDDMaterialNormalMapEx",
        "FUVNormalMap",
        "tDDMaterialNormalMapEx",
        "tNormalMap",
    )?;
    Ok(Some(ExDetail {
        ex_path: String::from_utf8_lossy(ex_path.as_bytes()).into_owned(),
        factor,
        uv: material_ctrl::normal_uv_transform(named),
    }))
}

/// The normal map with `tDetailNormalMap` (where `FBump` is `FBumpDetailNormalMap` at a non-zero
/// power) and/or `tDDMaterialNormalMapEx` (at a positive `CBDDMaterialParam.fDDMaterialFactor`)
/// baked in; `None` for any other.
pub(super) fn bake(
    builder: &mut Builder,
    images: &mut Images,
    source: &Source<'_>,
    named: &NamedMaterial,
) -> Result<Option<Index<Texture>>, ModelTextureError> {
    let standard = standard_detail(named)?;
    let ex = ex_detail(named)?;
    let file = match (standard, ex) {
        (None, None) => return Ok(None),
        (Some(std), None) => {
            let normal = path(named, "tNormalMap")?;
            let stem = normal.rsplit(['\\', '/']).next().unwrap_or(&normal);
            images.made_rgba(
                &format!(
                    "{DETAIL_BUMP} {normal} {} {} {}",
                    std.detail_path, std.power, std.scale
                ),
                &format!("{stem}.detail"),
                || {
                    let normal = rgba(source, &normal)?;
                    let detail = rgba(source, &std.detail_path).map_err(|source| {
                        ModelTextureError::TextureAt {
                            slot: "tDetailNormalMap".to_owned(),
                            path: std.detail_path.clone(),
                            source: Arc::new(source),
                        }
                    })?;
                    Ok(baked(&normal, &detail, std.power, std.scale))
                },
            )?
        }
        (std, Some(ex)) => {
            let has_normal = named.textures.contains_key("tNormalMap");
            let normal_path = has_normal.then(|| path(named, "tNormalMap")).transpose()?;
            let stem_base = normal_path.as_deref().unwrap_or(&ex.ex_path);
            let stem = stem_base.rsplit(['\\', '/']).next().unwrap_or(stem_base);
            let std_key = std.as_ref().map_or_else(String::new, |s| {
                format!(" {} {} {}", s.detail_path, s.power, s.scale)
            });
            let key = format!(
                "dd_normal {}{std_key} {} {} {:?}",
                normal_path.as_deref().unwrap_or("<flat>"),
                ex.ex_path,
                ex.factor,
                ex.uv
            );
            let suffix = if std.is_some() {
                format!("{stem}.detail.dd_normal")
            } else {
                format!("{stem}.dd_normal")
            };
            images.made_rgba(&key, &suffix, || {
                let ex_img =
                    rgba(source, &ex.ex_path).map_err(|source| ModelTextureError::TextureAt {
                        slot: "tDDMaterialNormalMapEx".to_owned(),
                        path: ex.ex_path.clone(),
                        source: Arc::new(source),
                    })?;
                let mut normal_img = match &normal_path {
                    Some(path) => rgba(source, path)?,
                    None => image::RgbaImage::from_pixel(
                        ex_img.width().max(1),
                        ex_img.height().max(1),
                        image::Rgba([127, 127, 255, u8::MAX]),
                    ),
                };
                if let Some(std) = &std {
                    let detail = rgba(source, &std.detail_path).map_err(|source| {
                        ModelTextureError::TextureAt {
                            slot: "tDetailNormalMap".to_owned(),
                            path: std.detail_path.clone(),
                            source: Arc::new(source),
                        }
                    })?;
                    normal_img = baked(&normal_img, &detail, std.power, std.scale);
                }
                Ok(baked_uv(&normal_img, &ex_img, ex.factor, ex.uv))
            })?
        }
    };
    Ok(Some(images.texture(builder, &file)))
}

/// Each texel of `normal` with the texel of `detail` at its place times `scale`, the detail
/// map repeating.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "texel coordinates of images far smaller than 2^24 texels a side"
)]
fn baked(
    normal: &image::RgbaImage,
    detail: &image::RgbaImage,
    power: f32,
    scale: f32,
) -> image::RgbaImage {
    let (width, height) = normal.dimensions();
    let (detail_width, detail_height) = detail.dimensions();
    let at = |texel: u32, size: u32, detail_size: u32| {
        let place = ((texel as f32 + 0.5) / size as f32 * scale).rem_euclid(1.0);
        ((place * detail_size as f32) as u32).min(detail_size.saturating_sub(1))
    };
    image::RgbaImage::from_fn(width, height, |x, y| {
        let texel = detail
            .get_pixel(at(x, width, detail_width), at(y, height, detail_height))
            .0;
        image::Rgba(detail_normal(normal.get_pixel(x, y).0, texel, power))
    })
}

fn baked_uv(
    normal: &image::RgbaImage,
    detail: &image::RgbaImage,
    factor: f32,
    uv: UvTransform,
) -> image::RgbaImage {
    let (width, height) = normal.dimensions();
    image::RgbaImage::from_fn(width, height, |x, y| {
        let texel = material_ctrl::sample_uv(detail, x, y, width, height, uv);
        image::Rgba(detail_normal(normal.get_pixel(x, y).0, texel, factor))
    })
}
