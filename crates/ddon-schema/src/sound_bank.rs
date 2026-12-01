//! rSoundBank (`.sbkr`): a sound bank's programs, their elements (each a wave it plays) and its
//! buses, 7,175 loose files on the PC client.
//!
//! `rSoundBank::load` (its types in `rSoundBank.h`) reads, through an `MtDataReader`:
//!
//! 1. `Header`, 0x14 bytes: `mMagic` `SBKR`, `mVersion` (4 in the season 2 build, which
//!    refuses another), `mProgramNum`, `mElementNum`, `mBusNum`;
//! 2. `mProgramNum` `Program`s, each read whole: a word of bit fields, `mpElements` (the file
//!    holds its first element's index, which the load turns into a pointer) and a word of bit
//!    fields; on the PS4 the pointer is 8 bytes at 8 and the struct 0x18 bytes, on the PC 4
//!    bytes at 4 and 12 in all;
//! 3. `mElementNum` elements: the wave's path (`readString` into a 64-byte buffer, so at most
//!    63 bytes), then `Element` from `mDTIID` on, 0x50 bytes in both layouts (`sizeof(Element)
//!    - offsetof(Element, mDTIID)`: 0x58 - 8 on the PS4, 0x54 - 4 on the PC);
//! 4. `mBusNum` `Bus`es, 8 bytes each.
//!
//! An element's fields after `mDTIID` are all fixed-width and packed, so both layouts are the
//! same bytes; each field's member offset is its offset in `Element` on the PS4.
//!
//! The programs' element ranges are consecutive: a program's first element is where the one
//! before it ends. A document may leave `first_element` out for the writer to compute, and the
//! writer checks a given one; the ranges must fit in the element list.

use crate::Error;
use crate::Text;
use crate::core::{
    Bits, Computed, Ctx, FieldTable, Ps4Route, Ps4Zeros, Ranged, Rest, Word, bit_field, count,
    pack_bits, resource, write_ranged,
};
use binrw::binrw;
use serde::{Deserialize, Serialize};

/// `readString`'s buffer: a path and its terminator.
const PATH_BUFFER: usize = 64;

/// The refusal of a path `readString`'s buffer cannot hold.
pub const LONG_PATH: Error = Error::Invalid {
    what: "an element's path",
    why: "it is 64 bytes or more, past readString's buffer",
};

/// A bank file: `mMagic`, then the version that selects its layout.
#[resource(
    class = "rSoundBank",
    ext = "sbkr",
    magic = 0x524b_4253_u32,
    ps4 = Ps4Route::Direct,
    season2 = V4
)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FieldTable)]
#[field_table(record = "Header", magic = "mMagic", version = "mVersion")]
pub enum SoundBank {
    /// `Header::mVersion`, the version the season 2 build loads.
    #[brw(magic = 4u32)]
    V4(#[brw(args_raw = ctx)] Bank),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 4's header after `mVersion`, and its programs, elements and buses.
#[derive(FieldTable)]
#[field_table(record = "Header")]
#[binrw]
#[brw(little, import_raw(ctx: Ctx))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bank {
    #[field(name = "mProgramNum", member_offset = 8)]
    #[br(temp)]
    #[bw(try_calc = count(programs.len(), "mProgramNum"))]
    program_num: u32,
    #[field(name = "mElementNum", member_offset = 0xc)]
    #[br(temp)]
    #[bw(try_calc = count(elements.len(), "mElementNum"))]
    element_num: u32,
    #[field(name = "mBusNum", member_offset = 0x10)]
    #[br(temp)]
    #[bw(try_calc = count(buses.len(), "mBusNum"))]
    bus_num: u32,
    #[field(name = "mpProgramArray", kind = "Program[mProgramNum]", elements)]
    #[br(count = program_num, args { inner: ctx })]
    #[bw(write_with = write_ranged, args(ctx, elements.len()))]
    pub programs: Vec<Program>,
    #[field(name = "mpElementArray", kind = "Element[mElementNum]", elements)]
    #[br(count = element_num)]
    pub elements: Vec<Element>,
    #[field(name = "mpBusArray", kind = "Bus[mBusNum]", elements)]
    #[br(count = bus_num)]
    pub buses: Vec<Bus>,
}

/// `rSoundBank::Program`: two words of bit fields around `mpElements`, each padded to a
/// pointer's width.
#[derive(FieldTable)]
#[field_table(record = "Program")]
#[binrw]
#[brw(little, import_raw(ctx: Ctx))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Program {
    #[field(
        bits = "mProgramNumber:16, mMonophonic:1, mElementNum:10, mHistoricalRandom:1, mPadding:4",
        member_offset = 0
    )]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "mProgramNumber", value: (*program_number).into(), width: 16 },
        Bits { name: "mMonophonic", value: (*monophonic).into(), width: 1 },
        Bits { name: "mElementNum", value: (*element_num).into(), width: 10 },
        Bits { name: "mHistoricalRandom", value: (*historical_random).into(), width: 1 },
        Bits { name: "mPadding", value: (*padding).into(), width: 4 },
    ]))]
    first: u32,
    /// `mProgramNumber`, 16 bits.
    #[field(skip)]
    #[br(calc = bit_field(first, 0, 16))]
    #[bw(ignore)]
    pub program_number: u16,
    /// `mMonophonic`, 1 bit.
    #[field(skip)]
    #[br(calc = bit_field::<u8>(first, 16, 1) != 0)]
    #[bw(ignore)]
    pub monophonic: bool,
    /// `mElementNum`, 10 bits.
    #[field(skip)]
    #[br(calc = bit_field(first, 17, 10))]
    #[bw(ignore)]
    pub element_num: u16,
    /// `mHistoricalRandom`, 1 bit.
    #[field(skip)]
    #[br(calc = bit_field::<u8>(first, 27, 1) != 0)]
    #[bw(ignore)]
    pub historical_random: bool,
    /// `mPadding`, 4 bits.
    #[field(skip)]
    #[br(calc = bit_field(first, 28, 4))]
    #[bw(ignore)]
    pub padding: u8,
    #[field(name = "padding")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Ps4Zeros, ctx))]
    first_pad: Computed<Ps4Zeros<4>>,
    #[field(name = "mpElements", member_offset = 8)]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(first_element.unwrap_or_default(), ctx))]
    first: Computed<Word>,
    /// `mpElements` as the file holds it: the index of the program's first element, where the
    /// program before it ends. Left out, the writer computes it.
    #[field(skip)]
    #[br(calc = Some(first.value))]
    #[bw(ignore)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_element: Option<Word>,
    #[field(bits = "mRandomAmount:24, mOutputBus:8", member_offset = 0x10)]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "mRandomAmount", value: *random_amount, width: 24 },
        Bits { name: "mOutputBus", value: (*output_bus).into(), width: 8 },
    ]))]
    last: u32,
    /// `mRandomAmount`, 24 bits.
    #[field(skip)]
    #[br(calc = bit_field(last, 0, 24))]
    #[bw(ignore)]
    pub random_amount: u32,
    /// `mOutputBus`, 8 bits.
    #[field(skip)]
    #[br(calc = bit_field(last, 24, 8))]
    #[bw(ignore)]
    pub output_bus: u8,
    #[field(name = "padding")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Ps4Zeros, ctx))]
    last_pad: Computed<Ps4Zeros<4>>,
}

