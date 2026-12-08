//! rEffectList's move records (`rEffectList.h`), each at its size in memory, by `MOVE_TYPE`:
//! `EFL_MOVE_COMMON` for `MOVE_TYPE_NONE` with an offset, and each struct extending the one
//! before it as its `base`.

use super::index::{KeyKind, Kind, Ref, Target};
use crate::core::model;
use crate::effect_buffer::{Path64, RangeF, RangeU16, bit_word};
use crate::tbl2::types::{Array, F32};
use binrw::binrw;

/// `MtEaseCurve`: an easing curve's two control values.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EaseCurve {
    /// `p1`.
    pub p1: F32,
    /// `p2`.
    pub p2: F32,
}

bit_word! {
    /// `EFL_MOVE_COMMON`'s word at 0x4: `ForceType`, `RotAxisType`, `RotOrder` and `CollParamOffset`.
    pub struct MoveCommonWord04 {
        /// `ForceType`.
        force_type: u8 = 8,
        /// `RotAxisType`.
        rot_axis_type: u8 = 4,
        /// `RotOrder`.
        rot_order: u8 = 4,
        /// `CollParamOffset`.
        coll_param_offset: u16 = 16,
    }
}

/// `EFL_MOVE_COMMON`, 0x10 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct MoveCommon {
    /// `MoveOptionFlag`.
    pub move_option_flag: u32,
    /// `ForceType`, `RotAxisType`, `RotOrder` and `CollParamOffset`.
    pub word_04: MoveCommonWord04,
    /// `ForceRate`.
    pub force_rate: RangeF,
}

impl MoveCommon {
    /// The struct's width.
    pub const WIDTH: usize = 0x10;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[Ref::new(
        "CollParamOffset",
        0x4,
        16,
        16,
        Target::Record(Kind::Coll),
    )];
}

bit_word! {
    /// `EFL_MOVE_BASE`'s word at 0x38: `KeyframeRotParamOffset` and `KeyframeSpeedParamOffset`.
    pub struct MoveBaseWord38 {
        /// `KeyframeRotParamOffset`.
        keyframe_rot_param_offset: u16 = 16,
        /// `KeyframeSpeedParamOffset`.
        keyframe_speed_param_offset: u16 = 16,
    }
}

bit_word! {
    /// `EFL_MOVE_BASE`'s word at 0x3c: `KeyframeFallSpeedParamOffset` and `MBase163e`.
    pub struct MoveBaseWord3c {
        /// `KeyframeFallSpeedParamOffset`.
        keyframe_fall_speed_param_offset: u16 = 16,
        /// `MBase163e`.
        m_base_163e: u16 = 16,
    }
}

/// `EFL_MOVE_BASE`, 0x40 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct MoveBase {
    /// `EFL_MOVE_COMMON`, the struct this one extends.
    pub base: MoveCommon,
    /// `Rot`.
    pub rot: Array<RangeF, 3>,
    /// `Speed`.
    pub speed: RangeF,
    /// `Gravity`.
    pub gravity: RangeF,
    /// `KeyframeRotParamOffset` and `KeyframeSpeedParamOffset`.
    pub word_38: MoveBaseWord38,
    /// `KeyframeFallSpeedParamOffset` and `MBase163e`.
    pub word_3c: MoveBaseWord3c,
}

impl MoveBase {
    /// The struct's width.
    pub const WIDTH: usize = 0x40;
}

/// `EFL_MOVE_ADD`, 0x50 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct MoveAdd {
    /// `EFL_MOVE_BASE`, the struct this one extends.
    pub base: MoveBase,
    /// `Acceleration`.
    pub acceleration: RangeF,
    /// `AlwaysCorrectReleaseFrame`.
    pub always_correct_release_frame: RangeU16,
    /// `MAdd324c`.
    pub m_add_324c: u32,
}

