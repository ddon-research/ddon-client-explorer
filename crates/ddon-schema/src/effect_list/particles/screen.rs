//! rEffectList's filter, light, hit and force particles (`rEffectList.h`), each at its size in
//! memory; `FilterType` selects a filter's struct and `LightType` a light's.

use crate::core::model;
use crate::effect_buffer::{Color, Path64, RangeF, bit_word};
use crate::effect_list::index::{KeyKind, Kind, Ref, Target};
use crate::effect_list::particles::common::{ParticleCommon, ParticleForceCommon};
use crate::tbl2::types::{Array, F32};
use binrw::binrw;

bit_word! {
    /// `EFL_PARTICLE_FILTER`'s word at 0x40: `FilterType`, `ScreenAttenuateFlag`, `DistZAddFlag`, `OcclusionEnable`, `OcclusionWidthEnable`, `PFilter0741` and `LocalPriority`.
    pub struct ParticleFilterWord40 {
        /// `FilterType`.
        filter_type: u8 = 8,
        /// `ScreenAttenuateFlag`.
        screen_attenuate_flag: u8 = 1,
        /// `DistZAddFlag`.
        dist_z_add_flag: u8 = 1,
        /// `OcclusionEnable`.
        occlusion_enable: u8 = 1,
        /// `OcclusionWidthEnable`.
        occlusion_width_enable: u8 = 1,
        /// `PFilter0741`.
        p_filter_0741: u8 = 4,
        /// `LocalPriority`.
        local_priority: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARTICLE_FILTER`'s word at 0x44: `KeyframeColorParamOffset` and `ScreenAttenuateDist`.
    pub struct ParticleFilterWord44 {
        /// `KeyframeColorParamOffset`.
        keyframe_color_param_offset: u16 = 16,
        /// `ScreenAttenuateDist`.
        screen_attenuate_dist: u16 = 16,
    }
}

/// `EFL_PARTICLE_FILTER`, 0x60 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleFilter {
    /// `EFL_PARTICLE_COMMON`, the struct this one extends.
    pub base: ParticleCommon,
    /// `FilterType`, `ScreenAttenuateFlag`, `DistZAddFlag`, `OcclusionEnable`, `OcclusionWidthEnable`, `PFilter0741` and `LocalPriority`.
    pub word_40: ParticleFilterWord40,
    /// `KeyframeColorParamOffset` and `ScreenAttenuateDist`.
    pub word_44: ParticleFilterWord44,
    /// `ScreenAttenuateRate`.
    pub screen_attenuate_rate: F32,
    /// `OcclusionRadius`.
    pub occlusion_radius: F32,
    /// `StartZ`.
    pub start_z: F32,
    /// `EndZ`.
    pub end_z: F32,
    /// `StartZAdd`.
    pub start_z_add: F32,
    /// `EndZAdd`.
    pub end_z_add: F32,
}

bit_word! {
    /// `EFL_PARTICLE_RADIAL_BLUR_FILTER`'s word at 0x60: `BlendStateType`, `Samples`, `FilterMode` and `FilterOptionFlag`.
    pub struct ParticleRadialBlurFilterWord60 {
        /// `BlendStateType`.
        blend_state_type: u8 = 8,
        /// `Samples`.
        samples: u8 = 8,
        /// `FilterMode`.
        filter_mode: u8 = 8,
        /// `FilterOptionFlag`.
        filter_option_flag: u8 = 8,
    }
}

/// `EFL_PARTICLE_RADIAL_BLUR_FILTER`, 0xe0 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleRadialBlurFilter {
    /// `EFL_PARTICLE_FILTER`, the struct this one extends.
    pub base: ParticleFilter,
    /// `BlendStateType`, `Samples`, `FilterMode` and `FilterOptionFlag`.
    pub word_60: ParticleRadialBlurFilterWord60,
    /// `BrightThreshold`.
    pub bright_threshold: F32,
    /// `BlurStart`.
    pub blur_start: F32,
    /// `BlurWidth`.
    pub blur_width: F32,
    /// `StartW`.
    pub start_w: F32,
    /// `EndW`.
    pub end_w: F32,
    /// `StartH`.
    pub start_h: F32,
    /// `EndH`.
    pub end_h: F32,
    /// `FilterColor`.
    pub filter_color: Array<F32, 4>,
    /// `FilterCenter`.
    pub filter_center: Array<F32, 2>,
    /// `OcclusionOffset`.
    pub occlusion_offset: F32,
    /// `OcclusionScale`.
    pub occlusion_scale: F32,
    /// `AlphaMapPath`.
    pub alpha_map_path: Path64,
}

impl ParticleRadialBlurFilter {
    /// The struct's width.
    pub const WIDTH: usize = 0xe0;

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
            0x44,
            0,
            16,
            Target::Keyframes(KeyKind::Color),
        ),
    ];
}

bit_word! {
    /// `EFL_PARTICLE_COLOR_CORRECT_FILTER`'s word at 0x80: `CCFColorCorrectType`, `CCFColorCorrectScaleAlpha`, `PColorCorrectFilter0882` and `PColorCorrectFilter0883`.
    pub struct ParticleColorCorrectFilterWord80 {
        /// `CCFColorCorrectType`.
        ccf_color_correct_type: u8 = 8,
        /// `CCFColorCorrectScaleAlpha`.
        ccf_color_correct_scale_alpha: u8 = 8,
        /// `PColorCorrectFilter0882`.
        p_color_correct_filter_0882: u8 = 8,
        /// `PColorCorrectFilter0883`.
        p_color_correct_filter_0883: u8 = 8,
    }
}

/// `EFL_PARTICLE_COLOR_CORRECT_FILTER`, 0x90 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleColorCorrectFilter {
    /// `EFL_PARTICLE_FILTER`, the struct this one extends.
    pub base: ParticleFilter,
    /// `Factor`.
    pub factor: Array<F32, 4>,
    /// `Gamma`.
    pub gamma: Array<F32, 4>,
    /// `CCFColorCorrectType`, `CCFColorCorrectScaleAlpha`, `PColorCorrectFilter0882` and `PColorCorrectFilter0883`.
    pub word_80: ParticleColorCorrectFilterWord80,
    /// `PColorCorrectFilter3284`.
    pub p_color_correct_filter_3284: u32,
    /// `PColorCorrectFilter3288`.
    pub p_color_correct_filter_3288: u32,
    /// `PColorCorrectFilter328c`.
    pub p_color_correct_filter_328c: u32,
}

impl ParticleColorCorrectFilter {
    /// The struct's width.
    pub const WIDTH: usize = 0x90;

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
            0x44,
            0,
            16,
            Target::Keyframes(KeyKind::Color),
        ),
    ];
}

bit_word! {
    /// `EFL_PARTICLE_GOD_RAYS_FILTER`'s word at 0xa0: `GRFilterMode`, `GRFilterQuality`, `GRFilterOptionFlag`, `GRFilterIterativeNum` and `PGodRaysFilter0893`.
    pub struct ParticleGodRaysFilterWorda0 {
        /// `GRFilterMode`.
        gr_filter_mode: u8 = 4,
        /// `GRFilterQuality`.
        gr_filter_quality: u8 = 4,
        /// `GRFilterOptionFlag`.
        gr_filter_option_flag: u8 = 8,
        /// `GRFilterIterativeNum`.
        gr_filter_iterative_num: u8 = 8,
        /// `PGodRaysFilter0893`.
        p_god_rays_filter_0893: u8 = 8,
    }
}

/// `EFL_PARTICLE_GOD_RAYS_FILTER`, 0xb0 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleGodRaysFilter {
    /// `EFL_PARTICLE_FILTER`, the struct this one extends.
    pub base: ParticleFilter,
    /// `MaskRadius`.
    pub mask_radius: F32,
    /// `MaskWeight`.
    pub mask_weight: F32,
    /// `Decay`.
    pub decay: F32,
    /// `Threshold`.
    pub threshold: F32,
    /// `Gammma`.
    pub gammma: F32,
    /// `ShadowFactor`.
    pub shadow_factor: F32,
    /// `ShadowThreshold`.
    pub shadow_threshold: F32,
    /// `DirectionLength`.
    pub direction_length: F32,
    /// `Direction`.
    pub direction: Array<F32, 4>,
    /// `FilterColor`.
    pub filter_color: Array<F32, 4>,
    /// `GRFilterMode`, `GRFilterQuality`, `GRFilterOptionFlag`, `GRFilterIterativeNum` and `PGodRaysFilter0893`.
    pub word_a0: ParticleGodRaysFilterWorda0,
    /// `PGodRaysFilter3294`.
    pub p_god_rays_filter_3294: u32,
    /// `OcclusionOffset`.
    pub occlusion_offset: F32,
    /// `OcclusionScale`.
    pub occlusion_scale: F32,
}

impl ParticleGodRaysFilter {
    /// The struct's width.
    pub const WIDTH: usize = 0xb0;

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
            0x44,
            0,
            16,
            Target::Keyframes(KeyKind::Color),
        ),
    ];
}

bit_word! {
    /// `EFL_PARTICLE_BLOOM_FILTER`'s word at 0x78: `BloomConeFilter`, `PBloomFilter0758` and `PBloomFilter2459`.
    pub struct ParticleBloomFilterWord78 {
        /// `BloomConeFilter`.
        bloom_cone_filter: u8 = 1,
        /// `PBloomFilter0758`.
        p_bloom_filter_0758: u8 = 7,
        /// `PBloomFilter2459`.
        p_bloom_filter_2459: u32 = 24,
    }
}

/// `EFL_PARTICLE_BLOOM_FILTER`, 0x80 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleBloomFilter {
    /// `EFL_PARTICLE_FILTER`, the struct this one extends.
    pub base: ParticleFilter,
    /// `FilterColor`.
    pub filter_color: Array<F32, 4>,
    /// `BloomDispersion`.
    pub bloom_dispersion: F32,
    /// `BloomThreshold`.
    pub bloom_threshold: F32,
    /// `BloomConeFilter`, `PBloomFilter0758` and `PBloomFilter2459`.
    pub word_78: ParticleBloomFilterWord78,
    /// `PBloomFilter325c`.
    pub p_bloom_filter_325c: u32,
}

impl ParticleBloomFilter {
    /// The struct's width.
    pub const WIDTH: usize = 0x80;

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
            0x44,
            0,
            16,
            Target::Keyframes(KeyKind::Color),
        ),
    ];
}

bit_word! {
    /// `EFL_PARTICLE_LIGHT`'s word at 0x44: `ColorFlag`, `LightType`, `PLight0445` and `KeyframeColorParamOffset`.
    pub struct ParticleLightWord44 {
        /// `ColorFlag`.
        color_flag: u8 = 8,
        /// `LightType`.
        light_type: u8 = 4,
        /// `PLight0445`.
        p_light_0445: u8 = 4,
        /// `KeyframeColorParamOffset`.
        keyframe_color_param_offset: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARTICLE_LIGHT`'s word at 0x7c: `RotAxisType`, `RotOrder`, `DirAxisType`, `PLight047d` and `KeyframeRotParamOffset`.
    pub struct ParticleLightWord7c {
        /// `RotAxisType`.
        rot_axis_type: u8 = 4,
        /// `RotOrder`.
        rot_order: u8 = 4,
        /// `DirAxisType`.
        dir_axis_type: u8 = 4,
        /// `PLight047d`.
        p_light_047d: u8 = 4,
        /// `KeyframeRotParamOffset`.
        keyframe_rot_param_offset: u16 = 16,
    }
}

/// `EFL_PARTICLE_LIGHT`, 0x80 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleLight {
    /// `EFL_PARTICLE_COMMON`, the struct this one extends.
    pub base: ParticleCommon,
    /// `LightAttribute`.
    pub light_attribute: u32,
    /// `ColorFlag`, `LightType`, `PLight0445` and `KeyframeColorParamOffset`.
    pub word_44: ParticleLightWord44,
    /// `Color`.
    pub color: Array<Color, 2>,
    /// `AttenuateStart`.
    pub attenuate_start: RangeF,
    /// `AttenuateStartAdd`.
    pub attenuate_start_add: RangeF,
    /// `AttenuateEnd`.
    pub attenuate_end: RangeF,
    /// `AttenuateEndAdd`.
    pub attenuate_end_add: RangeF,
    /// `LightMask`.
    pub light_mask: Array<F32, 2>,
    /// `DiffuseFactor`.
    pub diffuse_factor: F32,
    /// `RotAxisType`, `RotOrder`, `DirAxisType`, `PLight047d` and `KeyframeRotParamOffset`.
    pub word_7c: ParticleLightWord7c,
}

