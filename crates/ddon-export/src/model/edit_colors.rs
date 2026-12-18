//! A character edit's colours written into its model's materials, and the albedo programs that
//! read them baked into the base colour.
//!
//! The edit's constants ([`ddon_client::character_edit::colors::edit_constants`]) replace the
//! material's own before any bake, for each member the material's constant buffers hold. The
//! programs work in gamma 2.0: a colour texel is squared when read, and the square root of the
//! result is written, with the albedo texel's alpha. With the albedo texel `a`:
//!
//! - `FAlbedoMap`: `albedo = a.rgb² · fAlbedoColor`.
//! - `FEditSimpleAlbedoMapAlphaMap` (the edited skin), with the albedo blend map's texel `b` read
//!   where the albedo texel is, `C = $Globals.fAlbedoBlendColor`, `r =
//!   CBBurnCommon.fBAlbedoBlendRate` and `r2 = CBBurnCommon.fBAlbedoBlendRate2`:
//!   `albedo = a.rgb² · lerp(1, a.rgb², r) · lerp(1, a.rgb², (1 − a.a) · r2) · lerp(1, b.rgb² ·
//!   C.rgb, b.a · C.w)`. At rest (`C` white, `r` and `r2` 0) the blend map still darkens the
//!   albedo where it is not white.
//! - `FAlbedoMapBlendMaxAlpha` (the makeup), with the blend map's texel `b` read where the
//!   albedo texel is and `C = $Globals.fAlbedoBlendColor`: `albedo = lerp(a.rgb² ·
//!   fAlbedoColor, b.rgb² · C.rgb, b.a · C.w)`, and the alpha written is `max(a.a, b.a)`.
//! - `FBurnSimpleAlbedoMapAddBurnMap` (the burn map), with the burn map's green value `m` read
//!   where the albedo texel is, `A = a.rgb² · fAlbedoColor`, and from `CBBurnCommon` the burn
//!   colour `K = fBBlendMapColor`, `t = fBBlendAlphaThreshold`, `w = fBBlendAlphaBand` and `r =
//!   fBAlbedoBlendRate`: with `s = (m ≥ t ? 1 : 0)` where `w` is 0 and `saturate((m − t) / w)`
//!   otherwise, `albedo = lerp(A · lerp(1, A, r) · K, A, s)`. A texel whose `m` is under
//!   `fBAlphaClipThreshold` is discarded, and written with alpha 0. Its blend map adds `b.rgb² ·
//!   C.rgb · C.w · b.a` to `A`; read at the view-space normal it depends on the view and is left
//!   out, and read anywhere else the albedo is not baked. A white `fAlbedoColor`, no clip and a
//!   hard edge at a threshold of 0 leave every texel as it is, and the albedo map is kept.
//!
//! When a material holds `tDDMaterialAlbedoMapEx` and `CBDDMaterialParam.fDDMaterialFactor.x` is
//! above 0, that detail layer is sampled with any UV scale/offset transform on the slot and
//! blended over the base albedo in gamma 2.0 (`lerp(base, ex², ex.a · fDDMaterialFactor.x)`).
//!
//! The edit's textures replace the material's own before the bake
//! ([`super::edit_textures`]). The detail normal power is baked into the normal map
//! ([`super::detail_normal`]). An edit constant no bake reads is listed with its value in what
//! the document does not apply: `FAlbedoMapAdd` (the eyes) writes `a.rgb² · fAlbedoColor +
//! b.rgb² · C.rgb · C.w · b.a` with the albedo map's texel `a` read at the view-space normal and
//! the blend map's texel `b` at the primary coordinates, so its `fAlbedoColor` depends on the
//! view.

