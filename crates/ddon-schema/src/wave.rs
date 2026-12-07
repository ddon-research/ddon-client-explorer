//! rSoundSourceMSADPCM (`.xsew`): the PC client's sound waves, 90,483 loose files, each a RIFF
//! WAVE file in Microsoft ADPCM.
//!
//! The PS4 build has no such class (its waves are ATRAC9, `rSoundSourceAT9`), so there is no
//! `load` to cite: the layout is the documented RIFF format (Microsoft, *Multimedia Programming
//! Interface and Data Specifications 1.0*, 1991, "RIFF" and the `smpl` chunk; `mmreg.h`'s
//! `ADPCMWAVEFORMAT` for the `fmt ` chunk) and the client docs' class page
//! (`reference/resource-classes/sound/rSoundSourceMSADPCM.md`). A file is the `RIFF` tag, the
//! size of what follows it, the form type `WAVE`, then chunks: a four-byte id, the data's size
//! and the data, padded with a zero byte to an even length. The format has no version.
//!
//! Every PC file holds `fmt `, `data` and `smpl` inside the RIFF size, then two chunks after
//! it, `tIME` and `ver.`, 28 bytes the RIFF size does not count: the model keeps both lists.
//!
//! Each chunk is read by its id ([`Chunk`]): `fmt ` as `ADPCMWAVEFORMAT` ([`Format`]), `data`
//! as its bytes, `smpl` as the sampler chunk ([`Sampler`]), `tIME` and `ver.` as the one body
//! every PC file holds ([`TIME`], [`VERSION`]). A chunk of another id, or whose body is not of
//! its id's layout, is kept as its bytes ([`Chunk::Unknown`]), so every file reads and writes
//! back the same. The writer computes every size, count and pad. Declared here rather than
//! through a RIFF crate: none refuses what a byte-for-byte round trip cannot give back (a size
//! that is not the file's, a pad byte that is not zero).

use crate::Error;
use crate::core::model;
use crate::core::{
    FieldTable, Magic, Ps4Route, Zeros, count, position, refused, resource, stream_end,
};
use binrw::{BinRead, BinResult, BinWrite, binrw};
use std::borrow::Cow;
use std::io::Cursor;

/// `RIFF`.
pub const RIFF: [u8; 4] = *b"RIFF";
/// The form type, `WAVE`.
pub const WAVE: [u8; 4] = *b"WAVE";
/// [`RIFF`] and [`WAVE`] as the little-endian words the file holds.
const RIFF_WORD: u32 = u32::from_le_bytes(RIFF);
const WAVE_WORD: u32 = u32::from_le_bytes(WAVE);

/// `WAVE_FORMAT_ADPCM` (`mmreg.h`), the format tag [`Format`] reads.
pub const FORMAT_ADPCM: u16 = 2;
/// The `tIME` chunk's body in every one of the PC client's 90,483 files.
pub const TIME: [u8; 8] = [0x0f, 0x27, 0x0c, 0x1f, 0x17, 0x3b, 0x3b, 0x00];
/// The `ver.` chunk's body in every one of the PC client's 90,483 files: the word 1.
pub const VERSION: [u8; 4] = [1, 0, 0, 0];

/// A RIFF WAVE file: its chunks, in order, and those after the RIFF size.
#[resource(class = "rSoundSourceMSADPCM", ext = "xsew", ps4 = Ps4Route::Same)]
#[derive(FieldTable)]
#[field_table(record = "RIFF")]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wave {
    #[field(name = "ckID", kind = "char[4]")]
    #[br(temp)]
    #[bw(calc = Magic)]
    tag: Magic<RIFF_WORD>,
    #[field(name = "ckSize")]
    #[br(temp)]
    #[bw(try_calc = riff_size(chunks))]
    size: u32,
    #[field(name = "formType", kind = "char[4]")]
    #[br(temp)]
    #[bw(calc = Magic)]
    form: Magic<WAVE_WORD>,
    /// The chunks the RIFF size counts.
    // On one line: binrw's error context quotes a field's attributes by line.
    #[rustfmt::skip]
    #[field(name = "chunks", kind = "chunk[]", elements = "RawChunk, Format, Sampler")]
    #[br(parse_with = read_chunks, args(Some(size)))]
    #[bw(write_with = write_chunks)]
    pub chunks: Vec<Chunk>,
    /// The chunks after it (`tIME`, `ver.`), which the RIFF size leaves out.
    #[field(name = "trailer", kind = "chunk[]")]
    #[br(parse_with = read_chunks, args(None))]
    #[bw(write_with = write_chunks)]
    pub trailer: Vec<Chunk>,
}

