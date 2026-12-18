//! Runtime material control (`cDDMaterialCtrl`): `CBDDMaterialParam` and `CBBurnCommon`
//! presets, metadata extraction, and UV transform sampling for detail/status layers.

use super::materials::VIEW_NORMAL_UV;
use ddon_client::material::NamedMaterial;
use serde::Serialize;

/// Named `cDDMaterialCtrl` shader-data presets that modulate detail/status material parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StatusPreset {
    /// Infection / erosion growth (`cDDMaterialCtrl::cShaderDataErosion`).
    Erosion,
    /// Petrification (`cDDMaterialCtrl::cShaderDataStone`).
    Stone,
    /// Freeze / ice (`cDDMaterialCtrl::cShaderDataFreeze`).
    Freeze,
    /// Fire burn (`cDDMaterialCtrl::cShaderDataFireDamage`).
    FireDamage,
    /// Blood stain (`cDDMaterialCtrl::cShaderDataBloodStain`).
    BloodStain,
}

impl StatusPreset {
    /// The preset's name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Erosion => "erosion",
            Self::Stone => "stone",
            Self::Freeze => "freeze",
            Self::FireDamage => "fire_damage",
            Self::BloodStain => "blood_stain",
        }
    }

    /// The [`MaterialCtrl`] values produced by this preset at `intensity` (clamped to `0.0..=1.0`).
    pub fn ctrl(self, intensity: f32) -> MaterialCtrl {
        let factor = if intensity.is_finite() {
            intensity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let dd_material = Some(DdMaterialParam {
            factor: [factor, factor, 0.0, 0.0],
            uv_scale: [1.0, 1.0],
            uv_offset: [0.0, 0.0],
        });
        let burn_common = match self {
            Self::FireDamage => Some(BurnCommon {
                blend_map_color: Some([1.0, 0.35, 0.05]),
                alpha_clip_threshold: None,
                blend_alpha_threshold: None,
                blend_alpha_band: None,
                albedo_blend_rate: Some(factor),
                albedo_blend_rate2: None,
            }),
            Self::Erosion | Self::Stone | Self::Freeze | Self::BloodStain => None,
        };
        MaterialCtrl {
            dd_material,
            burn_common,
        }
    }
}

/// `CBDDMaterialParam` constants for detail/status layers (`tDDMaterialAlbedoMapEx` and
/// `tDDMaterialNormalMapEx`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct DdMaterialParam {
    /// `CBDDMaterialParam.fDDMaterialFactor`: blend weights (`x` albedo, `y` normal).
    pub factor: [f32; 4],
    /// Material UV scale applied when sampling `tDDMaterial*MapEx`.
    pub uv_scale: [f32; 2],
    /// Material UV offset applied when sampling `tDDMaterial*MapEx`.
    pub uv_offset: [f32; 2],
}

impl Default for DdMaterialParam {
    fn default() -> Self {
        Self {
            factor: [0.0; 4],
            uv_scale: [1.0, 1.0],
            uv_offset: [0.0, 0.0],
        }
    }
}

/// `CBBurnCommon` constants read by burn, skin, and infection materials.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct BurnCommon {
    /// `CBBurnCommon.fBBlendMapColor`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blend_map_color: Option<[f32; 3]>,
    /// `CBBurnCommon.fBAlphaClipThreshold`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alpha_clip_threshold: Option<f32>,
    /// `CBBurnCommon.fBBlendAlphaThreshold`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blend_alpha_threshold: Option<f32>,
    /// `CBBurnCommon.fBBlendAlphaBand`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blend_alpha_band: Option<f32>,
    /// `CBBurnCommon.fBAlbedoBlendRate`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub albedo_blend_rate: Option<f32>,
    /// `CBBurnCommon.fBAlbedoBlendRate2`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub albedo_blend_rate2: Option<f32>,
}