use super::Source;
use super::colors::{baked, byte, unit};
use super::detail_normal;
use super::edit_textures::EditTextureSource;
use super::error::{EditPathError, EditReadError, ModelTextureError};
use super::material_ctrl;
use super::materials::VIEW_NORMAL_UV;
use super::textures::{Images, rgba};
use crate::gltf_builder::Builder;
use ddon_client::Layout;
use ddon_client::character_edit::colors::{
    ALBEDO_BLEND_COLOR, ALBEDO_BLEND_RATE, ALBEDO_BLEND_RATE2, ALBEDO_COLOR, EditConstant,
    EditPalettes, EditPart, edit_constants,
};
use ddon_client::character_edit::textures::{
    EYEBROW_PALETTE, EditTextures, PaletteSet, TexturePalettes, edit_textures,
};
use ddon_client::character_edit::{CharacterEdit, EditColors, EditParam};
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::dti::{self, ResPathId};
use ddon_client::index::{ArchiveIndex, ByteSource, SourceName};
use ddon_client::material::{NamedMaterial, TextureRef};
use ddon_client::montage::color::ConstantMember;
use ddon_client::tbl2::{CharacterEditColorDef, CharacterEditTexturePalette};
use gltf::json::{Index, Texture};
use serde::Serialize;
use std::sync::Arc;

/// The `FAlbedo` choice that multiplies the albedo map by `fAlbedoColor`.
const ALBEDO_MAP: &str = "FAlbedoMap";
/// The `FAlbedo` choice of the edited skin.
const EDIT_SKIN: &str = "FEditSimpleAlbedoMapAlphaMap";
/// The `FAlbedo` choice that tints the albedo map by its colour mask, which reads
/// `fAlbedoColor` too.
const COLOR_MASK: &str = "FAlbedoMapAddColorMask";
/// The `FAlbedo` choice of the makeup: the albedo map under its blend map, the greater alpha.
const MAKEUP: &str = "FAlbedoMapBlendMaxAlpha";
/// The `FAlbedo` choice of the burn map: the albedo map plus its blend map, toward the burn
/// colour where the burn map is under its threshold.
const BURN: &str = "FBurnSimpleAlbedoMapAddBurnMap";

/// A map an albedo program reads beside the albedo map: its texture slot, the function that
/// gives where it is read, and what of the program it carries.
#[derive(Clone, Copy)]
struct SecondMap {
    slot: &'static str,
    uv: &'static str,
    carries: &'static str,
}

/// The albedo blend map.
const BLEND_MAP: SecondMap = SecondMap {
    slot: "tAlbedoBlendMap",
    uv: "FUVAlbedoBlendMap",
    carries: "blend",
};
/// The albedo burn map.
const BURN_MAP: SecondMap = SecondMap {
    slot: "tAlbedoBurnMap",
    uv: "FUVAlbedoBurnMap",
    carries: "burn",
};

/// Which palette rows an export writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaletteVariants {
    /// The rows the edit picks.
    #[default]
    Off,
    /// Those, and each other row of a palette as a `KHR_materials_variants` variant of the
    /// materials whose baked colour it gives (`super::edit_variants`).
    EachRow,
}

/// The character edit an export applies: its values, the palettes and the model it colours.
pub struct Edit<'a> {
    pub param: &'a EditParam,
    pub palettes: &'a EditPalettes,
    pub part: EditPart,
    /// The edit's textures; `None` where no texture palette was read.
    pub textures: Option<&'a EditTextureSource<'a>>,
    pub variants: PaletteVariants,
}

/// The constants the edited skin's albedo reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkinConstants {
    /// `$Globals.fAlbedoBlendColor`.
    pub blend_color: [f32; 4],
    /// `CBBurnCommon.fBAlbedoBlendRate`.
    pub rate: f32,
    /// `CBBurnCommon.fBAlbedoBlendRate2`.
    pub rate2: f32,
}

/// The texel `FAlbedoMap` makes of albedo texel `albedo` with `fAlbedoColor` `color`.
pub fn albedo_color(albedo: [u8; 4], color: [f32; 3]) -> [u8; 4] {
    let mut out = albedo;
    for (channel, factor) in out.iter_mut().zip(color) {
        let texel = unit(*channel);
        *channel = byte(texel * texel * factor);
    }
    out
}

