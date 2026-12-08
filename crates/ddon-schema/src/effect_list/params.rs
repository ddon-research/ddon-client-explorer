//! rEffectList's parameter structs a particle names (`rEffectList.h`): its texture scroll,
//! pattern animation, shade light, lens flare elements and line parameters, each at its size in
//! memory. Their keyframe offsets count from the start of the particle that names them, as
//! `cParticleGenerator::initParticleTexScroll` and `initParticleLineFixOfs` read them.

use crate::core::model;
use crate::effect_buffer::{Color, Path64, RangeF, RangeU16, bit_word};
use crate::effect_list::index::{KeyKind, Ref, Target};
use crate::effect_list::moves::{Chain, EaseCurve};
use crate::tbl2::types::{Array, F32};
use binrw::binrw;

/// `EFL_PARAM_TEX_SCROLL_BASE`, 0x30 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct TexScrollBase {
    /// `TexScrollOffsetU`.
    pub tex_scroll_offset_u: RangeF,
    /// `TexScrollOffsetV`.
    pub tex_scroll_offset_v: RangeF,
    /// `TexScrollSpeedU`.
    pub tex_scroll_speed_u: RangeF,
    /// `TexScrollSpeedV`.
    pub tex_scroll_speed_v: RangeF,
    /// `TexScrollSpeedCoef`.
    pub tex_scroll_speed_coef: F32,
    /// `ParamTexScroll3224`.
    pub param_tex_scroll_3224: F32,
    /// `ParamTexScroll3228`.
    pub param_tex_scroll_3228: F32,
    /// `ParamTexScroll322c`.
    pub param_tex_scroll_322c: F32,
}

impl TexScrollBase {
    /// The struct's width.
    pub const WIDTH: usize = 0x30;
}

/// `EFL_PARAM_TEX_SCROLL`, 0x40 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct TexScroll {
    /// `EFL_PARAM_TEX_SCROLL_BASE`, the struct this one extends.
    pub base: TexScrollBase,
    /// `KeyframeTexScrollUParamOffset`.
    pub keyframe_tex_scroll_u_param_offset: u32,
    /// `KeyframeTexScrollVParamOffset`.
    pub keyframe_tex_scroll_v_param_offset: u32,
    /// `KeyframeTexScrollSpeedUParamFlag`.
    pub keyframe_tex_scroll_speed_u_param_flag: u32,
    /// `KeyframeTexScrollSpeedVParamFlag`.
    pub keyframe_tex_scroll_speed_v_param_flag: u32,
}

impl TexScroll {
    /// The struct's width.
    pub const WIDTH: usize = 0x40;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[
        Ref::new(
            "KeyframeTexScrollUParamOffset",
            0x30,
            0,
            32,
            Target::Keyframes(KeyKind::F32),
        )
        .on_particle(),
        Ref::new(
            "KeyframeTexScrollVParamOffset",
            0x34,
            0,
            32,
            Target::Keyframes(KeyKind::F32),
        )
        .on_particle(),
    ];
}

bit_word! {
    /// `EFL_PARAM_PAT_ANIM`'s word at 0x40: `AnimFlag`, `SeqNoMin` and `SeqNoRange`.
    pub struct PatAnimWord40 {
        /// `AnimFlag`.
        anim_flag: u16 = 16,
        /// `SeqNoMin`.
        seq_no_min: u8 = 8,
        /// `SeqNoRange`.
        seq_no_range: u8 = 8,
    }
}

bit_word! {
    /// `EFL_PARAM_PAT_ANIM`'s word at 0x44: `PatNoMin` and `PatNoRange`.
    pub struct PatAnimWord44 {
        /// `PatNoMin`.
        pat_no_min: u16 = 16,
        /// `PatNoRange`.
        pat_no_range: u16 = 16,
    }
}

