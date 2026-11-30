//! rSoundBank (`.sbkr`): a sound bank's programs, their elements (each a wave it plays) and its
//! buses, 7,175 loose files on the PC client.
//!
//! `rSoundBank::load` (`recompilation/src/XFramework/rSoundBank.cpp:39`, its types in
//! `rSoundBank.h` from DWARF) reads, through an `MtDataReader`:
//!
//! 1. `Header`, 0x14 bytes: `mMagic` `SBKR`, `mVersion` (the load refuses another than the
//!    class's, 4), `mProgramNum`, `mElementNum`,
//!    `mBusNum`;
//! 2. `mProgramNum` `Program`s, each read whole: a word of bit fields, `mpElements` (the file
//!    holds its first element's index, which the load turns into a pointer) and a word of bit
//!    fields; on the PS4 the pointer is 8 bytes at 8 and the struct 0x18 bytes, on the PC 4
//!    bytes at 4 and 12 in all (`pc32/sound_bank.rs`, every PC file);
//! 3. `mElementNum` elements: the wave's path (`readString` into a 64-byte buffer, so at most
//!    63 bytes), then `Element` from `mDTIID` on, 0x50 bytes in both layouts (`sizeof(Element)
//!    - offsetof(Element, mDTIID)`: 0x58 - 8 on the PS4, 0x54 - 4 on the PC);
//! 4. `mBusNum` `Bus`es, 8 bytes each.
//!
//! An element's 0x4c bytes after `mDTIID` are read by DWARF's members ([`ELEMENT_FIELDS`],
//! [`Record`]): all fixed-width and packed, so both layouts are the same bytes.

use crate::core::{Ctx, FieldTable, Parsed, Ps4Route, Resource};
use crate::record::{Member, Record};
use crate::stream::{Reader, Writer, u32_bit_field};
use crate::{Error, FieldRow, Layout, Text, expect};
use serde::{Deserialize, Serialize};

/// `Header::mMagic`, `SBKR`.
pub const MAGIC: u32 = 0x524b_4253;
/// The version the load takes.
pub const VERSION: u32 = 4;
/// `readString`'s buffer: a path and its terminator.
const PATH_BUFFER: usize = 64;
/// `Element` from `mOscillator` on, after `mDTIID`.
pub const ELEMENT_PARAMS: usize = 0x4c;

/// A bank.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SoundBank {
    pub programs: Vec<Program>,
    pub elements: Vec<Element>,
    pub buses: Vec<Bus>,
}

/// `rSoundBank::Program`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Program {
    /// `mProgramNumber`, 16 bits.
    pub program_number: u16,
    /// `mMonophonic`, 1 bit.
    pub monophonic: bool,
    /// `mElementNum`, 10 bits.
    pub element_num: u16,
    /// `mHistoricalRandom`, 1 bit.
    pub historical_random: bool,
    /// `mPadding`, 4 bits.
    pub padding: u8,
    /// `mpElements` as the file holds it: the index of the program's first element.
    pub first_element: u64,
    /// `mRandomAmount`, 24 bits.
    pub random_amount: u32,
    /// `mOutputBus`, 8 bits.
    pub output_bus: u8,
}

/// An element: its wave's path and `Element` from `mDTIID` on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Element {
    /// The wave's path; empty for an element with no source.
    pub path: Text,
    /// `mDTIID`: the source's class.
    pub dti_id: u32,
    /// `mOscillator` to `mFlangingTime`, [`ELEMENT_PARAMS`] bytes, by member.
    pub params: Record,
}

/// `rSoundBank::Bus`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bus {
    #[serde(with = "crate::float")]
    pub level: f32,
    pub bus_no: u8,
    pub padding: u8,
    pub pitch: i16,
}

