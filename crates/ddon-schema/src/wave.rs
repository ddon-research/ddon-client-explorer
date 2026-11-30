//! rSoundSourceMSADPCM (`.xsew`): the PC client's sound waves, 90,483 loose files, each a RIFF
//! WAVE file in Microsoft ADPCM.
//!
//! The PS4 build has no such class (its waves are ATRAC9, `rSoundSourceAT9`), so there is no
//! `load` to cite: the layout is the documented RIFF format (Microsoft, *Multimedia Programming
//! Interface and Data Specifications 1.0*, 1991, "RIFF"; `mmreg.h`'s `ADPCMWAVEFORMAT` for the
//! `fmt ` chunk) and the client docs' class page (`reference/resource-classes/sound/
//! rSoundSourceMSADPCM.md`). A file is the `RIFF` tag, the size of what follows it, the form
//! type `WAVE`, then chunks: a four-byte id, the data's size and the data, padded with a zero
//! byte to an even length.
//!
//! Every PC file holds `fmt `, `data` and `smpl` inside the RIFF size, then two chunks after
//! it, `tIME` and `ver.`, 28 bytes the RIFF size does not count (all 90,483 files, measured
//! 2026-11-30): the model keeps both lists.
//!
//! The model keeps each chunk's id and data, so the writer computes every size and pad. A
//! chunk's data is kept as its bytes; a pointer-free format, so a layout changes nothing.
//! Hand-written: a RIFF crate reads chunks, but none refuses what a byte-for-byte round trip
//! cannot give back (a size that is not the file's, a pad byte that is not zero).

use crate::core::{Ctx, FieldTable, Parsed, Ps4Route, Resource};
use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow, Layout, expect, wide};
use serde::{Deserialize, Serialize};

/// `RIFF`.
pub const RIFF: [u8; 4] = *b"RIFF";
/// The form type, `WAVE`.
pub const WAVE: [u8; 4] = *b"WAVE";

/// A RIFF WAVE file: its chunks, in order, and those after the RIFF size.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wave {
    /// The chunks the RIFF size counts.
    pub chunks: Vec<Chunk>,
    /// The chunks after it (`tIME`, `ver.`), which the RIFF size leaves out.
    pub trailer: Vec<Chunk>,
}

/// One chunk: its id (`fmt `, `fact`, `data`, …) and its data, without the pad byte.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chunk {
    pub id: [u8; 4],
    #[serde(with = "crate::bytes")]
    pub data: Vec<u8>,
}

impl Wave {
    /// Reads a `.xsew` file; RIFF has no pointer, so both layouts are the same bytes.
    fn read_file(bytes: &[u8], _layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let tag = reader.u32("the RIFF tag")?;
        expect(
            "the RIFF tag",
            0,
            tag.into(),
            u32::from_le_bytes(RIFF).into(),
        )?;
        let size = reader.u32("the RIFF size")?;
        let end = usize::try_from(size)
            .ok()
            .and_then(|size| size.checked_add(8))
            .filter(|end| *end >= 12 && *end <= bytes.len())
            .ok_or(Error::Invalid {
                what: "the RIFF size",
                why: "it does not end within the file, after the form type",
            })?;
        let form = reader.u32("the form type")?;
        expect(
            "the form type",
            8,
            form.into(),
            u32::from_le_bytes(WAVE).into(),
        )?;
        let chunks = read_chunks(&mut reader, end)?;
        let trailer = read_chunks(&mut reader, bytes.len())?;
        reader.finish()?;
        Ok(Self { chunks, trailer })
    }

    /// Writes the file, every size and pad computed.
    fn write_file(&self, _layout: Layout) -> Result<Vec<u8>, Error> {
        let mut writer = Writer::default();
        writer.bytes.extend_from_slice(&RIFF);
        writer.u32(0);
        writer.bytes.extend_from_slice(&WAVE);
        write_chunks(&mut writer, &self.chunks)?;
        let size = Writer::len32(writer.bytes.len() - 8, "the RIFF size")?;
        writer.bytes[4..8].copy_from_slice(&size.to_le_bytes());
        write_chunks(&mut writer, &self.trailer)?;
        Ok(writer.bytes)
    }

    /// The chunk with `id`, the first if there are several.
    pub fn chunk(&self, id: [u8; 4]) -> Option<&Chunk> {
        self.chunks.iter().find(|chunk| chunk.id == id)
    }

    /// The field table of the RIFF header and a chunk's header.
    fn fields(_layout: Layout) -> Vec<FieldRow> {
        let row = |record, name, kind, offset, width| FieldRow {
            record,
            name,
            kind,
            offset: Some(offset),
            width: Some(width),
            member_offset: None,
        };
        vec![
            row("RIFF", "ckID", "char[4]", 0, 4),
            row("RIFF", "ckSize", "u32", 4, 4),
            row("RIFF", "formType", "char[4]", 8, 4),
            row("chunk", "ckID", "char[4]", 0, 4),
            row("chunk", "ckSize", "u32", 4, 4),
            FieldRow {
                record: "chunk",
                name: "ckData",
                kind: "u8[ckSize], padded to even",
                offset: Some(8),
                width: None,
                member_offset: None,
            },
        ]
    }
}

/// The chunks up to `end`; the last must end there exactly.
fn read_chunks(reader: &mut Reader<'_>, end: usize) -> Result<Vec<Chunk>, Error> {
    let mut chunks = Vec::new();
    while reader.at() < end {
        let id = reader.u32("a chunk id")?.to_le_bytes();
        let size = reader.u32("a chunk size")?;
        let size = usize::try_from(size).map_err(|_| Error::Overflow {
            what: "a chunk size",
        })?;
        let data = reader.take(size, "a chunk's data")?.to_vec();
        if size % 2 == 1 {
            reader.zeros(1, "a chunk's pad byte")?;
        }
        chunks.push(Chunk { id, data });
    }
    expect("a chunk's end", reader.at(), wide(reader.at()), wide(end))?;
    Ok(chunks)
}

fn write_chunks(writer: &mut Writer, chunks: &[Chunk]) -> Result<(), Error> {
    for chunk in chunks {
        writer.bytes.extend_from_slice(&chunk.id);
        writer.u32(Writer::len32(chunk.data.len(), "a chunk size")?);
        writer.bytes.extend_from_slice(&chunk.data);
        if chunk.data.len() % 2 == 1 {
            writer.u8(0);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;

impl Resource for Wave {
    const CLASS: &'static str = "rSoundSourceMSADPCM";
    const EXTENSION: &'static str = "xsew";
    const PS4: Ps4Route = Ps4Route::Same;
    const SEASON2_VERSION: Option<u32> = None;

    fn parse(bytes: &[u8], ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_file(bytes, ctx.layout)?, bytes))
    }

    fn emit(&self, ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_file(ctx.layout)
    }
}

impl FieldTable for Wave {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        Self::fields(layout)
    }
}