/// `EFL_PARAM_PAT_ANIM`, 0x50 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct PatAnim {
    /// `AnimPath`.
    pub anim_path: Path64,
    /// `AnimFlag`, `SeqNoMin` and `SeqNoRange`.
    pub word_40: PatAnimWord40,
    /// `PatNoMin` and `PatNoRange`.
    pub word_44: PatAnimWord44,
    /// `PatSpeed`.
    pub pat_speed: F32,
    /// `PatNoMax`.
    pub pat_no_max: F32,
}

impl PatAnim {
    /// The struct's width.
    pub const WIDTH: usize = 0x50;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[];
}

bit_word! {
    /// `EFL_PARAM_SHADE_LIGHT`'s word at 0x1c: `KeyframeColorParamOffset` and `KeyframeRangeParamOffset`.
    pub struct ShadeLightWord1c {
        /// `KeyframeColorParamOffset`.
        keyframe_color_param_offset: u16 = 16,
        /// `KeyframeRangeParamOffset`.
        keyframe_range_param_offset: u16 = 16,
    }
}

/// `EFL_PARAM_SHADE_LIGHT`, 0x20 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ShadeLight {
    /// `Ofs`.
    pub ofs: Array<F32, 3>,
    /// `Color`.
    pub color: Color,
    /// `Range`.
    pub range: F32,
    /// `Attenuation`.
    pub attenuation: F32,
    /// `KeyframeOfsParamOffset`.
    pub keyframe_ofs_param_offset: u32,
    /// `KeyframeColorParamOffset` and `KeyframeRangeParamOffset`.
    pub word_1c: ShadeLightWord1c,
}

impl ShadeLight {
    /// The struct's width.
    pub const WIDTH: usize = 0x20;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[
        Ref::new(
            "KeyframeOfsParamOffset",
            0x18,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        )
        .on_particle(),
        Ref::new(
            "KeyframeColorParamOffset",
            0x1c,
            0,
            16,
            Target::Keyframes(KeyKind::Color),
        )
        .on_particle(),
        Ref::new(
            "KeyframeRangeParamOffset",
            0x1c,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        )
        .on_particle(),
    ];
}

bit_word! {
    /// `EFL_PARAM_LENS_FLARE`'s word at 0x0: `SeqNo`, `PatNo` and `AnimFlag`.
    pub struct LensFlareParamWord00 {
        /// `SeqNo`.
        seq_no: u8 = 8,
        /// `PatNo`.
        pat_no: u8 = 8,
        /// `AnimFlag`.
        anim_flag: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARAM_LENS_FLARE`'s word at 0x8: `PatCenterX` and `PatCenterY`.
    pub struct LensFlareParamWord08 {
        /// `PatCenterX`.
        pat_center_x: u16 = 16,
        /// `PatCenterY`.
        pat_center_y: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARAM_LENS_FLARE`'s word at 0xc: `OcclusionFactor`, `ParamLensFlare080d`, `ParamLensFlare080e` and `ParamLensFlare080f`.
    pub struct LensFlareParamWord0c {
        /// `OcclusionFactor`.
        occlusion_factor: u8 = 8,
        /// `ParamLensFlare080d`.
        param_lens_flare_080d: u8 = 8,
        /// `ParamLensFlare080e`.
        param_lens_flare_080e: u8 = 8,
        /// `ParamLensFlare080f`.
        param_lens_flare_080f: u8 = 8,
    }
}

/// `EFL_PARAM_LENS_FLARE`, 0x20 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct LensFlareParam {
    /// `SeqNo`, `PatNo` and `AnimFlag`.
    pub word_00: LensFlareParamWord00,
    /// `Color`.
    pub color: Color,
    /// `PatCenterX` and `PatCenterY`.
    pub word_08: LensFlareParamWord08,
    /// `OcclusionFactor`, `ParamLensFlare080d`, `ParamLensFlare080e` and `ParamLensFlare080f`.
    pub word_0c: LensFlareParamWord0c,
    /// `Scale`.
    pub scale: F32,
    /// `PlaceRate`.
    pub place_rate: F32,
    /// `Angle`.
    pub angle: F32,
    /// `AngleCoef`.
    pub angle_coef: F32,
}

