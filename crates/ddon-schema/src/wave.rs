//! rSoundSourceMSADPCM (`.xsew`): the PC client's sound waves, RIFF WAVE files.
//!
//! No class of that name is in the PS4 ELF (its sources are ATRAC9's, `rSoundSourceAT9`), so
//! the reconstruction has no `load` to cite; the layout is the documented RIFF form's:
//!
//! - **RIFF and WAVE:** Microsoft and IBM, *Multimedia Programming Interface and Data
//!   Specifications 1.0* (1991), §3 "Resource Interchange File Format": a chunk is a four-byte
//!   id, a `u32` size and the data, padded to an even length; a `RIFF` chunk holds a form type
//!   (`WAVE`) and its chunks. The `fmt ` chunk is `WAVEFORMATEX`: `wFormatTag`, `nChannels`,
//!   `nSamplesPerSec`, `nAvgBytesPerSec`, `nBlockAlign`, `wBitsPerSample` and, past the 16
//!   bytes of `PCMWAVEFORMAT`, `cbSize` and that many bytes.
//! - **Microsoft ADPCM:** `ADPCMWAVEFORMAT` (`mmreg.h`; *Multimedia Standards Update*, 1994):
//!   `wFormatTag` 2, then after `cbSize` `wSamplesPerBlock`, `wNumCoef` and `wNumCoef` pairs of
//!   `i16` coefficients.
//! - **`smpl`:** the sampler chunk of the same update: manufacturer, product, sample period,
//!   MIDI unity note and pitch fraction, SMPTE format and offset, the loop count, the sampler
//!   data's size, each loop's six `u32` and the sampler data.
//!
//! Every PC file (90,483, measured 2026-11-30) is `fmt ` (50 bytes: Microsoft ADPCM, 4 bits a
//! sample, the seven standard coefficient pairs), `data` and `smpl` inside the RIFF form, then a
//! `tIME` and a `ver.` chunk after it, which the RIFF size does not count. No source describes
//! `tIME` or `ver.`, so they are kept as their bytes ([`Opaque`]), never read as fields.

#[cfg(test)]
mod tests;

use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow, Layout, expect, wide};
use serde::{Deserialize, Serialize};

/// The class's extension, without the dot.
pub const EXTENSION: &str = "xsew";
/// `WAVE_FORMAT_ADPCM`, Microsoft ADPCM's `wFormatTag`.
pub const FORMAT_ADPCM: u16 = 2;
/// The seven coefficient pairs every Microsoft ADPCM encoder writes (`ADPCMCOEFSET`, the
/// *Multimedia Standards Update*'s table).
pub const STANDARD_COEFFICIENTS: [[i16; 2]; 7] = [
    [256, 0],
    [512, -256],
    [0, 0],
    [192, 64],
    [240, 0],
    [460, -208],
    [392, -232],
];

const RIFF: &[u8; 4] = b"RIFF";
const WAVE: &[u8; 4] = b"WAVE";
const FMT: &[u8; 4] = b"fmt ";
const DATA: &[u8; 4] = b"data";
const SMPL: &[u8; 4] = b"smpl";
/// One `smpl` loop's size.
const LOOP: usize = 24;

/// A wave file: its format, its chunks inside the RIFF form after `fmt `, and the chunks after
/// the form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wave {
    pub format: WaveFormat,
    /// The RIFF form's chunks after `fmt `, in the file's order.
    pub chunks: Vec<Chunk>,
    /// Chunks after the RIFF form's end, which its size does not count.
    pub trailing: Vec<Opaque>,
}

/// The `fmt ` chunk, `WAVEFORMATEX`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaveFormat {
    /// `wFormatTag`.
    pub tag: u16,
    /// `nChannels`.
    pub channels: u16,
    /// `nSamplesPerSec`.
    pub sample_rate: u32,
    /// `nAvgBytesPerSec`.
    pub byte_rate: u32,
    /// `nBlockAlign`.
    pub block_align: u16,
    /// `wBitsPerSample`.
    pub bits_per_sample: u16,
    pub extension: Extension,
}

