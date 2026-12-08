//! rEffectList's polygon particles (`rEffectList.h`), each at its size in memory.

use crate::core::model;
use crate::effect_buffer::{Color, RangeF, RangeU16, bit_word};
use crate::effect_list::index::{KeyKind, Kind, Ref, Target};
use crate::effect_list::moves::Chain;
use crate::effect_list::particles::common::ParticlePrimCommon;
use crate::tbl2::types::{Array, F32};
use binrw::binrw;

bit_word! {
    /// `EFL_PARTICLE_POLYGON`'s word at 0x1a0: `RotAxisType`, `RotOrder`, `DirAxisType`, `RotResetFlag`, `PolygonFixType`, `PolygonBillboardType`, `PolygonDivideNum`, `PolygonBillboardOrder`, `PolygonBillboardLookAt` and `PPolygon021a3`.
    pub struct ParticlePolygonWord1a0 {
        /// `RotAxisType`.
        rot_axis_type: u8 = 4,
        /// `RotOrder`.
        rot_order: u8 = 4,
        /// `DirAxisType`.
        dir_axis_type: u8 = 4,
        /// `RotResetFlag`.
        rot_reset_flag: u8 = 4,
        /// `PolygonFixType`.
        polygon_fix_type: u8 = 4,
        /// `PolygonBillboardType`.
        polygon_billboard_type: u8 = 4,
        /// `PolygonDivideNum`.
        polygon_divide_num: u8 = 4,
        /// `PolygonBillboardOrder`.
        polygon_billboard_order: u8 = 1,
        /// `PolygonBillboardLookAt`.
        polygon_billboard_look_at: u8 = 1,
        /// `PPolygon021a3`.
        p_polygon_021a_3: u8 = 2,
    }
}

/// `EFL_PARTICLE_POLYGON`, 0x1f0 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticlePolygon {
    /// `EFL_PARTICLE_PRIM_COMMON`, the struct this one extends.
    pub base: ParticlePrimCommon,
    /// `Rot`.
    pub rot: Array<RangeF, 3>,
    /// `RotAdd`.
    pub rot_add: Array<RangeF, 3>,
    /// `RotAxisType`, `RotOrder`, `DirAxisType`, `RotResetFlag`, `PolygonFixType`, `PolygonBillboardType`, `PolygonDivideNum`, `PolygonBillboardOrder`, `PolygonBillboardLookAt` and `PPolygon021a3`.
    pub word_1a0: ParticlePolygonWord1a0,
    /// `RotAddCoef`.
    pub rot_add_coef: F32,
    /// `TexScrollParamOffset`.
    pub tex_scroll_param_offset: u32,
    /// `KeyframeRotParamOffset`.
    pub keyframe_rot_param_offset: u32,
    /// `KeyframeWidthParamOffset`.
    pub keyframe_width_param_offset: u32,
    /// `KeyframeHeightParamOffset`.
    pub keyframe_height_param_offset: u32,
    /// `PolygonDivideDist`.
    pub polygon_divide_dist: u32,
    /// `KeyframeModelScaleParamOffset`.
    pub keyframe_model_scale_param_offset: u32,
    /// `Width`.
    pub width: RangeF,
    /// `Height`.
    pub height: RangeF,
    /// `WidthAdd`.
    pub width_add: RangeF,
    /// `HeightAdd`.
    pub height_add: RangeF,
    /// `DistortRate`.
    pub distort_rate: Array<F32, 4>,
}

impl ParticlePolygon {
    /// The struct's width.
    pub const WIDTH: usize = 0x1f0;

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
            0x1a8,
            0,
            32,
            Target::Record(Kind::TexScroll),
        ),
        Ref::new(
            "KeyframeRotParamOffset",
            0x1ac,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        ),
        Ref::new(
            "KeyframeWidthParamOffset",
            0x1b0,
            0,
            32,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeHeightParamOffset",
            0x1b4,
            0,
            32,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeModelScaleParamOffset",
            0x1bc,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        ),
    ];
}

bit_word! {
    /// `EFL_PARTICLE_ADHESION`'s word at 0x1f0: `AdhesionType`, `AdhesionOptionFlag`, `AdhesionEnvMapFactor` and `AdhesionSpecularPower`.
    pub struct ParticleAdhesionWord1f0 {
        /// `AdhesionType`.
        adhesion_type: u8 = 8,
        /// `AdhesionOptionFlag`.
        adhesion_option_flag: u8 = 8,
        /// `AdhesionEnvMapFactor`.
        adhesion_env_map_factor: u8 = 8,
        /// `AdhesionSpecularPower`.
        adhesion_specular_power: u8 = 8,
    }
}

