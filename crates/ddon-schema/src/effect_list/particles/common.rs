//! rEffectList's particle bases (`rEffectList.h`): `EFL_PARTICLE_COMMON` and the structs
//! the particle kinds extend, each holding the one before it as its `base`.

use crate::core::model;
use crate::effect_buffer::{Color, Path64, Point, RangeF, bit_word};
use crate::tbl2::types::{Array, F32};
use binrw::binrw;

bit_word! {
    /// `EFL_PARTICLE_COMMON`'s word at 0x0: `DrawMode`, `EntryType`, `CullingFlag` and `BlendState`.
    pub struct ParticleCommonWord00 {
        /// `DrawMode`.
        draw_mode: u8 = 8,
        /// `EntryType`.
        entry_type: u8 = 8,
        /// `CullingFlag`.
        culling_flag: u8 = 8,
        /// `BlendState`.
        blend_state: u8 = 8,
    }
}

bit_word! {
    /// `EFL_PARTICLE_COMMON`'s word at 0x14: `FixOtDepth`, `VolumeBlendRate` and `VolumeBlendRateRange`.
    pub struct ParticleCommonWord14 {
        /// `FixOtDepth`.
        fix_ot_depth: u16 = 16,
        /// `VolumeBlendRate`.
        volume_blend_rate: u8 = 8,
        /// `VolumeBlendRateRange`.
        volume_blend_rate_range: u8 = 8,
    }
}

bit_word! {
    /// `EFL_PARTICLE_COMMON`'s word at 0x18: `ColorCorrectType`, `GpuParticleType`, `ShadeLightType`, `ShaderType`, `SynchroUnitFlag`, `OtDepthBiasFlag`, `SynchroUnitLimitFlag`, `PScaleAdaptedFlag`, `PCommon041a` and `RotOptionFlag`.
    pub struct ParticleCommonWord18 {
        /// `ColorCorrectType`.
        color_correct_type: u8 = 4,
        /// `GpuParticleType`.
        gpu_particle_type: u8 = 4,
        /// `ShadeLightType`.
        shade_light_type: u8 = 4,
        /// `ShaderType`.
        shader_type: u8 = 4,
        /// `SynchroUnitFlag`.
        synchro_unit_flag: u8 = 1,
        /// `OtDepthBiasFlag`.
        ot_depth_bias_flag: u8 = 1,
        /// `SynchroUnitLimitFlag`.
        synchro_unit_limit_flag: u8 = 1,
        /// `PScaleAdaptedFlag`.
        p_scale_adapted_flag: u8 = 1,
        /// `PCommon041a`.
        p_common_041a: u8 = 4,
        /// `RotOptionFlag`.
        rot_option_flag: u8 = 8,
    }
}

bit_word! {
    /// `EFL_PARTICLE_COMMON`'s word at 0x38: `KeyframeIntensityParamOffset` and `KeyframeScaleParamOffset`.
    pub struct ParticleCommonWord38 {
        /// `KeyframeIntensityParamOffset`.
        keyframe_intensity_param_offset: u16 = 16,
        /// `KeyframeScaleParamOffset`.
        keyframe_scale_param_offset: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARTICLE_COMMON`'s word at 0x3c: `LevelCorrectionParamOffset` and `CullingParamOffset`.
    pub struct ParticleCommonWord3c {
        /// `LevelCorrectionParamOffset`.
        level_correction_param_offset: u16 = 16,
        /// `CullingParamOffset`.
        culling_param_offset: u16 = 16,
    }
}

/// `EFL_PARTICLE_COMMON`, 0x40 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleCommon {
    /// `DrawMode`, `EntryType`, `CullingFlag` and `BlendState`.
    pub word_00: ParticleCommonWord00,
    /// `ParticleOptionFlag`.
    pub particle_option_flag: u32,
    /// `LightGroupFlag`.
    pub light_group_flag: u32,
    /// `Zofs`.
    pub zofs: i32,
    /// `OtDepthBias`.
    pub ot_depth_bias: F32,
    /// `FixOtDepth`, `VolumeBlendRate` and `VolumeBlendRateRange`.
    pub word_14: ParticleCommonWord14,
    /// `ColorCorrectType`, `GpuParticleType`, `ShadeLightType`, `ShaderType`, `SynchroUnitFlag`, `OtDepthBiasFlag`, `SynchroUnitLimitFlag`, `PScaleAdaptedFlag`, `PCommon041a` and `RotOptionFlag`.
    pub word_18: ParticleCommonWord18,
    /// `ScaleAddCoef`.
    pub scale_add_coef: F32,
    /// `Intensity`.
    pub intensity: RangeF,
    /// `Scale`.
    pub scale: RangeF,
    /// `ScaleAdd`.
    pub scale_add: RangeF,
    /// `KeyframeIntensityParamOffset` and `KeyframeScaleParamOffset`.
    pub word_38: ParticleCommonWord38,
    /// `LevelCorrectionParamOffset` and `CullingParamOffset`.
    pub word_3c: ParticleCommonWord3c,
}

bit_word! {
    /// `EFL_PARTICLE_DRAW_COMMON`'s word at 0x40: `ColorFlag`, `KeyframePatSpeedParamFlag`, `PDrawCommon0741` and `KeyframeColorParamOffset`.
    pub struct ParticleDrawCommonWord40 {
        /// `ColorFlag`.
        color_flag: u8 = 8,
        /// `KeyframePatSpeedParamFlag`.
        keyframe_pat_speed_param_flag: u8 = 1,
        /// `PDrawCommon0741`.
        p_draw_common_0741: u8 = 7,
        /// `KeyframeColorParamOffset`.
        keyframe_color_param_offset: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARTICLE_DRAW_COMMON`'s word at 0x44: `KeyframePatNoParamOffset` and `PDrawCommon1646`.
    pub struct ParticleDrawCommonWord44 {
        /// `KeyframePatNoParamOffset`.
        keyframe_pat_no_param_offset: u16 = 16,
        /// `PDrawCommon1646`.
        p_draw_common_1646: u16 = 16,
    }
}

/// `EFL_PARTICLE_DRAW_COMMON`, 0x50 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleDrawCommon {
    /// `EFL_PARTICLE_COMMON`, the struct this one extends.
    pub base: ParticleCommon,
    /// `ColorFlag`, `KeyframePatSpeedParamFlag`, `PDrawCommon0741` and `KeyframeColorParamOffset`.
    pub word_40: ParticleDrawCommonWord40,
    /// `KeyframePatNoParamOffset` and `PDrawCommon1646`.
    pub word_44: ParticleDrawCommonWord44,
    /// `Color`.
    pub color: Array<Color, 2>,
}