/// One chunk as the file holds it: its id, its size and its body, then a zero pad byte when
/// the size is odd.
#[derive(FieldTable)]
#[field_table(record = "chunk")]
#[binrw]
#[brw(little)]
struct RawChunk {
    #[field(name = "ckID", kind = "char[4]")]
    id: [u8; 4],
    #[field(name = "ckSize")]
    #[br(temp)]
    #[bw(try_calc = count(data.len(), "a chunk size"))]
    size: u32,
    #[field(name = "ckData", kind = "u8[ckSize], padded to even")]
    #[br(count = size)]
    data: Vec<u8>,
    #[field(skip)]
    #[br(temp, if(size % 2 == 1))]
    #[bw(calc = (data.len() % 2 == 1).then_some(Zeros))]
    pad: Option<Zeros<1>>,
}

/// One chunk, read by its id.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chunk {
    /// `fmt `: the wave's format.
    Format(Format),
    /// `data`: the encoded samples.
    Data {
        /// The bytes, the samples `sound import` encodes from a WAV or FLAC file.
        #[serde(with = "crate::bytes")]
        #[schemars(extend("x-edit" = {"kind": "payload", "route": "sound import"}))]
        bytes: Vec<u8>,
    },
    /// `smpl`: the sampler's note and loops.
    Sampler(Sampler),
    /// `tIME`, whose body is [`TIME`]: the writer gives it whatever the document holds.
    Time,
    /// `ver.`, whose body is [`VERSION`]: the writer gives it whatever the document holds.
    Version,
    /// A chunk of an id with no layout here, or whose body is not its id's layout: its id and
    /// its bytes. No PC client file holds one.
    Unknown {
        /// The id, a four-character code as text.
        #[serde(with = "crate::four_cc")]
        id: [u8; 4],
        /// The body, without the pad byte.
        #[serde(with = "crate::bytes")]
        data: Vec<u8>,
    },
}

/// The `fmt ` chunk of a Microsoft ADPCM wave, `ADPCMWAVEFORMAT` (`mmreg.h`): `WAVEFORMATEX`,
/// then the samples per block and the coefficient pairs. Every PC client file's is 50 bytes:
/// tag 2, 4 bits a sample, the seven standard pairs.
#[derive(FieldTable)]
#[field_table(record = "ADPCMWAVEFORMAT")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Format {
    /// `wFormatTag`, [`FORMAT_ADPCM`].
    #[field(name = "wFormatTag")]
    #[br(assert(format_tag == FORMAT_ADPCM))]
    pub format_tag: u16,
    /// `nChannels`.
    #[field(name = "nChannels")]
    pub channels: u16,
    /// `nSamplesPerSec`, the frames per second.
    #[field(name = "nSamplesPerSec")]
    pub samples_per_sec: u32,
    /// `nAvgBytesPerSec`.
    #[field(name = "nAvgBytesPerSec")]
    pub avg_bytes_per_sec: u32,
    /// `nBlockAlign`, the bytes of a block.
    #[field(name = "nBlockAlign")]
    pub block_align: u16,
    /// `wBitsPerSample`.
    #[field(name = "wBitsPerSample")]
    pub bits_per_sample: u16,
    #[field(name = "cbSize")]
    #[br(temp)]
    #[bw(try_calc = extra_size(coefficients.len()))]
    extra: u16,
    /// `wSamplesPerBlock`, the frames of a block.
    #[field(name = "wSamplesPerBlock")]
    pub samples_per_block: u16,
    #[field(name = "wNumCoef")]
    #[br(temp, assert(Ok(extra) == extra_size(usize::from(coefficient_count))))]
    #[bw(try_calc = count(coefficients.len(), "wNumCoef"))]
    coefficient_count: u16,
    /// `aCoef`, the coefficient pairs.
    #[field(name = "aCoef", kind = "ADPCMCOEFSET[wNumCoef]", elements)]
    #[br(count = coefficient_count)]
    pub coefficients: Vec<Coefficient>,
}

/// `ADPCMCOEFSET` (`mmreg.h`): one coefficient pair.
#[derive(FieldTable)]
#[field_table(record = "ADPCMCOEFSET")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coefficient {
    /// `iCoef1`.
    #[field(name = "iCoef1")]
    pub first: i16,
    /// `iCoef2`.
    #[field(name = "iCoef2")]
    pub second: i16,
}