/// The texel `FEditSimpleAlbedoMapAlphaMap` makes of albedo texel `albedo` and blend map texel
/// `blend` (RGBA, 8 bits each) with `constants`.
pub fn edit_skin(albedo: [u8; 4], blend: [u8; 4], constants: &SkinConstants) -> [u8; 4] {
    let alpha = unit(albedo[3]);
    let weight = unit(blend[3]) * constants.blend_color[3];
    let mut out = albedo;
    for channel in 0..3 {
        let a2 = unit(albedo[channel]).powi(2);
        let b2 = unit(blend[channel]).powi(2);
        let value = a2
            * (1.0 + constants.rate * (a2 - 1.0))
            * (1.0 + (1.0 - alpha) * constants.rate2 * (a2 - 1.0))
            * (1.0 + weight * (b2 * constants.blend_color[channel] - 1.0));
        out[channel] = byte(value);
    }
    out
}

/// The constants the makeup's albedo reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MakeupConstants {
    /// `$Globals.fAlbedoColor`.
    pub color: [f32; 3],
    /// `$Globals.fAlbedoBlendColor`.
    pub blend_color: [f32; 4],
}

/// The texel `FAlbedoMapBlendMaxAlpha` makes of albedo texel `albedo` and blend map texel
/// `blend` (RGBA, 8 bits each) with `constants`.
pub fn edit_makeup(albedo: [u8; 4], blend: [u8; 4], constants: &MakeupConstants) -> [u8; 4] {
    let weight = unit(blend[3]) * constants.blend_color[3];
    let mut out = [0, 0, 0, albedo[3].max(blend[3])];
    for channel in 0..3 {
        let base = unit(albedo[channel]).powi(2) * constants.color[channel];
        let over = unit(blend[channel]).powi(2) * constants.blend_color[channel];
        out[channel] = byte(base + weight * (over - base));
    }
    out
}

/// The constants the burn map's albedo reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BurnConstants {
    /// `$Globals.fAlbedoColor`.
    pub color: [f32; 3],
    /// `CBBurnCommon.fBBlendMapColor`, the burn colour.
    pub blend_color: [f32; 3],
    /// `CBBurnCommon.fBAlphaClipThreshold`: a texel whose burn value is under it is discarded.
    pub clip: f32,
    /// `CBBurnCommon.fBBlendAlphaThreshold`.
    pub threshold: f32,
    /// `CBBurnCommon.fBBlendAlphaBand`: the width over which the burn fades; 0 for a hard edge.
    pub band: f32,
    /// `CBBurnCommon.fBAlbedoBlendRate`.
    pub rate: f32,
}

impl BurnConstants {
    /// Whether every texel comes out as the albedo map's own: a white `fAlbedoColor`, no clip,
    /// and a hard edge at a threshold no burn value is under.
    fn at_rest(&self) -> bool {
        #[expect(
            clippy::float_cmp,
            reason = "white and a band of 0 are the exact values that leave a texel as it is"
        )]
        let rest = self.color == [1.0; 3] && self.band == 0.0;
        rest && self.clip <= 0.0 && self.threshold <= 0.0
    }
}

/// The texel `tDDMaterialAlbedoMapEx` makes over base albedo texel `albedo` with detail
/// texel `detail` (RGBA, 8 bits each) at blend factor `factor` (`CBDDMaterialParam.fDDMaterialFactor.x`).
pub fn detail_albedo(albedo: [u8; 4], detail: [u8; 4], factor: f32) -> [u8; 4] {
    let factor = if factor.is_finite() {
        factor.max(0.0)
    } else {
        0.0
    };
    let weight = (unit(detail[3]) * factor).clamp(0.0, 1.0);
    let mut out = albedo;
    for channel in 0..3 {
        let base = unit(albedo[channel]).powi(2);
        let over = unit(detail[channel]).powi(2);
        out[channel] = byte(base + weight * (over - base));
    }
    out
}

/// The texel `FBurnSimpleAlbedoMapAddBurnMap` makes of albedo texel `albedo` and burn map
/// texel `burn` (RGBA, 8 bits each) with `constants`, the blend map left out.
pub fn burn(albedo: [u8; 4], burn: [u8; 4], constants: &BurnConstants) -> [u8; 4] {
    let value = unit(burn[1]);
    let weight = if constants.band == 0.0 {
        if value >= constants.threshold {
            1.0
        } else {
            0.0
        }
    } else {
        ((value - constants.threshold) / constants.band).clamp(0.0, 1.0)
    };
    let alpha = if value < constants.clip { 0 } else { albedo[3] };
    let mut out = [0, 0, 0, alpha];
    for channel in 0..3 {
        let base = unit(albedo[channel]).powi(2) * constants.color[channel];
        let burnt = base * (1.0 + constants.rate * (base - 1.0)) * constants.blend_color[channel];
        out[channel] = byte(burnt + weight * (base - burnt));
    }
    out
}