/// An element: its wave's path and `Element` from `mDTIID` on.
#[derive(FieldTable)]
#[field_table(record = "Element")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Element {
    /// The wave's path; empty for an element with no source.
    #[field(name = "path")]
    #[br(assert(path.as_bytes().len() < PATH_BUFFER, LONG_PATH))]
    #[bw(assert(path.as_bytes().len() < PATH_BUFFER, LONG_PATH))]
    pub path: Text,
    /// `mDTIID`: the source's class.
    #[field(name = "mDTIID", member_offset = 8)]
    pub dti_id: u32,
    #[field(name = "mOscillator", member_offset = 0xc)]
    pub oscillator: u8,
    #[field(name = "mAttribute", member_offset = 0xd)]
    pub attribute: u8,
    #[field(name = "mAttribute2", member_offset = 0xe)]
    pub attribute2: u8,
    #[field(name = "mAlternateGroup", member_offset = 0xf)]
    pub alternate_group: u8,
    #[field(name = "mRandomTrigger", member_offset = 0x10)]
    pub random_trigger: u8,
    #[field(name = "mLevel", member_offset = 0x11)]
    pub level: u8,
    #[field(name = "mRandomLevelLow", member_offset = 0x12)]
    pub random_level_low: u8,
    #[field(name = "mRandomLevelHigh", member_offset = 0x13)]
    pub random_level_high: u8,
    #[field(name = "mPan", member_offset = 0x14)]
    pub pan: i8,
    #[field(name = "mRandomPanLeft", member_offset = 0x15)]
    pub random_pan_left: i8,
    #[field(name = "mRandomPanRight", member_offset = 0x16)]
    pub random_pan_right: i8,
    #[field(name = "mLinkGroup", member_offset = 0x17)]
    pub link_group: u8,
    #[field(name = "mPitch", member_offset = 0x18)]
    pub pitch: i16,
    #[field(name = "mRandomPitchLow", member_offset = 0x1a)]
    pub random_pitch_low: i16,
    #[field(name = "mRandomPitchHigh", member_offset = 0x1c)]
    pub random_pitch_high: i16,
    #[field(name = "mDelayTime", member_offset = 0x1e)]
    pub delay_time: u16,
    #[field(name = "mVelocityLowRange", member_offset = 0x20)]
    pub velocity_low_range: u8,
    #[field(name = "mVelocityHighRange", member_offset = 0x21)]
    pub velocity_high_range: u8,
    #[field(name = "mVelocityLowLevel", member_offset = 0x22)]
    pub velocity_low_level: u8,
    #[field(name = "mVelocityHighLevel", member_offset = 0x23)]
    pub velocity_high_level: u8,
    /// An `MtEaseCurve`: `p1`, `p2`.
    #[field(name = "mVelocityCurve", kind = "MtEaseCurve", member_offset = 0x24)]
    #[serde(with = "crate::float::array")]
    pub velocity_curve: [f32; 2],
    #[field(name = "mAEGAttackTime", member_offset = 0x2c)]
    pub aeg_attack_time: u16,
    #[field(name = "mAEGDecayTime", member_offset = 0x2e)]
    pub aeg_decay_time: u16,
    #[field(name = "mAEGSustainRate", member_offset = 0x30)]
    pub aeg_sustain_rate: i16,
    #[field(name = "mAEGReleaseTime", member_offset = 0x32)]
    pub aeg_release_time: u16,
    #[field(name = "mPEGAttackTime", member_offset = 0x34)]
    pub peg_attack_time: u16,
    #[field(name = "mPEGDecayTime", member_offset = 0x36)]
    pub peg_decay_time: u16,
    #[field(name = "mPEGSustainRate", member_offset = 0x38)]
    pub peg_sustain_rate: i16,
    #[field(name = "mPEGReleaseTime", member_offset = 0x3a)]
    pub peg_release_time: u16,
    #[field(name = "mAEGSustainLevel", member_offset = 0x3c)]
    pub aeg_sustain_level: u8,
    #[field(name = "mAEGRateScaling", member_offset = 0x3d)]
    pub aeg_rate_scaling: i8,
    #[field(name = "mAEGRateVelocitySens", member_offset = 0x3e)]
    pub aeg_rate_velocity_sens: i8,
    #[field(name = "mPEGInitialLevel", member_offset = 0x3f)]
    pub peg_initial_level: i8,
    #[field(name = "mPEGAttackLevel", member_offset = 0x40)]
    pub peg_attack_level: i8,
    #[field(name = "mPEGSustainLevel", member_offset = 0x41)]
    pub peg_sustain_level: i8,
    #[field(name = "mPEGReleaseLevel", member_offset = 0x42)]
    pub peg_release_level: i8,
    #[field(name = "mPEGRateScaling", member_offset = 0x43)]
    pub peg_rate_scaling: i8,
    #[field(name = "mPEGRateVelocitySens", member_offset = 0x44)]
    pub peg_rate_velocity_sens: i8,
    #[field(name = "mPEGRange", member_offset = 0x45)]
    pub peg_range: i8,
    #[field(name = "mRandomValueLow", member_offset = 0x46)]
    pub random_value_low: u16,
    #[field(name = "mRandomValueHigh", member_offset = 0x48)]
    pub random_value_high: u16,
    #[field(name = "mFilterType", member_offset = 0x4a)]
    pub filter_type: u8,
    #[field(name = "mFilterQ", member_offset = 0x4b)]
    pub filter_q: u8,
    #[field(name = "mFilterGain", member_offset = 0x4c)]
    pub filter_gain: i16,
    #[field(name = "mFilterFreq", member_offset = 0x4e)]
    pub filter_freq: u16,
    #[field(name = "mRandomFilterFreqRange", member_offset = 0x50)]
    pub random_filter_freq_range: u16,
    #[field(name = "mFilterFreqVelocitySens", member_offset = 0x52)]
    pub filter_freq_velocity_sens: i8,
    #[field(name = "mOriginalKey", member_offset = 0x53)]
    pub original_key: u8,
    #[field(name = "mLowKey", member_offset = 0x54)]
    pub low_key: u8,
    #[field(name = "mHighKey", member_offset = 0x55)]
    pub high_key: u8,
    #[field(name = "mFlangingTime", member_offset = 0x56)]
    pub flanging_time: u16,
}

/// `rSoundBank::Bus`.
#[derive(FieldTable)]
#[field_table(record = "Bus")]
#[binrw]
#[brw(little)]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bus {
    #[field(name = "mLevel", member_offset = 0)]
    #[serde(with = "crate::float")]
    pub level: f32,
    #[field(name = "mBusNo", member_offset = 4)]
    pub bus_no: u8,
    #[field(name = "mPadding", member_offset = 5)]
    pub padding: u8,
    #[field(name = "mPitch", member_offset = 6)]
    pub pitch: i16,
}

impl Ranged for Program {
    const RECORD: &'static str = "program";
    const FIELD: &'static str = "mpElements";
    type First = Word;

    fn count(&self) -> u64 {
        self.element_num.into()
    }

    fn first(&self) -> Option<Word> {
        self.first_element
    }

    fn encode(start: u64, _: u64) -> Word {
        Word(start)
    }

    fn with_first(&self, first: Word) -> Self {
        Self {
            first_element: Some(first),
            ..*self
        }
    }
}
