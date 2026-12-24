//! rSoundRequest (`.srqr`): the sound requests a resource can play, each naming a bank, 5,811
//! loose files on the PC client.
//!
//! `rSoundRequest::load` reads the whole file and refuses a magic other than `SRQR` or a
//! version other than 3 (the season 2 build's); `rSoundRequest::setup` follows the offsets of
//! `ReadHeader` (`rSoundRequest.h`): `mpElement` is right after the header, `FilePathOffset` a
//! table of each bank's path offset, which an element's `mBankFileNameTableIndex` indexes (-1
//! for none), and `SpeakerSetOffset`, `SpeakerOffset`, `DirectionalCurveOffset` and
//! `DirectionalCurveElementOffset` the arrays of `rSoundSpeakerSetXml` (`rSoundSpeakerSet.h`),
//! each linking by an index (-1 for none). `rSoundRequest::save` writes them in that order:
//! the header, the elements, the path table, the paths, zeros to 16 bytes, the speaker sets,
//! the speakers.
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
//! The header's offsets follow from the blocks, so the reader checks each against where its
//! block lies and the writer computes them. `save` writes a directional curve in fewer bytes
//! than the load reads, so a request with one is refused. An element's fields outside its
//! pointers are fixed-width and packed, the same in both layouts.

use crate::core::model;
use crate::core::{
    Align, Computed, FieldTable, Place, Placed, Ps4Route, Ranged, ReadContext, Rest, SignedWord,
    Word, Zeros, count, index_in, position, refused, resource, write_checked, write_ranged,
};
use crate::{Error, Text};
use binrw::{BinRead, BinResult, binrw};

/// `Element` up to `mpBank`: `mReqNo` to `mBankFileNameTableIndex`.
const ELEMENT_HEAD: usize = 0x58;
/// `Element` from `mLFESend` to `mSpeakerSetIndex`.
const ELEMENT_TAIL: usize = 0x20;
/// Where `ReadHeader`'s offsets start.
const OFFSETS_AT: u64 = 0x20;
/// The speaker blocks' alignment from the file's start.
const ALIGN: usize = 16;
/// A header offset, as a refusal names it.
const OFFSET: &str = "a ReadHeader offset";

/// The refusal of bank paths the elements do not name one for one.
pub const UNNAMED_PATHS: Error = Error::Invalid {
    what: "the bank paths",
    why: "there is not one per index up to the largest an element names",
};

/// A request file: `Magic`, then the version that selects its layout.
#[resource(
    class = "rSoundRequest",
    ext = "srqr",
    magic = 0x5251_5253_u32,
    ps4 = Ps4Route::Direct,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "ReadHeader", magic = "Magic", version = "Version")]