/// An edit constant as the material's `extras` give it.
#[derive(Serialize)]
pub(super) struct EditedConstant {
    /// `<buffer>.<member>`.
    constant: String,
    value: Vec<f32>,
    /// The `cEditParam` member it is worked out from.
    field: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    palette: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    row: Option<usize>,
}

/// What an edit gave a material, as its `extras` give it.
#[derive(Serialize)]
pub(super) struct EditExtras {
    /// `body`, `hair`, `beard` or `makeup`.
    part: &'static str,
    /// `MATERIAL_INFO.id`.
    id: u16,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    constants: Vec<EditedConstant>,
}

/// `named` with `edit`'s constants for a material with `MATERIAL_INFO.id` `id` written over
/// its own, for each member its buffers hold; what the material's `extras` record, and what of
/// the edit the document does not apply.
pub(super) fn apply(
    named: &mut NamedMaterial,
    id: u16,
    edit: &Edit<'_>,
) -> (EditExtras, Vec<String>) {
    let written = write(named, id, edit, &edit.param.colors());
    let albedo = named.functions.get("FAlbedo").map_or("", String::as_str);
    let view = named.functions.get("FUVAlbedoMap").map(String::as_str) == Some(VIEW_NORMAL_UV);
    let not_applied: Vec<String> = written
        .iter()
        .filter(|constant| {
            !baked_by(albedo, constant.value.target) && !detail_normal::bakes(named, constant)
        })
        .map(|constant| {
            let target = constant.value.target;
            let why = if view && target == ALBEDO_COLOR {
                format!(
                    "under FAlbedo {albedo} it multiplies tAlbedoMap read at the view-space \
                     normal (FUVAlbedoMap {VIEW_NORMAL_UV}), which depends on the view and \
                     glTF has no texture coordinate for"
                )
            } else {
                format!("no bake reads it under FAlbedo {albedo}")
            };
            format!(
                "{}.{} = {:?} from {}: {why}",
                target.buffer, target.member, constant.value.value, constant.field
            )
        })
        .collect();
    let extras = EditExtras {
        part: part_name(edit.part),
        id,
        constants: written
            .into_iter()
            .map(|constant| EditedConstant {
                constant: format!(
                    "{}.{}",
                    constant.value.target.buffer, constant.value.target.member
                ),
                value: constant.value.value,
                field: constant.field,
                palette: constant.row.map(|row| row.palette.name()),
                row: constant.row.map(|row| row.row),
            })
            .collect(),
    };
    (extras, not_applied)
}

/// The constants `edit` gives a material with `MATERIAL_INFO.id` `id` for the colour indices
/// `colors`, written over `named`'s own: each whose member the material's buffers hold.
pub(super) fn write(
    named: &mut NamedMaterial,
    id: u16,
    edit: &Edit<'_>,
    colors: &EditColors,
) -> Vec<EditConstant> {
    edit_constants(colors, &edit.param.values, edit.palettes, edit.part, id)
        .into_iter()
        .filter_map(|constant| {
            let target = constant.value.target;
            let key = format!("{}.{}", target.buffer, target.member);
            let slot = named.constants.get_mut(&key)?;
            slot.clone_from(&constant.value.value);
            Some(constant)
        })
        .collect()
}

/// Whether a bake of `albedo` reads the member `target`.
pub(super) fn baked_by(albedo: &str, target: ConstantMember) -> bool {
    match albedo {
        ALBEDO_MAP | COLOR_MASK | BURN => target == ALBEDO_COLOR,
        EDIT_SKIN => [ALBEDO_BLEND_COLOR, ALBEDO_BLEND_RATE, ALBEDO_BLEND_RATE2].contains(&target),
        MAKEUP => [ALBEDO_COLOR, ALBEDO_BLEND_COLOR].contains(&target),
        _ => false,
    }
}

