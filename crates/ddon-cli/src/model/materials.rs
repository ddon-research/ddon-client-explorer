//! A model's materials as glTF materials: the albedo, normal and emission textures, the alpha
//! mode, and the material's fields glTF has no place for in its `extras`.
//!
//! A material's alpha follows its `MATERIAL_INFO`: `BLEND` where its blend state blends the
//! first render target; else, where `alphatest` is set, `MASK` at the least alpha its
//! `alphatest_func` passes against `alphatest_ref`; else `OPAQUE`. The alpha test itself is in
//! the material's `extras`. Its metalness is 0, and its `tEmissionMap` is its emissive texture.
//!
//! Its specular term is `pow(N.H, fShininess) * fSpecularColor`, masked by the specular map's
//! green channel (`tSpecularMap`): `KHR_materials_specular`'s colour factor is
//! `$Globals.fSpecularColor`, and its texture holds that channel in its alpha. The roughness is
//! the Blinn-Phong exponent `n = fShininess` as a microfacet roughness: `alpha² = 2 / (n + 2)`,
//! and glTF's roughness is `sqrt(alpha)`, so `(2 / (n + 2))^(1/4)`. The material's named states
//! are in its `extras` under `ddon.states`, with what the document does not apply: an albedo
//! blend map read at the view-space normal (`FUVViewNormal`) depends on the view.

use super::colors::{self, Variants};
use super::document::{Builder, extras};
use super::sidecar::{MaterialMap, TextureMap};
use super::textures::{Images, rgba};
use super::{Colors, Source};
use crate::texture::encode_png;
use ddon_client::material::EffectNames;
use ddon_client::material::{MaterialInfo, NamedMaterial, TextureRef};
use ddon_client::model::vertex::HANDLE_INDEX;
use ddon_client::shader::{Effect, ObjectBody};
use gltf::json::extensions::material::SpecularColorFactor;
use gltf::json::material::{AlphaCutoff, AlphaMode, EmissiveFactor, StrengthFactor};
use gltf::json::validation::Checked;
use gltf::json::{Index, Material};
use serde::Serialize;

/// A material's fields glTF has no place for, as its `extras`.
#[derive(Serialize)]
struct MaterialExtras<'a> {
    material: Option<usize>,
    dti: Option<u32>,
    textures: &'a [TextureMap],
    /// The alpha test, where `alphatest` is set: the document's alpha mode does not always
    /// hold it.
    #[serde(skip_serializing_if = "Option::is_none")]
    alphatest: Option<AlphaTest>,
    /// The material's states named by the effect file, and what the document does not apply.
    #[serde(skip_serializing_if = "Option::is_none")]
    ddon: Option<DdonExtras<'a>>,
}

/// The named states and what of them the document does not apply.
#[derive(Serialize)]
struct DdonExtras<'a> {
    states: &'a NamedMaterial,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    not_applied: &'a [String],
}

/// A material's alpha test: its `nDraw::COMPARISON_FUNC` and its reference value.
#[derive(Serialize)]
struct AlphaTest {
    alphatest_func: u8,
    alphatest_ref: u8,
}

/// The glTF material of a material map: its albedo and normal textures, the rest in `extras`.
pub(super) fn gltf_material(
    builder: &mut Builder,
    map: &MaterialMap,
    info: Option<&MaterialInfo>,
    named: Option<&NamedMaterial>,
    images: &mut Images,
) -> Material {
    let mut material = Material {
        name: Some(map.name.clone()),
        extras: extras(&MaterialExtras {
            material: map.material,
            dti: map.dti,
            textures: &map.textures,
            alphatest: info.filter(|info| info.alphatest).map(|info| AlphaTest {
                alphatest_func: info.alphatest_func,
                alphatest_ref: info.alphatest_ref,
            }),
            ddon: named.map(|states| DdonExtras {
                states,
                not_applied: &map.not_applied,
            }),
        }),
        ..Material::default()
    };
    material.pbr_metallic_roughness.metallic_factor = StrengthFactor(0.0);
    for texture in &map.textures {
        let Some(file) = texture.file.as_deref() else {
            continue;
        };
        match texture.slot.as_str() {
            "tAlbedoMap" if material.pbr_metallic_roughness.base_color_texture.is_none() => {
                let index = images.texture(builder, file);
                material.pbr_metallic_roughness.base_color_texture =
                    Some(gltf::json::texture::Info {
                        index,
                        tex_coord: 0,
                        extensions: None,
                        extras: None,
                    });
            }
            "tNormalMap" if material.normal_texture.is_none() => {
                let index = images.texture(builder, file);
                material.normal_texture = Some(gltf::json::material::NormalTexture {
                    index,
                    scale: 1.0,
                    tex_coord: 0,
                    extensions: None,
                    extras: None,
                });
            }
            "tEmissionMap" if material.emissive_texture.is_none() => {
                let index = images.texture(builder, file);
                material.emissive_texture = Some(gltf::json::texture::Info {
                    index,
                    tex_coord: 0,
                    extensions: None,
                    extras: None,
                });
                material.emissive_factor = EmissiveFactor([1.0; 3]);
            }
            _ => {}
        }
    }
    material
}