/// Structured `cDDMaterialCtrl` constant buffer parameters (`CBDDMaterialParam` and
/// `CBBurnCommon`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct MaterialCtrl {
    /// `CBDDMaterialParam` values, when present or overridden.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dd_material: Option<DdMaterialParam>,
    /// `CBBurnCommon` values, when present or overridden.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub burn_common: Option<BurnCommon>,
}

/// Runtime status and detail material override applied over a material's constants before baking.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum MaterialStatus {
    /// Keep each material's own `CBDDMaterialParam` and `CBBurnCommon` constants.
    #[default]
    MaterialOwn,
    /// Override `CBDDMaterialParam.fDDMaterialFactor` and detail UV transform.
    DetailFactor {
        /// `CBDDMaterialParam.fDDMaterialFactor` (`[x, y, z, w]`).
        factor: [f32; 4],
        /// UV scale for detail maps (`[1.0, 1.0]` for identity).
        uv_scale: [f32; 2],
        /// UV offset for detail maps (`[0.0, 0.0]` for none).
        uv_offset: [f32; 2],
    },
    /// Apply a named `cDDMaterialCtrl` preset at `intensity` (`0.0..=1.0`).
    Preset {
        /// Preset mode.
        preset: StatusPreset,
        /// Blend intensity in `0.0..=1.0`.
        intensity: f32,
    },
    /// Explicit `CBDDMaterialParam` and `CBBurnCommon` overrides.
    Custom(MaterialCtrl),
}

impl MaterialStatus {
    /// Converts this status mode into its [`MaterialCtrl`] override, or `None` for
    /// [`MaterialStatus::MaterialOwn`].
    pub fn ctrl(self) -> Option<MaterialCtrl> {
        match self {
            Self::MaterialOwn => None,
            Self::DetailFactor {
                factor,
                uv_scale,
                uv_offset,
            } => Some(MaterialCtrl {
                dd_material: Some(DdMaterialParam {
                    factor,
                    uv_scale,
                    uv_offset,
                }),
                burn_common: None,
            }),
            Self::Preset { preset, intensity } => Some(preset.ctrl(intensity)),
            Self::Custom(ctrl) => Some(ctrl),
        }
    }
}

impl MaterialCtrl {
    /// Extracts `CBDDMaterialParam` and `CBBurnCommon` metadata from `named`, returning `None`
    /// when neither buffer is present.
    pub fn from_named(named: &NamedMaterial) -> Option<Self> {
        let has_dd = named
            .constants
            .contains_key("CBDDMaterialParam.fDDMaterialFactor")
            || named.textures.contains_key("tDDMaterialAlbedoMapEx")
            || named.textures.contains_key("tDDMaterialNormalMapEx");
        let dd_material = has_dd.then(|| {
            let factor = words4(named, "CBDDMaterialParam.fDDMaterialFactor", 0.0);
            let uv = albedo_uv_transform(named);
            DdMaterialParam {
                factor,
                uv_scale: uv.scale,
                uv_offset: uv.offset,
            }
        });

        let scalar = |name: &str| named.constants.get(name).and_then(|v| v.first()).copied();
        let blend_map_color = named
            .constants
            .get("CBBurnCommon.fBBlendMapColor")
            .filter(|v| v.len() >= 3)
            .map(|v| [v[0], v[1], v[2]]);
        let burn = BurnCommon {
            blend_map_color,
            alpha_clip_threshold: scalar("CBBurnCommon.fBAlphaClipThreshold"),
            blend_alpha_threshold: scalar("CBBurnCommon.fBBlendAlphaThreshold"),
            blend_alpha_band: scalar("CBBurnCommon.fBBlendAlphaBand"),
            albedo_blend_rate: scalar("CBBurnCommon.fBAlbedoBlendRate"),
            albedo_blend_rate2: scalar("CBBurnCommon.fBAlbedoBlendRate2"),
        };
        let has_burn = burn.blend_map_color.is_some()
            || burn.alpha_clip_threshold.is_some()
            || burn.blend_alpha_threshold.is_some()
            || burn.blend_alpha_band.is_some()
            || burn.albedo_blend_rate.is_some()
            || burn.albedo_blend_rate2.is_some();
        let burn_common = has_burn.then_some(burn);
        (dd_material.is_some() || burn_common.is_some()).then_some(Self {
            dd_material,
            burn_common,
        })
    }
}