/// What follows `PCMWAVEFORMAT`'s 16 bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Extension {
    /// Nothing: the chunk is 16 bytes, with no `cbSize`.
    None,
    /// `ADPCMWAVEFORMAT`'s fields, for tag [`FORMAT_ADPCM`].
    Adpcm(Adpcm),
    /// Another tag's `cbSize` bytes, as written.
    Bytes(Vec<u8>),
}

/// `ADPCMWAVEFORMAT` after `cbSize`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Adpcm {
    /// `wSamplesPerBlock`.
    pub samples_per_block: u16,
    /// `aCoef[wNumCoef]`: each pair's `iCoef1` and `iCoef2`.
    pub coefficients: Vec<[i16; 2]>,
}

/// A chunk of the RIFF form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Chunk {
    /// `data`: the samples as stored.
    Data(Vec<u8>),
    /// `smpl`.
    Sampler(Sampler),
    /// A chunk no source here describes, kept as written.
    Other(Opaque),
}

/// A chunk kept as its id and bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opaque {
    /// The four-byte id, ASCII.
    pub id: String,
    pub bytes: Vec<u8>,
}

/// The `smpl` chunk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sampler {
    pub manufacturer: u32,
    pub product: u32,
    /// `dwSamplePeriod`, in nanoseconds.
    pub sample_period: u32,
    pub midi_unity_note: u32,
    pub midi_pitch_fraction: u32,
    pub smpte_format: u32,
    pub smpte_offset: u32,
    pub loops: Vec<SampleLoop>,
    /// The `cbSamplerData` bytes after the loops.
    pub sampler_data: Vec<u8>,
}

/// One loop of a `smpl` chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleLoop {
    pub cue_point_id: u32,
    #[serde(rename = "type")]
    pub kind: u32,
    pub start: u32,
    pub end: u32,
    pub fraction: u32,
    pub play_count: u32,
}

/// One chunk's header and body, its offset in the file.
struct Raw<'a> {
    id: [u8; 4],
    body: &'a [u8],
    at: usize,
}

/// The next chunk at the reader, its pad byte checked to be zero.
fn raw<'a>(reader: &mut Reader<'a>) -> Result<Raw<'a>, Error> {
    let mut id = [0; 4];
    id.copy_from_slice(reader.take(4, "a chunk's id")?);
    let size = reader.u32("a chunk's size")?;
    let at = reader.at();
    let size = usize::try_from(size).map_err(|_| Error::Truncated {
        what: "a chunk",
        at,
    })?;
    let body = reader.take(size, "a chunk")?;
    if size % 2 == 1 {
        reader.zeros(1, "a chunk's pad byte")?;
    }
    Ok(Raw { id, body, at })
}

impl Wave {
    /// Reads a `.xsew` file. The PS4 client has no such class.
    pub fn read(bytes: &[u8], layout: Layout) -> Result<Self, Error> {
        pc_only(layout)?;
        let mut reader = Reader::new(bytes);
        let riff = raw(&mut reader)?;
        if &riff.id != RIFF {
            return Err(Error::Invalid {
                what: "the file",
                why: "it does not start with a RIFF chunk",
            });
        }
        let mut form = Reader::new(riff.body);
        let kind = form.take(4, "the form type")?;
        if kind != WAVE {
            return Err(Error::Invalid {
                what: "the RIFF form",
                why: "its type is not WAVE",
            });
        }
        let first = raw(&mut form).map_err(|error| error.moved(riff.at))?;
        if &first.id != FMT {
            return Err(Error::Invalid {
                what: "the WAVE form",
                why: "its first chunk is not `fmt `",
            });
        }
        let format =
            WaveFormat::read(first.body).map_err(|error| error.moved(riff.at + first.at))?;
        let mut chunks = Vec::new();
        while form.remaining() > 0 {
            let chunk = raw(&mut form).map_err(|error| error.moved(riff.at))?;
            let at = riff.at + chunk.at;
            chunks.push(Chunk::read(&chunk).map_err(|error| error.moved(at))?);
        }
        let mut trailing = Vec::new();
        while reader.remaining() > 0 {
            trailing.push(Opaque::of(&raw(&mut reader)?)?);
        }
        reader.finish()?;
        Ok(Self {
            format,
            chunks,
            trailing,
        })
    }

