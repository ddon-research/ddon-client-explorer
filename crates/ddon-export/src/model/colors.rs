//! A material's colour mask baked into its base colour, once per colour set of the model's
//! montage, each set a `KHR_materials_variants` variant.
//!
//! A material whose `FAlbedo` switch chooses `FAlbedoMapAddColorMask` tints its albedo map by
//! its colour mask map (`tColorMaskMap`) in the pixel shader, in gamma 2.0: a colour texel is
//! squared when read and the output's square root is written. With the albedo texel `a`, the
//! mask texel `c` and `m = (1 - c.rgb) * fColorMaskRate`:
//!
//! 1. `albedo = a.rgb² * fAlbedoColor`;
//! 2. `albedo *= lerp(1, fColorMaskColor1, m.r)`;
//! 3. where `fColorMaskThreshold.x - m.r >= 0`, `albedo *= lerp(1, fColorMaskColor2, m.g)`;
//! 4. where `fColorMaskThreshold.z - m.g >= 0` and `fColorMaskThreshold.y - m.r >= 0`,
//!    `albedo *= lerp(1, fColorMaskColor3, m.b)`;
//!
//! and the texel written is `sqrt(albedo)` with the albedo texel's alpha. The mask texel is
//! read where the albedo texel is, by its place in each map.
//!
//! The constants are the material's own (`CBColorMask`, `$Globals`), and a colour set of the
//! model's montage (`rDDOModelMontage::applyCoreColor`) replaces `fColorMaskColor1..3` and
//! `fSpecularColor` for each material slot it names. The document's material is the set the
//! item's colour number picks ([`ddon_client::montage::color::ColorChoice`]), or the
//! material's own constants where it picks none; each set is a variant.

use super::Colors;
use super::error::ModelTextureError;
use super::sidecar::ColorMap;
use super::textures::{Images, rgba};
use super::{Source, materials};
use crate::gltf_builder::Builder;
use crate::texture::encode_png;
use ddon_client::material::NamedMaterial;
use ddon_client::montage::color::ColorChoice;
use gltf::json::Material;
use image::RgbaImage;
use std::sync::Arc;

/// The `FAlbedo` choice that applies the colour mask.
const COLOR_MASK_ALBEDO: &str = "FAlbedoMapAddColorMask";

/// The constants the colour mask reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaskConstants {
    /// `$Globals.fAlbedoColor`.
    pub albedo: [f32; 3],
    /// `CBColorMask.fColorMaskRate`.
    pub rate: [f32; 3],
    /// `CBColorMask.fColorMaskThreshold`.
    pub threshold: [f32; 3],
    /// `CBColorMask.fColorMaskColor1..3`.
    pub colors: [[f32; 3]; 3],
}

/// The texel the colour mask makes of albedo texel `albedo` and mask texel `mask` (RGBA, 8 bits
/// each) with `constants`.
pub fn color_mask(albedo: [u8; 4], mask: [u8; 4], constants: &MaskConstants) -> [u8; 4] {
    let mut colour = [0.0f32; 3];
    let mut weight = [0.0f32; 3];
    for channel in 0..3 {
        let texel = unit(albedo[channel]);
        colour[channel] = texel * texel * constants.albedo[channel];
        weight[channel] = (1.0 - unit(mask[channel])) * constants.rate[channel];
    }
    let tint = |colour: &mut [f32; 3], color: [f32; 3], weight: f32| {
        for (value, color) in colour.iter_mut().zip(color) {
            *value *= 1.0 + weight * (color - 1.0);
        }
    };
    let [red, green, blue] = weight;
    let [first, second, third] = constants.threshold;
    tint(&mut colour, constants.colors[0], red);
    if first - red >= 0.0 {
        tint(&mut colour, constants.colors[1], green);
    }
    if third - green >= 0.0 && second - red >= 0.0 {
        tint(&mut colour, constants.colors[2], blue);
    }
    [byte(colour[0]), byte(colour[1]), byte(colour[2]), albedo[3]]
}

