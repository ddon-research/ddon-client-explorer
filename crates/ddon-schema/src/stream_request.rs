//! rSoundStreamRequest (`.stqr`): the streamed sounds a resource can play, each naming a
//! stream file, 1,323 loose files on the PC client.
//!
//! `rSoundStreamRequest::load` (`recompilation/src/XFramework/rSoundStreamRequest.cpp:143`)
//! reads the whole file and refuses a magic other than `STQR` or a version other than 2, then
//! follows the offsets of `ReadHeader` (DWARF, `rSoundStreamRequest.h`): `StreamInfoOffset`, an
//! array of `StreamInfo` (a path offset and the stream's format), which an element's
//! `mSrcFileNameTableIndex` indexes; `ElementOffset`, the elements; and the arrays of
//! `rSoundSpeakerSetXml` (`rSoundSpeakerSet.h`): speaker sets, speakers, directional curves
//! and their elements, each linking to the next by an index (-1 for none).
//! `rSoundStreamRequest::save` (line 298) writes them in that order: the header, the stream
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
//! The PC widths are measured on every PC file; the PS4's are DWARF's, the padding before a
//! pointer zeros. An element's fields before its pointers are kept as the file holds them.

#[cfg(test)]
mod tests;

use crate::core::{Ctx, Parsed, Ps4Route, Resource};
use crate::sound_request::{Speaker, SpeakerSet};
use crate::stream::{Reader, Writer};
use crate::{Error, Layout, Text, expect, wide};
use serde::{Deserialize, Serialize};

/// `NativeFileMagic`, `STQR`.
pub const MAGIC: u32 = 0x5251_5453;
/// `NativeFileVersion`.
pub const VERSION: u32 = 2;
/// `Element` up to its pointers: `mReqNo` to `mSpeakerSetIndex`.
pub const ELEMENT_HEAD: usize = 0x84;
/// `mSrcFileNameTableIndex`'s offset in an element.
const SOURCE_INDEX_AT: usize = 0x5c;
/// The speaker blocks' alignment from the file's start.
const ALIGN: usize = 16;

/// A stream request file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SoundStreamRequest {
    pub streams: Vec<StreamInfo>,
    pub elements: Vec<StreamElement>,
    pub speaker_sets: Vec<SpeakerSet>,
    pub speakers: Vec<Speaker>,
    pub curves: Vec<DirectionalCurve>,
    pub curve_elements: Vec<CurveElement>,
}

/// `rSoundStreamRequest::StreamInfo`: a stream's path and format.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamInfo {
    /// The path `mPathOffset` points to; `None` where the offset is 0 and the file holds no
    /// path (the request was saved without its source).
    pub path: Option<Text>,
    pub stream_length: u32,
    pub sample_num: u32,
    pub channel_num: u32,
    pub sample_rate: u32,
    pub loop_start: i32,
    pub loop_end: i32,
    /// `mDTIID`: the stream resource's class.
    pub dti_id: u32,
    pub format: u32,
}

/// `rSoundStreamRequest::Element`: its fixed-width fields as the file holds them and its two
/// run-time pointers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamElement {
    /// `mReqNo` to `mSpeakerSetIndex`, [`ELEMENT_HEAD`] bytes.
    #[serde(with = "crate::bytes")]
    pub head: Vec<u8>,
    /// `mpSpeakerSet`, a run-time slot.
    pub speaker_set: u64,
    /// `mpSource`, a run-time slot.
    pub source: u64,
}

impl StreamElement {
    /// `mSrcFileNameTableIndex`: the stream's entry in the stream infos, -1 for none.
    pub fn source_index(&self) -> Option<i32> {
        let bytes = self.head.get(SOURCE_INDEX_AT..SOURCE_INDEX_AT + 4)?;
        bytes.try_into().ok().map(i32::from_le_bytes)
    }
}