/// The `smpl` chunk (*Multimedia Programming Interface and Data Specifications 1.0*'s sampler
/// chunk): the sampler's fields, then its loops. Every PC client file's is 60 bytes: one loop,
/// no sampler data, and a sample period of 10⁹ ÷ `nSamplesPerSec` rounded down.
#[derive(FieldTable)]
#[field_table(record = "smpl")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sampler {
    /// `dwManufacturer`.
    #[field(name = "dwManufacturer")]
    pub manufacturer: u32,
    /// `dwProduct`.
    #[field(name = "dwProduct")]
    pub product: u32,
    /// `dwSamplePeriod`, a sample's nanoseconds.
    #[field(name = "dwSamplePeriod")]
    pub sample_period: u32,
    /// `dwMIDIUnityNote`.
    #[field(name = "dwMIDIUnityNote")]
    pub midi_unity_note: u32,
    /// `dwMIDIPitchFraction`.
    #[field(name = "dwMIDIPitchFraction")]
    pub midi_pitch_fraction: u32,
    /// `dwSMPTEFormat`.
    #[field(name = "dwSMPTEFormat")]
    pub smpte_format: u32,
    /// `dwSMPTEOffset`.
    #[field(name = "dwSMPTEOffset")]
    pub smpte_offset: u32,
    #[field(name = "cSampleLoops")]
    #[br(temp)]
    #[bw(try_calc = count(loops.len(), "cSampleLoops"))]
    loop_count: u32,
    /// `cbSamplerData`: zero, since the sampler data's layout is the manufacturer's; a chunk
    /// with sampler data is kept as its bytes.
    #[field(name = "cbSamplerData")]
    #[br(temp, assert(sampler_data == 0))]
    #[bw(calc = 0)]
    sampler_data: u32,
    /// The loops.
    #[field(name = "Loops", kind = "sample-loop[cSampleLoops]", elements)]
    #[br(count = loop_count)]
    pub loops: Vec<SampleLoop>,
}

/// One of a `smpl` chunk's loops, in frames of the `data` chunk's samples.
#[derive(FieldTable)]
#[field_table(record = "sample-loop")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SampleLoop {
    /// `dwIdentifier`, the cue point's id.
    #[field(name = "dwIdentifier")]
    pub cue_point_id: u32,
    /// `dwType`: 0 forward, 1 alternating, 2 backward.
    #[field(name = "dwType")]
    pub loop_type: u32,
    /// `dwStart`, the loop's first frame.
    #[field(name = "dwStart")]
    pub start: u32,
    /// `dwEnd`, the loop's last frame.
    #[field(name = "dwEnd")]
    pub end: u32,
    /// `dwFraction`.
    #[field(name = "dwFraction")]
    pub fraction: u32,
    /// `dwPlayCount`, 0 for a loop without end.
    #[field(name = "dwPlayCount")]
    pub play_count: u32,
}

impl Wave {
    /// The chunk with `id`, the first if there are several.
    pub fn chunk(&self, id: [u8; 4]) -> Option<&Chunk> {
        self.chunks.iter().find(|chunk| chunk.id() == id)
    }

    /// The `data` chunk's bytes, the first if there are several.
    pub fn data(&self) -> Option<&[u8]> {
        self.chunks.iter().find_map(|chunk| match chunk {
            Chunk::Data { bytes } => Some(bytes.as_slice()),
            _ => None,
        })
    }
}

impl Chunk {
    /// The chunk of `id` whose body is `body`: read by its id's layout, or kept as its bytes
    /// where it has none or `body` is not one, so that it writes back as `body`.
    pub fn read(id: [u8; 4], body: Vec<u8>) -> Self {
        let typed = match &id {
            b"fmt " => exactly(&body).map(Self::Format),
            b"data" => return Self::Data { bytes: body },
            b"smpl" => exactly(&body).map(Self::Sampler),
            b"tIME" => (body == TIME).then_some(Self::Time),
            b"ver." => (body == VERSION).then_some(Self::Version),
            _ => None,
        };
        typed.unwrap_or(Self::Unknown { id, data: body })
    }

