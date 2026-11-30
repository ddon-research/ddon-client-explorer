//! rSoundRequest (`.srqr`): the sound requests a resource can play, each naming a bank, 5,811
//! loose files on the PC client.
//!
//! `rSoundRequest::load` (`recompilation/src/XFramework/rSoundRequest.cpp:34`) reads the whole
//! file and refuses a magic other than `SRQR` or a version other than 3; `setup` (line 236)
//! follows the offsets of `ReadHeader` (DWARF, `rSoundRequest.h`): `mpElement` is right after
//! the header, `FilePathOffset` a table of each bank's path offset, which an element's
//! `mBankFileNameTableIndex` indexes (-1 for none), and `SpeakerSetOffset`, `SpeakerOffset`,
//! `DirectionalCurveOffset` and `DirectionalCurveElementOffset` the arrays of
//! `rSoundSpeakerSetXml` (`rSoundSpeakerSet.h`), each linking by an index (-1 for none).
//! `rSoundRequest::save` (line 56) writes them in that order: the header, the elements, the
//! path table, the paths, zeros to 16 bytes, the speaker sets, the speakers.
//!
//! The widths (`ReadHeader`'s offsets are `intptr`, an element holds three pointers, a speaker
//! set and a speaker one each) are:
//!
//! | record | PC | PS4 |
//! |---|---|---|
//! | `ReadHeader` | 8 `u32`, 5 `u32` offsets (0x34) | 8 `u32`, 5 `u64` offsets (0x48) |
//! | `Element` | 0x84: `mpBank` +0x58, `mpPackage` +0x5c, `mpSpeakerSet` +0x80 | 0x90: +0x58, +0x60, +0x88 |
//! | `SpeakerSet` | 12 | 16 |
//! | `Speaker` | 28 | 32 |
//!
//! No PC file has a directional curve, and `save` writes a curve in fewer bytes than the load
//! reads, so a request with one is refused. An element's fields outside its pointers are read
//! by DWARF's members ([`Record`]): all fixed-width and packed, the same in both layouts.

use crate::core::{Ctx, FieldTable, Parsed, Ps4Route, Resource};
use crate::record::{Member, Record, Value};
use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow, Layout, Text, expect, wide};
use serde::{Deserialize, Serialize};

/// `NativeFileMagic`, `SRQR`.
pub const MAGIC: u32 = 0x5251_5253;
/// `NativeFileVersion`.
pub const VERSION: u32 = 3;
/// `Element` up to `mpBank`: `mReqNo` to `mBankFileNameTableIndex`.
pub const ELEMENT_HEAD: usize = 0x58;
/// `Element` from `mLFESend` to `mSpeakerSetIndex`.
pub const ELEMENT_TAIL: usize = 0x20;
/// The speaker blocks' alignment from the file's start.
const ALIGN: usize = 16;

/// A request file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SoundRequest {
    /// `ReadHeader::padding`.
    pub padding: u32,
    pub elements: Vec<RequestElement>,
    /// The banks' paths, in the path table's order: one per index up to the largest an element
    /// names.
    pub bank_paths: Vec<Text>,
    pub speaker_sets: Vec<SpeakerSet>,
    pub speakers: Vec<Speaker>,
}

/// `rSoundRequest::Element`: its fixed-width fields as the file holds them and its three
/// run-time pointers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RequestElement {
    /// `mReqNo` to `mBankFileNameTableIndex`, [`ELEMENT_HEAD`] bytes, by member.
    pub head: Record,
    /// `mpBank`, a run-time slot.
    pub bank: u64,
    /// `mpPackage`, a run-time slot.
    pub package: u64,
    /// `mLFESend` to `mSpeakerSetIndex`, [`ELEMENT_TAIL`] bytes, by member.
    pub tail: Record,
    /// `mpSpeakerSet`, a run-time slot.
    pub speaker_set: u64,
}

impl RequestElement {
    /// `mBankFileNameTableIndex`: the bank's entry in the path table, -1 for none.
    pub fn bank_index(&self) -> Option<i32> {
        match self.head.get("mBankFileNameTableIndex")? {
            Value::Int(index) => i32::try_from(*index).ok(),
            _ => None,
        }
    }
}

/// `rSoundSpeakerSetXml::SpeakerSet`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeakerSet {
    pub coordinate: u32,
    pub speaker_num: u32,
    /// `mpSpeaker` as the file holds it: the first speaker's index, -1 for none.
    pub speaker: i64,
}