    /// Writes the file: the RIFF size counts the form's chunks, not the trailing ones.
    pub fn write(&self, layout: Layout) -> Result<Vec<u8>, Error> {
        pc_only(layout)?;
        let mut form = Writer::default();
        form.bytes.extend_from_slice(WAVE);
        let mut body = Writer::default();
        self.format.write(&mut body)?;
        chunk(&mut form, *FMT, &body.bytes)?;
        for each in &self.chunks {
            each.write(&mut form)?;
        }
        let mut writer = Writer::default();
        chunk(&mut writer, *RIFF, &form.bytes)?;
        for each in &self.trailing {
            chunk(&mut writer, each.id()?, &each.bytes)?;
        }
        Ok(writer.bytes)
    }

    /// The samples: the `data` chunk's bytes, if the file has one.
    pub fn data(&self) -> Option<&[u8]> {
        self.chunks.iter().find_map(|chunk| match chunk {
            Chunk::Data(bytes) => Some(bytes.as_slice()),
            Chunk::Sampler(_) | Chunk::Other(_) => None,
        })
    }

    /// The field table: the RIFF header, `fmt `'s fields, a chunk's header and `smpl`'s.
    pub fn field_table(_layout: Layout) -> Vec<FieldRow> {
        let row = |record, name, kind, offset, width| FieldRow {
            record,
            name,
            kind,
            offset: Some(offset),
            width: Some(width),
            member_offset: None,
        };
        let mut rows = vec![
            row("RIFF", "ckID", "u8[4]", 0, 4),
            row("RIFF", "ckSize", "u32", 4, 4),
            row("RIFF", "formType", "u8[4]", 8, 4),
            row("chunk", "ckID", "u8[4]", 0, 4),
            row("chunk", "ckSize", "u32", 4, 4),
        ];
        let format = [
            ("wFormatTag", "u16", 2),
            ("nChannels", "u16", 2),
            ("nSamplesPerSec", "u32", 4),
            ("nAvgBytesPerSec", "u32", 4),
            ("nBlockAlign", "u16", 2),
            ("wBitsPerSample", "u16", 2),
            ("cbSize", "u16", 2),
            ("wSamplesPerBlock", "u16", 2),
            ("wNumCoef", "u16", 2),
        ];
        let mut offset = 0;
        for (name, kind, width) in format {
            rows.push(row("fmt ", name, kind, offset, width));
            offset += width;
        }
        let sampler = [
            "dwManufacturer",
            "dwProduct",
            "dwSamplePeriod",
            "dwMIDIUnityNote",
            "dwMIDIPitchFraction",
            "dwSMPTEFormat",
            "dwSMPTEOffset",
            "cSampleLoops",
            "cbSamplerData",
        ];
        for (index, name) in sampler.into_iter().enumerate() {
            rows.push(row("smpl", name, "u32", index * 4, 4));
        }
        rows
    }
}

/// The class is the PC client's alone.
const fn pc_only(layout: Layout) -> Result<(), Error> {
    match layout {
        Layout::Pc => Ok(()),
        Layout::Ps4 => Err(Error::Invalid {
            what: "rSoundSourceMSADPCM",
            why: "the PS4 client has no such class: its sound sources are ATRAC9's",
        }),
    }
}

/// Writes a chunk: its id, size, body and pad byte.
fn chunk(writer: &mut Writer, id: [u8; 4], body: &[u8]) -> Result<(), Error> {
    writer.bytes.extend_from_slice(&id);
    writer.u32(Writer::len32(body.len(), "a chunk's size")?);
    writer.bytes.extend_from_slice(body);
    if body.len() % 2 == 1 {
        writer.u8(0);
    }
    Ok(())
}