impl MoveAdd {
    /// The struct's width.
    pub const WIDTH: usize = 0x50;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[
        Ref::new("CollParamOffset", 0x4, 16, 16, Target::Record(Kind::Coll)),
        Ref::new(
            "KeyframeRotParamOffset",
            0x38,
            0,
            16,
            Target::Keyframes(KeyKind::MoveRot),
        ),
        Ref::new(
            "KeyframeSpeedParamOffset",
            0x38,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeFallSpeedParamOffset",
            0x3c,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
    ];
}

/// `EFL_MOVE_MUL`, 0x50 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct MoveMul {
    /// `EFL_MOVE_BASE`, the struct this one extends.
    pub base: MoveBase,
    /// `SpeedCoef`.
    pub speed_coef: RangeF,
    /// `AlwaysCorrectReleaseFrame`.
    pub always_correct_release_frame: RangeU16,
    /// `MMul324c`.
    pub m_mul_324c: u32,
}

impl MoveMul {
    /// The struct's width.
    pub const WIDTH: usize = 0x50;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[
        Ref::new("CollParamOffset", 0x4, 16, 16, Target::Record(Kind::Coll)),
        Ref::new(
            "KeyframeRotParamOffset",
            0x38,
            0,
            16,
            Target::Keyframes(KeyKind::MoveRot),
        ),
        Ref::new(
            "KeyframeSpeedParamOffset",
            0x38,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeFallSpeedParamOffset",
            0x3c,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
    ];
}

bit_word! {
    /// `EFL_MOVE_SPIN`'s word at 0xa4: `CircleRotAddRandomReverse`, `CircleRadiusAddRandomReverse`, `CircleAngleAddRandomReverse`, `ApplyGeneratorRotation`, `MSpin04a4`, `MSpin08a5`, `MSpin08a6` and `MSpin08a7`.
    pub struct MoveSpinWorda4 {
        /// `CircleRotAddRandomReverse`.
        circle_rot_add_random_reverse: u8 = 1,
        /// `CircleRadiusAddRandomReverse`.
        circle_radius_add_random_reverse: u8 = 1,
        /// `CircleAngleAddRandomReverse`.
        circle_angle_add_random_reverse: u8 = 1,
        /// `ApplyGeneratorRotation`.
        apply_generator_rotation: u8 = 1,
        /// `MSpin04a4`.
        m_spin_04a_4: u8 = 4,
        /// `MSpin08a5`.
        m_spin_08a_5: u8 = 8,
        /// `MSpin08a6`.
        m_spin_08a_6: u8 = 8,
        /// `MSpin08a7`.
        m_spin_08a_7: u8 = 8,
    }
}

/// `EFL_MOVE_SPIN`, 0xc0 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct MoveSpin {
    /// `EFL_MOVE_MUL`, the struct this one extends.
    pub base: MoveMul,
    /// `CircleRot`.
    pub circle_rot: Array<RangeF, 3>,
    /// `CircleRotAdd`.
    pub circle_rot_add: Array<RangeF, 3>,
    /// `CircleRotAddCoef`.
    pub circle_rot_add_coef: Array<F32, 4>,
    /// `CircleRadius`.
    pub circle_radius: RangeF,
    /// `CircleRadiusAdd`.
    pub circle_radius_add: RangeF,
    /// `CircleRadiusAddCoef`.
    pub circle_radius_add_coef: F32,
    /// `CircleRotAddRandomReverse`, `CircleRadiusAddRandomReverse`, `CircleAngleAddRandomReverse`, `ApplyGeneratorRotation`, `MSpin04a4`, `MSpin08a5`, `MSpin08a6` and `MSpin08a7`.
    pub word_a4: MoveSpinWorda4,
    /// `CircleAngle`.
    pub circle_angle: RangeF,
    /// `CircleAngleAdd`.
    pub circle_angle_add: RangeF,
    /// `CircleAngleAddCoef`.
    pub circle_angle_add_coef: F32,
    /// `MSpin32bc`.
    pub m_spin_32bc: u32,
}

