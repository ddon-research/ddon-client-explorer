//! rEffectList's life records (`rEffectList.h`), each at its size in memory, by `LIFE_TYPE`.

use super::index::{KeyKind, Ref, Target};
use crate::core::model;
use crate::effect_buffer::{RangeU16, SimpleCurve, bit_word};
use binrw::binrw;

bit_word! {
    /// `EFL_LIFE_FRAME`'s word at 0xc: `KeepHoldFlag`, `KeyframeKeepFrameParamOffset` and `KeepHoldFrame`.
    pub struct LifeFrameWord0c {
        /// `KeepHoldFlag`.
        keep_hold_flag: u8 = 1,
        /// `KeyframeKeepFrameParamOffset`.
        keyframe_keep_frame_param_offset: u16 = 15,
        /// `KeepHoldFrame`.
        keep_hold_frame: u16 = 16,
    }
}

/// `EFL_LIFE_FRAME`, 0x10 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct LifeFrame {
    /// `AppearFrame`.
    pub appear_frame: RangeU16,
    /// `KeepFrame`.
    pub keep_frame: RangeU16,
    /// `VanishFrame`.
    pub vanish_frame: RangeU16,
    /// `KeepHoldFlag`, `KeyframeKeepFrameParamOffset` and `KeepHoldFrame`.
    pub word_0c: LifeFrameWord0c,
}

impl LifeFrame {
    /// The struct's width.
    pub const WIDTH: usize = 0x10;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[Ref::new(
        "KeyframeKeepFrameParamOffset",
        0xc,
        1,
        15,
        Target::Keyframes(KeyKind::U32),
    )];
}

/// `EFL_LIFE_KEYFRAME`, 0x10 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct LifeKeyframe {
    /// `VanishFrame`.
    pub vanish_frame: RangeU16,
    /// `KeyframeLifeRateParamOffset`.
    pub keyframe_life_rate_param_offset: u32,
    /// `LKeyframe3208`.
    pub l_keyframe_3208: u32,
    /// `LKeyframe320c`.
    pub l_keyframe_320c: u32,
}

impl LifeKeyframe {
    /// The struct's width.
    pub const WIDTH: usize = 0x10;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[Ref::new(
        "KeyframeLifeRateParamOffset",
        0x4,
        0,
        32,
        Target::Keyframes(KeyKind::F32),
    )];
}

/// `EFL_LIFE_HIDEFRAME`, 0x20 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct LifeHideframe {
    /// `EFL_LIFE_FRAME`, the struct this one extends.
    pub base: LifeFrame,
    /// `HideFrame`.
    pub hide_frame: RangeU16,
    /// `LHideFrame3214`.
    pub l_hide_frame_3214: u32,
    /// `LHideFrame3218`.
    pub l_hide_frame_3218: u32,
    /// `LHideFrame321c`.
    pub l_hide_frame_321c: u32,
}

impl LifeHideframe {
    /// The struct's width.
    pub const WIDTH: usize = 0x20;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[Ref::new(
        "KeyframeKeepFrameParamOffset",
        0xc,
        1,
        15,
        Target::Keyframes(KeyKind::U32),
    )];
}

/// `EFL_LIFE_CURVEFRAME`, 0x30 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct LifeCurveframe {
    /// `LifeRateCurve`.
    pub life_rate_curve: SimpleCurve,
    /// `LifeRateFrame`.
    pub life_rate_frame: RangeU16,
    /// `VanishFrame`.
    pub vanish_frame: RangeU16,
    /// `LCurveFrame3228`.
    pub l_curve_frame_3228: u32,
    /// `LCurveFrame322c`.
    pub l_curve_frame_322c: u32,
}

impl LifeCurveframe {
    /// The struct's width.
    pub const WIDTH: usize = 0x30;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[];
}