    /// The id, a four-character code.
    pub const fn id(&self) -> [u8; 4] {
        match self {
            Self::Format(_) => *b"fmt ",
            Self::Data { .. } => *b"data",
            Self::Sampler(_) => *b"smpl",
            Self::Time => *b"tIME",
            Self::Version => *b"ver.",
            Self::Unknown { id, .. } => *id,
        }
    }

    /// The body the file holds, without the pad byte.
    ///
    /// # Errors
    ///
    /// [`Error`] where a list of a typed chunk is longer than its count's width.
    pub fn body(&self) -> Result<Cow<'_, [u8]>, Error> {
        Ok(match self {
            Self::Format(format) => Cow::Owned(body_of(format)?),
            Self::Sampler(sampler) => Cow::Owned(body_of(sampler)?),
            Self::Data { bytes } => Cow::Borrowed(bytes.as_slice()),
            Self::Time => Cow::Borrowed(TIME.as_slice()),
            Self::Version => Cow::Borrowed(VERSION.as_slice()),
            Self::Unknown { data, .. } => Cow::Borrowed(data.as_slice()),
        })
    }
}

/// `body` read as `T`, `None` where it does not read as one, holds bytes past it, or would not
/// write back as itself.
fn exactly<T>(body: &[u8]) -> Option<T>
where
    T: for<'a> BinRead<Args<'a> = ()> + for<'a> BinWrite<Args<'a> = ()>,
{
    let mut reader = Cursor::new(body);
    let value = T::read_le(&mut reader).ok()?;
    let read = usize::try_from(reader.position()).ok()?;
    (read == body.len() && body_of(&value).ok()? == body).then_some(value)
}

/// `value` as the bytes of a chunk's body.
fn body_of<T: for<'a> BinWrite<Args<'a> = ()>>(value: &T) -> Result<Vec<u8>, Error> {
    let mut writer = Cursor::new(Vec::new());
    value.write_le(&mut writer).map_err(|_| Error::Overflow {
        what: "a chunk's list",
    })?;
    Ok(writer.into_inner())
}

/// `cbSize`: the bytes after it, the samples per block, the pair count and the pairs.
fn extra_size(pairs: usize) -> Result<u16, Error> {
    let what = "cbSize";
    let size = pairs
        .checked_mul(4)
        .and_then(|bytes| bytes.checked_add(4))
        .ok_or(Error::Overflow { what })?;
    count(size, what)
}

/// The RIFF size: the form type and every chunk with its header and pad.
fn riff_size(chunks: &[Chunk]) -> Result<u32, Error> {
    let what = "the RIFF size";
    let mut size = 4usize;
    for chunk in chunks {
        let body = chunk.body()?.len().next_multiple_of(2);
        size = size
            .checked_add(8)
            .and_then(|size| size.checked_add(body))
            .ok_or(Error::Overflow { what })?;
    }
    count(size, what)
}

/// `pos` as a byte offset in an [`Error`].
fn at(pos: u64) -> usize {
    usize::try_from(pos).unwrap_or(usize::MAX)
}

/// The chunks up to the end of the RIFF size (`riff_size` bytes from byte 8), or to the end of
/// the file; the last must end there exactly.
#[binrw::parser(reader, endian)]
fn read_chunks(riff_size: Option<u32>) -> BinResult<Vec<Chunk>> {
    let start = position(reader)?;
    let file_end = stream_end(reader)?;
    let end = riff_size.map_or(file_end, |size| u64::from(size) + 8);
    if end < start || end > file_end {
        return Err(refused(
            4,
            Error::Invalid {
                what: "the RIFF size",
                why: "it does not end within the file, after the form type",
            },
        ));
    }
    let mut chunks = Vec::new();
    let mut here = start;
    while here < end {
        let raw = RawChunk::read_options(reader, endian, ())?;
        chunks.push(Chunk::read(raw.id, raw.data));
        here = position(reader)?;
    }
    if here == end {
        Ok(chunks)
    } else {
        Err(refused(
            here,
            Error::Unexpected {
                what: "a chunk's end",
                at: at(here),
                found: here,
                expected: end,
            },
        ))
    }
}

/// Each chunk with its header and pad.
#[binrw::writer(writer, endian)]
fn write_chunks(chunks: &Vec<Chunk>) -> BinResult<()> {
    for chunk in chunks {
        let here = position(writer)?;
        let raw = RawChunk {
            id: chunk.id(),
            data: chunk
                .body()
                .map_err(|error| refused(here, error))?
                .into_owned(),
        };
        raw.write_options(writer, endian, ())?;
    }
    Ok(())
}
