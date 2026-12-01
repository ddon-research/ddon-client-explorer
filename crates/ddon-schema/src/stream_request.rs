//! rSoundStreamRequest (`.stqr`): the streamed sounds a resource can play, each naming a
//! stream file, 1,323 loose files on the PC client.
//!
//! `rSoundStreamRequest::load` reads the whole file and refuses a magic other than `STQR` or
//! a version other than 2 (the season 2 build's), then follows the offsets of `ReadHeader`
//! (`rSoundStreamRequest.h`): `StreamInfoOffset`, an array of `StreamInfo` (a path offset and
//! the stream's format), which an element's `mSrcFileNameTableIndex` indexes; `ElementOffset`,
//! the elements; and the arrays of `rSoundSpeakerSetXml` (`rSoundSpeakerSet.h`): speaker sets,
//! speakers, directional curves and their elements, each linking to the next by an index (-1
//! for none). `rSoundStreamRequest::save` writes them in that order: the header, the stream
//! infos, the elements, zeros to 16 bytes, the speaker sets, the speakers, the curves, the
//! curve elements and the paths.
//!
//! It is [`crate::sound_request`]'s sibling: the same speaker sets and speakers, an element of
//! fixed-width fields with two run-time pointers, and pointer-wide header offsets:
//!
//! | record | PC | PS4 |
//! |---|---|---|
//! | `ReadHeader` | 8 `u32`, 6 `u32` offsets (0x38) | 8 `u32`, 6 `u64` offsets (0x50) |
//! | `StreamInfo` | 0x24: `mPathOffset` a `u32` | 0x28: a `u64` |
//! | `Element` | 0x8c: `mpSpeakerSet` +0x84, `mpSource` +0x88 | 0x98: +0x88, +0x90 |
//! | `SpeakerSet`, `Speaker` | 12, 28 | 16, 32 |
//! | `DirectionalCurve` | 16: `mpElement` +0xc | 0x18: +0x10 |
//!
//! The PS4 aligns each pointer to 8 bytes, its padding zeros. The header's offsets and each
//! path's offset follow from the blocks, so the reader checks each against where its block
//! lies and the writer computes them.

use crate::core::{
    Align, Computed, Ctx, FieldTable, Place, Placed, Ps4Route, Ps4Zeros, Ranged, Rest, SignedWord,
    Word, count, index_in, position, refused, resource, write_checked, write_ranged,
};
use crate::sound_request::{Speaker, SpeakerSet, speaker_check};
use crate::{Error, Text};
use binrw::{BinRead, BinResult, binrw};
use serde::{Deserialize, Serialize};

/// `Element` up to its pointers: `mReqNo` to `mSpeakerSetIndex`.
const ELEMENT_HEAD: usize = 0x84;
/// Where `ReadHeader`'s offsets start.
const OFFSETS_AT: u64 = 0x20;
/// The speaker blocks' alignment from the file's start.
const ALIGN: usize = 16;