/// `Element`'s fields after `mDTIID`, as DWARF declares them: name, type, offset in `Element`
/// (subtract 0xc for the offset in an element's params).
pub const ELEMENT_FIELDS: [(&str, &str, usize); 51] = [
    ("mOscillator", "u8", 0xc),
    ("mAttribute", "u8", 0xd),
    ("mAttribute2", "u8", 0xe),
    ("mAlternateGroup", "u8", 0xf),
    ("mRandomTrigger", "u8", 0x10),
    ("mLevel", "u8", 0x11),
    ("mRandomLevelLow", "u8", 0x12),
    ("mRandomLevelHigh", "u8", 0x13),
    ("mPan", "s8", 0x14),
    ("mRandomPanLeft", "s8", 0x15),
    ("mRandomPanRight", "s8", 0x16),
    ("mLinkGroup", "u8", 0x17),
    ("mPitch", "s16", 0x18),
    ("mRandomPitchLow", "s16", 0x1a),
    ("mRandomPitchHigh", "s16", 0x1c),
    ("mDelayTime", "u16", 0x1e),
    ("mVelocityLowRange", "u8", 0x20),
    ("mVelocityHighRange", "u8", 0x21),
    ("mVelocityLowLevel", "u8", 0x22),
    ("mVelocityHighLevel", "u8", 0x23),
    ("mVelocityCurve", "MtEaseCurve", 0x24),
    ("mAEGAttackTime", "u16", 0x2c),
    ("mAEGDecayTime", "u16", 0x2e),
    ("mAEGSustainRate", "s16", 0x30),
    ("mAEGReleaseTime", "u16", 0x32),
    ("mPEGAttackTime", "u16", 0x34),
    ("mPEGDecayTime", "u16", 0x36),
    ("mPEGSustainRate", "s16", 0x38),
    ("mPEGReleaseTime", "u16", 0x3a),
    ("mAEGSustainLevel", "u8", 0x3c),
    ("mAEGRateScaling", "s8", 0x3d),
    ("mAEGRateVelocitySens", "s8", 0x3e),
    ("mPEGInitialLevel", "s8", 0x3f),
    ("mPEGAttackLevel", "s8", 0x40),
    ("mPEGSustainLevel", "s8", 0x41),
    ("mPEGReleaseLevel", "s8", 0x42),
    ("mPEGRateScaling", "s8", 0x43),
    ("mPEGRateVelocitySens", "s8", 0x44),
    ("mPEGRange", "s8", 0x45),
    ("mRandomValueLow", "u16", 0x46),
    ("mRandomValueHigh", "u16", 0x48),
    ("mFilterType", "u8", 0x4a),
    ("mFilterQ", "u8", 0x4b),
    ("mFilterGain", "s16", 0x4c),
    ("mFilterFreq", "u16", 0x4e),
    ("mRandomFilterFreqRange", "u16", 0x50),
    ("mFilterFreqVelocitySens", "s8", 0x52),
    ("mOriginalKey", "u8", 0x53),
    ("mLowKey", "u8", 0x54),
    ("mHighKey", "u8", 0x55),
    ("mFlangingTime", "u16", 0x56),
];

/// [`ELEMENT_FIELDS`]' names and types: an element's [`Record`].
pub fn element_members() -> [Member; 51] {
    ELEMENT_FIELDS.map(|(name, kind, _)| Member { name, kind })
}

/// `Program`'s first word: (name, first bit, bits).
const PROGRAM_BITS: [(&str, u32, u32); 5] = [
    ("mProgramNumber", 0, 16),
    ("mMonophonic", 16, 1),
    ("mElementNum", 17, 10),
    ("mHistoricalRandom", 27, 1),
    ("mPadding", 28, 4),
];

impl Program {
    fn first_word(&self) -> Result<u32, Error> {
        let values = [
            u32::from(self.program_number),
            u32::from(self.monophonic),
            u32::from(self.element_num),
            u32::from(self.historical_random),
            u32::from(self.padding),
        ];
        let mut word = 0;
        for ((name, shift, bits), value) in PROGRAM_BITS.into_iter().zip(values) {
            if value >> bits != 0 {
                return Err(Error::Overflow { what: name });
            }
            word |= value << shift;
        }
        Ok(word)
    }

    fn from_words(first: u32, first_element: u64, last: u32) -> Self {
        let field = |index: usize| {
            let (_, shift, bits) = PROGRAM_BITS[index];
            (first >> shift) & ((1 << bits) - 1)
        };
        // Each field is masked to at most 16 bits, so every narrowing below is exact.
        let narrow = |value: u32| u16::try_from(value).unwrap_or(u16::MAX);
        Self {
            program_number: narrow(field(0)),
            monophonic: field(1) != 0,
            element_num: narrow(field(2)),
            historical_random: field(3) != 0,
            padding: last_byte(field(4)),
            first_element,
            random_amount: last & 0x00ff_ffff,
            output_bus: last_byte(last >> 24),
        }
    }
}

/// The low byte of a value already masked to eight bits.
fn last_byte(value: u32) -> u8 {
    value.to_le_bytes()[0]
}

impl SoundBank {
    /// Reads a `.sbkr` file in `layout`.
    fn read_file(bytes: &[u8], layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("mMagic")?;
        expect("mMagic", 0, magic.into(), MAGIC.into())?;
        let version = reader.u32("mVersion")?;
        expect("mVersion", 4, version.into(), VERSION.into())?;
        let program_num = reader.u32("mProgramNum")?;
        let element_num = reader.u32("mElementNum")?;
        let bus_num = reader.u32("mBusNum")?;
        let pad = layout.pointer_width() - 4;
        let mut programs = Vec::new();
        for _ in 0..program_num {
            let first = reader.u32("Program")?;
            reader.zeros(pad, "Program's padding")?;
            let first_element = reader.word(layout, "Program::mpElements")?;
            let last = reader.u32("Program")?;
            reader.zeros(pad, "Program's padding")?;
            programs.push(Program::from_words(first, first_element, last));
        }
        let members = element_members();
        let mut elements = Vec::new();
        for _ in 0..element_num {
            let path = reader.cstring("an element's path")?;
            if path.len() >= PATH_BUFFER {
                return Err(Error::Invalid {
                    what: "an element's path",
                    why: "it is 64 bytes or more, past readString's buffer",
                });
            }
            elements.push(Element {
                path: Text::from(path),
                dti_id: reader.u32("Element::mDTIID")?,
                params: Record::read(&mut reader, &members)?,
            });
        }
        let mut buses = Vec::new();
        for _ in 0..bus_num {
            buses.push(Bus {
                level: reader.f32("Bus::mLevel")?,
                bus_no: reader.u8("Bus::mBusNo")?,
                padding: reader.u8("Bus::mPadding")?,
                pitch: i16::from_le_bytes(reader.u16("Bus::mPitch")?.to_le_bytes()),
            });
        }
        reader.finish()?;
        Ok(Self {
            programs,
            elements,
            buses,
        })
    }

