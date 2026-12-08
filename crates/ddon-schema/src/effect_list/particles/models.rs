//! rEffectList's model, lens flare and light shaft particles (`rEffectList.h`), each at its size
//! in memory.

use crate::core::model;
use crate::effect_buffer::{Color, Path64, RangeF, bit_word};
use crate::effect_list::index::{KeyKind, Kind, Ref, Target};
use crate::effect_list::moves::EaseCurve;
use crate::effect_list::particles::common::{
    ParticleCommon, ParticleDrawCommon, ParticlePrimCommon,
};
use crate::effect_list::records::Culling;
use crate::tbl2::types::{Array, F32};
use binrw::binrw;

bit_word! {
    /// `EFL_PARTICLE_MODEL`'s word at 0x100: `RotOrder`, `DirAxisType`, `ModelBillboardType`, `PartsNoMin` and `PartsNoRange`.
    pub struct ParticleModelWord100 {
        /// `RotOrder`.
        rot_order: u8 = 4,
        /// `DirAxisType`.
        dir_axis_type: u8 = 4,
        /// `ModelBillboardType`.
        model_billboard_type: u8 = 4,
        /// `PartsNoMin`.
        parts_no_min: u16 = 10,
        /// `PartsNoRange`.
        parts_no_range: u16 = 10,
    }
}

bit_word! {
    /// `EFL_PARTICLE_MODEL`'s word at 0x10c: `AnimFlag`, `RotResetFlag`, `ShadowCastGroup`, `ShadowReceiveGroup`, `ModelZofsFlag`, `ModelBillboardOrder`, `ModelBillboardLookAt` and `ModelScaleAddCoefFlag`.
    pub struct ParticleModelWord10c {
        /// `AnimFlag`.
        anim_flag: u16 = 16,
        /// `RotResetFlag`.
        rot_reset_flag: u8 = 4,
        /// `ShadowCastGroup`.
        shadow_cast_group: u8 = 4,
        /// `ShadowReceiveGroup`.
        shadow_receive_group: u8 = 4,
        /// `ModelZofsFlag`.
        model_zofs_flag: u8 = 1,
        /// `ModelBillboardOrder`.
        model_billboard_order: u8 = 1,
        /// `ModelBillboardLookAt`.
        model_billboard_look_at: u8 = 1,
        /// `ModelScaleAddCoefFlag`.
        model_scale_add_coef_flag: u8 = 1,
    }
}