/// `EFL_PARTICLE_ADHESION`, 0x200 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleAdhesion {
    /// `EFL_PARTICLE_POLYGON`, the struct this one extends.
    pub base: ParticlePolygon,
    /// `AdhesionType`, `AdhesionOptionFlag`, `AdhesionEnvMapFactor` and `AdhesionSpecularPower`.
    pub word_1f0: ParticleAdhesionWord1f0,
    /// `AdhesionEnvMapIntensity`.
    pub adhesion_env_map_intensity: F32,
    /// `AdhesionProjectionDist`.
    pub adhesion_projection_dist: RangeF,
}

impl ParticleAdhesion {
    /// The struct's width.
    pub const WIDTH: usize = 0x200;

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
            0x1a8,
            0,
            32,
            Target::Record(Kind::TexScroll),
        ),
        Ref::new(
            "KeyframeRotParamOffset",
            0x1ac,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        ),
        Ref::new(
            "KeyframeWidthParamOffset",
            0x1b0,
            0,
            32,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeHeightParamOffset",
            0x1b4,
            0,
            32,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeModelScaleParamOffset",
            0x1bc,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        ),
    ];
}

/// `EFL_PARTICLE_AXIS_POLYGON`, 0x220 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleAxisPolygon {
    /// `EFL_PARTICLE_POLYGON`, the struct this one extends.
    pub base: ParticlePolygon,
    /// `ModelScale`.
    pub model_scale: Array<RangeF, 3>,
    /// `ModelScaleAdd`.
    pub model_scale_add: Array<RangeF, 3>,
}

impl ParticleAxisPolygon {
    /// The struct's width.
    pub const WIDTH: usize = 0x220;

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
            0x1a8,
            0,
            32,
            Target::Record(Kind::TexScroll),
        ),
        Ref::new(
            "KeyframeRotParamOffset",
            0x1ac,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        ),
        Ref::new(
            "KeyframeWidthParamOffset",
            0x1b0,
            0,
            32,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeHeightParamOffset",
            0x1b4,
            0,
            32,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeModelScaleParamOffset",
            0x1bc,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        ),
    ];
}

bit_word! {
    /// `EFL_PARTICLE_POLYGON_STRIP`'s word at 0x170: `LineOfsNum`, `ColorPlaceType`, `LayerDivideNum`, `ColorPlaceNo` and `SplineDivideNum`.
    pub struct ParticlePolygonStripWord170 {
        /// `LineOfsNum`.
        line_ofs_num: u8 = 8,
        /// `ColorPlaceType`.
        color_place_type: u8 = 4,
        /// `LayerDivideNum`.
        layer_divide_num: u8 = 4,
        /// `ColorPlaceNo`.
        color_place_no: u8 = 8,
        /// `SplineDivideNum`.
        spline_divide_num: u8 = 8,
    }
}

