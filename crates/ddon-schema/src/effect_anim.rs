//! rEffectAnim (`.ean`): an effect's texture animation sequences, 11,125 loose files on the PC
//! client.
//!
//! `rEffectAnim::load` (`recompilation/src/XFramework/rEffectAnim.cpp:30`, its types in
//! `rEffectAnim.h` from DWARF) reads the whole file, checks `EAN_HEADER` (16 bytes: `Magic`
//! `EAN\0`, `Version` 0x20120224, `ParamBuffSize`, and a word of `SeqNum : 24` and
//! `OptionFlag : 8`), refuses a `ParamBuffSize` of zero, and copies `ParamBuffSize` bytes from
//! byte 16 into `mpParamBuff`; `rEffectAnim::save` (line 98) writes the header and those bytes,
//! nothing more, so a byte after them is refused here.
//!
//! The buffer is the game's `mSeqIndexArray` (the union over `mpParamBuff`): `SeqNum`
//! `SEQ_INDEX`es (0x20 bytes: `SeqPatTopOffset`, `SeqPatNum : 16`, `DefaultAnimFlag : 16`,
//! two `MtPoint`s and four 16-bit fields), then the `SEQ_PAT`s (0x18 bytes: `U`, `V`, `W`, `H`
//! as `s16`s and `U0` to `V1` as `f32`s) each index's `SeqPatTopOffset` and `SeqPatNum` range
//! over. In all 11,125 PC files the ranges follow the indices one after another in index order
//! and fill the buffer (measured 2026-11-30), so the model keeps each sequence's own fields and
//! its patterns, and the writer computes `SeqNum`, the offsets, the counts and the size; the
//! reader refuses a buffer laid out otherwise. The records are fixed-width (no pointer), so the
//! two layouts are the same bytes.

use crate::core::{Ctx, FieldTable, Parsed, Ps4Route, Resource};
use crate::record::{Member, Record, field_rows};
use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow, Layout, expect, wide};
use serde::{Deserialize, Serialize};

/// `EAN_HEADER::Magic`, `EAN\0`.
pub const MAGIC: u32 = 0x004e_4145;
/// `EAN_HEADER::Version`.
pub const VERSION: u32 = 0x2012_0224;
/// `sizeof(EAN_HEADER)`.
const HEADER_SIZE: usize = 16;
/// `SeqNum`'s 24 bits.
const SEQ_BITS: u32 = 0x00ff_ffff;
/// `sizeof(SEQ_INDEX)` and `sizeof(SEQ_PAT)`.
const INDEX_SIZE: usize = 0x20;
const PAT_SIZE: usize = 0x18;

/// `SEQ_INDEX` after `SeqPatTopOffset` and `SeqPatNum`, which the writer computes; the 16-bit
/// fields of each word are spelled as `u16`s, low half first.
pub const SEQ_INDEX: [Member; 7] = [
    member("DefaultAnimFlag", "u16"),
    member("DefaultPatCenter", "MtPoint"),
    member("ConPatBasePoint", "MtPoint"),
    member("ConPatColNum", "u16"),
    member("ConPatTotalNum", "u16"),
    member("ConPatSizeW", "u16"),
    member("ConPatSizeH", "u16"),
];
/// `SEQ_PAT`: the union's `U`, `V`, `W` and `H` (its other member, `Rect`, is the same bytes).
pub const SEQ_PAT: [Member; 8] = [
    member("U", "s16"),
    member("V", "s16"),
    member("W", "s16"),
    member("H", "s16"),
    member("U0", "f32"),
    member("V0", "f32"),
    member("U1", "f32"),
    member("V1", "f32"),
];

const fn member(name: &'static str, kind: &'static str) -> Member {
    Member { name, kind }
}

/// An effect animation: its option and its sequences.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EffectAnim {
    /// `OptionFlag`, the header word's top 8 bits.
    pub option_flag: u8,
    /// `mSeqIndexArray`; the load refuses an empty buffer, so at least one.
    pub sequences: Vec<Sequence>,
}

/// A `SEQ_INDEX` and its `SEQ_PAT`s.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sequence {
    /// [`SEQ_INDEX`]'s members.
    pub index: Record,
    /// The patterns, `SeqPatNum` of them.
    pub pats: Vec<Record>,
}

fn empty() -> Error {
    Error::Invalid {
        what: "ParamBuffSize",
        why: "the load refuses an empty parameter buffer",
    }
}

impl EffectAnim {
    /// Reads a `.ean` file; both layouts are the same bytes.
    fn read_file(bytes: &[u8], _layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("Magic")?;
        expect("Magic", 0, magic.into(), MAGIC.into())?;
        let version = reader.u32("Version")?;
        expect("Version", 4, version.into(), VERSION.into())?;
        let size = reader.u32("ParamBuffSize")?;
        if size == 0 {
            return Err(empty());
        }
        let word = reader.u32("SeqNum")?;
        let size = usize::try_from(size).map_err(|_| Error::Overflow {
            what: "ParamBuffSize",
        })?;
        let buffer = reader.take(size, "the parameter buffer")?;
        reader.finish()?;
        let sequences =
            read_buffer(buffer, word & SEQ_BITS).map_err(|error| error.moved(HEADER_SIZE))?;
        Ok(Self {
            option_flag: word.to_le_bytes()[3],
            sequences,
        })
    }