impl LensFlareParam {
    /// The struct's width.
    pub const WIDTH: usize = 0x20;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[];
}

bit_word! {
    /// `EFL_PARAM_LINE_FIX`'s word at 0x60: `RotAxisType`, `RotOrder`, `DirAxisType`, `ParamLineFix0461` and `ParamLineFix1662`.
    pub struct LineFixWord60 {
        /// `RotAxisType`.
        rot_axis_type: u8 = 4,
        /// `RotOrder`.
        rot_order: u8 = 4,
        /// `DirAxisType`.
        dir_axis_type: u8 = 4,
        /// `ParamLineFix0461`.
        param_line_fix_0461: u8 = 4,
        /// `ParamLineFix1662`.
        param_line_fix_1662: u16 = 16,
    }
}

/// `EFL_PARAM_LINE_FIX`, 0x70 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct LineFix {
    /// `ModelScale`.
    pub model_scale: Array<RangeF, 3>,
    /// `ModelScaleAdd`.
    pub model_scale_add: Array<RangeF, 3>,
    /// `Rot`.
    pub rot: Array<RangeF, 3>,
    /// `RotAdd`.
    pub rot_add: Array<RangeF, 3>,
    /// `RotAxisType`, `RotOrder`, `DirAxisType`, `ParamLineFix0461` and `ParamLineFix1662`.
    pub word_60: LineFixWord60,
    /// `RotAddCoef`.
    pub rot_add_coef: F32,
    /// `KeyframeModelScaleParamOffset`.
    pub keyframe_model_scale_param_offset: u32,
    /// `KeyframeRotParamOffset`.
    pub keyframe_rot_param_offset: u32,
}

impl LineFix {
    /// The struct's width.
    pub const WIDTH: usize = 0x70;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[
        Ref::new(
            "KeyframeModelScaleParamOffset",
            0x68,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        )
        .on_particle(),
        Ref::new(
            "KeyframeRotParamOffset",
            0x6c,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        )
        .on_particle(),
    ];
}

/// `EFL_PARAM_LINE_FIX_END`, 0x10 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct LineFixEnd {
    /// `ReleaseDist`.
    pub release_dist: RangeF,
    /// `ParamLineFixEnd3208`.
    pub param_line_fix_end_3208: u32,
    /// `ParamLineFixEnd320c`.
    pub param_line_fix_end_320c: u32,
}

impl LineFixEnd {
    /// The struct's width.
    pub const WIDTH: usize = 0x10;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[];
}

bit_word! {
    /// `EFL_PARAM_LINE_LENGTH`'s word at 0x30: `RotAxisType`, `RotOrder`, `DirAxisType`, `ParamLineFix0431` and `KeyframeLengthParamOffset`.
    pub struct LineLengthWord30 {
        /// `RotAxisType`.
        rot_axis_type: u8 = 4,
        /// `RotOrder`.
        rot_order: u8 = 4,
        /// `DirAxisType`.
        dir_axis_type: u8 = 4,
        /// `ParamLineFix0431`.
        param_line_fix_0431: u8 = 4,
        /// `KeyframeLengthParamOffset`.
        keyframe_length_param_offset: u16 = 16,
    }
}

/// `EFL_PARAM_LINE_LENGTH`, 0x50 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct LineLength {
    /// `Rot`.
    pub rot: Array<RangeF, 3>,
    /// `RotAdd`.
    pub rot_add: Array<RangeF, 3>,
    /// `RotAxisType`, `RotOrder`, `DirAxisType`, `ParamLineFix0431` and `KeyframeLengthParamOffset`.
    pub word_30: LineLengthWord30,
    /// `RotAddCoef`.
    pub rot_add_coef: F32,
    /// `Length`.
    pub length: RangeF,
    /// `LengthAdd`.
    pub length_add: RangeF,
    /// `LengthAddCoef`.
    pub length_add_coef: F32,
    /// `KeyframeRotParamOffset`.
    pub keyframe_rot_param_offset: u32,
}