/// A colour texel's 8-bit value as a fraction of 1.
pub(super) fn unit(value: u8) -> f32 {
    f32::from(value) / 255.0
}

/// The 8-bit value a gamma 2.0 program writes of `value`: its square root, rounded and clamped.
pub(super) fn byte(value: f32) -> u8 {
    let scaled = (value.max(0.0).sqrt() * 255.0).round().min(255.0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the value is rounded and clamped to 0..=255"
    )]
    let byte = scaled as u8;
    byte
}

/// A material's colour-mask constants as its states give them; `None` where its `FAlbedo`
/// switch does not choose the colour mask.
pub(super) fn constants(named: &NamedMaterial) -> Option<MaskConstants> {
    if named.functions.get("FAlbedo").map(String::as_str) != Some(COLOR_MASK_ALBEDO) {
        return None;
    }
    let three = |name: &str, default: f32| {
        let values = named.constants.get(name);
        let at = |index: usize| {
            values
                .and_then(|values| values.get(index))
                .copied()
                .unwrap_or(default)
        };
        [at(0), at(1), at(2)]
    };
    Some(MaskConstants {
        albedo: three("$Globals.fAlbedoColor", 1.0),
        rate: three("CBColorMask.fColorMaskRate", 0.0),
        threshold: three("CBColorMask.fColorMaskThreshold", 1.0),
        colors: [
            three("CBColorMask.fColorMaskColor1", 1.0),
            three("CBColorMask.fColorMaskColor2", 1.0),
            three("CBColorMask.fColorMaskColor3", 1.0),
        ],
    })
}

/// One colour set's values for a material slot.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SetColors {
    colors: [[f32; 3]; 3],
    specular: [f32; 3],
}

/// What a material's colour sets gave the document.
#[derive(Debug, Default)]
pub(super) struct Variants {
    /// Each set's material: the set and the material, `None` for the document's own.
    pub(super) materials: Vec<(u32, Option<Material>)>,
}

/// What the colouring of one material reads.
pub(super) struct Colouring<'s, 'a> {
    pub(super) source: &'s Source<'a>,
    pub(super) colors: Option<&'s Colors<'s>>,
    /// The model's material slot.
    pub(super) slot: usize,
    pub(super) material_count: usize,
}

/// `material` with its colour mask baked into its base colour by the set the item picks (or
/// its own constants), and a material for each other set of the montage. Nothing where the
/// material has no colour mask, or its maps do not read.
pub(super) fn colour(
    builder: &mut Builder,
    images: &mut Images,
    colouring: &Colouring<'_, '_>,
    named: &NamedMaterial,
    material: &mut Material,
) -> Result<Variants, ModelTextureError> {
    let Some(own) = constants(named) else {
        return Ok(Variants::default());
    };
    let path = |slot: &str| match named.textures.get(slot) {
        Some(ddon_client::material::TextureRef::Path(path)) => {
            Ok(String::from_utf8_lossy(path.as_bytes()).into_owned())
        }
        _ => Err(ModelTextureError::MissingTexturePath {
            slot: slot.to_owned(),
        }),
    };
    let albedo_path = path("tAlbedoMap")?;
    let mask_path = path("tColorMaskMap")?;
    let detail = super::material_ctrl::detail_albedo_layer(named)?;
    let mut maps = None;
    let stem = albedo_path
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(&albedo_path);
    let SlotColorSets { default, all: sets } = sets(colouring);
    let mut bake = |set: Option<u32>, colors: [[f32; 3]; 3]| -> Result<_, ModelTextureError> {
        let constants = MaskConstants { colors, ..own };
        let key = match &detail {
            Some((ex_path, factor, uv)) => {
                format!(
                    "color mask {albedo_path} {mask_path} {constants:?} {ex_path} {factor} {uv:?}"
                )
            }
            None => format!("color mask {albedo_path} {mask_path} {constants:?}"),
        };
        let name = set.map_or_else(
            || format!("{stem}.color"),
            |set| format!("{stem}.color{set}"),
        );
        let file = images.made(&key, &name, || {
            let (albedo, mask, ex) = if let Some(loaded) = &maps {
                loaded
            } else {
                let ex = load_detail_albedo(
                    colouring.source,
                    detail.as_ref().map(|(path, _, _)| path.as_str()),
                )?;
                maps.insert((
                    rgba(colouring.source, &albedo_path)?,
                    rgba(colouring.source, &mask_path)?,
                    ex,
                ))
            };
            let masked = baked(albedo, mask, |texel, mask| {
                color_mask(texel, mask, &constants)
            });
            let final_img = match (&detail, ex) {
                (Some((_, factor, uv)), Some(ex_img)) => {
                    super::material_ctrl::composite_detail_albedo(&masked, ex_img, *factor, *uv)
                }
                _ => masked,
            };
            Ok(encode_png(&final_img)?)
        })?;
        Ok(images.texture(builder, &file))
    };
    let specular_disabled =
        named.functions.get("FSpecular").map(String::as_str) == Some("FSpecularDisable");
    let default_colors = default.map_or(own.colors, |set| set.1.colors);
    let texture = bake(default.map(|set| set.0), default_colors)?;
    materials::set_base_color(material, texture);
    if !specular_disabled && let Some((_, set)) = default {
        materials::set_specular_color(material, set.specular);
    }
    let mut variants = Variants::default();
    for (set, values) in sets {
        if default.is_some_and(|default| default.0 == set) {
            variants.materials.push((set, None));
            continue;
        }
        let mut copy = material.clone();
        let texture = bake(Some(set), values.colors)?;
        materials::set_base_color(&mut copy, texture);
        if !specular_disabled {
            materials::set_specular_color(&mut copy, values.specular);
        }
        copy.name = copy.name.map(|name| format!("{name} color {set}"));
        variants.materials.push((set, Some(copy)));
    }
    Ok(variants)
}