    /// Writes the file; both layouts are the same bytes.
    fn write_file(&self, _layout: Layout) -> Result<Vec<u8>, Error> {
        if self.sequences.is_empty() {
            return Err(empty());
        }
        let seq_num = u32::try_from(self.sequences.len())
            .ok()
            .filter(|count| *count <= SEQ_BITS)
            .ok_or(Error::Overflow { what: "SeqNum" })?;
        let pats: usize = self
            .sequences
            .iter()
            .map(|sequence| sequence.pats.len())
            .sum();
        let size = INDEX_SIZE * self.sequences.len() + PAT_SIZE * pats;
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u32(VERSION);
        writer.u32(Writer::len32(size, "ParamBuffSize")?);
        writer.u32(seq_num | u32::from(self.option_flag) << 24);
        let mut top = INDEX_SIZE * self.sequences.len();
        for sequence in &self.sequences {
            writer.u32(Writer::len32(top, "SeqPatTopOffset")?);
            writer.u16(
                u16::try_from(sequence.pats.len())
                    .map_err(|_| Error::Overflow { what: "SeqPatNum" })?,
            );
            sequence.index.write(&mut writer, &SEQ_INDEX)?;
            top += PAT_SIZE * sequence.pats.len();
        }
        for pat in self.sequences.iter().flat_map(|sequence| &sequence.pats) {
            pat.write(&mut writer, &SEQ_PAT)?;
        }
        Ok(writer.bytes)
    }

    /// The field table of `EAN_HEADER`, `SEQ_INDEX` and `SEQ_PAT`.
    fn fields(_layout: Layout) -> Vec<FieldRow> {
        let row = |record, name, kind, offset, width| FieldRow {
            record,
            name,
            kind,
            offset: Some(offset),
            width: Some(width),
            member_offset: Some(offset),
        };
        let mut rows = vec![
            row("EAN_HEADER", "Magic", "u32", 0, 4),
            row("EAN_HEADER", "Version", "u32", 4, 4),
            row("EAN_HEADER", "ParamBuffSize", "u32", 8, 4),
            row("EAN_HEADER", "SeqNum", "u32 : 24", 12, 4),
            row("EAN_HEADER", "OptionFlag", "u32 : 8", 12, 4),
            row("SEQ_INDEX", "SeqPatTopOffset", "u32", 0, 4),
            row("SEQ_INDEX", "SeqPatNum", "u32 : 16", 4, 4),
            row("SEQ_INDEX", "DefaultAnimFlag", "u32 : 16", 4, 4),
            row("SEQ_INDEX", "DefaultPatCenter", "MtPoint", 8, 8),
            row("SEQ_INDEX", "ConPatBasePoint", "MtPoint", 0x10, 8),
            row("SEQ_INDEX", "ConPatColNum", "u32 : 16", 0x18, 4),
            row("SEQ_INDEX", "ConPatTotalNum", "u32 : 16", 0x18, 4),
            row("SEQ_INDEX", "ConPatSizeW", "u32 : 16", 0x1c, 4),
            row("SEQ_INDEX", "ConPatSizeH", "u32 : 16", 0x1c, 4),
        ];
        let pat_at = [0, 2, 4, 6, 8, 0xc, 0x10, 0x14];
        rows.extend(field_rows("SEQ_PAT", &SEQ_PAT, |index| {
            pat_at.get(index).copied()
        }));
        rows
    }
}

/// The buffer's sequences: `seq_num` indices, then each one's patterns in index order.
fn read_buffer(buffer: &[u8], seq_num: u32) -> Result<Vec<Sequence>, Error> {
    let mut reader = Reader::new(buffer);
    let mut heads = Vec::new();
    for _ in 0..seq_num {
        let at = reader.at();
        let top = reader.u32("SeqPatTopOffset")?;
        let pats = reader.u16("SeqPatNum")?;
        heads.push((at, top, pats, Record::read(&mut reader, &SEQ_INDEX)?));
    }
    let mut sequences = Vec::new();
    for (at, top, pats, index) in heads {
        expect("SeqPatTopOffset", at, top.into(), wide(reader.at()))?;
        let mut records = Vec::new();
        for _ in 0..pats {
            records.push(Record::read(&mut reader, &SEQ_PAT)?);
        }
        sequences.push(Sequence {
            index,
            pats: records,
        });
    }
    reader.finish()?;
    Ok(sequences)
}

#[cfg(test)]
mod tests;

impl Resource for EffectAnim {
    const CLASS: &'static str = "rEffectAnim";
    const EXTENSION: &'static str = "ean";
    const PS4: Ps4Route = Ps4Route::Same;
    const SEASON2_VERSION: Option<u32> = Some(VERSION);

    fn parse(bytes: &[u8], ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_file(bytes, ctx.layout)?, bytes))
    }

    fn emit(&self, ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_file(ctx.layout)
    }
}

impl FieldTable for EffectAnim {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        Self::fields(layout)
    }
}