/// `rSoundSpeakerSetXml::Speaker`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Speaker {
    #[serde(with = "crate::float::array")]
    pub position: [f32; 3],
    #[serde(with = "crate::float::array")]
    pub orientation: [f32; 3],
    /// `mpDirectionalCurve` as the file holds it: the curve's index, -1 for none.
    pub directional_curve: i64,
}

/// Where the layout pass puts each block.
struct Places {
    table: usize,
    paths: usize,
    sets: usize,
    speakers: usize,
    end: usize,
}

impl SoundRequest {
    fn places(&self, layout: Layout) -> Places {
        let word = layout.pointer_width();
        let element = ELEMENT_HEAD + 2 * word + ELEMENT_TAIL + word;
        let table = 0x20 + 5 * word + element * self.elements.len();
        let paths = table + word * self.bank_paths.len();
        let path_bytes: usize = self.bank_paths.iter().map(|p| p.as_bytes().len() + 1).sum();
        let sets = (paths + path_bytes).next_multiple_of(ALIGN);
        let speakers = sets + (8 + word) * self.speaker_sets.len();
        Places {
            table,
            paths,
            sets,
            speakers,
            end: speakers + (24 + word) * self.speakers.len(),
        }
    }

    /// The path table's entries the elements name: one more than the largest index.
    fn banks_named(elements: &[RequestElement]) -> Result<usize, Error> {
        let mut banks = 0;
        for element in elements {
            match element.bank_index() {
                Some(-1) => {}
                Some(index) => {
                    let index = usize::try_from(index).map_err(|_| Error::Invalid {
                        what: "mBankFileNameTableIndex",
                        why: "it is negative and not -1",
                    })?;
                    banks = banks.max(index + 1);
                }
                None => {
                    return Err(Error::Invalid {
                        what: "an element's head",
                        why: "it holds no s32 mBankFileNameTableIndex",
                    });
                }
            }
        }
        Ok(banks)
    }

    /// Reads a `.srqr` file in `layout`.
    fn read_file(bytes: &[u8], layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("Magic")?;
        expect("Magic", 0, magic.into(), MAGIC.into())?;
        let version = reader.u32("Version")?;
        expect("Version", 4, version.into(), VERSION.into())?;
        let element_num = reader.u32("numElement")?;
        let set_num = reader.u32("numSpeakerSet")?;
        let speaker_num = reader.u32("numSpeaker")?;
        reader.zeros(8, "numDirectionalCurve")?;
        let padding = reader.u32("padding")?;
        let mut offsets = [(0, 0); 5];
        for offset in &mut offsets {
            *offset = (reader.at(), reader.word(layout, "a ReadHeader offset")?);
        }
        let (head, tail) = element_members();
        let mut elements = Vec::new();
        for _ in 0..element_num {
            elements.push(RequestElement {
                head: Record::read(&mut reader, &head)?,
                bank: reader.word(layout, "Element::mpBank")?,
                package: reader.word(layout, "Element::mpPackage")?,
                tail: Record::read(&mut reader, &tail)?,
                speaker_set: reader.word(layout, "Element::mpSpeakerSet")?,
            });
        }
        let banks = Self::banks_named(&elements)?;
        let mut path_offsets = Vec::new();
        for _ in 0..banks {
            path_offsets.push((reader.at(), reader.word(layout, "a bank's path offset")?));
        }
        let mut bank_paths = Vec::new();
        for (at, offset) in path_offsets {
            expect("a bank's path offset", at, offset, wide(reader.at()))?;
            bank_paths.push(Text::from(reader.cstring("a bank's path")?));
        }
        let padding_to = reader.at().next_multiple_of(ALIGN);
        reader.zeros(
            padding_to - reader.at(),
            "the padding before the speaker sets",
        )?;
        let mut speaker_sets = Vec::new();
        for _ in 0..set_num {
            speaker_sets.push(SpeakerSet {
                coordinate: reader.u32("SpeakerSet::mCoordinate")?,
                speaker_num: reader.u32("SpeakerSet::mSpeakerNum")?,
                speaker: reader.signed_word(layout, "SpeakerSet::mpSpeaker")?,
            });
        }
        let mut speakers = Vec::new();
        for _ in 0..speaker_num {
            let mut position = [0.0; 3];
            let mut orientation = [0.0; 3];
            for float in position.iter_mut().chain(&mut orientation) {
                *float = reader.f32("Speaker")?;
            }
            speakers.push(Speaker {
                position,
                orientation,
                directional_curve: reader.signed_word(layout, "Speaker::mpDirectionalCurve")?,
            });
        }
        reader.finish()?;
        let request = Self {
            padding,
            elements,
            bank_paths,
            speaker_sets,
            speakers,
        };
        let places = request.places(layout);
        let expected = [
            places.table,
            places.sets,
            places.speakers,
            places.end,
            places.end,
        ];
        for ((at, found), expected) in offsets.into_iter().zip(expected) {
            expect("a ReadHeader offset", at, found, wide(expected))?;
        }
        Ok(request)
    }