fn load_detail_albedo(
    source: &Source<'_>,
    ex_path: Option<&str>,
) -> Result<Option<RgbaImage>, ModelTextureError> {
    ex_path
        .map(|ex_path| {
            rgba(source, ex_path).map_err(|source| ModelTextureError::TextureAt {
                slot: "tDDMaterialAlbedoMapEx".to_owned(),
                path: ex_path.to_owned(),
                source: Arc::new(source),
            })
        })
        .transpose()
}

struct SlotColorSets {
    default: Option<(u32, SetColors)>,
    all: Vec<(u32, SetColors)>,
}

/// The set the item picks with its values for the slot, and every set's values for it.
fn sets(colouring: &Colouring<'_, '_>) -> SlotColorSets {
    let Some(colors) = colouring.colors else {
        return SlotColorSets {
            default: None,
            all: Vec::new(),
        };
    };
    let records = colors.montage.colors();
    let all: Vec<(u32, SetColors)> = (0u32..)
        .zip(records)
        .filter_map(|(set, records)| {
            let record = records
                .iter()
                .find(|record| usize::try_from(record.index).ok() == Some(colouring.slot))?;
            let rgb = |value: [f32; 4]| [value[0], value[1], value[2]];
            Some((
                set,
                SetColors {
                    colors: record.color_mask().map(rgb),
                    specular: record.specular,
                },
            ))
        })
        .collect();
    let choice = colors
        .montage
        .color_set(colors.item, colouring.material_count);
    let picked = match choice {
        ColorChoice::None => None,
        ColorChoice::Set { set, .. } | ColorChoice::Own { set, .. } => Some(set),
    };
    let default = picked.and_then(|picked| all.iter().copied().find(|(set, _)| *set == picked));
    SlotColorSets { default, all }
}

