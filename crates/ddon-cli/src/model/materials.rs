//! A model's materials as glTF materials: the albedo, normal and emission textures, the alpha
//! mode, and the material's fields glTF has no place for in its `extras`.
//!
//! A material's alpha follows its `MATERIAL_INFO`: `BLEND` where its blend state blends the
//! first render target; else, where `alphatest` is set, `MASK` at the least alpha its
//! `alphatest_func` passes against `alphatest_ref`; else `OPAQUE`. The alpha test itself is in
//! the material's `extras`. Its metalness is 0, and its `tEmissionMap` is its emissive texture.

use super::document::{Builder, extras};
use super::sidecar::{MaterialMap, TextureMap};
use super::textures::Images;
use ddon_client::material::MaterialInfo;
use ddon_client::model::vertex::HANDLE_INDEX;
use ddon_client::shader::{Effect, ObjectBody};
use gltf::json::Material;
use gltf::json::material::{AlphaCutoff, AlphaMode, EmissiveFactor, StrengthFactor};
use gltf::json::validation::Checked;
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