/// Applies `status` overrides to `named`'s constants before baking.
pub(super) fn apply_status(named: &mut NamedMaterial, status: MaterialStatus) {
    let Some(ctrl) = status.ctrl() else {
        return;
    };
    if let Some(dd) = ctrl.dd_material {
        let applies = named
            .constants
            .contains_key("CBDDMaterialParam.fDDMaterialFactor")
            || named.textures.contains_key("tDDMaterialAlbedoMapEx")
            || named.textures.contains_key("tDDMaterialNormalMapEx");
        if applies {
            named.constants.insert(
                "CBDDMaterialParam.fDDMaterialFactor".to_owned(),
                dd.factor.to_vec(),
            );
            #[expect(
                clippy::float_cmp,
                reason = "identity UV scale [1.0, 1.0] needs no constant override"
            )]
            let has_scale = dd.uv_scale != [1.0, 1.0];
            if has_scale {
                named.constants.insert(
                    "CBDDMaterialParam.fDDMaterialUVScale".to_owned(),
                    dd.uv_scale.to_vec(),
                );
            }
            if dd.uv_offset != [0.0, 0.0] {
                named.constants.insert(
                    "CBDDMaterialParam.fDDMaterialUVOffset".to_owned(),
                    dd.uv_offset.to_vec(),
                );
            }
        }
    }
    if let Some(burn) = ctrl.burn_common {
        let has_burn_slot = named.textures.contains_key("tAlbedoBurnMap")
            || named
                .constants
                .keys()
                .any(|key| key.starts_with("CBBurnCommon."));
        if has_burn_slot {
            apply_burn_common(named, &burn);
        }
    }
}

fn apply_burn_common(named: &mut NamedMaterial, burn: &BurnCommon) {
    if let Some(color) = burn.blend_map_color {
        named.constants.insert(
            "CBBurnCommon.fBBlendMapColor".to_owned(),
            vec![color[0], color[1], color[2]],
        );
    }
    let scalars = [
        (
            "CBBurnCommon.fBAlphaClipThreshold",
            burn.alpha_clip_threshold,
        ),
        (
            "CBBurnCommon.fBBlendAlphaThreshold",
            burn.blend_alpha_threshold,
        ),
        ("CBBurnCommon.fBBlendAlphaBand", burn.blend_alpha_band),
        ("CBBurnCommon.fBAlbedoBlendRate", burn.albedo_blend_rate),
        ("CBBurnCommon.fBAlbedoBlendRate2", burn.albedo_blend_rate2),
    ];
    for (key, value) in scalars {
        if let Some(value) = value {
            named.constants.insert(key.to_owned(), vec![value]);
        }
    }
}

/// UV scale and offset transform for sampling a detail map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct UvTransform {
    pub(super) scale: [f32; 2],
    pub(super) offset: [f32; 2],
}

impl Default for UvTransform {
    fn default() -> Self {
        Self {
            scale: [1.0, 1.0],
            offset: [0.0, 0.0],
        }
    }
}

/// Detail albedo blend factor (`CBDDMaterialParam.fDDMaterialFactor.x`).
pub(super) fn dd_albedo_factor(named: &NamedMaterial) -> f32 {
    named
        .constants
        .get("CBDDMaterialParam.fDDMaterialFactor")
        .and_then(|values| values.first())
        .copied()
        .filter(|value| value.is_finite())
        .unwrap_or(0.0)
}