/// The name of `part` in the `extras`.
pub(super) const fn part_name(part: EditPart) -> &'static str {
    match part {
        EditPart::Body => "body",
        EditPart::Hair => "hair",
        EditPart::Beard => "beard",
        EditPart::Makeup => "makeup",
    }
}

/// What a bake reads and writes: the material's states, the textures and the images made.
struct Baking<'s, 'a> {
    images: &'s mut Images,
    source: &'s Source<'a>,
    named: &'s NamedMaterial,
}

impl Baking<'_, '_> {
    /// The first four words of constant `name`, `default` for each it does not hold.
    fn words(&self, name: &str, default: f32) -> [f32; 4] {
        let values = self.named.constants.get(name);
        let at = |index: usize| {
            values
                .and_then(|values| values.get(index))
                .copied()
                .unwrap_or(default)
        };
        [at(0), at(1), at(2), at(3)]
    }

    /// The path of the texture in `slot`.
    fn path(&self, slot: &str) -> Result<String, ModelTextureError> {
        match self.named.textures.get(slot) {
            Some(TextureRef::Path(path)) => {
                Ok(String::from_utf8_lossy(path.as_bytes()).into_owned())
            }
            _ => Err(ModelTextureError::MissingTexturePath {
                slot: slot.to_owned(),
            }),
        }
    }

    /// Refuses `program`'s bake where `map` is read at another place than the albedo map.
    fn same_place(&self, program: &'static str, map: SecondMap) -> Result<(), ModelTextureError> {
        let uv = |name: &str| self.named.functions.get(name);
        if uv(map.uv) == uv("FUVAlbedoMap") {
            return Ok(());
        }
        Err(ModelTextureError::SecondMapPlacement {
            program,
            detail_slot: map.slot,
            detail_uv: uv(map.uv).cloned(),
            base_slot: "tAlbedoMap",
            base_uv: uv("FUVAlbedoMap").cloned(),
            carries: map.carries,
        })
    }

    /// Active `tDDMaterialAlbedoMapEx` layer (`path`, `factor`, `uv_transform`), if present with
    /// a non-zero factor.
    fn detail_layer(
        &self,
    ) -> Result<Option<(String, f32, material_ctrl::UvTransform)>, ModelTextureError> {
        material_ctrl::detail_albedo_layer(self.named)
    }