/// `rSoundSpeakerSetXml::DirectionalCurve`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DirectionalCurve {
    pub element_num: u32,
    #[serde(with = "crate::float")]
    pub zero_radian_value: f32,
    #[serde(with = "crate::float")]
    pub pi_radian_value: f32,
    /// `mpElement` as the file holds it: the first element's index, -1 for none.
    pub element: i64,
}

/// `rSoundSpeakerSetXml::DirectionalCurveElement`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CurveElement {
    #[serde(with = "crate::float")]
    pub angle: f32,
    #[serde(with = "crate::float")]
    pub value: f32,
}

/// The records' widths in a layout.
struct Widths {
    word: usize,
    header: usize,
    stream: usize,
    element: usize,
    set: usize,
    speaker: usize,
    curve: usize,
}

impl Widths {
    const fn of(layout: Layout) -> Self {
        let word = layout.pointer_width();
        Self {
            word,
            header: 0x20 + 6 * word,
            stream: word + 0x20,
            // The PS4 aligns the pointers to eight bytes.
            element: ELEMENT_HEAD.next_multiple_of(word) + 2 * word,
            set: 8 + word,
            speaker: 24 + word,
            curve: 12usize.next_multiple_of(word) + word,
        }
    }
}

/// Where the layout pass puts each block: the header's six offsets, then the paths and the end.
struct Places {
    streams: usize,
    elements: usize,
    sets: usize,
    speakers: usize,
    curves: usize,
    curve_elements: usize,
    paths: usize,
}

impl Places {
    const fn offsets(&self) -> [usize; 6] {
        [
            self.streams,
            self.elements,
            self.sets,
            self.speakers,
            self.curves,
            self.curve_elements,
        ]
    }
}

impl SoundStreamRequest {
    fn places(&self, widths: &Widths) -> Places {
        let streams = widths.header;
        let elements = streams + widths.stream * self.streams.len();
        let sets = (elements + widths.element * self.elements.len()).next_multiple_of(ALIGN);
        let speakers = sets + widths.set * self.speaker_sets.len();
        let curves = speakers + widths.speaker * self.speakers.len();
        let curve_elements = curves + widths.curve * self.curves.len();
        Places {
            streams,
            elements,
            sets,
            speakers,
            curves,
            curve_elements,
            paths: curve_elements + 8 * self.curve_elements.len(),
        }
    }