impl MoveSpin {
    /// The struct's width.
    pub const WIDTH: usize = 0xc0;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[
        Ref::new("CollParamOffset", 0x4, 16, 16, Target::Record(Kind::Coll)),
        Ref::new(
            "KeyframeRotParamOffset",
            0x38,
            0,
            16,
            Target::Keyframes(KeyKind::MoveRot),
        ),
        Ref::new(
            "KeyframeSpeedParamOffset",
            0x38,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeFallSpeedParamOffset",
            0x3c,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
    ];
}

bit_word! {
    /// `EFL_MOVE_PATH_COMMON`'s word at 0x40: `ReleaseType`, `OptionFlag` and `KeyframeReleaseFrameParamOffset`.
    pub struct MovePathCommonWord40 {
        /// `ReleaseType`.
        release_type: u8 = 8,
        /// `OptionFlag`.
        option_flag: u8 = 8,
        /// `KeyframeReleaseFrameParamOffset`.
        keyframe_release_frame_param_offset: u16 = 16,
    }
}

/// `EFL_MOVE_PATH_COMMON`, 0x70 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct MovePathCommon {
    /// `EFL_MOVE_BASE`, the struct this one extends.
    pub base: MoveBase,
    /// `ReleaseType`, `OptionFlag` and `KeyframeReleaseFrameParamOffset`.
    pub word_40: MovePathCommonWord40,
    /// `ReleaseFrame`.
    pub release_frame: RangeU16,
    /// `Acceleration`.
    pub acceleration: RangeF,
    /// `Path3DScaleX`.
    pub path_3d_scale_x: RangeF,
    /// `Path3DScaleY`.
    pub path_3d_scale_y: RangeF,
    /// `Path3DScaleZ`.
    pub path_3d_scale_z: RangeF,
    /// `PathLengthScale`.
    pub path_length_scale: RangeF,
}

impl MovePathCommon {
    /// The struct's width.
    pub const WIDTH: usize = 0x70;
}

bit_word! {
    /// `EFL_MOVE_PATH_STRIP`'s word at 0x78: `PathStripType`, `PathStripFlag` and `PathStripPartsNo`.
    pub struct MovePathStripWord78 {
        /// `PathStripType`.
        path_strip_type: u8 = 8,
        /// `PathStripFlag`.
        path_strip_flag: u8 = 8,
        /// `PathStripPartsNo`.
        path_strip_parts_no: u16 = 16,
    }
}

/// `EFL_MOVE_PATH_STRIP`, 0xd0 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct MovePathStrip {
    /// `EFL_MOVE_PATH_COMMON`, the struct this one extends.
    pub base: MovePathCommon,
    /// `Distance`.
    pub distance: RangeF,
    /// `PathStripType`, `PathStripFlag` and `PathStripPartsNo`.
    pub word_78: MovePathStripWord78,
    /// `PathCurveDivideNum`.
    pub path_curve_divide_num: u32,
    /// `PathStripPath`.
    pub path_strip_path: Path64,
    /// `ReachCurve`.
    pub reach_curve: EaseCurve,
    /// `ReachFrame`.
    pub reach_frame: RangeU16,
    /// `MPathStrip32cc`.
    pub m_path_strip_32cc: u32,
}

impl MovePathStrip {
    /// The struct's width.
    pub const WIDTH: usize = 0xd0;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[
        Ref::new("CollParamOffset", 0x4, 16, 16, Target::Record(Kind::Coll)),
        Ref::new(
            "KeyframeRotParamOffset",
            0x38,
            0,
            16,
            Target::Keyframes(KeyKind::MoveRot),
        ),
        Ref::new(
            "KeyframeSpeedParamOffset",
            0x38,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeFallSpeedParamOffset",
            0x3c,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeReleaseFrameParamOffset",
            0x40,
            16,
            16,
            Target::Keyframes(KeyKind::U32),
        ),
    ];
}