/// A stream request file: `Magic`, then the version that selects its layout.
#[resource(
    class = "rSoundStreamRequest",
    ext = "stqr",
    magic = 0x5251_5453_u32,
    ps4 = Ps4Route::Direct,
    season2 = V2
)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FieldTable)]
#[field_table(record = "ReadHeader", magic = "Magic", version = "Version")]
pub enum SoundStreamRequest {
    /// `NativeFileVersion`, the version the season 2 build loads.
    #[brw(magic = 2u32)]
    V2(#[brw(args_raw = ctx)] StreamRequest),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 2's header after `Version`, and its blocks; the streams' paths last.
#[derive(FieldTable)]
#[field_table(record = "ReadHeader")]
#[binrw]
#[brw(little, import_raw(ctx: Ctx))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StreamRequest {
    #[field(name = "numStream")]
    #[br(temp)]
    #[bw(try_calc = count(streams.len(), "numStream"))]
    stream_num: u32,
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
    #[field(name = "numDirectionalCurve")]
    #[br(temp)]
    #[bw(try_calc = count(curves.len(), "numDirectionalCurve"))]
    curve_num: u32,
    #[field(name = "numDirectionalCurveElement")]
    #[br(temp)]
    #[bw(try_calc = count(curve_elements.len(), "numDirectionalCurveElement"))]
    curve_element_num: u32,
    #[field(name = "StreamInfoOffset")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(places(ctx, self).offsets[0], ctx))]
    streams_offset: Computed<Word>,
    #[field(name = "ElementOffset")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(places(ctx, self).offsets[1], ctx))]
    elements_offset: Computed<Word>,
    #[field(name = "SpeakerSetOffset")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(places(ctx, self).offsets[2], ctx))]
    sets_offset: Computed<Word>,
    #[field(name = "SpeakerOffset")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(places(ctx, self).offsets[3], ctx))]
    speakers_offset: Computed<Word>,
    #[field(name = "DirectionalCurveOffset")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(places(ctx, self).offsets[4], ctx))]
    curves_offset: Computed<Word>,
    #[field(name = "DirectionalCurveElementOffset")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(places(ctx, self).offsets[5], ctx))]
    curve_elements_offset: Computed<Word>,
    #[field(skip)]
    #[br(temp, args_raw = place(ctx, 0, streams_offset))]
    #[bw(calc = Placed)]
    streams_at: Placed,
    /// The stream infos as the file holds them, each path as its offset.
    #[field(
        name = "stream infos",
        kind = "StreamInfo[numStream]",
        elements = "StreamRecord"
    )]
    #[br(temp, count = stream_num, args { inner: ctx })]
    #[bw(calc = stream_records(ctx, self))]
    records: Vec<Computed<StreamRecord>>,
    #[field(skip)]
    #[br(temp, args_raw = place(ctx, 1, elements_offset))]
    #[bw(calc = Placed)]
    elements_at: Placed,
    #[field(name = "mpElement", kind = "Element[numElement]", elements)]
    #[br(count = element_num, args { inner: ctx })]
    #[bw(write_with = write_checked, args(ctx, |at, element: &StreamElement| {
        index_in(
            || format!("element {at}"),
            "mSrcFileNameTableIndex",
            element.src_file_name_table_index.into(),
            streams.len(),
        )?;
        index_in(
            || format!("element {at}"),
            "mSpeakerSetIndex",
            element.speaker_set_index.into(),
            speaker_sets.len(),
        )
    }))]
    pub elements: Vec<StreamElement>,
    #[field(name = "padding")]
    #[br(temp)]
    #[bw(calc = Align)]
    align: Align<16>,
    #[field(skip)]
    #[br(temp, args_raw = place(ctx, 2, sets_offset))]
    #[bw(calc = Placed)]
    sets_at: Placed,
    #[field(name = "mpSpeakerSets", kind = "SpeakerSet[numSpeakerSet]", elements)]
    #[br(count = set_num, args { inner: ctx })]
    #[bw(write_with = write_ranged, args(ctx, speakers.len()))]
    pub speaker_sets: Vec<SpeakerSet>,
    #[field(skip)]
    #[br(temp, args_raw = place(ctx, 3, speakers_offset))]
    #[bw(calc = Placed)]
    speakers_at: Placed,
    #[field(name = "mpSpeakers", kind = "Speaker[numSpeaker]", elements)]
    #[br(count = speaker_num, args { inner: ctx })]
    #[bw(write_with = write_checked, args(ctx, speaker_check(curves.len())))]
    pub speakers: Vec<Speaker>,
    #[field(skip)]
    #[br(temp, args_raw = place(ctx, 4, curves_offset))]
    #[bw(calc = Placed)]
    curves_at: Placed,
    #[field(
        name = "mpDirectionalCurves",
        kind = "DirectionalCurve[numDirectionalCurve]",
        elements
    )]
    #[br(count = curve_num, args { inner: ctx })]
    #[bw(write_with = write_ranged, args(ctx, curve_elements.len()))]
    pub curves: Vec<DirectionalCurve>,
    #[field(skip)]
    #[br(temp, args_raw = place(ctx, 5, curve_elements_offset))]
    #[bw(calc = Placed)]
    curve_elements_at: Placed,
    #[field(
        name = "mpDirectionalCurveElements",
        kind = "DirectionalCurveElement[numDirectionalCurveElement]",
        elements
    )]
    #[br(count = curve_element_num)]
    pub curve_elements: Vec<CurveElement>,
    /// The streams: each one's format, and its path, which the file holds here at the end.
    #[field(name = "paths", kind = "string[]")]
    #[br(parse_with = read_streams, args(ctx, streams_offset, &records))]
    #[bw(map = |streams: &Vec<StreamInfo>| paths(streams))]
    pub streams: Vec<StreamInfo>,
}