impl LineLength {
    /// The struct's width.
    pub const WIDTH: usize = 0x50;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[
        Ref::new(
            "KeyframeLengthParamOffset",
            0x30,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        )
        .on_particle(),
        Ref::new(
            "KeyframeRotParamOffset",
            0x4c,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        )
        .on_particle(),
    ];
}

bit_word! {
    /// `EFL_PARAM_LINE_ZIGZAG`'s word at 0x78: `CurveOptionFlag` and `ParamLineZigzag167a`.
    pub struct LineZigzagWord78 {
        /// `CurveOptionFlag`.
        curve_option_flag: u16 = 16,
        /// `ParamLineZigzag167a`.
        param_line_zigzag_167a: u16 = 16,
    }
}

/// `EFL_PARAM_LINE_ZIGZAG`, 0xb0 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct LineZigzag {
    /// `EFL_PARAM_LINE_LENGTH`, the struct this one extends.
    pub base: LineLength,
    /// `VertexAmplitudeX`.
    pub vertex_amplitude_x: RangeF,
    /// `VertexAmplitudeY`.
    pub vertex_amplitude_y: RangeF,
    /// `VertexAmplitudeZ`.
    pub vertex_amplitude_z: RangeF,
    /// `VertexUpdateFrame`.
    pub vertex_update_frame: RangeU16,
    /// `KeyframeModelScaleParamOffset`.
    pub keyframe_model_scale_param_offset: u32,
    /// `VertexAmpCurve`.
    pub vertex_amp_curve: EaseCurve,
    /// `CurveOptionFlag` and `ParamLineZigzag167a`.
    pub word_78: LineZigzagWord78,
    /// `ParamLineZigzag327c`.
    pub param_line_zigzag_327c: u32,
    /// `ModelScale`.
    pub model_scale: Array<RangeF, 3>,
    /// `ModelScaleAdd`.
    pub model_scale_add: Array<RangeF, 3>,
}

impl LineZigzag {
    /// The struct's width.
    pub const WIDTH: usize = 0xb0;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[
        Ref::new(
            "KeyframeLengthParamOffset",
            0x30,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        )
        .on_particle(),
        Ref::new(
            "KeyframeRotParamOffset",
            0x4c,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        )
        .on_particle(),
        Ref::new(
            "KeyframeModelScaleParamOffset",
            0x6c,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        )
        .on_particle(),
    ];
}

bit_word! {
    /// `EFL_PARAM_CLOTH_STRAIGHT`'s word at 0x1c: `SubRangeDivideNum` and `ParamClothStraight161e`.
    pub struct ClothStraightWord1c {
        /// `SubRangeDivideNum`.
        sub_range_divide_num: u16 = 16,
        /// `ParamClothStraight161e`.
        param_cloth_straight_161e: u16 = 16,
    }
}

/// `EFL_PARAM_CLOTH_STRAIGHT`, 0x20 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ClothStraight {
    /// `SubRange`.
    pub sub_range: Array<RangeF, 3>,
    /// `SubRangeType`.
    pub sub_range_type: u32,
    /// `SubRangeDivideNum` and `ParamClothStraight161e`.
    pub word_1c: ClothStraightWord1c,
}

impl ClothStraight {
    /// The struct's width.
    pub const WIDTH: usize = 0x20;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[];
}

bit_word! {
    /// `EFL_PARAM_CLOTH_CURVE`'s word at 0x50: `RotAxisType`, `RotOrder`, `DirAxisType`, `CurveType` and `CurveOptionFlag`.
    pub struct ClothCurveWord50 {
        /// `RotAxisType`.
        rot_axis_type: u8 = 4,
        /// `RotOrder`.
        rot_order: u8 = 4,
        /// `DirAxisType`.
        dir_axis_type: u8 = 4,
        /// `CurveType`.
        curve_type: u8 = 4,
        /// `CurveOptionFlag`.
        curve_option_flag: u16 = 16,
    }
}