bit_word! {
    /// `EFL_PARTICLE_PAT_COMMON`'s word at 0x50: `AnimFlag`, `SeqNoMin` and `SeqNoRange`.
    pub struct ParticlePatCommonWord50 {
        /// `AnimFlag`.
        anim_flag: u16 = 16,
        /// `SeqNoMin`.
        seq_no_min: u8 = 8,
        /// `SeqNoRange`.
        seq_no_range: u8 = 8,
    }
}

bit_word! {
    /// `EFL_PARTICLE_PAT_COMMON`'s word at 0x54: `PatNoMin` and `PatNoRange`.
    pub struct ParticlePatCommonWord54 {
        /// `PatNoMin`.
        pat_no_min: u16 = 16,
        /// `PatNoRange`.
        pat_no_range: u16 = 16,
    }
}

/// `EFL_PARTICLE_PAT_COMMON`, 0x60 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticlePatCommon {
    /// `EFL_PARTICLE_DRAW_COMMON`, the struct this one extends.
    pub base: ParticleDrawCommon,
    /// `AnimFlag`, `SeqNoMin` and `SeqNoRange`.
    pub word_50: ParticlePatCommonWord50,
    /// `PatNoMin` and `PatNoRange`.
    pub word_54: ParticlePatCommonWord54,
    /// `PatSpeed`.
    pub pat_speed: F32,
    /// `PatNoMax`.
    pub pat_no_max: F32,
}

bit_word! {
    /// `EFL_PARTICLE_PRIM_COMMON`'s word at 0x68: `FresnelFactorFix` and `FresnelBiasFix`.
    pub struct ParticlePrimCommonWord68 {
        /// `FresnelFactorFix`.
        fresnel_factor_fix: u16 = 16,
        /// `FresnelBiasFix`.
        fresnel_bias_fix: u16 = 16,
    }
}

/// `EFL_PARTICLE_PRIM_COMMON`, 0x170 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticlePrimCommon {
    /// `EFL_PARTICLE_PAT_COMMON`, the struct this one extends.
    pub base: ParticlePatCommon,
    /// `PatCenter`.
    pub pat_center: Point,
    /// `FresnelFactorFix` and `FresnelBiasFix`.
    pub word_68: ParticlePrimCommonWord68,
    /// `FresnelExponent`.
    pub fresnel_exponent: F32,
    /// `TexturePath`.
    pub texture_path: Array<Path64, 3>,
    /// `AnimPath`.
    pub anim_path: Path64,
}

bit_word! {
    /// `EFL_PARTICLE_FORCE_COMMON`'s word at 0x80: `GrassWindType`, `DelayOfsNum`, `PForceCommon08a2` and `PForceCommon08a3`.
    pub struct ParticleForceCommonWord80 {
        /// `GrassWindType`.
        grass_wind_type: u8 = 8,
        /// `DelayOfsNum`.
        delay_ofs_num: u8 = 8,
        /// `PForceCommon08a2`.
        p_force_common_08a_2: u8 = 8,
        /// `PForceCommon08a3`.
        p_force_common_08a_3: u8 = 8,
    }
}

/// `EFL_PARTICLE_FORCE_COMMON`, 0x88 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleForceCommon {
    /// `EFL_PARTICLE_COMMON`, the struct this one extends.
    pub base: ParticleCommon,
    /// `ForcePath`.
    pub force_path: Path64,
    /// `GrassWindType`, `DelayOfsNum`, `PForceCommon08a2` and `PForceCommon08a3`.
    pub word_80: ParticleForceCommonWord80,
    /// `GrassWindGroup`.
    pub grass_wind_group: u32,
}
