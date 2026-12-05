//! The detail normal map baked into the normal map, where a material's `FBump` is
//! `FBumpDetailNormalMap`.
//!
//! The program reads the normal map's texel `n` and the detail normal map's texel `d` at the
//! normal map's place times `$Globals.fDetailNormalUVScale`, X from alpha and Y from green,
//! each byte `b` as `2 · (b / 255 − 127 / 255)`, and with `p = $Globals.fDetailNormalPower`:
//! `x = n.x + p · d.x`, `y = n.y + p · d.y`, `z = sqrt(max(1 − x² − y², 0))`; the normal it
//! lights with is `(x, y, z)` in the tangent frame, scaled to unit length. A converted normal
//! map holds X in red and Y in green, so the bake reads those, and writes the unit normal as
//! the converted normal maps are written: each axis `v` as `(v + 1) · 127.5`, opaque.
//!
//! At a power of 0 the detail map adds nothing and the normal map is the material's own. The
//! bake is refused where the detail map is read at another set of coordinates than the normal
//! map.

use super::Source;
use super::textures::{Images, rgba};
use crate::gltf_builder::Builder;
use crate::texture::encode_png;
use ddon_client::character_edit::colors::{DETAIL_NORMAL_POWER, EditConstant};
use ddon_client::material::{NamedMaterial, TextureRef};
use gltf::json::{Index, Texture};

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
fn path(named: &NamedMaterial, slot: &str) -> Result<String, String> {
    match named.textures.get(slot) {
        Some(TextureRef::Path(path)) => Ok(String::from_utf8_lossy(path.as_bytes()).into_owned()),
        _ => Err(format!("{slot} holds no texture path")),
    }
}

/// The normal map with the detail normal map baked in, for a material of states `named` whose
/// `FBump` is `FBumpDetailNormalMap` at a power other than 0; `None` for any other. Why not
/// where its maps do not read, or the detail map is read at another set of coordinates.
pub(super) fn bake(
    builder: &mut Builder,
    images: &mut Images,
    source: &Source<'_>,
    named: &NamedMaterial,
) -> Result<Option<Index<Texture>>, String> {
    if named.functions.get("FBump").map(String::as_str) != Some(DETAIL_BUMP) {
        return Ok(None);
    }
    let power = word(named, "$Globals.fDetailNormalPower", 1.0);
    if power == 0.0 {
        return Ok(None);
    }
    let uv = |name: &str| named.functions.get(name);
    if uv("FUVDetailNormalMap") != uv("FUVNormalMap") {
        return Err(format!(
            "{DETAIL_BUMP}: tDetailNormalMap is read at {:?}, tNormalMap at {:?}, so the detail \
             normal map is not baked",
            uv("FUVDetailNormalMap"),
            uv("FUVNormalMap")
        ));
    }
    let scale = word(named, "$Globals.fDetailNormalUVScale", 1.0);
    let normal = path(named, "tNormalMap")?;
    let detail = path(named, "tDetailNormalMap")?;
    let stem = normal.rsplit(['\\', '/']).next().unwrap_or(&normal);
    let file = images.made(
        &format!("{DETAIL_BUMP} {normal} {detail} {power} {scale}"),
        &format!("{stem}.detail"),
        || {
            let normal = rgba(source, &normal)?;
            let detail =
                rgba(source, &detail).map_err(|why| format!("tDetailNormalMap {detail}: {why}"))?;
            encode_png(&baked(&normal, &detail, power, scale))
        },
    )?;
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