impl WaveFormat {
    fn read(body: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader::new(body);
        let tag = reader.u16("wFormatTag")?;
        let channels = reader.u16("nChannels")?;
        let sample_rate = reader.u32("nSamplesPerSec")?;
        let byte_rate = reader.u32("nAvgBytesPerSec")?;
        let block_align = reader.u16("nBlockAlign")?;
        let bits_per_sample = reader.u16("wBitsPerSample")?;
        let extension = if reader.remaining() == 0 {
            Extension::None
        } else {
            let at = reader.at();
            let size = reader.u16("cbSize")?;
            expect("cbSize", at, size.into(), wide(reader.remaining()))?;
            if tag == FORMAT_ADPCM {
                let samples_per_block = reader.u16("wSamplesPerBlock")?;
                let at = reader.at();
                let count = reader.u16("wNumCoef")?;
                let pairs = usize::from(count);
                expect("wNumCoef", at, count.into(), wide(reader.remaining() / 4))?;
                let mut coefficients = Vec::with_capacity(pairs);
                for _ in 0..pairs {
                    let first = reader.u16("iCoef1")?.to_le_bytes();
                    let second = reader.u16("iCoef2")?.to_le_bytes();
                    coefficients.push([i16::from_le_bytes(first), i16::from_le_bytes(second)]);
                }
                Extension::Adpcm(Adpcm {
                    samples_per_block,
                    coefficients,
                })
            } else {
                Extension::Bytes(
                    reader
                        .take(usize::from(size), "the format's extra bytes")?
                        .to_vec(),
                )
            }
        };
        reader.finish()?;
        Ok(Self {
            tag,
            channels,
            sample_rate,
            byte_rate,
            block_align,
            bits_per_sample,
            extension,
        })
    }

    fn write(&self, writer: &mut Writer) -> Result<(), Error> {
        writer.u16(self.tag);
        writer.u16(self.channels);
        writer.u32(self.sample_rate);
        writer.u32(self.byte_rate);
        writer.u16(self.block_align);
        writer.u16(self.bits_per_sample);
        let start = writer.bytes.len();
        match &self.extension {
            Extension::None => return Ok(()),
            Extension::Adpcm(adpcm) => {
                if self.tag != FORMAT_ADPCM {
                    return Err(Error::Invalid {
                        what: "the format",
                        why: "ADPCMWAVEFORMAT's fields are tag 2's alone",
                    });
                }
                let count = u16::try_from(adpcm.coefficients.len())
                    .map_err(|_| Error::Overflow { what: "wNumCoef" })?;
                writer.u16(0);
                writer.u16(adpcm.samples_per_block);
                writer.u16(count);
                for [first, second] in &adpcm.coefficients {
                    writer.bytes.extend_from_slice(&first.to_le_bytes());
                    writer.bytes.extend_from_slice(&second.to_le_bytes());
                }
            }
            Extension::Bytes(bytes) => {
                if self.tag == FORMAT_ADPCM {
                    return Err(Error::Invalid {
                        what: "the format",
                        why: "tag 2's extension is ADPCMWAVEFORMAT's fields",
                    });
                }
                writer.u16(0);
                writer.bytes.extend_from_slice(bytes);
            }
        }
        let size = writer.bytes.len() - start - 2;
        let size = u16::try_from(size).map_err(|_| Error::Overflow { what: "cbSize" })?;
        writer.bytes[start..start + 2].copy_from_slice(&size.to_le_bytes());
        Ok(())
    }
}

impl Chunk {
    fn read(raw: &Raw<'_>) -> Result<Self, Error> {
        match &raw.id {
            DATA => Ok(Self::Data(raw.body.to_vec())),
            SMPL => Sampler::read(raw.body).map(Self::Sampler),
            _ => Opaque::of(raw).map(Self::Other),
        }
    }