/// `nDraw::COMPARISON_FUNC`'s `GREATER`: the alpha passes above the reference.
const GREATER: u8 = 4;
/// `nDraw::COMPARISON_FUNC`'s `GREATER_EQUAL`: the alpha passes at the reference and above.
const GREATER_EQUAL: u8 = 6;
/// `nDraw::COMPARISON_FUNC`'s `ALWAYS`: every alpha passes.
const ALWAYS: u8 = 7;

/// `material`'s alpha from its `MATERIAL_INFO`: `BLEND` where its blend state blends the
/// first render target; else, where `alphatest` is set, `MASK` at the least alpha the test
/// passes in 8 bits (`(alphatest_ref + 1) / 255` for `GREATER`, `alphatest_ref / 255` for
/// `GREATER_EQUAL`), `OPAQUE` for `ALWAYS`; else `OPAQUE`. A test of any other function draws
/// opaque, and the reason is returned for the sidecar.
pub(super) fn alpha(
    material: &mut Material,
    info: Option<&MaterialInfo>,
    effect: &Effect,
) -> Option<String> {
    let info = info?;
    if blends(effect, info.bsstate) {
        material.alpha_mode = Checked::Valid(AlphaMode::Blend);
        return None;
    }
    if !info.alphatest {
        return None;
    }
    let least = match info.alphatest_func {
        GREATER => u16::from(info.alphatest_ref) + 1,
        GREATER_EQUAL => u16::from(info.alphatest_ref),
        ALWAYS => return None,
        func => {
            return Some(format!(
                "alphatest_func {func} (alphatest_ref {}) has no glTF alpha mode: drawn opaque",
                info.alphatest_ref
            ));
        }
    };
    material.alpha_mode = Checked::Valid(AlphaMode::Mask);
    material.alpha_cutoff = Some(AlphaCutoff(f32::from(least) / 255.0));
    None
}

/// `nDraw::BLEND_DESC::blend_enable`'s bit of the first render target: the bit after
/// `atc_enable` in the desc's first word (`nDrawBlendState.h`).
const BLEND_ENABLE_FIRST_TARGET: u32 = 1 << 1;

/// Whether the blend state `handle` names blends the first render target: its object in the
/// effect file holds an `nDraw::BLEND_DESC`.
pub(super) fn blends(effect: &Effect, handle: u32) -> bool {
    let Ok(index) = usize::try_from(handle & HANDLE_INDEX) else {
        return false;
    };
    let Some(Some(object)) = effect.objects.get(index) else {
        return false;
    };
    let ObjectBody::Kept(kept) = &object.body else {
        return false;
    };
    let Some(word) = kept.bytes.first_chunk::<4>() else {
        return false;
    };
    object.kind_name() == Some("BLEND")
        && u32::from_le_bytes(*word) & BLEND_ENABLE_FIRST_TARGET != 0
}

/// The `FUVAlbedoBlendMap` choice that reads the albedo blend map at the view-space normal.
const VIEW_NORMAL_UV: &str = "FUVViewNormal";

/// What of a material's states the document does not apply, each with why.
pub(super) fn not_applied(named: &NamedMaterial) -> Vec<String> {
    let blend = named.textures.contains_key("tAlbedoBlendMap");
    let view = named.functions.get("FUVAlbedoBlendMap").map(String::as_str) == Some(VIEW_NORMAL_UV);
    if blend && view {
        vec![
            "tAlbedoBlendMap with $Globals.fAlbedoBlendColor: read at the view-space normal \
             (FUVViewNormal), so it depends on the view and is not baked"
                .to_owned(),
        ]
    } else {
        Vec::new()
    }
}

/// `material`'s base colour texture `texture`.
pub(super) fn set_base_color(material: &mut Material, texture: Index<gltf::json::Texture>) {
    material.pbr_metallic_roughness.base_color_texture = Some(gltf::json::texture::Info {
        index: texture,
        tex_coord: 0,
        extensions: None,
        extras: None,
    });
}