/// `rSoundStreamRequest::StreamInfo` as the file holds it: the path's offset, then the format.
#[derive(FieldTable)]
#[field_table(record = "StreamInfo")]
#[binrw]
#[brw(little, import_raw(ctx: Ctx))]
#[derive(Clone, Debug, PartialEq, Eq)]
struct StreamRecord {
    /// The path's offset, 0 for none.
    #[field(name = "mPathOffset")]
    #[brw(args_raw = ctx)]
    path_offset: Word,
    #[field(record)]
    format: StreamFormat,
}

/// A stream: its path and its format.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamInfo {
    /// The path `mPathOffset` points to; `None` where the offset is 0 and the file holds no
    /// path (the request was saved without its source).
    pub path: Option<Text>,
    pub format: StreamFormat,
}

/// `StreamInfo` after `mPathOffset`.
#[derive(FieldTable)]
#[field_table(record = "StreamInfo")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamFormat {
    #[field(name = "mStreamLength")]
    pub stream_length: u32,
    #[field(name = "mSampleNum")]
    pub sample_num: u32,
    #[field(name = "mChannelNum")]
    pub channel_num: u32,
    #[field(name = "mSampleRate")]
    pub sample_rate: u32,
    #[field(name = "mLoopStart")]
    pub loop_start: i32,
    #[field(name = "mLoopEnd")]
    pub loop_end: i32,
    /// `mDTIID`: the stream resource's class.
    #[field(name = "mDTIID")]
    pub dti_id: u32,
    #[field(name = "mFormat")]
    pub format: u32,
}

/// `rSoundStreamRequest::Element`: its fixed-width fields as the file holds them and its two
/// run-time pointers.
#[derive(FieldTable)]
#[field_table(record = "Element")]
#[binrw]
#[brw(little, import_raw(ctx: Ctx))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StreamElement {
    #[field(name = "mReqNo")]
    pub req_no: u16,
    #[field(name = "pad_0")]
    pub pad_0: i16,
    #[field(name = "mCategory")]
    pub category: u32,
    #[field(name = "mCommand")]
    pub command: u32,
    #[field(name = "mReadType")]
    pub read_type: u32,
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
    #[field(name = "mPan")]
    pub pan: i16,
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
    #[field(name = "mTime")]
    pub time: u32,
    #[field(name = "mKillTime")]
    pub kill_time: u32,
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
    /// The stream's entry in the stream infos, -1 for none.
    #[field(name = "mSrcFileNameTableIndex")]
    pub src_file_name_table_index: i32,
    #[field(name = "mDiskLocation")]
    pub disk_location: u32,
    #[field(name = "mLFESend")]
    #[serde(with = "crate::float")]
    pub lfe_send: f32,
    #[field(name = "mCenterVolume")]
    pub center_volume: u32,
    #[field(name = "mLFECurveID")]
    pub lfe_curve_id: i32,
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
    #[field(name = "padding")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Ps4Zeros, ctx))]
    pad: Computed<Ps4Zeros<4>>,
    /// `mpSpeakerSet`, a run-time slot.
    #[field(name = "mpSpeakerSet")]
    #[brw(args_raw = ctx)]
    pub speaker_set: Word,
    /// `mpSource`, a run-time slot.
    #[field(name = "mpSource")]
    #[brw(args_raw = ctx)]
    pub source: Word,
}

/// `rSoundSpeakerSetXml::DirectionalCurve`.
#[derive(FieldTable)]
#[field_table(record = "DirectionalCurve")]
#[binrw]
#[brw(little, import_raw(ctx: Ctx))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DirectionalCurve {
    #[field(name = "mElementNum")]
    pub element_num: u32,
    #[field(name = "mZeroRadianValue")]
    #[serde(with = "crate::float")]
    pub zero_radian_value: f32,
    #[field(name = "mPiRadianValue")]
    #[serde(with = "crate::float")]
    pub pi_radian_value: f32,
    #[field(name = "padding")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Ps4Zeros, ctx))]
    pad: Computed<Ps4Zeros<4>>,
    #[field(name = "mpElement")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(element.unwrap_or(SignedWord(-1)), ctx))]
    first: Computed<SignedWord>,
    /// `mpElement` as the file holds it: the first element's index, where the curve before it
    /// ends, -1 for none. Left out, the writer computes it.
    #[field(skip)]
    #[br(calc = Some(first.value))]
    #[bw(ignore)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<SignedWord>,
}

impl Ranged for DirectionalCurve {
    const RECORD: &'static str = "directional curve";
    const FIELD: &'static str = "mpElement";
    type First = SignedWord;

