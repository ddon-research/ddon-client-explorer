//! rSoundSourceMSADPCM (`.xsew`): the PC client's sound waves, 90,483 loose files, each a RIFF
//! WAVE file in Microsoft ADPCM.
//!
//! The PS4 build has no such class (its waves are ATRAC9, `rSoundSourceAT9`), so there is no
//! `load` to cite: the layout is the documented RIFF format (Microsoft, *Multimedia Programming
//! Interface and Data Specifications 1.0*, 1991, "RIFF"; `mmreg.h`'s `ADPCMWAVEFORMAT` for the
//! `fmt ` chunk) and the client docs' class page (`reference/resource-classes/sound/
//! rSoundSourceMSADPCM.md`). A file is the `RIFF` tag, the size of what follows it, the form
//! type `WAVE`, then chunks: a four-byte id, the data's size and the data, padded with a zero
//! byte to an even length. The format has no version.
//!
//! Every PC file holds `fmt `, `data` and `smpl` inside the RIFF size, then two chunks after
//! it, `tIME` and `ver.`, 28 bytes the RIFF size does not count: the model keeps both lists.
//!
//! The model keeps each chunk's id and data, so the writer computes every size and pad. A
//! chunk's data is kept as its bytes; a pointer-free format, so a layout changes nothing.
//! Declared here rather than through a RIFF crate: none refuses what a byte-for-byte round
//! trip cannot give back (a size that is not the file's, a pad byte that is not zero).

use crate::Error;
use crate::core::model;
use crate::core::{
    FieldTable, Magic, Ps4Route, Zeros, count, position, refused, resource, stream_end,
};
use binrw::{BinRead, BinResult, binrw};

/// `RIFF`.
pub const RIFF: [u8; 4] = *b"RIFF";
/// The form type, `WAVE`.
pub const WAVE: [u8; 4] = *b"WAVE";
/// [`RIFF`] and [`WAVE`] as the little-endian words the file holds.
const RIFF_WORD: u32 = u32::from_le_bytes(RIFF);
const WAVE_WORD: u32 = u32::from_le_bytes(WAVE);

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
    #[field(name = "chunks", kind = "chunk[]", elements)]
    #[br(parse_with = read_chunks, args(Some(size)))]
    pub chunks: Vec<Chunk>,
    /// The chunks after it (`tIME`, `ver.`), which the RIFF size leaves out.
    #[field(name = "trailer", kind = "chunk[]")]
    #[br(parse_with = read_chunks, args(None))]
    pub trailer: Vec<Chunk>,
}

/// One chunk: its id (`fmt `, `fact`, `data`, …) and its data, without the pad byte.
#[derive(FieldTable)]
#[field_table(record = "chunk")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    /// The id, a four-character code as text.
    #[field(name = "ckID", kind = "char[4]")]
    #[serde(with = "crate::four_cc")]
    pub id: [u8; 4],
    #[field(name = "ckSize")]
    #[br(temp)]
    #[bw(try_calc = count(data.len(), "a chunk size"))]
    size: u32,
    /// The data, `ckSize` bytes, then a zero pad byte when `ckSize` is odd. A `data` chunk's
    /// are the samples `sound import` encodes from a WAV or FLAC file; every other chunk's
    /// (`fmt `, `smpl`, `tIME`, `ver.`) it keeps from the file it takes as its template.
    #[field(name = "ckData", kind = "u8[ckSize], padded to even")]
    #[br(count = size)]
    #[serde(with = "crate::bytes")]
    #[schemars(extend("x-edit" = {"kind": "payload", "route": "sound import", "only": "data"}))]
    pub data: Vec<u8>,
    #[field(skip)]
    #[br(temp, if(size % 2 == 1))]
    #[bw(calc = (data.len() % 2 == 1).then_some(Zeros))]
    pad: Option<Zeros<1>>,
}

impl Wave {
    /// The chunk with `id`, the first if there are several.
    pub fn chunk(&self, id: [u8; 4]) -> Option<&Chunk> {
        self.chunks.iter().find(|chunk| chunk.id == id)
    }
}

/// The RIFF size: the form type and every chunk with its header and pad.
fn riff_size(chunks: &[Chunk]) -> Result<u32, Error> {
    let size = chunks.iter().try_fold(4usize, |size, chunk| {
        size.checked_add(8)?
            .checked_add(chunk.data.len().next_multiple_of(2))
    });
    let what = "the RIFF size";
    count(size.ok_or(Error::Overflow { what })?, what)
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
        chunks.push(Chunk::read_options(reader, endian, ())?);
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