    fn write(&self, writer: &mut Writer) -> Result<(), Error> {
        match self {
            Self::Data(bytes) => chunk(writer, *DATA, bytes),
            Self::Sampler(sampler) => chunk(writer, *SMPL, &sampler.write()?),
            Self::Other(opaque) => {
                let id = opaque.id()?;
                if [FMT, DATA, SMPL, RIFF].contains(&&id) {
                    return Err(Error::Invalid {
                        what: "an opaque chunk",
                        why: "its id is one this module reads as fields",
                    });
                }
                chunk(writer, id, &opaque.bytes)
            }
        }
    }
}

impl Opaque {
    fn of(raw: &Raw<'_>) -> Result<Self, Error> {
        if !raw
            .id
            .iter()
            .all(|byte| byte.is_ascii_graphic() || *byte == b' ')
        {
            return Err(Error::Invalid {
                what: "a chunk's id",
                why: "it is not four ASCII characters",
            });
        }
        Ok(Self {
            id: raw.id.iter().map(|&byte| char::from(byte)).collect(),
            bytes: raw.body.to_vec(),
        })
    }

    fn id(&self) -> Result<[u8; 4], Error> {
        let bytes = self.id.as_bytes();
        let ascii = bytes
            .iter()
            .all(|byte| byte.is_ascii_graphic() || *byte == b' ');
        match <[u8; 4]>::try_from(bytes) {
            Ok(id) if ascii => Ok(id),
            _ => Err(Error::Invalid {
                what: "a chunk's id",
                why: "it is not four ASCII characters",
            }),
        }
    }
}

impl Sampler {
    fn read(body: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader::new(body);
        let mut word = |what| reader.u32(what);
        let manufacturer = word("dwManufacturer")?;
        let product = word("dwProduct")?;
        let sample_period = word("dwSamplePeriod")?;
        let midi_unity_note = word("dwMIDIUnityNote")?;
        let midi_pitch_fraction = word("dwMIDIPitchFraction")?;
        let smpte_format = word("dwSMPTEFormat")?;
        let smpte_offset = word("dwSMPTEOffset")?;
        let at = reader.at();
        let count = reader.u32("cSampleLoops")?;
        let data_size = reader.u32("cbSamplerData")?;
        let fits = usize::try_from(count)
            .ok()
            .and_then(|count| count.checked_mul(LOOP))
            .is_some_and(|bytes| bytes <= reader.remaining());
        if !fits {
            return Err(Error::Truncated {
                what: "the sample loops",
                at,
            });
        }
        let mut loops = Vec::new();
        for _ in 0..count {
            loops.push(SampleLoop {
                cue_point_id: reader.u32("dwIdentifier")?,
                kind: reader.u32("dwType")?,
                start: reader.u32("dwStart")?,
                end: reader.u32("dwEnd")?,
                fraction: reader.u32("dwFraction")?,
                play_count: reader.u32("dwPlayCount")?,
            });
        }
        let data_size = usize::try_from(data_size).map_err(|_| Error::Truncated {
            what: "the sampler data",
            at: reader.at(),
        })?;
        let sampler_data = reader.take(data_size, "the sampler data")?.to_vec();
        reader.finish()?;
        Ok(Self {
            manufacturer,
            product,
            sample_period,
            midi_unity_note,
            midi_pitch_fraction,
            smpte_format,
            smpte_offset,
            loops,
            sampler_data,
        })
    }

    fn write(&self) -> Result<Vec<u8>, Error> {
        let mut writer = Writer::default();
        for word in [
            self.manufacturer,
            self.product,
            self.sample_period,
            self.midi_unity_note,
            self.midi_pitch_fraction,
            self.smpte_format,
            self.smpte_offset,
        ] {
            writer.u32(word);
        }
        writer.u32(Writer::len32(self.loops.len(), "cSampleLoops")?);
        writer.u32(Writer::len32(self.sampler_data.len(), "cbSamplerData")?);
        for each in &self.loops {
            for word in [
                each.cue_point_id,
                each.kind,
                each.start,
                each.end,
                each.fraction,
                each.play_count,
            ] {
                writer.u32(word);
            }
        }
        writer.bytes.extend_from_slice(&self.sampler_data);
        Ok(writer.bytes)
    }
}