/// `material`'s `KHR_materials_specular` colour factor `color`.
pub(super) fn set_specular_color(material: &mut Material, color: [f32; 3]) {
    let extensions = material.extensions.get_or_insert_with(Default::default);
    let specular = extensions.specular.get_or_insert_with(Default::default);
    specular.specular_color_factor = SpecularColorFactor(color);
}

/// The roughness of Blinn-Phong exponent `shininess`: `(2 / (n + 2))^(1/4)`, 1 for an exponent
/// of 0 or less.
pub fn roughness(shininess: f32) -> f32 {
    if shininess <= 0.0 || !shininess.is_finite() {
        return 1.0;
    }
    (2.0 / (shininess + 2.0)).sqrt().sqrt()
}

/// `material`'s specular and roughness from its named states: the colour factor, the specular
/// map's green channel as the specular texture's alpha, and the roughness of `fShininess`.
pub(super) fn specular(
    builder: &mut Builder,
    images: &mut Images,
    source: &Source<'_>,
    named: &NamedMaterial,
    material: &mut Material,
) -> Option<String> {
    let value = |name: &str| named.constants.get(name);
    if let Some(&[n, ..]) = value("$Globals.fShininess").map(Vec::as_slice) {
        material.pbr_metallic_roughness.roughness_factor = StrengthFactor(roughness(n));
    }
    if let Some(&[r, g, b, ..]) = value("$Globals.fSpecularColor").map(Vec::as_slice) {
        set_specular_color(material, [r, g, b]);
    }
    let Some(TextureRef::Path(path)) = named.textures.get("tSpecularMap") else {
        return None;
    };
    let path = String::from_utf8_lossy(path.as_bytes()).into_owned();
    let stem = path.rsplit(['\\', '/']).next().unwrap_or(&path);
    let made = images.made(
        &format!("specular {path}"),
        &format!("{stem}.specular"),
        || {
            let map = rgba(source, &path)?;
            let alpha = image::RgbaImage::from_fn(map.width(), map.height(), |x, y| {
                image::Rgba([255, 255, 255, map.get_pixel(x, y).0[1]])
            });
            encode_png(&alpha)
        },
    );
    let file = match made {
        Ok(file) => file,
        Err(why) => return Some(format!("tSpecularMap {path}: {why}")),
    };
    let texture = images.texture(builder, &file);
    let extensions = material.extensions.get_or_insert_with(Default::default);
    let specular = extensions.specular.get_or_insert_with(Default::default);
    specular.specular_texture = Some(gltf::json::texture::Info {
        index: texture,
        tex_coord: 0,
        extensions: None,
        extras: None,
    });
    None
}

/// `extension` listed in the document's `extensionsUsed`, once.
pub(super) fn uses(root: &mut gltf::json::Root, extension: &str) {
    if !root.extensions_used.iter().any(|used| used == extension) {
        root.extensions_used.push(extension.to_owned());
    }
}

/// Each of the model's materials as a glTF material pushed in slot order: its textures, alpha,
/// specular and roughness, and its colour mask baked; each coloured material's other colour
/// sets, to be pushed after the rest.
pub(super) fn build(
    builder: &mut Builder,
    images: &mut Images,
    source: &Source<'_>,
    colors: Option<&Colors<'_>>,
    maps: &mut [MaterialMap],
) -> Vec<(usize, Variants)> {
    let count = source.model.materials.len();
    let names = EffectNames::new(source.effect);
    let mut variants = Vec::new();
    for (slot, material) in maps.iter_mut().enumerate() {
        let info = material
            .material
            .and_then(|index| source.materials?.materials.get(index));
        let named = material
            .material
            .and_then(|index| source.materials?.named(index, &names).ok());
        if let Some(named) = &named {
            material.not_applied = not_applied(named);
        }
        let mut gltf_material = gltf_material(builder, material, info, named.as_ref(), images);
        material.alpha_warning = alpha(&mut gltf_material, info, source.effect);
        if let Some(named) = &named {
            let colouring = colors::Colouring {
                source,
                colors,
                slot,
                material_count: count,
            };
            material.color_warnings.extend(specular(
                builder,
                images,
                source,
                named,
                &mut gltf_material,
            ));
            match colors::colour(builder, images, &colouring, named, &mut gltf_material) {
                Ok(found) => variants.push((slot, found)),
                Err(why) => material.color_warnings.push(why),
            }
        }
        builder.root.push(gltf_material);
    }
    if builder.root.materials.iter().any(|material| {
        material
            .extensions
            .as_ref()
            .is_some_and(|e| e.specular.is_some())
    }) {
        uses(&mut builder.root, "KHR_materials_specular");
    }
    variants
}