    /// Reads a `.stqr` file in `layout`.
    fn read_file(bytes: &[u8], layout: Layout) -> Result<Self, Error> {
        let widths = Widths::of(layout);
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("Magic")?;
        expect("Magic", 0, magic.into(), MAGIC.into())?;
        let version = reader.u32("Version")?;
        expect("Version", 4, version.into(), VERSION.into())?;
        let mut counts = [0; 6];
        for count in &mut counts {
            *count = reader.u32("a ReadHeader count")?;
        }
        let [
            stream_num,
            element_num,
            set_num,
            speaker_num,
            curve_num,
            curve_element_num,
        ] = counts;
        let mut offsets = [(0, 0); 6];
        for offset in &mut offsets {
            *offset = (reader.at(), reader.word(layout, "a ReadHeader offset")?);
        }
        let mut path_offsets = Vec::new();
        let mut streams = Vec::new();
        for _ in 0..stream_num {
            path_offsets.push((reader.at(), reader.word(layout, "StreamInfo::mPathOffset")?));
            streams.push(read_stream(&mut reader)?);
        }
        let elements = (0..element_num)
            .map(|_| read_element(&mut reader, layout, &widths))
            .collect::<Result<Vec<_>, _>>()?;
        let padding_to = reader.at().next_multiple_of(ALIGN);
        reader.zeros(
            padding_to - reader.at(),
            "the padding before the speaker sets",
        )?;
        let speaker_sets = (0..set_num)
            .map(|_| read_set(&mut reader, layout))
            .collect::<Result<Vec<_>, _>>()?;
        let speakers = (0..speaker_num)
            .map(|_| read_speaker(&mut reader, layout))
            .collect::<Result<Vec<_>, _>>()?;
        let curves = (0..curve_num)
            .map(|_| read_curve(&mut reader, layout, &widths))
            .collect::<Result<Vec<_>, _>>()?;
        let curve_elements = (0..curve_element_num)
            .map(|_| {
                Ok(CurveElement {
                    angle: reader.f32("DirectionalCurveElement::mAngle")?,
                    value: reader.f32("DirectionalCurveElement::mValue")?,
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        for ((at, offset), stream) in path_offsets.into_iter().zip(&mut streams) {
            if offset != 0 {
                expect("StreamInfo::mPathOffset", at, offset, wide(reader.at()))?;
                stream.path = Some(Text::from(reader.cstring("a stream's path")?));
            }
        }
        reader.finish()?;
        let request = Self {
            streams,
            elements,
            speaker_sets,
            speakers,
            curves,
            curve_elements,
        };
        let places = request.places(&widths);
        for ((at, found), expected) in offsets.into_iter().zip(places.offsets()) {
            expect("a ReadHeader offset", at, found, wide(expected))?;
        }
        Ok(request)
    }

    /// Writes the request in `layout`, its counts, offsets and padding computed.
    fn write_file(&self, layout: Layout) -> Result<Vec<u8>, Error> {
        if self
            .elements
            .iter()
            .any(|element| element.head.len() != ELEMENT_HEAD)
        {
            return Err(Error::Invalid {
                what: "an element's head",
                why: "it is not Element's 0x84 bytes before mpSpeakerSet",
            });
        }
        let widths = Widths::of(layout);
        let places = self.places(&widths);
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u32(VERSION);
        let counts = [
            (self.streams.len(), "numStream"),
            (self.elements.len(), "numElement"),
            (self.speaker_sets.len(), "numSpeakerSet"),
            (self.speakers.len(), "numSpeaker"),
            (self.curves.len(), "numDirectionalCurve"),
            (self.curve_elements.len(), "numDirectionalCurveElement"),
        ];
        for (count, what) in counts {
            writer.u32(Writer::len32(count, what)?);
        }
        for offset in places.offsets() {
            writer.word(wide(offset), layout, "a ReadHeader offset")?;
        }
        let mut path = places.paths;
        for stream in &self.streams {
            let offset = match &stream.path {
                Some(text) => {
                    let at = path;
                    path += text.as_bytes().len() + 1;
                    at
                }
                None => 0,
            };
            writer.word(wide(offset), layout, "StreamInfo::mPathOffset")?;
            writer.u32(stream.stream_length);
            writer.u32(stream.sample_num);
            writer.u32(stream.channel_num);
            writer.u32(stream.sample_rate);
            writer.u32(unsigned(stream.loop_start));
            writer.u32(unsigned(stream.loop_end));
            writer.u32(stream.dti_id);
            writer.u32(stream.format);
        }
        for element in &self.elements {
            writer.bytes.extend_from_slice(&element.head);
            writer.zeros(widths.element - 2 * widths.word - ELEMENT_HEAD);
            writer.word(element.speaker_set, layout, "Element::mpSpeakerSet")?;
            writer.word(element.source, layout, "Element::mpSource")?;
        }
        writer.zeros(places.sets - writer.bytes.len());
        self.write_speakers(&mut writer, layout, &widths)?;
        for element in &self.curve_elements {
            writer.f32(element.angle);
            writer.f32(element.value);
        }
        for path in self
            .streams
            .iter()
            .filter_map(|stream| stream.path.as_ref())
        {
            writer.cstring(path.as_bytes(), "a stream's path")?;
        }
        Ok(writer.bytes)
    }

    /// The speaker sets, the speakers and the directional curves.
    fn write_speakers(
        &self,
        writer: &mut Writer,
        layout: Layout,
        widths: &Widths,
    ) -> Result<(), Error> {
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
        for curve in &self.curves {
            writer.u32(curve.element_num);
            writer.f32(curve.zero_radian_value);
            writer.f32(curve.pi_radian_value);
            writer.zeros(widths.curve - widths.word - 12);
            writer.signed_word(curve.element, layout, "DirectionalCurve::mpElement")?;
        }
        Ok(())
    }
}

/// A `StreamInfo` after its path offset; its path comes from the end of the file.
fn read_stream(reader: &mut Reader<'_>) -> Result<StreamInfo, Error> {
    Ok(StreamInfo {
        path: None,
        stream_length: reader.u32("StreamInfo::mStreamLength")?,
        sample_num: reader.u32("StreamInfo::mSampleNum")?,
        channel_num: reader.u32("StreamInfo::mChannelNum")?,
        sample_rate: reader.u32("StreamInfo::mSampleRate")?,
        loop_start: signed(reader.u32("StreamInfo::mLoopStart")?),
        loop_end: signed(reader.u32("StreamInfo::mLoopEnd")?),
        dti_id: reader.u32("StreamInfo::mDTIID")?,
        format: reader.u32("StreamInfo::mFormat")?,
    })
}

fn read_element(
    reader: &mut Reader<'_>,
    layout: Layout,
    widths: &Widths,
) -> Result<StreamElement, Error> {
    let head = reader.take(ELEMENT_HEAD, "Element")?.to_vec();
    reader.zeros(
        widths.element - 2 * widths.word - ELEMENT_HEAD,
        "the padding before Element::mpSpeakerSet",
    )?;
    Ok(StreamElement {
        head,
        speaker_set: reader.word(layout, "Element::mpSpeakerSet")?,
        source: reader.word(layout, "Element::mpSource")?,
    })
}

fn read_set(reader: &mut Reader<'_>, layout: Layout) -> Result<SpeakerSet, Error> {
    Ok(SpeakerSet {
        coordinate: reader.u32("SpeakerSet::mCoordinate")?,
        speaker_num: reader.u32("SpeakerSet::mSpeakerNum")?,
        speaker: reader.signed_word(layout, "SpeakerSet::mpSpeaker")?,
    })
}

fn read_speaker(reader: &mut Reader<'_>, layout: Layout) -> Result<Speaker, Error> {
    let mut position = [0.0; 3];
    let mut orientation = [0.0; 3];
    for float in position.iter_mut().chain(&mut orientation) {
        *float = reader.f32("Speaker")?;
    }
    Ok(Speaker {
        position,
        orientation,
        directional_curve: reader.signed_word(layout, "Speaker::mpDirectionalCurve")?,
    })
}

fn read_curve(
    reader: &mut Reader<'_>,
    layout: Layout,
    widths: &Widths,
) -> Result<DirectionalCurve, Error> {
    let element_num = reader.u32("DirectionalCurve::mElementNum")?;
    let zero_radian_value = reader.f32("DirectionalCurve::mZeroRadianValue")?;
    let pi_radian_value = reader.f32("DirectionalCurve::mPiRadianValue")?;
    reader.zeros(
        widths.curve - widths.word - 12,
        "the padding before DirectionalCurve::mpElement",
    )?;
    Ok(DirectionalCurve {
        element_num,
        zero_radian_value,
        pi_radian_value,
        element: reader.signed_word(layout, "DirectionalCurve::mpElement")?,
    })
}

/// An `s32` field read as its four bytes.
const fn signed(value: u32) -> i32 {
    i32::from_le_bytes(value.to_le_bytes())
}

/// An `s32` field written as its four bytes.
const fn unsigned(value: i32) -> u32 {
    u32::from_le_bytes(value.to_le_bytes())
}

impl Resource for SoundStreamRequest {
    const CLASS: &'static str = "rSoundStreamRequest";
    const EXTENSION: &'static str = "stqr";
    const PS4: Ps4Route = Ps4Route::Direct;
    const SEASON2_VERSION: Option<u32> = Some(VERSION);

    fn parse(bytes: &[u8], ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_file(bytes, ctx.layout)?, bytes))
    }

    fn emit(&self, ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_file(ctx.layout)
    }
}