bit_word! {
    /// `EFL_PARTICLE_MODEL`'s word at 0x130: `KeyframeRotParamOffset` and `KeyframeModelScaleParamOffset`.
    pub struct ParticleModelWord130 {
        /// `KeyframeRotParamOffset`.
        keyframe_rot_param_offset: u16 = 16,
        /// `KeyframeModelScaleParamOffset`.
        keyframe_model_scale_param_offset: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARTICLE_MODEL`'s word at 0x134: `TexScrollParamOffset` and `SubTexScrollParamOffset`.
    pub struct ParticleModelWord134 {
        /// `TexScrollParamOffset`.
        tex_scroll_param_offset: u16 = 16,
        /// `SubTexScrollParamOffset`.
        sub_tex_scroll_param_offset: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARTICLE_MODEL`'s word at 0x138: `PatAnimParamOffset`, `ModelPatAnimFlag`, `SubTexScrollNum` and `TexScrollKeyframe`.
    pub struct ParticleModelWord138 {
        /// `PatAnimParamOffset`.
        pat_anim_param_offset: u16 = 16,
        /// `ModelPatAnimFlag`.
        model_pat_anim_flag: u8 = 8,
        /// `SubTexScrollNum`.
        sub_tex_scroll_num: u8 = 4,
        /// `TexScrollKeyframe`.
        tex_scroll_keyframe: u8 = 4,
    }
}

bit_word! {
    /// `EFL_PARTICLE_MODEL`'s word at 0x13c: `EdgeSmoothingType`, `PModel0413c`, `PModel0813d`, `PModel0813e` and `PModel0813f`.
    pub struct ParticleModelWord13c {
        /// `EdgeSmoothingType`.
        edge_smoothing_type: u8 = 4,
        /// `PModel0413c`.
        p_model_0413c: u8 = 4,
        /// `PModel0813d`.
        p_model_0813d: u8 = 8,
        /// `PModel0813e`.
        p_model_0813e: u8 = 8,
        /// `PModel0813f`.
        p_model_0813f: u8 = 8,
    }
}

/// `EFL_PARTICLE_MODEL`, 0x140 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleModel {
    /// `EFL_PARTICLE_DRAW_COMMON`, the struct this one extends.
    pub base: ParticleDrawCommon,
    /// `ModelPath`.
    pub model_path: Path64,
    /// `ModelScale`.
    pub model_scale: Array<RangeF, 3>,
    /// `ModelScaleAdd`.
    pub model_scale_add: Array<RangeF, 3>,
    /// `ModelScaleAddCoef`.
    pub model_scale_add_coef: Array<F32, 4>,
    /// `Rot`.
    pub rot: Array<RangeF, 3>,
    /// `RotAdd`.
    pub rot_add: Array<RangeF, 3>,
    /// `RotOrder`, `DirAxisType`, `ModelBillboardType`, `PartsNoMin` and `PartsNoRange`.
    pub word_100: ParticleModelWord100,
    /// `PartsNoMax`.
    pub parts_no_max: F32,
    /// `AnimSpeed`.
    pub anim_speed: F32,
    /// `AnimFlag`, `RotResetFlag`, `ShadowCastGroup`, `ShadowReceiveGroup`, `ModelZofsFlag`, `ModelBillboardOrder`, `ModelBillboardLookAt` and `ModelScaleAddCoefFlag`.
    pub word_10c: ParticleModelWord10c,
    /// `ModelZofs`.
    pub model_zofs: F32,
    /// `EnvMapPower`.
    pub env_map_power: F32,
    /// `RotAddCoef`.
    pub rot_add_coef: F32,
    /// `SubPosDistCoef`.
    pub sub_pos_dist_coef: F32,
    /// `TransparentPriorityBias`.
    pub transparent_priority_bias: i32,
    /// `ModelLightBoundaryRadius`.
    pub model_light_boundary_radius: F32,
    /// `EdgeSmoothingCoefStart`.
    pub edge_smoothing_coef_start: F32,
    /// `EdgeSmoothingCoefEnd`.
    pub edge_smoothing_coef_end: F32,
    /// `KeyframeRotParamOffset` and `KeyframeModelScaleParamOffset`.
    pub word_130: ParticleModelWord130,
    /// `TexScrollParamOffset` and `SubTexScrollParamOffset`.
    pub word_134: ParticleModelWord134,
    /// `PatAnimParamOffset`, `ModelPatAnimFlag`, `SubTexScrollNum` and `TexScrollKeyframe`.
    pub word_138: ParticleModelWord138,
    /// `EdgeSmoothingType`, `PModel0413c`, `PModel0813d`, `PModel0813e` and `PModel0813f`.
    pub word_13c: ParticleModelWord13c,
}

impl ParticleModel {
    /// The struct's width.
    pub const WIDTH: usize = 0x140;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[
        Ref::new(
            "KeyframeIntensityParamOffset",
            0x38,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeScaleParamOffset",
            0x38,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "LevelCorrectionParamOffset",
            0x3c,
            0,
            16,
            Target::Record(Kind::LevelCorrection),
        ),
        Ref::new(
            "CullingParamOffset",
            0x3c,
            16,
            16,
            Target::Record(Kind::Culling),
        ),
        Ref::new(
            "KeyframeColorParamOffset",
            0x40,
            16,
            16,
            Target::Keyframes(KeyKind::Color),
        ),
        Ref::new(
            "KeyframePatNoParamOffset",
            0x44,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeRotParamOffset",
            0x130,
            0,
            16,
            Target::Keyframes(KeyKind::Vector3),
        ),
        Ref::new(
            "KeyframeModelScaleParamOffset",
            0x130,
            16,
            16,
            Target::Keyframes(KeyKind::Vector3),
        ),
        Ref::new(
            "TexScrollParamOffset",
            0x134,
            0,
            16,
            Target::Record(Kind::TexScroll),
        ),
        Ref::new(
            "PatAnimParamOffset",
            0x138,
            0,
            16,
            Target::Record(Kind::PatAnim),
        ),
    ];
}

bit_word! {
    /// `EFL_PARTICLE_PRIM_MODEL`'s word at 0x170: `PrimModelType`, `PrimModelAxis`, `RotOrder`, `DirAxisType`, `ColorPlaceType`, `PPrimModel04172`, `ModelBillboardType` and `NormAttenuateFlag`.
    pub struct ParticlePrimModelWord170 {
        /// `PrimModelType`.
        prim_model_type: u8 = 4,
        /// `PrimModelAxis`.
        prim_model_axis: u8 = 4,
        /// `RotOrder`.
        rot_order: u8 = 4,
        /// `DirAxisType`.
        dir_axis_type: u8 = 4,
        /// `ColorPlaceType`.
        color_place_type: u8 = 4,
        /// `PPrimModel04172`.
        p_prim_model_04172: u8 = 4,
        /// `ModelBillboardType`.
        model_billboard_type: u8 = 4,
        /// `NormAttenuateFlag`.
        norm_attenuate_flag: u8 = 4,
    }
}