    /// `FAlbedoMap`'s image descriptor `(key, suffix, image)`; `None` for a white `fAlbedoColor`.
    fn color_image(&self) -> Result<Option<BakedBase>, ModelTextureError> {
        let [r, g, b, _] = self.words("$Globals.fAlbedoColor", 1.0);
        let color = [r, g, b];
        #[expect(
            clippy::float_cmp,
            reason = "white is the one colour the multiply leaves every texel as it is"
        )]
        let white = color == [1.0; 3];
        if white {
            return Ok(None);
        }
        let albedo = self.path("tAlbedoMap")?;
        let stem = stem_of(&albedo);
        let map = rgba(self.source, &albedo)?;
        let image = image::RgbaImage::from_fn(map.width(), map.height(), |x, y| {
            image::Rgba(albedo_color(map.get_pixel(x, y).0, color))
        });
        Ok(Some(BakedBase {
            key: format!("albedo color {albedo} {color:?}"),
            stem_suffix: format!("{stem}.albedo"),
            image,
        }))
    }

    /// The image of `program`, which makes each texel of the albedo map and `map`'s texel at its
    /// place by `texel`; `key` tells its constants apart, and the image is named after the
    /// albedo map and `suffix`.
    fn blended_image(
        &self,
        (program, map): (&'static str, SecondMap),
        (key, suffix): (&str, &str),
        texel: impl Fn([u8; 4], [u8; 4]) -> [u8; 4],
    ) -> Result<BakedBase, ModelTextureError> {
        self.same_place(program, map)?;
        let albedo = self.path("tAlbedoMap")?;
        let second = self.path(map.slot)?;
        let stem = stem_of(&albedo);
        let albedo_img = rgba(self.source, &albedo)?;
        let second_img =
            rgba(self.source, &second).map_err(|source| ModelTextureError::TextureAt {
                slot: map.slot.to_owned(),
                path: second.clone(),
                source: Arc::new(source),
            })?;
        Ok(BakedBase {
            key: format!("{program} {albedo} {second} {key}"),
            stem_suffix: format!("{stem}.{suffix}"),
            image: baked(&albedo_img, &second_img, texel),
        })
    }

    /// `FBurnSimpleAlbedoMapAddBurnMap`'s image; `None` where every texel comes out as the
    /// albedo map's own. Refused where its blend map is read at another place than the
    /// view-space normal.
    fn burn_image(&self) -> Result<Option<BakedBase>, ModelTextureError> {
        let blend_uv = self.named.functions.get(BLEND_MAP.uv).map(String::as_str);
        if self.named.textures.contains_key(BLEND_MAP.slot) && blend_uv != Some(VIEW_NORMAL_UV) {
            return Err(ModelTextureError::BurnBlendViewNormal {
                program: BURN,
                blend_uv: blend_uv.map(str::to_owned),
            });
        }
        let [r, g, b, _] = self.words("$Globals.fAlbedoColor", 1.0);
        let [kr, kg, kb, _] = self.words("CBBurnCommon.fBBlendMapColor", 1.0);
        let constants = BurnConstants {
            color: [r, g, b],
            blend_color: [kr, kg, kb],
            clip: self.words("CBBurnCommon.fBAlphaClipThreshold", 0.0)[0],
            threshold: self.words("CBBurnCommon.fBBlendAlphaThreshold", 0.0)[0],
            band: self.words("CBBurnCommon.fBBlendAlphaBand", 0.2)[0],
            rate: self.words("CBBurnCommon.fBAlbedoBlendRate", 1.0)[0],
        };
        if constants.at_rest() {
            return Ok(None);
        }
        self.blended_image(
            (BURN, BURN_MAP),
            (&format!("{constants:?}"), "burn"),
            |texel, map| burn(texel, map, &constants),
        )
        .map(Some)
    }

    /// `FEditSimpleAlbedoMapAlphaMap`'s image.
    fn skin_image(&self) -> Result<BakedBase, ModelTextureError> {
        let constants = SkinConstants {
            blend_color: self.words("$Globals.fAlbedoBlendColor", 1.0),
            rate: self.words("CBBurnCommon.fBAlbedoBlendRate", 0.0)[0],
            rate2: self.words("CBBurnCommon.fBAlbedoBlendRate2", 0.0)[0],
        };
        self.blended_image(
            (EDIT_SKIN, BLEND_MAP),
            (&format!("{constants:?}"), "skin"),
            |texel, blend| edit_skin(texel, blend, &constants),
        )
    }

    /// `FAlbedoMapBlendMaxAlpha`'s image.
    fn makeup_image(&self) -> Result<BakedBase, ModelTextureError> {
        let [r, g, b, _] = self.words("$Globals.fAlbedoColor", 1.0);
        let constants = MakeupConstants {
            color: [r, g, b],
            blend_color: self.words("$Globals.fAlbedoBlendColor", 1.0),
        };
        self.blended_image(
            (MAKEUP, BLEND_MAP),
            (&format!("{constants:?}"), "makeup"),
            |texel, blend| edit_makeup(texel, blend, &constants),
        )
    }
}

struct BakedBase {
    key: String,
    stem_suffix: String,
    image: image::RgbaImage,
}

