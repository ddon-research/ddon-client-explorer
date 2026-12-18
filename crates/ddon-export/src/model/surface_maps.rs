//! `tThinMap` (translucency / membrane opacity) and `tAlbedoBurnMap` / emissive growth
//! material translation into glTF PBR opacity, `alphaMode`, `emissiveTexture` and
//! `emissiveFactor`, preserving all raw material state info in `extras`.

use super::Source;
use super::colors::{baked, byte, unit};
use super::error::ModelTextureError;
use super::material_ctrl;
use super::textures::{Images, rgba};
use crate::gltf_builder::Builder;
use ddon_client::material::{NamedMaterial, TextureRef};
use gltf::json::Material;
use gltf::json::material::{AlphaCutoff, AlphaMode, EmissiveFactor};
use gltf::json::validation::Checked;
use std::sync::Arc;

/// Whether the material's blend equation cannot be expressed by a glTF alpha mode.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum BlendSupport {
    Representable,
    Other,
}

/// Applies `tThinMap` and `tAlbedoBurnMap` / emissive growth properties to `material`.
pub(super) fn apply(
    builder: &mut Builder,
    images: &mut Images,
    source: &Source<'_>,
    named: &NamedMaterial,
    blend: BlendSupport,
    material: &mut Material,
) -> Vec<String> {
    let mut warnings = Vec::new();
    if let Err(why) = apply_thin(builder, images, source, named, blend, material) {
        warnings.push(why.to_string());
    }
    if let Err(why) = apply_emissive_and_burn(builder, images, source, named, blend, material) {
        warnings.push(why.to_string());
    }
    warnings
}

fn apply_thin(
    builder: &mut Builder,
    images: &mut Images,
    source: &Source<'_>,
    named: &NamedMaterial,
    blend: BlendSupport,
    material: &mut Material,
) -> Result<(), ModelTextureError> {
    if named.functions.get("FThin").map(String::as_str) == Some("FThinOff") {
        return Ok(());
    }
    let Some(TextureRef::Path(thin_path)) = named.textures.get("tThinMap") else {
        return Ok(());
    };
    let thin_path = String::from_utf8_lossy(thin_path.as_bytes()).into_owned();
    let thin_color = three_of(
        named,
        &["$Globals.fThinColor", "CBMaterial.fThinColor"],
        [1.0; 3],
    );
    let thin_rate = one_of(
        named,
        &[
            "$Globals.fThinRate",
            "CBMaterial.fThinRate",
            "$Globals.fThinAlpha",
        ],
        1.0,
    );
    let thin_img = rgba(source, &thin_path).map_err(|source| ModelTextureError::TextureAt {
        slot: "tThinMap".to_owned(),
        path: thin_path.clone(),
        source: Arc::new(source),
    })?;

    if let Some(tex_info) = material.pbr_metallic_roughness.base_color_texture.as_mut() {
        let uri = builder
            .root
            .textures
            .get(tex_info.index.value())
            .and_then(|tex| builder.root.images.get(tex.source.value()))
            .and_then(|img| img.uri.as_deref())
            .map(str::to_owned);
        let albedo_fallback = match named.textures.get("tAlbedoMap") {
            Some(TextureRef::Path(path)) => {
                Some(String::from_utf8_lossy(path.as_bytes()).into_owned())
            }
            _ => None,
        };
        let uri_key = uri.as_deref().unwrap_or("base");
        let base_img = images.rgba_of_file(source, uri_key, albedo_fallback.as_deref())?;
        let stem = uri_key
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(uri_key)
            .strip_suffix(".png")
            .unwrap_or(uri_key);
        let key = format!("thin {uri_key} {thin_path} {thin_color:?} {thin_rate}");
        let file = images.made_rgba(&key, &format!("{stem}.thin"), || {
            Ok(baked(&base_img, &thin_img, |albedo, thin| {
                thin_albedo(albedo, thin, thin_color, thin_rate)
            }))
        })?;
        tex_info.index = images.texture(builder, &file);
    } else {
        let mut total = 0.0_f64;
        let count = f64::from(thin_img.width() * thin_img.height()).max(1.0);
        for px in thin_img.pixels() {
            let luma =
                (f64::from(px.0[0]) + f64::from(px.0[1]) + f64::from(px.0[2])) / (3.0 * 255.0);
            let a = f64::from(px.0[3]) / 255.0;
            total += (luma * a * f64::from(thin_rate)).clamp(0.0, 1.0);
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "average strength in [0.0, 1.0] fits cleanly in f32"
        )]
        let mean_strength = (total / count) as f32;
        material.pbr_metallic_roughness.base_color_factor.0[3] *=
            (1.0 - 0.5 * mean_strength).clamp(0.0, 1.0);
    }

    if material.alpha_mode == Checked::Valid(AlphaMode::Opaque)
        && blend == BlendSupport::Representable
    {
        material.alpha_mode = Checked::Valid(AlphaMode::Blend);
    }
    Ok(())
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "alpha is clamped to 0.0..=1.0 before scaling to 0..=255"
)]
fn thin_albedo(albedo: [u8; 4], thin: [u8; 4], color: [f32; 3], rate: f32) -> [u8; 4] {
    let luma = (unit(thin[0]) + unit(thin[1]) + unit(thin[2])) / 3.0;
    let rate = if rate.is_finite() { rate.max(0.0) } else { 1.0 };
    let strength = (luma * unit(thin[3]) * rate).clamp(0.0, 1.0);
    let alpha = (unit(albedo[3]) * (1.0 - 0.5 * strength)).clamp(0.0, 1.0);
    let mut out = [0, 0, 0, (alpha * 255.0).round() as u8];
    for channel in 0..3 {
        let base = unit(albedo[channel]).powi(2);
        let tinted = base * (1.0 + strength * (color[channel] - 1.0));
        out[channel] = byte(tinted);
    }
    out
}