bit_word! {
    /// `EFL_PARTICLE_PRIM_MODEL`'s word at 0x174: `HoriColorPlaceNo`, `RotResetFlag`, `ModelBillboardOrder`, `ModelBillboardLookAt`, `PPrimModel02176` and `ProjectionType`.
    pub struct ParticlePrimModelWord174 {
        /// `HoriColorPlaceNo`.
        hori_color_place_no: u16 = 16,
        /// `RotResetFlag`.
        rot_reset_flag: u8 = 4,
        /// `ModelBillboardOrder`.
        model_billboard_order: u8 = 1,
        /// `ModelBillboardLookAt`.
        model_billboard_look_at: u8 = 1,
        /// `PPrimModel02176`.
        p_prim_model_02176: u8 = 2,
        /// `ProjectionType`.
        projection_type: u8 = 8,
    }
}

bit_word! {
    /// `EFL_PARTICLE_PRIM_MODEL`'s word at 0x180: `RotDivNum` and `RotTexDivNum`.
    pub struct ParticlePrimModelWord180 {
        /// `RotDivNum`.
        rot_div_num: u16 = 16,
        /// `RotTexDivNum`.
        rot_tex_div_num: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARTICLE_PRIM_MODEL`'s word at 0x184: `RotDrawStart` and `RotDrawEnd`.
    pub struct ParticlePrimModelWord184 {
        /// `RotDrawStart`.
        rot_draw_start: u16 = 16,
        /// `RotDrawEnd`.
        rot_draw_end: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARTICLE_PRIM_MODEL`'s word at 0x188: `HoriDivNum` and `HoriTexDivNum`.
    pub struct ParticlePrimModelWord188 {
        /// `HoriDivNum`.
        hori_div_num: u16 = 16,
        /// `HoriTexDivNum`.
        hori_tex_div_num: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARTICLE_PRIM_MODEL`'s word at 0x18c: `HoriDrawStart` and `HoriDrawEnd`.
    pub struct ParticlePrimModelWord18c {
        /// `HoriDrawStart`.
        hori_draw_start: u16 = 16,
        /// `HoriDrawEnd`.
        hori_draw_end: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARTICLE_PRIM_MODEL`'s word at 0x250: `KeyframeUpperRadiusParamOffset` and `KeyframeLowerRadiusParamOffset`.
    pub struct ParticlePrimModelWord250 {
        /// `KeyframeUpperRadiusParamOffset`.
        keyframe_upper_radius_param_offset: u16 = 16,
        /// `KeyframeLowerRadiusParamOffset`.
        keyframe_lower_radius_param_offset: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARTICLE_PRIM_MODEL`'s word at 0x254: `KeyframeUpperHeightParamOffset` and `KeyframeLowerHeightParamOffset`.
    pub struct ParticlePrimModelWord254 {
        /// `KeyframeUpperHeightParamOffset`.
        keyframe_upper_height_param_offset: u16 = 16,
        /// `KeyframeLowerHeightParamOffset`.
        keyframe_lower_height_param_offset: u16 = 16,
    }
}

/// `EFL_PARTICLE_PRIM_MODEL`, 0x260 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticlePrimModel {
    /// `EFL_PARTICLE_PRIM_COMMON`, the struct this one extends.
    pub base: ParticlePrimCommon,
    /// `PrimModelType`, `PrimModelAxis`, `RotOrder`, `DirAxisType`, `ColorPlaceType`, `PPrimModel04172`, `ModelBillboardType` and `NormAttenuateFlag`.
    pub word_170: ParticlePrimModelWord170,
    /// `HoriColorPlaceNo`, `RotResetFlag`, `ModelBillboardOrder`, `ModelBillboardLookAt`, `PPrimModel02176` and `ProjectionType`.
    pub word_174: ParticlePrimModelWord174,
    /// `PlaceColor`.
    pub place_color: Array<Color, 2>,
    /// `RotDivNum` and `RotTexDivNum`.
    pub word_180: ParticlePrimModelWord180,
    /// `RotDrawStart` and `RotDrawEnd`.
    pub word_184: ParticlePrimModelWord184,
    /// `HoriDivNum` and `HoriTexDivNum`.
    pub word_188: ParticlePrimModelWord188,
    /// `HoriDrawStart` and `HoriDrawEnd`.
    pub word_18c: ParticlePrimModelWord18c,
    /// `ModelScale`.
    pub model_scale: Array<RangeF, 3>,
    /// `ModelScaleAdd`.
    pub model_scale_add: Array<RangeF, 3>,
    /// `Rot`.
    pub rot: Array<RangeF, 3>,
    /// `RotAdd`.
    pub rot_add: Array<RangeF, 3>,
    /// `Radius`.
    pub radius: Array<RangeF, 2>,
    /// `RadiusAdd`.
    pub radius_add: Array<RangeF, 2>,
    /// `Height`.
    pub height: Array<RangeF, 2>,
    /// `HeightAdd`.
    pub height_add: Array<RangeF, 2>,
    /// `NormAttenuateAngleStart`.
    pub norm_attenuate_angle_start: F32,
    /// `NormAttenuateAngleEnd`.
    pub norm_attenuate_angle_end: F32,
    /// `NormAttenuateCurve`.
    pub norm_attenuate_curve: EaseCurve,
    /// `TexScrollParamOffset`.
    pub tex_scroll_param_offset: u32,
    /// `KeyframePlaceColorParamOffset`.
    pub keyframe_place_color_param_offset: u32,
    /// `KeyframeRotParamOffset`.
    pub keyframe_rot_param_offset: u32,
    /// `KeyframeModelScaleParamOffset`.
    pub keyframe_model_scale_param_offset: u32,
    /// `KeyframeUpperRadiusParamOffset` and `KeyframeLowerRadiusParamOffset`.
    pub word_250: ParticlePrimModelWord250,
    /// `KeyframeUpperHeightParamOffset` and `KeyframeLowerHeightParamOffset`.
    pub word_254: ParticlePrimModelWord254,
    /// `RotAddCoef`.
    pub rot_add_coef: F32,
    /// `SubPosDistCoef`.
    pub sub_pos_dist_coef: F32,
}

impl ParticlePrimModel {
    /// The struct's width.
    pub const WIDTH: usize = 0x260;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[
        Ref::new(
            "KeyframeIntensityParamOffset",
            0x38,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeScaleParamOffset",
            0x38,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "LevelCorrectionParamOffset",
            0x3c,
            0,
            16,
            Target::Record(Kind::LevelCorrection),
        ),
        Ref::new(
            "CullingParamOffset",
            0x3c,
            16,
            16,
            Target::Record(Kind::Culling),
        ),
        Ref::new(
            "KeyframeColorParamOffset",
            0x40,
            16,
            16,
            Target::Keyframes(KeyKind::Color),
        ),
        Ref::new(
            "KeyframePatNoParamOffset",
            0x44,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "TexScrollParamOffset",
            0x240,
            0,
            32,
            Target::Record(Kind::TexScroll),
        ),
        Ref::new(
            "KeyframePlaceColorParamOffset",
            0x244,
            0,
            32,
            Target::Keyframes(KeyKind::Color),
        ),
        Ref::new(
            "KeyframeRotParamOffset",
            0x248,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        ),
        Ref::new(
            "KeyframeModelScaleParamOffset",
            0x24c,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        ),
        Ref::new(
            "KeyframeUpperRadiusParamOffset",
            0x250,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeLowerRadiusParamOffset",
            0x250,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeUpperHeightParamOffset",
            0x254,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeLowerHeightParamOffset",
            0x254,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
    ];
}

bit_word! {
    /// `EFL_PARTICLE_LENS_FLARE`'s word at 0x40: `LensFlareNum`, `RotAxisType`, `RotOrder` and `ScreenAttenuateDist`.
    pub struct ParticleLensFlareWord40 {
        /// `LensFlareNum`.
        lens_flare_num: u8 = 8,
        /// `RotAxisType`.
        rot_axis_type: u8 = 4,
        /// `RotOrder`.
        rot_order: u8 = 4,
        /// `ScreenAttenuateDist`.
        screen_attenuate_dist: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARTICLE_LENS_FLARE`'s word at 0x44: `KeyframeRotParamOffset`, `PLensFlare0846` and `PLensFlare0847`.
    pub struct ParticleLensFlareWord44 {
        /// `KeyframeRotParamOffset`.
        keyframe_rot_param_offset: u16 = 16,
        /// `PLensFlare0846`.
        p_lens_flare_0846: u8 = 8,
        /// `PLensFlare0847`.
        p_lens_flare_0847: u8 = 8,
    }
}

/// `EFL_PARTICLE_LENS_FLARE`, 0x120 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleLensFlare {
    /// `EFL_PARTICLE_COMMON`, the struct this one extends.
    pub base: ParticleCommon,
    /// `LensFlareNum`, `RotAxisType`, `RotOrder` and `ScreenAttenuateDist`.
    pub word_40: ParticleLensFlareWord40,
    /// `KeyframeRotParamOffset`, `PLensFlare0846` and `PLensFlare0847`.
    pub word_44: ParticleLensFlareWord44,
    /// `Rot`.
    pub rot: Array<RangeF, 3>,
    /// `OcclusionScale`.
    pub occlusion_scale: F32,
    /// `IntensityScaleDist`.
    pub intensity_scale_dist: F32,
    /// `IntensityScaleMin`.
    pub intensity_scale_min: F32,
    /// `IntensityScaleMax`.
    pub intensity_scale_max: F32,
    /// `CullingParam`.
    pub culling_param: Culling,
    /// `AnimPath`.
    pub anim_path: Path64,
    /// `BaseMapPath`.
    pub base_map_path: Path64,
}

impl ParticleLensFlare {
    /// The struct's width.
    pub const WIDTH: usize = 0x120;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[
        Ref::new(
            "KeyframeIntensityParamOffset",
            0x38,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeScaleParamOffset",
            0x38,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "LevelCorrectionParamOffset",
            0x3c,
            0,
            16,
            Target::Record(Kind::LevelCorrection),
        ),
        Ref::new(
            "CullingParamOffset",
            0x3c,
            16,
            16,
            Target::Record(Kind::Culling),
        ),
        Ref::new(
            "KeyframeRotParamOffset",
            0x44,
            0,
            16,
            Target::Keyframes(KeyKind::Vector3),
        ),
    ];
}

bit_word! {
    /// `EFL_PARTICLE_LIGHT_SHAFT`'s word at 0x1a0: `RotAxisType`, `RotOrder`, `DirAxisType`, `RotResetFlag`, `PrimNum` and `PLightShaft081a3`.
    pub struct ParticleLightShaftWord1a0 {
        /// `RotAxisType`.
        rot_axis_type: u8 = 4,
        /// `RotOrder`.
        rot_order: u8 = 4,
        /// `DirAxisType`.
        dir_axis_type: u8 = 4,
        /// `RotResetFlag`.
        rot_reset_flag: u8 = 4,
        /// `PrimNum`.
        prim_num: u8 = 8,
        /// `PLightShaft081a3`.
        p_light_shaft_081a_3: u8 = 8,
    }
}

/// `EFL_PARTICLE_LIGHT_SHAFT`, 0x1d0 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleLightShaft {
    /// `EFL_PARTICLE_PRIM_COMMON`, the struct this one extends.
    pub base: ParticlePrimCommon,
    /// `Rot`.
    pub rot: Array<RangeF, 3>,
    /// `RotAdd`.
    pub rot_add: Array<RangeF, 3>,
    /// `RotAxisType`, `RotOrder`, `DirAxisType`, `RotResetFlag`, `PrimNum` and `PLightShaft081a3`.
    pub word_1a0: ParticleLightShaftWord1a0,
    /// `RotAddCoef`.
    pub rot_add_coef: F32,
    /// `KeyframeRotParamOffset`.
    pub keyframe_rot_param_offset: u32,
    /// `AlphaRate`.
    pub alpha_rate: F32,
    /// `Dist`.
    pub dist: Array<F32, 2>,
    /// `Size`.
    pub size: Array<F32, 2>,
    /// `PrimPlaceCurve`.
    pub prim_place_curve: EaseCurve,
    /// `PLightShaft321c8`.
    pub p_light_shaft_321c_8: u32,
    /// `PLightShaft321cc`.
    pub p_light_shaft_321cc: u32,
}

impl ParticleLightShaft {
    /// The struct's width.
    pub const WIDTH: usize = 0x1d0;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[
        Ref::new(
            "KeyframeIntensityParamOffset",
            0x38,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeScaleParamOffset",
            0x38,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "LevelCorrectionParamOffset",
            0x3c,
            0,
            16,
            Target::Record(Kind::LevelCorrection),
        ),
        Ref::new(
            "CullingParamOffset",
            0x3c,
            16,
            16,
            Target::Record(Kind::Culling),
        ),
        Ref::new(
            "KeyframeColorParamOffset",
            0x40,
            16,
            16,
            Target::Keyframes(KeyKind::Color),
        ),
        Ref::new(
            "KeyframePatNoParamOffset",
            0x44,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeRotParamOffset",
            0x1a8,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        ),
    ];
}
