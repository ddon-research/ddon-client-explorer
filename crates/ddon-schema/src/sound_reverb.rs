//! rSoundReverb (`.revr`): the reverbs a sound's request names by id, each an I3DL2 parameter
//! set with its output level.
//!
//! `rSoundReverb::load` (`rSoundReverb.cpp`) reads the whole file into one buffer: its `HEADER`
//! (`rSoundReverb.h`: the magic `REVR`, `Version` as one byte, `ArrayNum` and `OneSize` as
//! `u16`, twelve bytes with its padding), then `ArrayNum` records, each the reverb's id
//! (`u32`), its output level (`f32`) and an `sSound::ReverbParameter` (`sSound.h`), 64 bytes
//! together. It refuses another magic or version; `OneSize`, the bytes of one
//! `sSound::ReverbParameter`, it does not read.
//!
//! The writer computes the count from the reverbs it holds. No value is a pointer, so the PC
//! and PS4 layouts are the same bytes.

use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, Zeros, count, resource};
use crate::tbl2::types::F32;
use binrw::binrw;

/// `OneSize`: the bytes of one `sSound::ReverbParameter`.
const ONE_SIZE: u16 = 56;

/// A reverb file: the magic, then the version that selects its layout.
#[resource(
    class = "rSoundReverb",
    ext = "revr",
    magic = 0x5256_4552_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rSoundReverb")]
pub enum SoundReverb {
    /// `NativeFileVersion`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 1u8)]
    V1(Reverbs),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u8, bytes: Rest },
}

/// Version 1's members: the rest of the header, then the reverbs.
#[derive(FieldTable)]
#[field_table(record = "rSoundReverb")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reverbs {
    #[field(name = "padding")]
    #[br(temp)]
    #[bw(calc = Zeros)]
    version_pad: Zeros<1>,
    #[field(name = "ArrayNum")]
    #[br(temp)]
    #[bw(try_calc = count(reverbs.len(), "ArrayNum"))]
    array_num: u16,
    #[field(name = "OneSize")]
    #[br(temp, assert(one_size == ONE_SIZE, Error::Unexpected {
        what: "OneSize",
        at: 8,
        found: one_size.into(),
        expected: ONE_SIZE.into(),
    }))]
    #[bw(calc = ONE_SIZE)]
    one_size: u16,
    #[field(name = "padding")]
    #[br(temp)]
    #[bw(calc = Zeros)]
    header_pad: Zeros<2>,
    /// `mReverb`: the reverbs, in the file's order.
    #[field(
        name = "mReverb",
        kind = "cSoundReverbData[ArrayNum]",
        member_offset = 0x80,
        elements
    )]
    #[br(count = array_num)]
    pub reverbs: Vec<ReverbData>,
}

/// `rSoundReverb::cSoundReverbData` as a file holds it: the id and the output level, then the
/// members of `sSound::ReverbParameter` in its order.
#[derive(FieldTable)]
#[field_table(record = "rSoundReverb::cSoundReverbData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReverbData {
    #[field(name = "mId", member_offset = 0x8)]
    pub id: u32,
    /// `mOutputLevel`, in decibels.
    #[field(name = "mOutputLevel", member_offset = 0x44)]
    pub output_level: F32,
    #[field(name = "mReverbData.mRoom", member_offset = 0xc)]
    pub room: i32,
    #[field(name = "mReverbData.mRoomHF", member_offset = 0x10)]
    pub room_hf: i32,
    #[field(name = "mReverbData.mDecayTime", member_offset = 0x14)]
    pub decay_time: F32,
    #[field(name = "mReverbData.mDecayHFRatio", member_offset = 0x18)]
    pub decay_hf_ratio: F32,
    #[field(name = "mReverbData.mReflections", member_offset = 0x1c)]
    pub reflections: i32,
    #[field(name = "mReverbData.mReflectionsDelay", member_offset = 0x20)]
    pub reflections_delay: F32,
    #[field(name = "mReverbData.mReverb", member_offset = 0x24)]
    pub reverb: i32,
    #[field(name = "mReverbData.mReverbDelay", member_offset = 0x28)]
    pub reverb_delay: F32,
    #[field(name = "mReverbData.mDiffusion", member_offset = 0x2c)]
    pub diffusion: F32,
    #[field(name = "mReverbData.mDensity", member_offset = 0x30)]
    pub density: F32,
    #[field(name = "mReverbData.mHFReference", member_offset = 0x34)]
    pub hf_reference: F32,
    #[field(name = "mReverbData.mEarlyReflectionScaler", member_offset = 0x38)]
    pub early_reflection_scaler: F32,
    #[field(name = "mReverbData.mLFreference", member_offset = 0x3c)]
    pub lf_reference: F32,
    #[field(name = "mReverbData.mRoomLF", member_offset = 0x40)]
    pub room_lf: F32,
}
