//! rSoundSubMixer (`.smxr`): one state of the sound mix: whether it is active, its priority,
//! its equalizer and reverb presets, and the faders that set a send's volume, equalizer and
//! effect over a transition, a sustain and a release time.
//!
//! `rSoundSubMixer::load` (`rSoundSubMixer.cpp`) reads, through an `MtDataReader`:
//! `rSoundSubMixer::NATIVE_FILE_HEADER` (the magic `SMXR` and the version, `u32` each; the
//! version must be `NativeFileVersion` 1), `mActive` (one byte), `mPriority` (`s8`), the
//! padding to a multiple of four, `mEQPreset` (nine `s32`s) and `mReverbPreset` (four) copied
//! whole, then a `u32` count of `rSoundSubMixer::Fader`s, each its fader id (`u8`), send id
//! (`s16`), volume (`f32`), equalizer and effect numbers (`s8` each), `mAbs` (one byte), the
//! padding to a multiple of four, its transition time (`u16`), curve (`s16`), sustain time
//! (`u16`) and release time (`u16`), and the padding to a multiple of four.
//! `rSoundSubMixer::save` writes the same values in the same order with the same padding.
//!
//! The writer computes the fader count from the faders it holds. No value is a pointer, so
//! the PC and PS4 layouts are the same bytes.

use crate::core::model;
use crate::core::{Align, FieldTable, Ps4Route, Rest, resource};
use crate::tbl2::types::{Array, F32, List};
use binrw::binrw;

/// A sub-mixer file: the magic, then the version that selects its layout.
#[resource(
    class = "rSoundSubMixer",
    ext = "smxr",
    magic = 0x5258_4d53_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rSoundSubMixer", magic = "Magic", version = "Version")]
pub enum SoundSubMixer {
    /// `NativeFileVersion`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 1u32)]
    V1(SubMixer),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 1's members, in the load's order.
#[derive(FieldTable)]
#[field_table(record = "rSoundSubMixer")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct SubMixer {
    /// `mActive`: the byte as the file holds it.
    #[field(name = "mActive", kind = "bool", member_offset = 0xe4)]
    pub active: u8,
    #[field(name = "mPriority", member_offset = 0xe5)]
    pub priority: i8,
    #[field(skip)]
    #[br(temp)]
    #[bw(calc = Align)]
    presets_align: Align<4>,
    #[field(name = "mEQPreset", kind = "s32[9]", member_offset = 0xb0)]
    pub eq_preset: Array<i32, 9>,
    #[field(name = "mReverbPreset", kind = "s32[4]", member_offset = 0xd4)]
    pub reverb_preset: Array<i32, 4>,
    #[field(name = "mFaders", member_offset = 0x70, elements)]
    pub faders: List<Fader>,
}

/// `rSoundSubMixer::Fader`: what one fader sets a send to, and over which times.
#[derive(FieldTable)]
#[field_table(record = "rSoundSubMixer::Fader")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Fader {
    #[field(name = "mFaderID", member_offset = 0x16)]
    pub fader_id: u8,
    #[field(name = "mSendID", member_offset = 0xc)]
    pub send_id: i16,
    #[field(name = "mVol", member_offset = 0x8)]
    pub vol: F32,
    #[field(name = "mEqNo", member_offset = 0x17)]
    pub eq_no: i8,
    #[field(name = "mEffectNo", member_offset = 0x18)]
    pub effect_no: i8,
    /// `mAbs`: the byte as the file holds it.
    #[field(name = "mAbs", kind = "bool", member_offset = 0x19)]
    pub abs: u8,
    #[field(skip)]
    #[br(temp)]
    #[bw(calc = Align)]
    times_align: Align<4>,
    #[field(name = "mTransitionTime", member_offset = 0xe)]
    pub transition_time: u16,
    #[field(name = "mCurve", member_offset = 0x10)]
    pub curve: i16,
    #[field(name = "mSustainTime", member_offset = 0x12)]
    pub sustain_time: u16,
    #[field(name = "mReleaseTime", member_offset = 0x14)]
    pub release_time: u16,
    #[field(skip)]
    #[br(temp)]
    #[bw(calc = Align)]
    end_align: Align<4>,
}
