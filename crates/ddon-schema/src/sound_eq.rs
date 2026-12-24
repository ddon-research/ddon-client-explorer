//! rSoundEQ (`.equr`): the equalizers a sound's request names by id, each a four-band
//! parameter set with its category.
//!
//! `rSoundEQ::load` (`rSoundEQ.cpp`) reads the whole file into one buffer: its `HEADER`
//! (`rSoundEQ.h`: the magic `EQUR`, `Version` as one byte, `ArrayNum` and `OneSize` as `u16`,
//! twelve bytes with its padding), then `ArrayNum` records, each the equalizer's id and its
//! category (`u32` each) and an `sSound::EQParameter` (`sSound.h`), 68 bytes together. It
//! refuses another magic or version; `OneSize`, the bytes of one `sSound::EQParameter`, it does
//! not read.
//!
//! The writer computes the count from the equalizers it holds. No value is a pointer, so the
//! PC and PS4 layouts are the same bytes.

use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, Zeros, count, resource};
use crate::tbl2::types::F32;
use binrw::binrw;

/// `OneSize`: the bytes of one `sSound::EQParameter`.
const ONE_SIZE: u16 = 60;

/// An equalizer file: the magic, then the version that selects its layout.
#[resource(
    class = "rSoundEQ",
    ext = "equr",
    magic = 0x5255_5145_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rSoundEQ")]
pub enum SoundEq {
    /// `NativeFileVersion`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 1u8)]
    V1(Equalizers),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u8, bytes: Rest },
}

/// Version 1's members: the rest of the header, then the equalizers.
#[derive(FieldTable)]
#[field_table(record = "rSoundEQ")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Equalizers {
    #[field(name = "padding")]
    #[br(temp)]
    #[bw(calc = Zeros)]
    version_pad: Zeros<1>,
    #[field(name = "ArrayNum")]
    #[br(temp)]
    #[bw(try_calc = count(equalizers.len(), "ArrayNum"))]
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
    /// `mSoundEQ`: the equalizers, in the file's order.
    #[field(
        name = "mSoundEQ",
        kind = "cEQData[ArrayNum]",
        member_offset = 0x80,
        elements
    )]
    #[br(count = array_num)]
    pub equalizers: Vec<EqData>,
}

/// `rSoundEQ::cEQData` as a file holds it: the id and the category, then the members of
/// `sSound::EQParameter` in its order.
#[derive(FieldTable)]
#[field_table(record = "rSoundEQ::cEQData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EqData {
    #[field(name = "mId", member_offset = 0x8)]
    pub id: u32,
    #[field(name = "mCategory", member_offset = 0xc)]
    pub category: u32,
    #[field(name = "mEQData.mEnable", member_offset = 0x10)]
    pub enable: u32,
    #[field(name = "mEQData.mLowType", member_offset = 0x14)]
    pub low_type: u32,
    #[field(name = "mEQData.mHighType", member_offset = 0x18)]
    pub high_type: u32,
    #[field(name = "mEQData.mLowFreq", member_offset = 0x1c)]
    pub low_freq: F32,
    #[field(name = "mEQData.mLowGain", member_offset = 0x20)]
    pub low_gain: F32,
    #[field(name = "mEQData.mLowQ", member_offset = 0x24)]
    pub low_q: F32,
    #[field(name = "mEQData.mMidLowFreq", member_offset = 0x28)]
    pub mid_low_freq: F32,
    #[field(name = "mEQData.mMidLowGain", member_offset = 0x2c)]
    pub mid_low_gain: F32,
    #[field(name = "mEQData.mMidLowQ", member_offset = 0x30)]
    pub mid_low_q: F32,
    #[field(name = "mEQData.mMidHighFreq", member_offset = 0x34)]
    pub mid_high_freq: F32,
    #[field(name = "mEQData.mMidHighGain", member_offset = 0x38)]
    pub mid_high_gain: F32,
    #[field(name = "mEQData.mMidHighQ", member_offset = 0x3c)]
    pub mid_high_q: F32,
    #[field(name = "mEQData.mHighFreq", member_offset = 0x40)]
    pub high_freq: F32,
    #[field(name = "mEQData.mHighGain", member_offset = 0x44)]
    pub high_gain: F32,
    #[field(name = "mEQData.mHighQ", member_offset = 0x48)]
    pub high_q: F32,
}