    /// Writes the request in `layout`, its counts, offsets and padding computed.
    fn write_file(&self, layout: Layout) -> Result<Vec<u8>, Error> {
        if Self::banks_named(&self.elements)? != self.bank_paths.len() {
            return Err(Error::Invalid {
                what: "the bank paths",
                why: "there is not one per index up to the largest an element names",
            });
        }
        let places = self.places(layout);
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u32(VERSION);
        writer.u32(Writer::len32(self.elements.len(), "numElement")?);
        writer.u32(Writer::len32(self.speaker_sets.len(), "numSpeakerSet")?);
        writer.u32(Writer::len32(self.speakers.len(), "numSpeaker")?);
        writer.zeros(8);
        writer.u32(self.padding);
        for offset in [
            places.table,
            places.sets,
            places.speakers,
            places.end,
            places.end,
        ] {
            writer.word(wide(offset), layout, "a ReadHeader offset")?;
        }
        let (head, tail) = element_members();
        for element in &self.elements {
            element.head.write(&mut writer, &head)?;
            writer.word(element.bank, layout, "Element::mpBank")?;
            writer.word(element.package, layout, "Element::mpPackage")?;
            element.tail.write(&mut writer, &tail)?;
            writer.word(element.speaker_set, layout, "Element::mpSpeakerSet")?;
        }
        let mut offset = places.paths;
        for path in &self.bank_paths {
            writer.word(wide(offset), layout, "a bank's path offset")?;
            offset += path.as_bytes().len() + 1;
        }
        for path in &self.bank_paths {
            writer.cstring(path.as_bytes(), "a bank's path")?;
        }
        writer.zeros(places.sets - writer.bytes.len());
        for set in &self.speaker_sets {
            writer.u32(set.coordinate);
            writer.u32(set.speaker_num);
            writer.signed_word(set.speaker, layout, "SpeakerSet::mpSpeaker")?;
        }
        for speaker in &self.speakers {
            for float in speaker.position.iter().chain(&speaker.orientation) {
                writer.f32(*float);
            }
            let curve = speaker.directional_curve;
            writer.signed_word(curve, layout, "Speaker::mpDirectionalCurve")?;
        }
        Ok(writer.bytes)
    }

    /// The field table of `ReadHeader`, `Element`, `SpeakerSet` and `Speaker` in `layout`.
    fn fields(layout: Layout) -> Vec<FieldRow> {
        let word = layout.pointer_width();
        let (unsigned, signed) = if word == 4 {
            ("u32", "s32")
        } else {
            ("u64", "s64")
        };
        let row = |record, name, kind, offset, width| FieldRow {
            record,
            name,
            kind,
            offset: Some(offset),
            width: Some(width),
            member_offset: None,
        };
        let mut rows = Vec::new();
        let counts = [
            "Magic",
            "Version",
            "numElement",
            "numSpeakerSet",
            "numSpeaker",
            "numDirectionalCurve",
            "numDirectionalCurveElement",
            "padding",
        ];
        for (at, name) in counts.into_iter().enumerate() {
            rows.push(row("ReadHeader", name, "u32", at * 4, 4));
        }
        let offsets = [
            "FilePathOffset",
            "SpeakerSetOffset",
            "SpeakerOffset",
            "DirectionalCurveOffset",
            "DirectionalCurveElementOffset",
        ];
        for (at, name) in offsets.into_iter().enumerate() {
            rows.push(row("ReadHeader", name, signed, 0x20 + at * word, word));
        }
        // In member order: the head, the two run-time slots, the tail.
        let (head, tail) = ELEMENT_FIELDS.split_at(
            ELEMENT_FIELDS
                .iter()
                .position(|&(_, _, at, _)| at >= ELEMENT_HEAD)
                .unwrap_or(ELEMENT_FIELDS.len()),
        );
        for &(name, kind, at, width) in head {
            rows.push(row("Element", name, kind, at, width));
        }
        rows.push(row("Element", "mpBank", unsigned, ELEMENT_HEAD, word));
        rows.push(row(
            "Element",
            "mpPackage",
            unsigned,
            ELEMENT_HEAD + word,
            word,
        ));
        for &(name, kind, at, width) in tail {
            let at = at - 0x68 + ELEMENT_HEAD + 2 * word;
            rows.push(row("Element", name, kind, at, width));
        }
        let set_at = ELEMENT_HEAD + 2 * word + ELEMENT_TAIL;
        rows.push(row("Element", "mpSpeakerSet", unsigned, set_at, word));
        rows.push(row("SpeakerSet", "mCoordinate", "u32", 0, 4));
        rows.push(row("SpeakerSet", "mSpeakerNum", "u32", 4, 4));
        rows.push(row("SpeakerSet", "mpSpeaker", signed, 8, word));
        rows.push(row("Speaker", "mPosition", "MtFloat3", 0, 12));
        rows.push(row("Speaker", "mOrientation", "MtFloat3", 12, 12));
        rows.push(row("Speaker", "mpDirectionalCurve", signed, 24, word));
        rows
    }
}