pub enum SoundRequest {
    /// `NativeFileVersion`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 3u32)]
    V3(#[brw(args_raw = ctx)] Request),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 3's header after `Version`, and its blocks.
#[derive(FieldTable)]
#[field_table(record = "ReadHeader")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    #[field(name = "numElement")]
    #[br(temp)]
    #[bw(try_calc = count(elements.len(), "numElement"))]
    element_num: u32,
    #[field(name = "numSpeakerSet")]
    #[br(temp)]
    #[bw(try_calc = count(speaker_sets.len(), "numSpeakerSet"))]
    set_num: u32,
    #[field(name = "numSpeaker")]
    #[br(temp)]
    #[bw(try_calc = count(speakers.len(), "numSpeaker"))]
    speaker_num: u32,
    /// No directional curve: see the module's text.
    #[field(name = "numDirectionalCurve", kind = "u32")]
    #[br(temp)]
    #[bw(calc = Zeros)]
    curve_num: Zeros<4>,
    #[field(name = "numDirectionalCurveElement", kind = "u32")]
    #[br(temp)]
    #[bw(calc = Zeros)]
    curve_element_num: Zeros<4>,
    /// `ReadHeader::padding`.
    #[field(name = "padding")]
    pub padding: u32,
    #[field(name = "FilePathOffset")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(places(ctx, self).table, ctx))]
    path_table_offset: Computed<Word>,
    #[field(name = "SpeakerSetOffset")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(places(ctx, self).sets, ctx))]
    sets_offset: Computed<Word>,
    #[field(name = "SpeakerOffset")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(places(ctx, self).speakers, ctx))]
    speakers_offset: Computed<Word>,
    #[field(name = "DirectionalCurveOffset")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(places(ctx, self).end, ctx))]
    curves_offset: Computed<Word>,
    #[field(name = "DirectionalCurveElementOffset")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(places(ctx, self).end, ctx))]
    curve_elements_offset: Computed<Word>,
    #[field(name = "mpElement", kind = "Element[numElement]", elements)]
    #[br(count = element_num, args { inner: ctx })]
    #[bw(write_with = write_checked, args(ctx, |at, element: &RequestElement| index_in(
        || format!("element {at}"),
        "mSpeakerSetIndex",
        element.speaker_set_index.into(),
        speaker_sets.len(),
    )))]
    pub elements: Vec<RequestElement>,
    #[field(skip)]
    #[br(temp, args_raw = place(ctx, 0, path_table_offset))]
    #[bw(calc = Placed)]
    path_table_at: Placed,
    /// Each bank path's offset, one per index up to the largest an element names.
    #[field(name = "path offsets", kind = "intptr[]")]
    #[br(temp, parse_with = read_path_table, args(ctx, &elements))]
    #[bw(try_calc = path_table(ctx, self))]
    path_table: Vec<Computed<Word>>,
    /// The banks' paths, in the path table's order.
    #[field(name = "paths", kind = "string[]")]
    #[br(parse_with = read_paths, args(ctx, path_table_offset, &path_table))]
    pub bank_paths: Vec<Text>,
    #[field(name = "padding")]
    #[br(temp)]
    #[bw(calc = Align)]
    align: Align<16>,
    #[field(skip)]
    #[br(temp, args_raw = place(ctx, 1, sets_offset))]
    #[bw(calc = Placed)]
    sets_at: Placed,
    #[field(name = "mpSpeakerSets", kind = "SpeakerSet[numSpeakerSet]", elements)]
    #[br(count = set_num, args { inner: ctx })]
    #[bw(write_with = write_ranged, args(ctx, speakers.len()))]
    pub speaker_sets: Vec<SpeakerSet>,
    #[field(skip)]
    #[br(temp, args_raw = place(ctx, 2, speakers_offset))]
    #[bw(calc = Placed)]
    speakers_at: Placed,
    #[field(name = "mpSpeakers", kind = "Speaker[numSpeaker]", elements)]
    #[br(count = speaker_num, args { inner: ctx })]
    #[bw(write_with = write_checked, args(ctx, speaker_check(0)))]
    pub speakers: Vec<Speaker>,
    #[field(skip)]
    #[br(temp, args_raw = place(ctx, 3, curves_offset))]
    #[bw(calc = Placed)]
    curves_at: Placed,
    #[field(skip)]
    #[br(temp, args_raw = place(ctx, 4, curve_elements_offset))]
    #[bw(calc = Placed)]
    curve_elements_at: Placed,
}

