//! rEffectList's billboard particles and the kinds that draw like them (`rEffectList.h`),
//! each at its size in memory.

use crate::core::model;
use crate::effect_buffer::{Color, Path64, RangeF, RangeU16, bit_word};
use crate::effect_list::index::{KeyKind, Kind, Ref, Target};
use crate::effect_list::moves::EaseCurve;
use crate::effect_list::particles::Range;
use crate::effect_list::particles::common::{
    ParticleDrawCommon, ParticlePatCommon, ParticlePrimCommon,
};
use crate::tbl2::types::{Array, F32};
use binrw::binrw;

/// `EFL_PARTICLE_BILLBOARD`, 0x1a0 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleBillboard {
    /// `EFL_PARTICLE_PRIM_COMMON`, the struct this one extends.
    pub base: ParticlePrimCommon,
    /// `Angle`.
    pub angle: RangeF,
    /// `AngleAdd`.
    pub angle_add: RangeF,
    /// `AspectRatio`.
    pub aspect_ratio: RangeF,
    /// `AspectRatioAdd`.
    pub aspect_ratio_add: RangeF,
    /// `AngleAddCoef`.
    pub angle_add_coef: F32,
    /// `AngleAddRandomReverse`.
    pub angle_add_random_reverse: u32,
    /// `KeyframeAngleParamOffset`.
    pub keyframe_angle_param_offset: u32,
    /// `ShadeLightParamOffset`.
    pub shade_light_param_offset: u32,
}

impl ParticleBillboard {
    /// The struct's width.
    pub const WIDTH: usize = 0x1a0;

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
            "KeyframeAngleParamOffset",
            0x198,
            0,
            32,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "ShadeLightParamOffset",
            0x19c,
            0,
            32,
            Target::Record(Kind::ShadeLight),
        ),
    ];
}

bit_word! {
    /// `EFL_PARTICLE_BILLBOARD_STRIP`'s word at 0x1a0: `LineType`, `LineOfsNum`, `ColorPlaceType`, `BillboardStrip041a2` and `ColorPlaceNo`.
    pub struct ParticleBillboardStripWord1a0 {
        /// `LineType`.
        line_type: u8 = 8,
        /// `LineOfsNum`.
        line_ofs_num: u8 = 8,
        /// `ColorPlaceType`.
        color_place_type: u8 = 4,
        /// `BillboardStrip041a2`.
        billboard_strip_041a_2: u8 = 4,
        /// `ColorPlaceNo`.
        color_place_no: u8 = 8,
    }
}

/// `EFL_PARTICLE_BILLBOARD_STRIP`, 0x1c0 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleBillboardStrip {
    /// `EFL_PARTICLE_BILLBOARD`, the struct this one extends.
    pub base: ParticleBillboard,
    /// `LineType`, `LineOfsNum`, `ColorPlaceType`, `BillboardStrip041a2` and `ColorPlaceNo`.
    pub word_1a0: ParticleBillboardStripWord1a0,
    /// `KeyframePlaceColorParamOffset`.
    pub keyframe_place_color_param_offset: u32,
    /// `PlaceColor`.
    pub place_color: Array<Color, 2>,
    /// `VertexInterpolateNum`.
    pub vertex_interpolate_num: u32,
    /// `BillboardStrip321b4`.
    pub billboard_strip_321b_4: u32,
    /// `BillboardStrip321b8`.
    pub billboard_strip_321b_8: u32,
    /// `BillboardStrip321bc`.
    pub billboard_strip_321bc: u32,
}

impl ParticleBillboardStrip {
    /// The struct's width.
    pub const WIDTH: usize = 0x1c0;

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
            "KeyframeAngleParamOffset",
            0x198,
            0,
            32,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "ShadeLightParamOffset",
            0x19c,
            0,
            32,
            Target::Record(Kind::ShadeLight),
        ),
        Ref::new(
            "KeyframePlaceColorParamOffset",
            0x1a4,
            0,
            32,
            Target::Keyframes(KeyKind::Color),
        ),
    ];
}

bit_word! {
    /// `EFL_PARTICLE_SIZE_BILLBOARD`'s word at 0x1ac: `AngleAddRandomReverse`, `PSizeBillboard071ac`, `PSizeBillboard081ad` and `PSizeBillboard161ae`.
    pub struct ParticleSizeBillboardWord1ac {
        /// `AngleAddRandomReverse`.
        angle_add_random_reverse: u8 = 1,
        /// `PSizeBillboard071ac`.
        p_size_billboard_071ac: u8 = 7,
        /// `PSizeBillboard081ad`.
        p_size_billboard_081ad: u8 = 8,
        /// `PSizeBillboard161ae`.
        p_size_billboard_161ae: u16 = 16,
    }
}