/// [`ELEMENT_FIELDS`]' members before `mpBank` and after `mpPackage`.
fn element_members() -> (Vec<Member>, Vec<Member>) {
    let (mut head, mut tail) = (Vec::new(), Vec::new());
    for &(name, kind, at, _) in &ELEMENT_FIELDS {
        let part = if at < ELEMENT_HEAD {
            &mut head
        } else {
            &mut tail
        };
        part.push(Member { name, kind });
    }
    (head, tail)
}

/// `Element`'s fixed-width fields as DWARF declares them: name, type, PS4 offset, width.
const ELEMENT_FIELDS: [(&str, &str, usize, usize); 46] = [
    ("mReqNo", "u16", 0x0, 2),
    ("mKey", "u8", 0x2, 1),
    ("mVelocity", "u8", 0x3, 1),
    ("mCategory", "u32", 0x4, 4),
    ("mCommand", "u32", 0x8, 4),
    ("mGlobal", "u8", 0xc, 1),
    ("pad_01", "u8", 0xd, 1),
    ("mID_1", "s16", 0xe, 2),
    ("mID_2", "s16", 0x10, 2),
    ("mID_3", "s16", 0x12, 2),
    ("mPriority", "u8", 0x14, 1),
    ("mPrioMode", "u8", 0x15, 1),
    ("pad_02", "s16", 0x16, 2),
    ("mLimit", "u32", 0x18, 4),
    ("mLink", "s16", 0x1c, 2),
    ("mProgramNo", "s16", 0x1e, 2),
    ("mPan", "s16", 0x20, 2),
    ("pad_04", "s16", 0x22, 2),
    ("mVol", "f32", 0x24, 4),
    ("mEffectSend", "f32", 0x28, 4),
    ("mPitchShift", "s32", 0x2c, 4),
    ("mDelayTimer", "u32", 0x30, 4),
    ("mBookingTimer", "u32", 0x34, 4),
    ("mVolumeCurveID", "s32", 0x38, 4),
    ("mEffectCurveID", "s32", 0x3c, 4),
    ("mDirectionalCurveID", "s32", 0x40, 4),
    ("mFreeArea00_07", "u32", 0x44, 4),
    ("mFreeArea08", "u8", 0x48, 1),
    ("mFreeArea09", "u8", 0x49, 1),
    ("mFreeArea10", "u8", 0x4a, 1),
    ("mFreeArea11", "u8", 0x4b, 1),
    ("mFreeArea12", "s16", 0x4c, 2),
    ("mFreeArea13", "s16", 0x4e, 2),
    ("mFreeArea14", "s16", 0x50, 2),
    ("mFreeArea15", "s16", 0x52, 2),
    ("mBankFileNameTableIndex", "s32", 0x54, 4),
    ("mLFESend", "f32", 0x68, 4),
    ("mLFECurveID", "s32", 0x6c, 4),
    ("mCenterVolume", "u32", 0x70, 4),
    ("mEqNo", "s16", 0x74, 2),
    ("mEqEffectNo", "s16", 0x76, 2),
    ("mEffectNo", "s16", 0x78, 2),
    ("pad_03", "s16", 0x7a, 2),
    ("mInteriorDistance", "f32", 0x7c, 4),
    ("mDopplerScaler", "f32", 0x80, 4),
    ("mSpeakerSetIndex", "s32", 0x84, 4),
];

#[cfg(test)]
mod tests;

impl Resource for SoundRequest {
    const CLASS: &'static str = "rSoundRequest";
    const EXTENSION: &'static str = "srqr";
    const PS4: Ps4Route = Ps4Route::Direct;
    const SEASON2_VERSION: Option<u32> = Some(VERSION);

    fn parse(bytes: &[u8], ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_file(bytes, ctx.layout)?, bytes))
    }

    fn emit(&self, ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_file(ctx.layout)
    }
}

impl FieldTable for SoundRequest {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        Self::fields(layout)
    }
}