fn stem_of(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// The base colour texture baked by its `FAlbedo` program where it is `FAlbedoMap` with an
/// `fAlbedoColor` other than white, `FEditSimpleAlbedoMapAlphaMap`, `FAlbedoMapBlendMaxAlpha`,
/// or `FBurnSimpleAlbedoMapAddBurnMap` where it does not leave every texel as it is, and/or
/// `tDDMaterialAlbedoMapEx` where `CBDDMaterialParam.fDDMaterialFactor.x` is above 0; `None` for
/// any other. Why not where its maps do not read, or where a map is read at another place than the
/// albedo map.
pub(super) fn bake(
    builder: &mut Builder,
    images: &mut Images,
    source: &Source<'_>,
    named: &NamedMaterial,
) -> Result<Option<Index<Texture>>, ModelTextureError> {
    let baking = Baking {
        images,
        source,
        named,
    };
    let albedo_fn = named.functions.get("FAlbedo").map(String::as_str);
    let detail = baking.detail_layer()?;
    let base = match albedo_fn {
        Some(ALBEDO_MAP) => baking.color_image()?,
        Some(EDIT_SKIN) => Some(baking.skin_image()?),
        Some(MAKEUP) => Some(baking.makeup_image()?),
        Some(BURN) => baking.burn_image()?,
        _ => None,
    };
    let file = match (base, detail) {
        (base, Some((ex_path, factor, uv))) if albedo_fn != Some(COLOR_MASK) => {
            let (base_key, base_stem, base_img) = if let Some(base) = base {
                (base.key, base.stem_suffix, base.image)
            } else {
                let albedo = baking.path("tAlbedoMap")?;
                let stem = stem_of(&albedo).to_owned();
                let img = rgba(source, &albedo)?;
                (format!("albedo {albedo}"), stem, img)
            };
            let key = format!("{base_key} dd_albedo {ex_path} {factor} {uv:?}");
            let stem = format!("{base_stem}.dd_albedo");
            Some(baking.images.made_rgba(&key, &stem, || {
                let ex_img =
                    rgba(source, &ex_path).map_err(|source| ModelTextureError::TextureAt {
                        slot: "tDDMaterialAlbedoMapEx".to_owned(),
                        path: ex_path.clone(),
                        source: Arc::new(source),
                    })?;
                Ok(material_ctrl::composite_detail_albedo(
                    &base_img, &ex_img, factor, uv,
                ))
            })?)
        }
        (Some(base), _) => Some(
            baking
                .images
                .made_rgba(&base.key, &base.stem_suffix, || Ok(base.image))?,
        ),
        (None, _) => None,
    };
    Ok(file.map(|file| images.texture(builder, &file)))
}

/// The archive in a client's `rom` folder that holds the edit palettes.
pub const PALETTE_ARCHIVE: &str = "character_edit_common.arc";
/// The palettes' entries in it, skin, hair and makeup (`cpCharacterEdit::updateBody`).
const PALETTE_ENTRIES: [&str; 3] = [
    "obj\\pl\\pl000000\\edit\\palette\\common\\color_skin",
    "obj\\pl\\pl000000\\edit\\palette\\common\\color_hair",
    "obj\\pl\\pl000000\\edit\\palette\\common\\color_makeup",
];
/// The palettes' class.
const PALETTE_CLASS: &str = "rCharacterEditColorDef";
/// The texture palettes' class.
const TEXTURE_PALETTE_CLASS: &str = "rCharacterEditTexturePalette";

/// An edit's textures with the set its makeup and scar palettes are of.
struct ReadTextures {
    textures: EditTextures,
    set: PaletteSet,
}

/// An edit read from its files, which [`Edit`] borrows.
pub struct ReadEdit {
    param: EditParam,
    palettes: EditPalettes,
    part: EditPart,
    /// `None` for a unit type with no set of palettes.
    textures: Option<ReadTextures>,
    variants: PaletteVariants,
}

impl ReadEdit {
    /// The edit's textures, each found by its resource id through `path`.
    pub fn textures<'a>(
        &'a self,
        path: &'a dyn Fn(ResPathId) -> Result<String, EditPathError>,
    ) -> Option<EditTextureSource<'a>> {
        self.textures.as_ref().map(|read| EditTextureSource {
            textures: &read.textures,
            set: read.set,
            path,
        })
    }

    /// The edit an export applies, with its textures `textures`.
    pub const fn edit<'a>(&'a self, textures: Option<&'a EditTextureSource<'a>>) -> Edit<'a> {
        Edit {
            param: &self.param,
            palettes: &self.palettes,
            part: self.part,
            textures,
            variants: self.variants,
        }
    }
}