/// Detail normal blend factor (`CBDDMaterialParam.fDDMaterialFactor.y` if non-zero, else `.x`).
pub(super) fn dd_normal_factor(named: &NamedMaterial) -> f32 {
    let Some(values) = named.constants.get("CBDDMaterialParam.fDDMaterialFactor") else {
        return 0.0;
    };
    if let Some(&y) = values.get(1)
        && y.is_finite()
        && y != 0.0
    {
        return y;
    }
    values
        .first()
        .copied()
        .filter(|value| value.is_finite())
        .unwrap_or(0.0)
}

/// UV transform for `tDDMaterialAlbedoMapEx`.
pub(super) fn albedo_uv_transform(named: &NamedMaterial) -> UvTransform {
    uv_transform(
        named,
        &[
            "CBDDMaterialParam.fDDMaterialAlbedoUVTransform",
            "CBDDMaterialParam.fDDMaterialUVTransform",
            "$Globals.fDDMaterialUVTransform",
        ],
        &[
            "CBDDMaterialParam.fDDMaterialAlbedoUVScale",
            "CBDDMaterialParam.fDDMaterialUVScale",
            "$Globals.fDDMaterialAlbedoUVScale",
            "$Globals.fDDMaterialUVScale",
            "$Globals.fDetailAlbedoUVScale",
        ],
        &[
            "CBDDMaterialParam.fDDMaterialAlbedoUVOffset",
            "CBDDMaterialParam.fDDMaterialUVOffset",
            "$Globals.fDDMaterialAlbedoUVOffset",
            "$Globals.fDDMaterialUVOffset",
            "$Globals.fDetailAlbedoUVOffset",
        ],
    )
}

/// UV transform for `tDDMaterialNormalMapEx`.
pub(super) fn normal_uv_transform(named: &NamedMaterial) -> UvTransform {
    uv_transform(
        named,
        &[
            "CBDDMaterialParam.fDDMaterialNormalUVTransform",
            "CBDDMaterialParam.fDDMaterialUVTransform",
            "$Globals.fDDMaterialUVTransform",
        ],
        &[
            "CBDDMaterialParam.fDDMaterialNormalUVScale",
            "CBDDMaterialParam.fDDMaterialUVScale",
            "$Globals.fDDMaterialNormalUVScale",
            "$Globals.fDDMaterialUVScale",
        ],
        &[
            "CBDDMaterialParam.fDDMaterialNormalUVOffset",
            "CBDDMaterialParam.fDDMaterialUVOffset",
            "$Globals.fDDMaterialNormalUVOffset",
            "$Globals.fDDMaterialUVOffset",
        ],
    )
}

fn uv_transform(
    named: &NamedMaterial,
    transforms: &[&str],
    scales: &[&str],
    offsets: &[&str],
) -> UvTransform {
    let mut out = UvTransform::default();
    for key in transforms {
        if let Some(values) = named.constants.get(*key)
            && values.len() >= 4
        {
            out.scale = sanitize2([values[0], values[1]], [1.0, 1.0]);
            out.offset = sanitize2([values[2], values[3]], [0.0, 0.0]);
            return out;
        }
    }
    for key in scales {
        if let Some(values) = named.constants.get(*key)
            && !values.is_empty()
        {
            let sx = values[0];
            let sy = values.get(1).copied().unwrap_or(sx);
            out.scale = sanitize2([sx, sy], [1.0, 1.0]);
            break;
        }
    }
    for key in offsets {
        if let Some(values) = named.constants.get(*key)
            && values.len() >= 2
        {
            out.offset = sanitize2([values[0], values[1]], [0.0, 0.0]);
            break;
        }
    }
    out
}

fn sanitize2(values: [f32; 2], fallback: [f32; 2]) -> [f32; 2] {
    [
        if values[0].is_finite() {
            values[0]
        } else {
            fallback[0]
        },
        if values[1].is_finite() {
            values[1]
        } else {
            fallback[1]
        },
    ]
}