/// `rSoundRequest::Element`: its fixed-width fields as the file holds them and its three
/// run-time pointers.
#[derive(FieldTable)]
#[field_table(record = "Element")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct RequestElement {
    #[field(name = "mReqNo")]
    pub req_no: u16,
    #[field(name = "mKey")]
    pub key: u8,
    #[field(name = "mVelocity")]
    pub velocity: u8,
    #[field(name = "mCategory")]
    pub category: u32,
    #[field(name = "mCommand")]
    pub command: u32,
    #[field(name = "mGlobal")]
    pub global: u8,
    #[field(name = "pad_01")]
    pub pad_01: u8,
    #[field(name = "mID_1")]
    pub id_1: i16,
    #[field(name = "mID_2")]
    pub id_2: i16,
    #[field(name = "mID_3")]
    pub id_3: i16,
    #[field(name = "mPriority")]
    pub priority: u8,
    #[field(name = "mPrioMode")]
    pub prio_mode: u8,
    #[field(name = "pad_02")]
    pub pad_02: i16,
    #[field(name = "mLimit")]
    pub limit: u32,
    #[field(name = "mLink")]
    pub link: i16,
    #[field(name = "mProgramNo")]
    pub program_no: i16,
    #[field(name = "mPan")]
    pub pan: i16,
    #[field(name = "pad_04")]
    pub pad_04: i16,
    #[field(name = "mVol")]
    #[serde(with = "crate::float")]
    pub vol: f32,
    #[field(name = "mEffectSend")]
    #[serde(with = "crate::float")]
    pub effect_send: f32,
    #[field(name = "mPitchShift")]
    pub pitch_shift: i32,
    #[field(name = "mDelayTimer")]
    pub delay_timer: u32,
    #[field(name = "mBookingTimer")]
    pub booking_timer: u32,
    #[field(name = "mVolumeCurveID")]
    pub volume_curve_id: i32,
    #[field(name = "mEffectCurveID")]
    pub effect_curve_id: i32,
    #[field(name = "mDirectionalCurveID")]
    pub directional_curve_id: i32,
    #[field(name = "mFreeArea00_07")]
    pub free_area00_07: u32,
    #[field(name = "mFreeArea08")]
    pub free_area08: u8,
    #[field(name = "mFreeArea09")]
    pub free_area09: u8,
    #[field(name = "mFreeArea10")]
    pub free_area10: u8,
    #[field(name = "mFreeArea11")]
    pub free_area11: u8,
    #[field(name = "mFreeArea12")]
    pub free_area12: i16,
    #[field(name = "mFreeArea13")]
    pub free_area13: i16,
    #[field(name = "mFreeArea14")]
    pub free_area14: i16,
    #[field(name = "mFreeArea15")]
    pub free_area15: i16,
    /// The bank's entry in the path table, -1 for none.
    #[field(name = "mBankFileNameTableIndex")]
    pub bank_file_name_table_index: i32,
    /// `mpBank`, a run-time slot.
    #[field(name = "mpBank")]
    #[brw(args_raw = ctx)]
    pub bank: Word,
    /// `mpPackage`, a run-time slot.
    #[field(name = "mpPackage")]
    #[brw(args_raw = ctx)]
    pub package: Word,
    #[field(name = "mLFESend")]
    #[serde(with = "crate::float")]
    pub lfe_send: f32,
    #[field(name = "mLFECurveID")]
    pub lfe_curve_id: i32,
    #[field(name = "mCenterVolume")]
    pub center_volume: u32,
    #[field(name = "mEqNo")]
    pub eq_no: i16,
    #[field(name = "mEqEffectNo")]
    pub eq_effect_no: i16,
    #[field(name = "mEffectNo")]
    pub effect_no: i16,
    #[field(name = "pad_03")]
    pub pad_03: i16,
    #[field(name = "mInteriorDistance")]
    #[serde(with = "crate::float")]
    pub interior_distance: f32,
    #[field(name = "mDopplerScaler")]
    #[serde(with = "crate::float")]
    pub doppler_scaler: f32,
    #[field(name = "mSpeakerSetIndex")]
    pub speaker_set_index: i32,
    /// `mpSpeakerSet`, a run-time slot.
    #[field(name = "mpSpeakerSet")]
    #[brw(args_raw = ctx)]
    pub speaker_set: Word,
}

/// `rSoundSpeakerSetXml::SpeakerSet`.
#[derive(FieldTable)]
#[field_table(record = "SpeakerSet")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeakerSet {
    #[field(name = "mCoordinate")]
    pub coordinate: u32,
    #[field(name = "mSpeakerNum")]
    pub speaker_num: u32,
    #[field(name = "mpSpeaker")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(speaker.unwrap_or(SignedWord(-1)), ctx))]
    first: Computed<SignedWord>,
    /// `mpSpeaker` as the file holds it: the first speaker's index, where the set before it
    /// ends, -1 for none. Left out, the writer computes it.
    #[field(skip)]
    #[br(calc = Some(first.value))]
    #[bw(ignore)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<SignedWord>,
}

impl Ranged for SpeakerSet {
    const RECORD: &'static str = "speaker set";
    const FIELD: &'static str = "mpSpeaker";
    type First = SignedWord;

    fn count(&self) -> u64 {
        self.speaker_num.into()
    }

    fn first(&self) -> Option<SignedWord> {
        self.speaker
    }

    fn encode(start: u64, count: u64) -> SignedWord {
        match count {
            0 => SignedWord(-1),
            _ => SignedWord(i64::try_from(start).unwrap_or(i64::MAX)),
        }
    }

    fn with_first(&self, first: SignedWord) -> Self {
        Self {
            speaker: Some(first),
            ..*self
        }
    }
}

/// Each speaker's directional curve: one of the `curves`, or -1 for none.
pub(crate) fn speaker_check(curves: usize) -> impl Fn(usize, &Speaker) -> Result<(), Error> {
    move |at, speaker| {
        index_in(
            || format!("speaker {at}"),
            "mpDirectionalCurve",
            speaker.directional_curve.0,
            curves,
        )
    }
}