/// How an edit file is read: its name in refusals, the archive of its palettes, the model it
/// colours, whether each palette row is a variant, and its layout.
pub struct EditRead<'a> {
    /// The edit file's name in refusals.
    pub shown: &'a str,
    /// The source that holds the palettes' archive.
    pub palettes: &'a dyn ByteSource,
    /// The palettes' archive in it ([`PALETTE_ARCHIVE`] in a client's `rom`).
    pub archive: &'a SourceName,
    /// The model the edit colours.
    pub part: EditPart,
    /// Which palette rows the export writes.
    pub variants: PaletteVariants,
    /// The layout the files are in.
    pub layout: Layout,
}

/// The edit file `bytes` with its palettes, as `read` says.
///
/// # Errors
///
/// Why the edit or its palettes do not read, by the file's name.
pub fn read_edit(bytes: &[u8], read: &EditRead<'_>) -> Result<ReadEdit, EditReadError> {
    let param = match CharacterEdit::read(bytes, read.layout) {
        Ok(CharacterEdit::V23(param)) => param,
        Ok(CharacterEdit::Unknown { version, .. }) => {
            return Err(EditReadError::UnsupportedEditVersion {
                shown: read.shown.to_owned(),
                version,
            });
        }
        Err(source) => {
            return Err(EditReadError::EditSchema {
                shown: read.shown.to_owned(),
                source,
            });
        }
    };
    let set = PaletteSet::of(param.unit_type());
    let (palettes, textures) = palettes(read, set)?;
    let textures = set.zip(textures).map(|(set, palettes)| ReadTextures {
        textures: edit_textures(&param, &palettes),
        set,
    });
    Ok(ReadEdit {
        param,
        palettes,
        part: read.part,
        textures,
        variants: read.variants,
    })
}

/// The three colour palettes of `read`'s archive and, with a `set`, the eyebrow palette and
/// that set's makeup and scar palettes, read through an index of that archive.
fn palettes(
    read: &EditRead<'_>,
    set: Option<PaletteSet>,
) -> Result<(EditPalettes, Option<TexturePalettes>), EditReadError> {
    let archive = read.palettes.shown(read.archive);
    let (source, layout) = (read.palettes, read.layout);
    let cipher = Cipher::pc().map_err(|source| EditReadError::Cipher {
        archive: archive.clone(),
        source,
    })?;
    let build = ddon_client::ClientBuild {
        platform: ddon_client::Platform::of(layout),
        number: None,
    };
    let index = ArchiveIndex::build(source, std::slice::from_ref(read.archive), &cipher, build);
    if let Some(unindexed) = index.unindexed().first() {
        return Err(EditReadError::ArchiveIndex {
            archive,
            why: unindexed.why.clone(),
        });
    }
    let entry = |name: &str, class: &'static str| {
        let type_id = dti::type_id_of_class(class).unwrap_or_default();
        let holder = index.holders(name, type_id).first().ok_or_else(|| {
            EditReadError::MissingPaletteEntry {
                archive: archive.clone(),
                class,
                name: name.to_owned(),
            }
        })?;
        index.read_entry(holder, source, &cipher).map_err(|source| {
            EditReadError::PaletteEntryRead {
                archive: archive.clone(),
                source,
            }
        })
    };
    let color = |name: &str| {
        CharacterEditColorDef::read(&entry(name, PALETTE_CLASS)?, layout).map_err(|source| {
            EditReadError::PaletteSchema {
                archive: archive.clone(),
                name: name.to_owned(),
                source,
            }
        })
    };
    let [skin, hair, makeup] = PALETTE_ENTRIES;
    let colors =
        EditPalettes::new(&color(skin)?, &color(hair)?, &color(makeup)?).map_err(|source| {
            EditReadError::PaletteBuild {
                archive: archive.clone(),
                source,
            }
        })?;
    let texture = |name: &str| {
        CharacterEditTexturePalette::read(&entry(name, TEXTURE_PALETTE_CLASS)?, layout).map_err(
            |source| EditReadError::PaletteSchema {
                archive: archive.clone(),
                name: name.to_owned(),
                source,
            },
        )
    };
    let textures = match set {
        Some(set) => Some(
            TexturePalettes::new(
                &texture(EYEBROW_PALETTE)?,
                &texture(set.makeup_palette())?,
                &texture(set.scar_palette())?,
            )
            .map_err(|source| EditReadError::PaletteBuild { archive, source })?,
        ),
        None => None,
    };
    Ok((colors, textures))
}