impl ParticleLight {
    /// The struct's width.
    pub const WIDTH: usize = 0x80;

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
            0x44,
            16,
            16,
            Target::Keyframes(KeyKind::Color),
        ),
        Ref::new(
            "KeyframeRotParamOffset",
            0x7c,
            16,
            16,
            Target::Keyframes(KeyKind::Vector3),
        ),
    ];
}

/// `EFL_PARTICLE_SPOT_LIGHT`, 0xd0 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleSpotLight {
    /// `EFL_PARTICLE_LIGHT`, the struct this one extends.
    pub base: ParticleLight,
    /// `Rot`.
    pub rot: Array<RangeF, 3>,
    /// `RotAdd`.
    pub rot_add: Array<RangeF, 3>,
    /// `AttenuateCone`.
    pub attenuate_cone: RangeF,
    /// `AttenuateConeAdd`.
    pub attenuate_cone_add: RangeF,
    /// `AttenuateSpread`.
    pub attenuate_spread: RangeF,
    /// `AttenuateSpreadAdd`.
    pub attenuate_spread_add: RangeF,
}

impl ParticleSpotLight {
    /// The struct's width.
    pub const WIDTH: usize = 0xd0;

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
            0x44,
            16,
            16,
            Target::Keyframes(KeyKind::Color),
        ),
        Ref::new(
            "KeyframeRotParamOffset",
            0x7c,
            16,
            16,
            Target::Keyframes(KeyKind::Vector3),
        ),
    ];
}

/// `EFL_PARTICLE_HIT`, 0x50 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleHit {
    /// `EFL_PARTICLE_COMMON`, the struct this one extends.
    pub base: ParticleCommon,
    /// `HitRadius`.
    pub hit_radius: RangeF,
    /// `HitRadiusAdd`.
    pub hit_radius_add: F32,
    /// `PHit323c`.
    pub p_hit_323c: u32,
}

impl ParticleHit {
    /// The struct's width.
    pub const WIDTH: usize = 0x50;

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
    ];
}

/// `EFL_PARTICLE_FORCE`, 0x90 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleForce {
    /// `EFL_PARTICLE_FORCE_COMMON`, the struct this one extends.
    pub base: ParticleForceCommon,
    /// `PForce32a8`.
    pub p_force_32a_8: u32,
    /// `PForce32ac`.
    pub p_force_32ac: u32,
}

impl ParticleForce {
    /// The struct's width.
    pub const WIDTH: usize = 0x90;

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
    ];
}