/// `EFL_PARTICLE_SIZE_BILLBOARD`, 0x1c0 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleSizeBillboard {
    /// `EFL_PARTICLE_PRIM_COMMON`, the struct this one extends.
    pub base: ParticlePrimCommon,
    /// `Angle`.
    pub angle: RangeF,
    /// `AngleAdd`.
    pub angle_add: RangeF,
    /// `Width`.
    pub width: RangeF,
    /// `WidthAdd`.
    pub width_add: RangeF,
    /// `Height`.
    pub height: RangeF,
    /// `HeightAdd`.
    pub height_add: RangeF,
    /// `PatCenterCoef`.
    pub pat_center_coef: Array<F32, 2>,
    /// `AngleAddCoef`.
    pub angle_add_coef: F32,
    /// `AngleAddRandomReverse`, `PSizeBillboard071ac`, `PSizeBillboard081ad` and `PSizeBillboard161ae`.
    pub word_1ac: ParticleSizeBillboardWord1ac,
    /// `ShadeLightParamOffset`.
    pub shade_light_param_offset: u32,
    /// `KeyframeAngleParamOffset`.
    pub keyframe_angle_param_offset: u32,
    /// `KeyframeWidthParamOffset`.
    pub keyframe_width_param_offset: u32,
    /// `KeyframeHeightParamOffset`.
    pub keyframe_height_param_offset: u32,
}

impl ParticleSizeBillboard {
    /// The struct's width.
    pub const WIDTH: usize = 0x1c0;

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
            "ShadeLightParamOffset",
            0x1b0,
            0,
            32,
            Target::Record(Kind::ShadeLight),
        ),
        Ref::new(
            "KeyframeAngleParamOffset",
            0x1b4,
            0,
            32,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeWidthParamOffset",
            0x1b8,
            0,
            32,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeHeightParamOffset",
            0x1bc,
            0,
            32,
            Target::Keyframes(KeyKind::F32),
        ),
    ];
}

/// `EFL_PARTICLE_MASS_BILLBOARD`, 0xe0 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleMassBillboard {
    /// `EFL_PARTICLE_PAT_COMMON`, the struct this one extends.
    pub base: ParticlePatCommon,
    /// `AnimPath`.
    pub anim_path: Path64,
    /// `BaseMapPath`.
    pub base_map_path: Path64,
}

impl ParticleMassBillboard {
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
    ];
}