    fn count(&self) -> u64 {
        self.element_num.into()
    }

    fn first(&self) -> Option<SignedWord> {
        self.element
    }

    fn encode(start: u64, count: u64) -> SignedWord {
        SpeakerSet::encode(start, count)
    }

    fn with_first(&self, first: SignedWord) -> Self {
        Self {
            element: Some(first),
            ..*self
        }
    }
}

/// `rSoundSpeakerSetXml::DirectionalCurveElement`.
#[derive(FieldTable)]
#[field_table(record = "DirectionalCurveElement")]
#[binrw]
#[brw(little)]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CurveElement {
    #[field(name = "mAngle")]
    #[serde(with = "crate::float")]
    pub angle: f32,
    #[field(name = "mValue")]
    #[serde(with = "crate::float")]
    pub value: f32,
}

/// Where the layout pass puts each block: the header's six offsets, then the paths.
struct Places {
    offsets: [Word; 6],
    paths: usize,
}

/// A file offset as a pointer-width word.
fn word(at: usize) -> Word {
    Word(u64::try_from(at).unwrap_or(u64::MAX))
}

fn places(ctx: Ctx, request: &StreamRequest) -> Places {
    let width = ctx.pointer_width();
    // The PS4 pads a pointer after four bytes to eight.
    let pad = width.saturating_sub(4);
    let streams = 0x20 + 6 * width;
    let elements = streams + (width + 0x20) * request.streams.len();
    let element = ELEMENT_HEAD + pad + 2 * width;
    let sets = (elements + element * request.elements.len()).next_multiple_of(ALIGN);
    let speakers = sets + (8 + width) * request.speaker_sets.len();
    let curves = speakers + (24 + width) * request.speakers.len();
    let curve_elements = curves + (12 + pad + width) * request.curves.len();
    Places {
        offsets: [streams, elements, sets, speakers, curves, curve_elements].map(word),
        paths: curve_elements + 8 * request.curve_elements.len(),
    }
}

/// Header offset `index` as a [`Place`].
fn place(ctx: Ctx, index: u64, offset: Computed<Word>) -> Place {
    let width = u64::try_from(ctx.pointer_width()).unwrap_or(8);
    Place {
        offset: offset.value.0,
        at: OFFSETS_AT + index * width,
        what: "a ReadHeader offset",
    }
}

/// The stream infos as the writer computes them: each path's offset, the paths one after
/// another at the end, 0 for a stream without one.
fn stream_records(ctx: Ctx, request: &StreamRequest) -> Vec<Computed<StreamRecord>> {
    let mut path = places(ctx, request).paths;
    let mut records = Vec::with_capacity(request.streams.len());
    for stream in &request.streams {
        let offset = match &stream.path {
            Some(text) => {
                let at = path;
                path += text.as_bytes().len() + 1;
                at
            }
            None => 0,
        };
        let record = StreamRecord {
            path_offset: word(offset),
            format: stream.format.clone(),
        };
        records.push(Computed::new(record, ctx));
    }
    records
}

/// The streams: each record's format, and the path at its offset, the paths in order; the
/// records lie from `records_at`.
#[binrw::parser(reader, endian)]
fn read_streams(
    ctx: Ctx,
    records_at: Computed<Word>,
    records: &[Computed<StreamRecord>],
) -> BinResult<Vec<StreamInfo>> {
    let record_width = u64::try_from(ctx.pointer_width() + 0x20).unwrap_or(u64::MAX);
    let mut streams = Vec::with_capacity(records.len());
    for (index, Computed { value: record, .. }) in (0u64..).zip(records) {
        let path = match record.path_offset.0 {
            0 => None,
            offset => {
                let pos = position(reader)?;
                if offset != pos {
                    let entry = records_at.value.0 + index * record_width;
                    return Err(refused(
                        entry,
                        Error::Unexpected {
                            what: "StreamInfo::mPathOffset",
                            at: usize::try_from(entry).unwrap_or(usize::MAX),
                            found: offset,
                            expected: pos,
                        },
                    ));
                }
                Some(Text::read_options(reader, endian, ())?)
            }
        };
        streams.push(StreamInfo {
            path,
            format: record.format.clone(),
        });
    }
    Ok(streams)
}

/// The paths the file holds at its end: each stream's that has one, in order.
fn paths(streams: &[StreamInfo]) -> Vec<Text> {
    streams
        .iter()
        .filter_map(|stream| stream.path.clone())
        .collect()
}