/// `rSoundSpeakerSetXml::Speaker`.
#[derive(FieldTable)]
#[field_table(record = "Speaker")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speaker {
    #[field(name = "mPosition", kind = "MtFloat3")]
    #[serde(with = "crate::float::array")]
    pub position: [f32; 3],
    #[field(name = "mOrientation", kind = "MtFloat3")]
    #[serde(with = "crate::float::array")]
    pub orientation: [f32; 3],
    /// `mpDirectionalCurve` as the file holds it: the curve's index, -1 for none.
    #[field(name = "mpDirectionalCurve")]
    #[brw(args_raw = ctx)]
    pub directional_curve: SignedWord,
}

/// Where the layout pass puts each block, as the header's offsets.
struct Places {
    table: Word,
    paths: usize,
    sets: Word,
    speakers: Word,
    end: Word,
}

/// A file offset as a pointer-width word.
fn word(at: usize) -> Word {
    Word(u64::try_from(at).unwrap_or(u64::MAX))
}

fn places(ctx: ReadContext, request: &Request) -> Places {
    let width = ctx.pointer_width();
    let element = ELEMENT_HEAD + 2 * width + ELEMENT_TAIL + width;
    let table = 0x20 + 5 * width + element * request.elements.len();
    let paths = table + width * request.bank_paths.len();
    let path_bytes: usize = request
        .bank_paths
        .iter()
        .map(|path| path.as_bytes().len() + 1)
        .sum();
    let sets = (paths + path_bytes).next_multiple_of(ALIGN);
    let speakers = sets + (8 + width) * request.speaker_sets.len();
    Places {
        table: word(table),
        paths,
        sets: word(sets),
        speakers: word(speakers),
        end: word(speakers + (24 + width) * request.speakers.len()),
    }
}

/// Header offset `index` as a [`Place`].
fn place(ctx: ReadContext, index: u64, offset: Computed<Word>) -> Place {
    let width = u64::try_from(ctx.pointer_width()).unwrap_or(8);
    Place {
        offset: offset.value.0,
        at: OFFSETS_AT + index * width,
        what: OFFSET,
    }
}

/// The path table's entries the elements name: one more than the largest index.
fn banks_named(elements: &[RequestElement]) -> Result<usize, Error> {
    let mut banks = 0;
    for element in elements {
        match element.bank_file_name_table_index {
            -1 => {}
            index => {
                let index = usize::try_from(index).map_err(|_| Error::Invalid {
                    what: "mBankFileNameTableIndex",
                    why: "it is negative and not -1",
                })?;
                banks = banks.max(index + 1);
            }
        }
    }
    Ok(banks)
}

/// The path table as the writer computes it: each path's offset, the paths one after another.
fn path_table(ctx: ReadContext, request: &Request) -> Result<Vec<Computed<Word>>, Error> {
    if banks_named(&request.elements)? != request.bank_paths.len() {
        return Err(UNNAMED_PATHS);
    }
    let mut offset = places(ctx, request).paths;
    let mut table = Vec::with_capacity(request.bank_paths.len());
    for path in &request.bank_paths {
        table.push(Computed::new(word(offset), ctx));
        offset += path.as_bytes().len() + 1;
    }
    Ok(table)
}

#[binrw::parser(reader, endian)]
fn read_path_table(
    ctx: ReadContext,
    elements: &[RequestElement],
) -> BinResult<Vec<Computed<Word>>> {
    let pos = position(reader)?;
    let banks = banks_named(elements).map_err(|error| refused(pos, error))?;
    (0..banks)
        .map(|_| Computed::<Word>::read_options(reader, endian, ctx))
        .collect()
}

/// The paths, each where its table entry says.
#[binrw::parser(reader, endian)]
fn read_paths(
    ctx: ReadContext,
    table_at: Computed<Word>,
    table: &[Computed<Word>],
) -> BinResult<Vec<Text>> {
    let width = u64::try_from(ctx.pointer_width()).unwrap_or(8);
    let mut paths = Vec::with_capacity(table.len());
    for (index, Computed { value: offset, .. }) in (0u64..).zip(table) {
        let pos = position(reader)?;
        if offset.0 != pos {
            let entry = table_at.value.0 + index * width;
            return Err(refused(
                entry,
                Error::Unexpected {
                    what: "a bank's path offset",
                    at: usize::try_from(entry).unwrap_or(usize::MAX),
                    found: offset.0,
                    expected: pos,
                },
            ));
        }
        paths.push(Text::read_options(reader, endian, ())?);
    }
    Ok(paths)
}