/// `EFL_PARAM_CLOTH_CURVE`, 0x70 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ClothCurve {
    /// `EFL_PARAM_CLOTH_STRAIGHT`, the struct this one extends.
    pub base: ClothStraight,
    /// `Rot`.
    pub rot: Array<RangeF, 3>,
    /// `RotAdd`.
    pub rot_add: Array<RangeF, 3>,
    /// `RotAxisType`, `RotOrder`, `DirAxisType`, `CurveType` and `CurveOptionFlag`.
    pub word_50: ClothCurveWord50,
    /// `KeyframeRotParamOffset`.
    pub keyframe_rot_param_offset: u32,
    /// `CurveCoef`.
    pub curve_coef: RangeF,
    /// `VertexAmpCurve`.
    pub vertex_amp_curve: EaseCurve,
    /// `RotAddCoef`.
    pub rot_add_coef: F32,
    /// `ParamLineFix326c`.
    pub param_line_fix_326c: u32,
}

impl ClothCurve {
    /// The struct's width.
    pub const WIDTH: usize = 0x70;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[Ref::new(
        "KeyframeRotParamOffset",
        0x54,
        0,
        32,
        Target::Keyframes(KeyKind::Vector3),
    )
    .on_particle()];
}

/// `EFL_PARAM_CLOTH_ZIGZAG`, 0xc0 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ClothZigzag {
    /// `EFL_PARAM_CLOTH_CURVE`, the struct this one extends.
    pub base: ClothCurve,
    /// `VertexAmplitudeX`.
    pub vertex_amplitude_x: RangeF,
    /// `VertexAmplitudeY`.
    pub vertex_amplitude_y: RangeF,
    /// `VertexAmplitudeZ`.
    pub vertex_amplitude_z: RangeF,
    /// `VertexUpdateFrame`.
    pub vertex_update_frame: RangeU16,
    /// `KeyframeModelScaleParamOffset`.
    pub keyframe_model_scale_param_offset: u32,
    /// `ModelScale`.
    pub model_scale: Array<RangeF, 3>,
    /// `ModelScaleAdd`.
    pub model_scale_add: Array<RangeF, 3>,
}

impl ClothZigzag {
    /// The struct's width.
    pub const WIDTH: usize = 0xc0;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[
        Ref::new(
            "KeyframeRotParamOffset",
            0x54,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        )
        .on_particle(),
        Ref::new(
            "KeyframeModelScaleParamOffset",
            0x8c,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        )
        .on_particle(),
    ];
}

bit_word! {
    /// `EFL_PARAM_CLOTH_CHAIN`'s word at 0xbc: `SubRangeDivideNum`, `ClothOptionFlag` and `ParamClothChain08bf`.
    pub struct ClothChainWordbc {
        /// `SubRangeDivideNum`.
        sub_range_divide_num: u16 = 16,
        /// `ClothOptionFlag`.
        cloth_option_flag: u8 = 8,
        /// `ParamClothChain08bf`.
        param_cloth_chain_08bf: u8 = 8,
    }
}

/// `EFL_PARAM_CLOTH_CHAIN`, 0xc0 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ClothChain {
    /// `EFL_PARAM_CHAIN`, the struct this one extends.
    pub base: Chain,
    /// `ConstOffFrame`.
    pub const_off_frame: RangeU16,
    /// `DistConvFrame`.
    pub dist_conv_frame: RangeU16,
    /// `DistExpansion`.
    pub dist_expansion: RangeF,
    /// `SubRange`.
    pub sub_range: Array<RangeF, 3>,
    /// `SubRangeType`.
    pub sub_range_type: u32,
    /// `SubRangeDivideNum`, `ClothOptionFlag` and `ParamClothChain08bf`.
    pub word_bc: ClothChainWordbc,
}

impl ClothChain {
    /// The struct's width.
    pub const WIDTH: usize = 0xc0;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = Chain::REFS;
}
