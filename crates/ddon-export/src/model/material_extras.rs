//! Extended glTF material `extras` serialization for draw states, techniques, and secondary
//! texture slots.

use super::edit_colors::EditExtras;
use super::material_ctrl::MaterialCtrl;
use super::sidecar::{MaterialMap, TextureMap};
use super::textures::Images;
use crate::gltf_builder::Builder;
use ddon_client::Text;
use ddon_client::material::NamedMaterial;
use ddon_client::shader::{
    BlendDesc, BlendEquation, ComparisonFunc, DepthStencilDesc, Object, PASS_TYPES,
};
use gltf::json::{Index, Texture};
use serde::Serialize;
use std::collections::BTreeMap;

/// Texture slots beyond `tAlbedoMap`/`tNormalMap`/`tEmissionMap`/`tSpecularMap` exposed in
/// `extras.ddon.slot_textures` for multi-layer terrain, detail/status, lightmap, and water shaders.
const EXTENDED_SLOTS: &[(&str, &str)] = &[
    ("tAlbedoMap2", "FUVAlbedoMap2"),
    ("tNormalMap2", "FUVNormalMap2"),
    ("tDDMaterialAlbedoMapEx", "FUVDDMaterialAlbedoMapEx"),
    ("tDDMaterialNormalMapEx", "FUVDDMaterialNormalMapEx"),
    ("tAlbedoBlendMap", "FUVAlbedoBlendMap"),
    ("tLightMap", "FUVLightMap"),
    ("tDetailNormalMap", "FUVDetailNormalMap"),
    ("tWaterNormalMap", "FUVWaterNormalMap"),
    ("tReflectMap", "FUVReflectMap"),
    ("tEnvMap", "FUVEnvMap"),
];

/// A material's fields glTF has no place for, as its `extras`.
#[derive(Serialize)]
pub(super) struct MaterialExtras<'a> {
    pub(super) material: Option<usize>,
    pub(super) dti: Option<u32>,
    pub(super) textures: &'a [TextureMap],
    /// The alpha test, where `alphatest` is set: the document's alpha mode does not always
    /// hold it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) alphatest: Option<AlphaTest>,
    /// The draw pass and the blend and depth states the material is drawn with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) draw: Option<DrawExtras<'a>>,
    /// The material's states named by the effect file, and what the document does not apply.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) ddon: Option<DdonExtras<'a>>,
}

/// The named states and what of them the document does not apply.
#[derive(Serialize)]
pub(super) struct DdonExtras<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) states: Option<&'a NamedMaterial>,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    pub(super) not_applied: &'a [String],
    /// What the character edit wrote into the material.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) edit: Option<&'a EditExtras>,
    /// Structured `cDDMaterialCtrl` (`CBDDMaterialParam` and `CBBurnCommon`) parameters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) material_ctrl: Option<MaterialCtrl>,
    /// Extended texture slot references into the glTF document's `textures` array.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) slot_textures: BTreeMap<String, SlotTextureExtras>,
}

/// A material's draw pass and the states its handles name.
#[derive(Serialize)]
pub(super) struct DrawExtras<'a> {
    /// `draw_pass`: an `nDraw::PASS_TYPE`.
    pub(super) draw_pass: u8,
    /// The pass's name, where `nDraw::PASS_TYPE` names it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) pass: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) blend: Option<BlendExtras<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) depth: Option<DepthExtras<'a>>,
}

/// A blend state: its name and, where it blends the first render target, its equations.
#[derive(Serialize)]
pub(super) struct BlendExtras<'a> {
    pub(super) state: Option<&'a Text>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) color: Option<BlendEquation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) alpha: Option<BlendEquation>,
    /// `Some(false)` when `wmask[0]` writes none of red, green, or blue.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) color_write: Option<bool>,
    /// `Some(true)` when `BLEND_DESC::atc_enable` (alpha-to-coverage) is set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) alpha_to_coverage: Option<bool>,
}

/// A depth state: its name, its depth test's function (`None` without the test) and whether it
/// writes depth.
#[derive(Serialize)]
pub(super) struct DepthExtras<'a> {
    pub(super) state: Option<&'a Text>,
    pub(super) test: Option<ComparisonFunc>,
    pub(super) write: bool,
}

/// A material's alpha test: its `nDraw::COMPARISON_FUNC` and its reference value.
#[derive(Serialize)]
pub(super) struct AlphaTest {
    pub(super) alphatest_func: u8,
    pub(super) alphatest_ref: u8,
}

/// Reference to an extended texture slot registered in glTF `textures`.
///
/// Field `index` keeps the standard glTF property name so multi-part scene assembly shifts it
/// alongside standard material texture indices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(super) struct SlotTextureExtras {
    pub(super) index: Index<Texture>,
    pub(super) tex_coord: u32,
}

pub(super) fn build_draw_extras<'a>(
    draw_pass: u8,
    blend: Option<(&'a Object, &'a BlendDesc)>,
    depth: Option<(&'a Object, &'a DepthStencilDesc)>,
) -> DrawExtras<'a> {
    DrawExtras {
        draw_pass,
        pass: PASS_TYPES.get(usize::from(draw_pass)).copied(),
        blend: blend.map(|(object, desc)| {
            let blends = desc.blends(0);
            let wm = desc.wmask[0];
            let color_write = (!(wm.red || wm.green || wm.blue)).then_some(false);
            BlendExtras {
                state: object.name.as_ref(),
                color: blends.then(|| desc.color()),
                alpha: blends.then(|| desc.alpha()),
                color_write,
                alpha_to_coverage: desc.atc_enable.then_some(true),
            }
        }),
        depth: depth.map(|(object, desc)| DepthExtras {
            state: object.name.as_ref(),
            test: desc.depth_enable.then(|| desc.depth_func()),
            write: desc.depth_wmask,
        }),
    }
}

/// Registers any converted extended-slot textures in `builder` and returns their slot map.
pub(super) fn collect_slot_textures(
    builder: &mut Builder,
    images: &mut Images,
    map: &MaterialMap,
    named: Option<&NamedMaterial>,
) -> BTreeMap<String, SlotTextureExtras> {
    let mut out = BTreeMap::new();
    for &(slot, uv_func) in EXTENDED_SLOTS {
        let Some(tex) = map
            .textures
            .iter()
            .find(|entry| entry.slot == slot && entry.file.is_some())
        else {
            continue;
        };
        let Some(file) = tex.file.as_deref() else {
            continue;
        };
        let index = images.texture(builder, file);
        let tex_coord = named
            .and_then(|n| n.functions.get(uv_func))
            .is_some_and(|func| func == "FUVSecondary")
            .into();
        out.insert(slot.to_owned(), SlotTextureExtras { index, tex_coord });
    }
    out
}