fn words4(named: &NamedMaterial, name: &str, default: f32) -> [f32; 4] {
    let values = named.constants.get(name);
    let at = |index: usize| {
        values
            .and_then(|values| values.get(index))
            .copied()
            .unwrap_or(default)
    };
    [at(0), at(1), at(2), at(3)]
}

/// Checks whether a detail slot's UV function switch can be baked in glTF alongside `base_uv_fn`.
pub(super) fn check_ex_uv(
    named: &NamedMaterial,
    ex_uv_fn: &str,
    base_uv_fn: &str,
    slot: &'static str,
    base_slot: &'static str,
) -> Result<(), super::error::ModelTextureError> {
    let Some(ex_uv) = named.functions.get(ex_uv_fn).map(String::as_str) else {
        return Ok(());
    };
    if ex_uv == VIEW_NORMAL_UV {
        return Err(super::error::ModelTextureError::ExViewNormal {
            slot: slot.to_owned(),
            view_normal_uv: VIEW_NORMAL_UV,
        });
    }
    if let Some(base_uv) = named.functions.get(base_uv_fn).map(String::as_str)
        && ex_uv != base_uv
    {
        return Err(super::error::ModelTextureError::ExUvMismatch {
            ex_slot: slot,
            base_slot,
            ex_uv: Some(ex_uv.to_owned()),
            base_uv: Some(base_uv.to_owned()),
        });
    }
    Ok(())
}

/// Active `tDDMaterialAlbedoMapEx` layer (`path`, `factor`, `uv_transform`) on `named`, if
/// present with a positive factor and valid UV placement.
pub(super) fn detail_albedo_layer(
    named: &NamedMaterial,
) -> Result<Option<(String, f32, UvTransform)>, super::error::ModelTextureError> {
    let factor = dd_albedo_factor(named);
    if factor <= 0.0 {
        return Ok(None);
    }
    let Some(ddon_client::material::TextureRef::Path(path)) =
        named.textures.get("tDDMaterialAlbedoMapEx")
    else {
        return Ok(None);
    };
    check_ex_uv(
        named,
        "FUVDDMaterialAlbedoMapEx",
        "FUVAlbedoMap",
        "tDDMaterialAlbedoMapEx",
        "tAlbedoMap",
    )?;
    let path = String::from_utf8_lossy(path.as_bytes()).into_owned();
    Ok(Some((path, factor, albedo_uv_transform(named))))
}

/// Composites `tDDMaterialAlbedoMapEx` (`detail_img`) over `base` modulated by `factor` and `uv`.
pub(super) fn composite_detail_albedo(
    base: &image::RgbaImage,
    detail_img: &image::RgbaImage,
    factor: f32,
    uv: UvTransform,
) -> image::RgbaImage {
    let (width, height) = base.dimensions();
    image::RgbaImage::from_fn(width, height, |x, y| {
        let ex = sample_uv(detail_img, x, y, width, height, uv);
        image::Rgba(super::edit_colors::detail_albedo(
            base.get_pixel(x, y).0,
            ex,
            factor,
        ))
    })
}

/// Samples `image` at `(x, y)` of a `(width, height)` base image transformed by `uv`, wrapping.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "texel coordinates of images far smaller than 2^24 texels a side"
)]
pub(super) fn sample_uv(
    image: &image::RgbaImage,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    uv: UvTransform,
) -> [u8; 4] {
    let (dw, dh) = image.dimensions();
    if dw == 0 || dh == 0 {
        return [255, 255, 255, 0];
    }
    let at = |texel: u32, size: u32, detail_size: u32, scale: f32, offset: f32| {
        let u = (texel as f32 + 0.5) / size.max(1) as f32;
        let place = (u * scale + offset).rem_euclid(1.0);
        ((place * detail_size as f32) as u32).min(detail_size.saturating_sub(1))
    };
    image
        .get_pixel(
            at(x, width, dw, uv.scale[0], uv.offset[0]),
            at(y, height, dh, uv.scale[1], uv.offset[1]),
        )
        .0
}