bit_word! {
    /// `EFL_PARTICLE_NODE_BILLBOARD`'s word at 0x1e0: `NodeOptionFlag` and `NodeLoopNum`.
    pub struct ParticleNodeBillboardWord1e0 {
        /// `NodeOptionFlag`.
        node_option_flag: u16 = 16,
        /// `NodeLoopNum`.
        node_loop_num: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARTICLE_NODE_BILLBOARD`'s word at 0x1e8: `NodeInpType`, `NodeRangeType`, `PNodeBillboard081ea` and `PNodeBillboard081eb`.
    pub struct ParticleNodeBillboardWord1e8 {
        /// `NodeInpType`.
        node_inp_type: u8 = 8,
        /// `NodeRangeType`.
        node_range_type: u8 = 8,
        /// `PNodeBillboard081ea`.
        p_node_billboard_081ea: u8 = 8,
        /// `PNodeBillboard081eb`.
        p_node_billboard_081eb: u8 = 8,
    }
}

/// `EFL_PARTICLE_NODE_BILLBOARD`, 0x200 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleNodeBillboard {
    /// `EFL_PARTICLE_MASS_BILLBOARD`, the struct this one extends.
    pub base: ParticleMassBillboard,
    /// `Param`.
    pub param: Array<Array<F32, 16>, 4>,
    /// `NodeOptionFlag` and `NodeLoopNum`.
    pub word_1e0: ParticleNodeBillboardWord1e0,
    /// `NodeFrame`.
    pub node_frame: RangeU16,
    /// `NodeInpType`, `NodeRangeType`, `PNodeBillboard081ea` and `PNodeBillboard081eb`.
    pub word_1e8: ParticleNodeBillboardWord1e8,
    /// `PNodeBillboard321ec`.
    pub p_node_billboard_321ec: u32,
    /// `Angle`.
    pub angle: RangeF,
    /// `PNodeBillboard321f8`.
    pub p_node_billboard_321f_8: u32,
    /// `PNodeBillboard321fc`.
    pub p_node_billboard_321fc: u32,
}

impl ParticleNodeBillboard {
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
    ];
}

bit_word! {
    /// `EFL_PARTICLE_CUSTOM`'s word at 0x170: `CustomType`, `PCustom08161` and `PCustom16162`.
    pub struct ParticleCustomWord170 {
        /// `CustomType`.
        custom_type: u8 = 8,
        /// `PCustom08161`.
        p_custom_08161: u8 = 8,
        /// `PCustom16162`.
        p_custom_16162: u16 = 16,
    }
}

/// `EFL_PARTICLE_CUSTOM`, 0x200 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleCustom {
    /// `EFL_PARTICLE_PRIM_COMMON`, the struct this one extends.
    pub base: ParticlePrimCommon,
    /// `CustomType`, `PCustom08161` and `PCustom16162`.
    pub word_170: ParticleCustomWord170,
    /// `CustomFlag`.
    pub custom_flag: u32,
    /// `CustomCurve`.
    pub custom_curve: EaseCurve,
    /// `CustomParamS`.
    pub custom_param_s: Array<i32, 8>,
    /// `CustomParamF`.
    pub custom_param_f: Array<F32, 8>,
    /// `CustomRangeParamS`.
    pub custom_range_param_s: Array<Range, 4>,
    /// `CustomRangeParamF`.
    pub custom_range_param_f: Array<RangeF, 4>,
}

impl ParticleCustom {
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
    ];
}

/// `EFL_PARTICLE_POINT`, 0x50 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticlePoint {
    /// `EFL_PARTICLE_DRAW_COMMON`, the struct this one extends.
    pub base: ParticleDrawCommon,
}

impl ParticlePoint {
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
    ];
}

bit_word! {
    /// `EFL_PARTICLE_TRAIL`'s word at 0x170: `TrailMaxOfsNum`, `TrailDivideNum`, `TrailExtensionNum`, `TrailVtxEnableFlag`, `TrailVtxSizeStopFlag`, `TrailVtxLifeStopFlag`, `TrailFollowTailPosFlag` and `PTrail04173`.
    pub struct ParticleTrailWord170 {
        /// `TrailMaxOfsNum`.
        trail_max_ofs_num: u16 = 16,
        /// `TrailDivideNum`.
        trail_divide_num: u8 = 4,
        /// `TrailExtensionNum`.
        trail_extension_num: u8 = 4,
        /// `TrailVtxEnableFlag`.
        trail_vtx_enable_flag: u8 = 1,
        /// `TrailVtxSizeStopFlag`.
        trail_vtx_size_stop_flag: u8 = 1,
        /// `TrailVtxLifeStopFlag`.
        trail_vtx_life_stop_flag: u8 = 1,
        /// `TrailFollowTailPosFlag`.
        trail_follow_tail_pos_flag: u8 = 1,
        /// `PTrail04173`.
        p_trail_04173: u8 = 4,
    }
}

bit_word! {
    /// `EFL_PARTICLE_TRAIL`'s word at 0x174: `SamplingInterval` and `TexScrollParamOffset`.
    pub struct ParticleTrailWord174 {
        /// `SamplingInterval`.
        sampling_interval: u16 = 16,
        /// `TexScrollParamOffset`.
        tex_scroll_param_offset: u16 = 16,
    }
}

/// `EFL_PARTICLE_TRAIL`, 0x1b0 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleTrail {
    /// `EFL_PARTICLE_PRIM_COMMON`, the struct this one extends.
    pub base: ParticlePrimCommon,
    /// `TrailMaxOfsNum`, `TrailDivideNum`, `TrailExtensionNum`, `TrailVtxEnableFlag`, `TrailVtxSizeStopFlag`, `TrailVtxLifeStopFlag`, `TrailFollowTailPosFlag` and `PTrail04173`.
    pub word_170: ParticleTrailWord170,
    /// `SamplingInterval` and `TexScrollParamOffset`.
    pub word_174: ParticleTrailWord174,
    /// `PTrail32178`.
    pub p_trail_32178: u32,
    /// `PTrail3217c`.
    pub p_trail_3217c: u32,
    /// `PTrail32180`.
    pub p_trail_32180: u32,
    /// `TrailZigzagScale`.
    pub trail_zigzag_scale: F32,
    /// `PatRepeatCoef`.
    pub pat_repeat_coef: RangeF,
    /// `TrailSize`.
    pub trail_size: RangeF,
    /// `TrailVtxSizeAdd`.
    pub trail_vtx_size_add: RangeF,
    /// `TrailVtxSizeWaitFrame`.
    pub trail_vtx_size_wait_frame: RangeU16,
    /// `TrailVtxAppearFrame`.
    pub trail_vtx_appear_frame: RangeU16,
    /// `TrailVtxKeepFrame`.
    pub trail_vtx_keep_frame: RangeU16,
    /// `TrailVtxVanishFrame`.
    pub trail_vtx_vanish_frame: RangeU16,
}

impl ParticleTrail {
    /// The struct's width.
    pub const WIDTH: usize = 0x1b0;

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
            0x174,
            16,
            16,
            Target::Record(Kind::TexScroll),
        ),
    ];
}