bit_word! {
    /// `EFL_PARTICLE_POLYGON_STRIP`'s word at 0x174: `RotAxisType`, `RotOrder`, `DirAxisType`, `PPolygonStrip04175` and `KeyframePlaceColorParamOffset`.
    pub struct ParticlePolygonStripWord174 {
        /// `RotAxisType`.
        rot_axis_type: u8 = 4,
        /// `RotOrder`.
        rot_order: u8 = 4,
        /// `DirAxisType`.
        dir_axis_type: u8 = 4,
        /// `PPolygonStrip04175`.
        p_polygon_strip_04175: u8 = 4,
        /// `KeyframePlaceColorParamOffset`.
        keyframe_place_color_param_offset: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARTICLE_POLYGON_STRIP`'s word at 0x178: `KeyframeRotParamOffset` and `KeyframeWidthParamOffset`.
    pub struct ParticlePolygonStripWord178 {
        /// `KeyframeRotParamOffset`.
        keyframe_rot_param_offset: u16 = 16,
        /// `KeyframeWidthParamOffset`.
        keyframe_width_param_offset: u16 = 16,
    }
}

/// `EFL_PARTICLE_POLYGON_STRIP`, 0x1d0 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticlePolygonStrip {
    /// `EFL_PARTICLE_PRIM_COMMON`, the struct this one extends.
    pub base: ParticlePrimCommon,
    /// `LineOfsNum`, `ColorPlaceType`, `LayerDivideNum`, `ColorPlaceNo` and `SplineDivideNum`.
    pub word_170: ParticlePolygonStripWord170,
    /// `RotAxisType`, `RotOrder`, `DirAxisType`, `PPolygonStrip04175` and `KeyframePlaceColorParamOffset`.
    pub word_174: ParticlePolygonStripWord174,
    /// `KeyframeRotParamOffset` and `KeyframeWidthParamOffset`.
    pub word_178: ParticlePolygonStripWord178,
    /// `WidthPlaceRate`.
    pub width_place_rate: F32,
    /// `PlaceColor`.
    pub place_color: Array<Color, 2>,
    /// `RotAddCoef`.
    pub rot_add_coef: F32,
    /// `FollowFrame`.
    pub follow_frame: RangeU16,
    /// `Rot`.
    pub rot: Array<RangeF, 3>,
    /// `RotAdd`.
    pub rot_add: Array<RangeF, 3>,
    /// `Width`.
    pub width: RangeF,
    /// `WidthAdd`.
    pub width_add: RangeF,
}

impl ParticlePolygonStrip {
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
            "KeyframePlaceColorParamOffset",
            0x174,
            16,
            16,
            Target::Keyframes(KeyKind::Color),
        ),
        Ref::new(
            "KeyframeRotParamOffset",
            0x178,
            0,
            16,
            Target::Keyframes(KeyKind::Vector3),
        ),
        Ref::new(
            "KeyframeWidthParamOffset",
            0x178,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
    ];
}

bit_word! {
    /// `EFL_PARTICLE_CLOTH_POLYGON`'s word at 0x1a0: `RotAxisType`, `RotOrder`, `DirAxisType`, `ClothPolygon041a1`, `ChainNum` and `ChainVertexNum`.
    pub struct ParticleClothPolygonWord1a0 {
        /// `RotAxisType`.
        rot_axis_type: u8 = 4,
        /// `RotOrder`.
        rot_order: u8 = 4,
        /// `DirAxisType`.
        dir_axis_type: u8 = 4,
        /// `ClothPolygon041a1`.
        cloth_polygon_041a_1: u8 = 4,
        /// `ChainNum`.
        chain_num: u8 = 8,
        /// `ChainVertexNum`.
        chain_vertex_num: u8 = 8,
    }
}

bit_word! {
    /// `EFL_PARTICLE_CLOTH_POLYGON`'s word at 0x1a8: `WaveFlag`, `FoldInterval`, `ClothPolygon081aa` and `ClothPolygon081ab`.
    pub struct ParticleClothPolygonWord1a8 {
        /// `WaveFlag`.
        wave_flag: u8 = 8,
        /// `FoldInterval`.
        fold_interval: u8 = 8,
        /// `ClothPolygon081aa`.
        cloth_polygon_081aa: u8 = 8,
        /// `ClothPolygon081ab`.
        cloth_polygon_081ab: u8 = 8,
    }
}

/// `EFL_PARTICLE_CLOTH_POLYGON`, 0x280 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleClothPolygon {
    /// `EFL_PARTICLE_PRIM_COMMON`, the struct this one extends.
    pub base: ParticlePrimCommon,
    /// `Rot`.
    pub rot: Array<RangeF, 3>,
    /// `RotAdd`.
    pub rot_add: Array<RangeF, 3>,
    /// `RotAxisType`, `RotOrder`, `DirAxisType`, `ClothPolygon041a1`, `ChainNum` and `ChainVertexNum`.
    pub word_1a0: ParticleClothPolygonWord1a0,
    /// `ChainForceAttenuateRate`.
    pub chain_force_attenuate_rate: F32,
    /// `WaveFlag`, `FoldInterval`, `ClothPolygon081aa` and `ClothPolygon081ab`.
    pub word_1a8: ParticleClothPolygonWord1a8,
    /// `RotAddCoef`.
    pub rot_add_coef: F32,
    /// `ChainWaveForce`.
    pub chain_wave_force: RangeF,
    /// `ChainWaveSpeed`.
    pub chain_wave_speed: RangeF,
    /// `VertexWaveForce`.
    pub vertex_wave_force: RangeF,
    /// `VertexWaveSpeed`.
    pub vertex_wave_speed: RangeF,
    /// `FoldDist`.
    pub fold_dist: RangeF,
    /// `KeyframeRotParamOffset`.
    pub keyframe_rot_param_offset: u32,
    /// `KeyframeWidthParamOffset`.
    pub keyframe_width_param_offset: u32,
    /// `Width`.
    pub width: RangeF,
    /// `WidthAdd`.
    pub width_add: RangeF,
    /// `ChainParam`.
    pub chain_param: Chain,
}

impl ParticleClothPolygon {
    /// The struct's width.
    pub const WIDTH: usize = 0x280;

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
            0x1d8,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        ),
        Ref::new(
            "KeyframeWidthParamOffset",
            0x1dc,
            0,
            32,
            Target::Keyframes(KeyKind::F32),
        ),
    ];
}