    /// Writes the bank in `layout`, its counts computed.
    fn write_file(&self, layout: Layout) -> Result<Vec<u8>, Error> {
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u32(VERSION);
        writer.u32(Writer::len32(self.programs.len(), "mProgramNum")?);
        writer.u32(Writer::len32(self.elements.len(), "mElementNum")?);
        writer.u32(Writer::len32(self.buses.len(), "mBusNum")?);
        let pad = layout.pointer_width() - 4;
        for program in &self.programs {
            if program.random_amount > 0x00ff_ffff {
                return Err(Error::Overflow {
                    what: "mRandomAmount",
                });
            }
            writer.u32(program.first_word()?);
            writer.zeros(pad);
            writer.word(program.first_element, layout, "Program::mpElements")?;
            writer.u32(program.random_amount | u32::from(program.output_bus) << 24);
            writer.zeros(pad);
        }
        let members = element_members();
        for element in &self.elements {
            let path = element.path.as_bytes();
            if path.len() >= PATH_BUFFER {
                return Err(Error::Invalid {
                    what: "an element's path",
                    why: "it is 64 bytes or more, past readString's buffer",
                });
            }
            writer.cstring(path, "an element's path")?;
            writer.u32(element.dti_id);
            element.params.write(&mut writer, &members)?;
        }
        for bus in &self.buses {
            writer.f32(bus.level);
            writer.u8(bus.bus_no);
            writer.u8(bus.padding);
            writer.bytes.extend_from_slice(&bus.pitch.to_le_bytes());
        }
        Ok(writer.bytes)
    }

    /// The field table of `Header`, `Program`, an element and `Bus` in `layout`.
    fn fields(layout: Layout) -> Vec<FieldRow> {
        let row = |record, name, kind, offset: Option<usize>, width, member| FieldRow {
            record,
            name,
            kind,
            offset,
            width,
            member_offset: member,
        };
        let word = layout.pointer_width();
        let mut rows = vec![];
        // DWARF declares `mMagic` an `s32`, the counts `u32`.
        for (at, (name, kind)) in [
            ("mMagic", "s32"),
            ("mVersion", "u32"),
            ("mProgramNum", "u32"),
            ("mElementNum", "u32"),
            ("mBusNum", "u32"),
        ]
        .into_iter()
        .enumerate()
        {
            rows.push(row(
                "Header",
                name,
                kind,
                Some(at * 4),
                Some(4),
                Some(at * 4),
            ));
        }
        for (name, _, width) in PROGRAM_BITS {
            rows.push(row(
                "Program",
                name,
                u32_bit_field(width),
                Some(0),
                Some(4),
                Some(0),
            ));
        }
        let kind = if word == 4 { "u32" } else { "u64" };
        rows.push(row(
            "Program",
            "mpElements",
            kind,
            Some(word),
            Some(word),
            Some(8),
        ));
        rows.push(row(
            "Program",
            "mRandomAmount",
            "u32 : 24",
            Some(2 * word),
            Some(4),
            Some(0x10),
        ));
        rows.push(row(
            "Program",
            "mOutputBus",
            "u32 : 8",
            Some(2 * word),
            Some(4),
            Some(0x10),
        ));
        rows.push(row("Element", "path", "string", Some(0), None, None));
        rows.push(row("Element", "mDTIID", "u32", None, Some(4), Some(8)));
        rows.extend(crate::record::field_rows(
            "Element",
            &element_members(),
            |index| Some(ELEMENT_FIELDS[index].2),
        ));
        let bus = [
            ("mLevel", "f32", 0, 4),
            ("mBusNo", "u8", 4, 1),
            ("mPadding", "u8", 5, 1),
        ];
        for (name, kind, at, width) in bus.into_iter().chain([("mPitch", "s16", 6, 2)]) {
            rows.push(row("Bus", name, kind, Some(at), Some(width), Some(at)));
        }
        rows
    }
}

#[cfg(test)]
mod tests;

impl Resource for SoundBank {
    const CLASS: &'static str = "rSoundBank";
    const EXTENSION: &'static str = "sbkr";
    const PS4: Ps4Route = Ps4Route::Direct;
    const SEASON2_VERSION: Option<u32> = Some(VERSION);

    fn parse(bytes: &[u8], ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_file(bytes, ctx.layout)?, bytes))
    }

    fn emit(&self, ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_file(ctx.layout)
    }
}

impl FieldTable for SoundBank {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        Self::fields(layout)
    }
}