/// The albedo map with `texel` applied to each of its texels and the second map's texel read at
/// its place in that map; a second map of no texels reads as white.
pub(super) fn baked(
    albedo: &RgbaImage,
    mask: &RgbaImage,
    texel: impl Fn([u8; 4], [u8; 4]) -> [u8; 4],
) -> RgbaImage {
    let (width, height) = albedo.dimensions();
    let (mask_width, mask_height) = mask.dimensions();
    let place = |at: u32, size: u32, mask_size: u32| {
        let scaled = u64::from(at) * u64::from(mask_size) / u64::from(size.max(1));
        u32::try_from(scaled)
            .unwrap_or(0)
            .min(mask_size.saturating_sub(1))
    };
    RgbaImage::from_fn(width, height, |x, y| {
        let albedo_texel = albedo.get_pixel(x, y).0;
        let mask_texel = if mask_width == 0 || mask_height == 0 {
            [255; 4]
        } else {
            mask.get_pixel(place(x, width, mask_width), place(y, height, mask_height))
                .0
        };
        image::Rgba(texel(albedo_texel, mask_texel))
    })
}

/// `names` added after the document's variants: the first one's number.
pub(super) fn add_variants(builder: &mut Builder, names: impl IntoIterator<Item = String>) -> u32 {
    use gltf::json::extensions::root::KhrMaterialsVariants;
    use gltf::json::extensions::scene::khr_materials_variants::Variant;
    let extensions = builder.root.extensions.get_or_insert_with(Default::default);
    let list = extensions
        .khr_materials_variants
        .get_or_insert_with(|| KhrMaterialsVariants {
            variants: Vec::new(),
        });
    let first = u32::try_from(list.variants.len()).unwrap_or(u32::MAX);
    list.variants
        .extend(names.into_iter().map(|name| Variant { name }));
    materials::uses(&mut builder.root, "KHR_materials_variants");
    first
}

/// Each primitive of the material in `slot` mapped to `mappings`, beside the mappings it
/// holds; whether there is one.
pub(super) fn map_primitives(
    builder: &mut Builder,
    slot: usize,
    mappings: &[gltf::json::extensions::mesh::Mapping],
) -> bool {
    use gltf::json::extensions::mesh::KhrMaterialsVariants;
    let mut mapped = false;
    for mesh in &mut builder.root.meshes {
        for primitive in &mut mesh.primitives {
            if primitive
                .material
                .is_some_and(|material| material.value() == slot)
            {
                let extensions = primitive.extensions.get_or_insert_with(Default::default);
                extensions
                    .khr_materials_variants
                    .get_or_insert_with(|| KhrMaterialsVariants {
                        mappings: Vec::new(),
                    })
                    .mappings
                    .extend_from_slice(mappings);
                mapped = true;
            }
        }
    }
    mapped
}

/// The montage's sets as the document's variants: each material's set materials pushed after
/// the others, each primitive of a coloured material mapped to them, and the sets named
/// `color <N>` at the root, the document's first variants. The sidecar's account of them.
pub(super) fn variants(
    builder: &mut Builder,
    colors: &Colors<'_>,
    found: Vec<(usize, Variants)>,
    material_count: usize,
) -> ColorMap {
    use gltf::json::extensions::mesh::Mapping;
    let montage = colors.montage;
    let mut warnings = Vec::new();
    let past = montage
        .color
        .iter()
        .filter(|record| {
            usize::try_from(record.index).map_or(true, |index| index >= material_count)
        })
        .count();
    if past > 0 {
        warnings.push(format!(
            "{past} COLOR_INFO records name a material slot at or past the model's \
             {material_count} materials"
        ));
    }
    let set = match montage.color_set(colors.item, material_count) {
        ColorChoice::Set { set, .. } | ColorChoice::Own { set, .. } => Some(set),
        ColorChoice::None => None,
    };
    let mut mapped = false;
    for (slot, variants) in found {
        if variants.materials.is_empty() {
            continue;
        }
        let mut mappings = Vec::new();
        for (set, material) in variants.materials {
            let index = match material {
                None => slot,
                Some(material) => builder.root.push(material).value(),
            };
            mappings.push(Mapping {
                material: u32::try_from(index).unwrap_or(u32::MAX),
                variants: vec![set],
            });
        }
        mapped |= map_primitives(builder, slot, &mappings);
    }
    if mapped {
        add_variants(
            builder,
            (0..montage.color_num).map(|set| format!("color {set}")),
        );
    }
    ColorMap {
        sets: montage.color_num,
        set,
        warnings,
    }
}