fn emission_enabled(named: &NamedMaterial) -> bool {
    matches!(
        named.functions.get("FEmission").map(String::as_str),
        Some("FEmissionMap" | "FEmissionConstant" | "FEmissionBlendRate") | None
    )
}

fn constant_emission_enabled(named: &NamedMaterial) -> bool {
    matches!(
        named.functions.get("FEmission").map(String::as_str),
        Some("FEmissionConstant" | "FEmissionBlendRate") | None
    )
}

fn apply_emissive_and_burn(
    builder: &mut Builder,
    images: &mut Images,
    source: &Source<'_>,
    named: &NamedMaterial,
    blend: BlendSupport,
    material: &mut Material,
) -> Result<(), ModelTextureError> {
    let emission_color = opt_three_of(
        named,
        &[
            "$Globals.fEmissionColor",
            "CBMaterial.fEmissionColor",
            "$Globals.fEmissiveColor",
            "CBBurnCommon.fBEmissiveColor",
        ],
    );
    let emission_power = opt_one_of(
        named,
        &[
            "$Globals.fEmissionPower",
            "CBMaterial.fEmissionPower",
            "$Globals.fEmissivePower",
            "CBMaterial.fEmissivePower",
        ],
    );
    let enabled = emission_enabled(named);

    if material.emissive_texture.is_some() {
        if enabled {
            if emission_color.is_some() || emission_power.is_some() {
                let color = emission_color.unwrap_or([1.0; 3]);
                let power = emission_power.unwrap_or(1.0);
                material.emissive_factor = EmissiveFactor(normalised_emissive(color, power));
            }
            return Ok(());
        }
        material.emissive_texture = None;
        material.emissive_factor = EmissiveFactor([0.0; 3]);
    }

    if let Some(TextureRef::Path(burn_path)) = named.textures.get("tAlbedoBurnMap") {
        let burn_path = String::from_utf8_lossy(burn_path.as_bytes()).into_owned();
        let clip = one_of(named, &["CBBurnCommon.fBAlphaClipThreshold"], 0.0);
        let threshold = one_of(named, &["CBBurnCommon.fBBlendAlphaThreshold"], 0.0);
        let band = one_of(named, &["CBBurnCommon.fBBlendAlphaBand"], 0.2);
        let blend_color = three_of(named, &["CBBurnCommon.fBBlendMapColor"], [1.0; 3]);
        let dd_factor = material_ctrl::dd_albedo_factor(named);

        if clip > 0.0
            && material.alpha_mode == Checked::Valid(AlphaMode::Opaque)
            && blend == BlendSupport::Representable
        {
            material.alpha_mode = Checked::Valid(AlphaMode::Mask);
            material.alpha_cutoff = Some(AlphaCutoff(0.5));
        }

        let active_emission = enabled
            .then_some(emission_color)
            .flatten()
            .filter(|c| c.iter().any(|v| *v > 0.0));
        let active_burn_growth =
            (threshold > 0.0 || dd_factor > 0.0) && blend_color.iter().any(|v| *v > 0.0);

        if active_emission.is_some() || active_burn_growth {
            let stem = burn_path.rsplit(['\\', '/']).next().unwrap_or(&burn_path);
            let key = format!("burn_emissive {burn_path} {clip} {threshold} {band}");
            let file = images.made_rgba(&key, &format!("{stem}.emissive"), || {
                let burn_img =
                    rgba(source, &burn_path).map_err(|source| ModelTextureError::TextureAt {
                        slot: "tAlbedoBurnMap".to_owned(),
                        path: burn_path.clone(),
                        source: Arc::new(source),
                    })?;
                Ok(burn_emissive_mask(&burn_img, clip, threshold, band))
            })?;
            let index = images.texture(builder, &file);
            material.emissive_texture = Some(gltf::json::texture::Info {
                index,
                tex_coord: 0,
                extensions: None,
                extras: None,
            });
            let color = active_emission.unwrap_or(blend_color);
            let power = emission_power.unwrap_or(1.0);
            material.emissive_factor = EmissiveFactor(normalised_emissive(color, power));
        }
        return Ok(());
    }

    if constant_emission_enabled(named)
        && let Some(color) = emission_color
        && color.iter().any(|v| *v > 0.0)
    {
        let power = emission_power.unwrap_or(1.0);
        material.emissive_factor = EmissiveFactor(normalised_emissive(color, power));
    }
    Ok(())
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "emissive mask weight clamped to 0.0..=1.0 before scaling to 0..=255"
)]
fn burn_emissive_mask(
    burn_img: &image::RgbaImage,
    clip: f32,
    threshold: f32,
    band: f32,
) -> image::RgbaImage {
    let (width, height) = burn_img.dimensions();
    image::RgbaImage::from_fn(width, height, |x, y| {
        let px = burn_img.get_pixel(x, y).0;
        let m = unit(px[1]);
        if m < clip {
            return image::Rgba([0, 0, 0, u8::MAX]);
        }
        let weight = if threshold > 0.0 || band > 0.0 {
            let s = if band == 0.0 {
                if m >= threshold { 1.0 } else { 0.0 }
            } else {
                ((m - threshold) / band).clamp(0.0, 1.0)
            };
            (1.0 - s).clamp(0.0, 1.0)
        } else {
            let avg = (unit(px[0]) + unit(px[1]) + unit(px[2])) / 3.0;
            m.max(avg).clamp(0.0, 1.0)
        };
        let v = (weight * 255.0).round() as u8;
        image::Rgba([v, v, v, u8::MAX])
    })
}