bit_word! {
    /// `EFL_PARAM_CHAIN`'s word at 0x0: `OptionFlag` and `PreUpdateLoopNum`.
    pub struct ChainWord00 {
        /// `OptionFlag`.
        option_flag: u16 = 16,
        /// `PreUpdateLoopNum`.
        pre_update_loop_num: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARAM_CHAIN`'s word at 0x4: `RotAxisType`, `RotOrder`, `BlendRotAxisType`, `BlendRotOrder`, `HoldPosNum` and `ParamChain0807`.
    pub struct ChainWord04 {
        /// `RotAxisType`.
        rot_axis_type: u8 = 4,
        /// `RotOrder`.
        rot_order: u8 = 4,
        /// `BlendRotAxisType`.
        blend_rot_axis_type: u8 = 4,
        /// `BlendRotOrder`.
        blend_rot_order: u8 = 4,
        /// `HoldPosNum`.
        hold_pos_num: u8 = 8,
        /// `ParamChain0807`.
        param_chain_0807: u8 = 8,
    }
}

bit_word! {
    /// `EFL_PARAM_CHAIN`'s word at 0x84: `KeyframeLengthParamOffset` and `KeyframeBlendRateParamOffset`.
    pub struct ChainWord84 {
        /// `KeyframeLengthParamOffset`.
        keyframe_length_param_offset: u16 = 16,
        /// `KeyframeBlendRateParamOffset`.
        keyframe_blend_rate_param_offset: u16 = 16,
    }
}

/// `EFL_PARAM_CHAIN`, 0x90 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    /// `OptionFlag` and `PreUpdateLoopNum`.
    pub word_00: ChainWord00,
    /// `RotAxisType`, `RotOrder`, `BlendRotAxisType`, `BlendRotOrder`, `HoldPosNum` and `ParamChain0807`.
    pub word_04: ChainWord04,
    /// `Length`.
    pub length: RangeF,
    /// `LengthAdd`.
    pub length_add: RangeF,
    /// `BlendRate`.
    pub blend_rate: RangeF,
    /// `Acceleration`.
    pub acceleration: RangeF,
    /// `FrameInf`.
    pub frame_inf: RangeF,
    /// `VertexInf`.
    pub vertex_inf: RangeF,
    /// `Rot`.
    pub rot: Array<RangeF, 3>,
    /// `BlendRot`.
    pub blend_rot: Array<RangeF, 3>,
    /// `ForceRate`.
    pub force_rate: RangeF,
    /// `ForceVertexAttenuateRate`.
    pub force_vertex_attenuate_rate: RangeF,
    /// `StretchScale`.
    pub stretch_scale: F32,
    /// `ShrinkCoef`.
    pub shrink_coef: F32,
    /// `LengthAddCoef`.
    pub length_add_coef: F32,
    /// `KeyframeLengthParamOffset` and `KeyframeBlendRateParamOffset`.
    pub word_84: ChainWord84,
    /// `KeyframeRotParamOffset`.
    pub keyframe_rot_param_offset: u32,
    /// `KeyframeBlendRotParamOffset`.
    pub keyframe_blend_rot_param_offset: u32,
}

impl Chain {
    /// The struct's width.
    pub const WIDTH: usize = 0x90;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[
        Ref::new(
            "KeyframeLengthParamOffset",
            0x84,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        )
        .on_particle(),
        Ref::new(
            "KeyframeBlendRateParamOffset",
            0x84,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        )
        .on_particle(),
        Ref::new(
            "KeyframeRotParamOffset",
            0x88,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        )
        .on_particle(),
        Ref::new(
            "KeyframeBlendRotParamOffset",
            0x8c,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        )
        .on_particle(),
    ];
}

bit_word! {
    /// `EFL_MOVE_PATH_CHAIN`'s word at 0x78: `ChainPosNum`, `MPathChain0879`, `MPathChain087a` and `MPathChain087b`.
    pub struct MovePathChainWord78 {
        /// `ChainPosNum`.
        chain_pos_num: u8 = 8,
        /// `MPathChain0879`.
        m_path_chain_0879: u8 = 8,
        /// `MPathChain087a`.
        m_path_chain_087a: u8 = 8,
        /// `MPathChain087b`.
        m_path_chain_087b: u8 = 8,
    }
}

/// `EFL_MOVE_PATH_CHAIN`, 0x110 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct MovePathChain {
    /// `EFL_MOVE_PATH_COMMON`, the struct this one extends.
    pub base: MovePathCommon,
    /// `Distance`.
    pub distance: RangeF,
    /// `ChainPosNum`, `MPathChain0879`, `MPathChain087a` and `MPathChain087b`.
    pub word_78: MovePathChainWord78,
    /// `MPathChain327c`.
    pub m_path_chain_327c: u32,
    /// `ChainParam`.
    pub chain_param: Chain,
}

impl MovePathChain {
    /// The struct's width.
    pub const WIDTH: usize = 0x110;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[
        Ref::new("CollParamOffset", 0x4, 16, 16, Target::Record(Kind::Coll)),
        Ref::new(
            "KeyframeRotParamOffset",
            0x38,
            0,
            16,
            Target::Keyframes(KeyKind::MoveRot),
        ),
        Ref::new(
            "KeyframeSpeedParamOffset",
            0x38,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeFallSpeedParamOffset",
            0x3c,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeReleaseFrameParamOffset",
            0x40,
            16,
            16,
            Target::Keyframes(KeyKind::U32),
        ),
    ];
}

/// `EFL_MOVE_PATH_KEYFRAME`, 0x80 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct MovePathKeyframe {
    /// `EFL_MOVE_PATH_COMMON`, the struct this one extends.
    pub base: MovePathCommon,
    /// `KeyframeOfsParamOffset`.
    pub keyframe_ofs_param_offset: u32,
    /// `MPathKeyframe3274`.
    pub m_path_keyframe_3274: u32,
    /// `MPathKeyframe3278`.
    pub m_path_keyframe_3278: u32,
    /// `MPathKeyframe327c`.
    pub m_path_keyframe_327c: u32,
}

impl MovePathKeyframe {
    /// The struct's width.
    pub const WIDTH: usize = 0x80;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[
        Ref::new("CollParamOffset", 0x4, 16, 16, Target::Record(Kind::Coll)),
        Ref::new(
            "KeyframeRotParamOffset",
            0x38,
            0,
            16,
            Target::Keyframes(KeyKind::MoveRot),
        ),
        Ref::new(
            "KeyframeSpeedParamOffset",
            0x38,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeFallSpeedParamOffset",
            0x3c,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeReleaseFrameParamOffset",
            0x40,
            16,
            16,
            Target::Keyframes(KeyKind::U32),
        ),
        Ref::new(
            "KeyframeOfsParamOffset",
            0x70,
            0,
            32,
            Target::Keyframes(KeyKind::Vector3),
        ),
    ];
}

/// `EFL_MOVE_PATH_LINE`, 0x80 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct MovePathLine {
    /// `EFL_MOVE_PATH_COMMON`, the struct this one extends.
    pub base: MovePathCommon,
    /// `Distance`.
    pub distance: RangeF,
    /// `PathLength`.
    pub path_length: F32,
    /// `MPathLine327c`.
    pub m_path_line_327c: u32,
}

impl MovePathLine {
    /// The struct's width.
    pub const WIDTH: usize = 0x80;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[
        Ref::new("CollParamOffset", 0x4, 16, 16, Target::Record(Kind::Coll)),
        Ref::new(
            "KeyframeRotParamOffset",
            0x38,
            0,
            16,
            Target::Keyframes(KeyKind::MoveRot),
        ),
        Ref::new(
            "KeyframeSpeedParamOffset",
            0x38,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeFallSpeedParamOffset",
            0x3c,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeReleaseFrameParamOffset",
            0x40,
            16,
            16,
            Target::Keyframes(KeyKind::U32),
        ),
    ];
}