fn normalised_emissive(color: [f32; 3], power: f32) -> [f32; 3] {
    let power = if power.is_finite() {
        power.max(0.0)
    } else {
        1.0
    };
    let scaled = color.map(|c| {
        if c.is_finite() {
            (c * power).max(0.0)
        } else {
            0.0
        }
    });
    let max = scaled[0].max(scaled[1]).max(scaled[2]);
    if max > 1.0 {
        scaled.map(|c| (c / max).clamp(0.0, 1.0))
    } else {
        scaled
    }
}

fn opt_three_of(named: &NamedMaterial, keys: &[&str]) -> Option<[f32; 3]> {
    for key in keys {
        if let Some(values) = named.constants.get(*key)
            && values.len() >= 3
        {
            return Some([values[0], values[1], values[2]]);
        }
    }
    None
}

fn three_of(named: &NamedMaterial, keys: &[&str], default: [f32; 3]) -> [f32; 3] {
    opt_three_of(named, keys).unwrap_or(default)
}

fn opt_one_of(named: &NamedMaterial, keys: &[&str]) -> Option<f32> {
    for key in keys {
        if let Some(values) = named.constants.get(*key)
            && let Some(&first) = values.first()
        {
            return Some(first);
        }
    }
    None
}

fn one_of(named: &NamedMaterial, keys: &[&str], default: f32) -> f32 {
    opt_one_of(named, keys).unwrap_or(default)
}
