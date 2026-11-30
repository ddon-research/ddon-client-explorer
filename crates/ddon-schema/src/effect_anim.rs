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
//! The parameter buffer is kept as its bytes: the load copies it whole, and the records the
//! game reads from it, `SEQ_INDEX` and `SEQ_PAT`, are fixed-width (DWARF: `u32`, `MtPoint`,
//! `s16`, `f32`, `u64`, no pointer), so the two layouts are the same bytes.

use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow, Layout, expect};
use serde::{Deserialize, Serialize};

/// `EAN_HEADER::Magic`, `EAN\0`.
pub const MAGIC: u32 = 0x004e_4145;
/// `EAN_HEADER::Version`.
pub const VERSION: u32 = 0x2012_0224;
/// `sizeof(EAN_HEADER)`.
const HEADER_SIZE: usize = 16;
/// `SeqNum`'s 24 bits.
const SEQ_BITS: u32 = 0x00ff_ffff;

/// An effect animation: its header's own fields and its parameter buffer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectAnim {
    /// `SeqNum`, 24 bits: the sequences the buffer holds.
    pub seq_num: u32,
    /// `OptionFlag`, the word's top 8 bits.
    pub option_flag: u8,
    /// `mpParamBuff`, `ParamBuffSize` bytes; the load refuses an empty one.
    #[serde(with = "crate::bytes")]
    pub params: Vec<u8>,
}

impl EffectAnim {
    /// Reads a `.ean` file; both layouts are the same bytes.
    pub fn read(bytes: &[u8], _layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("Magic")?;
        expect("Magic", 0, magic.into(), MAGIC.into())?;
        let version = reader.u32("Version")?;
        expect("Version", 4, version.into(), VERSION.into())?;
        let size = reader.u32("ParamBuffSize")?;
        if size == 0 {
            return Err(Error::Invalid {
                what: "ParamBuffSize",
                why: "the load refuses an empty parameter buffer",
            });
        }
        let word = reader.u32("SeqNum")?;
        let size = usize::try_from(size).map_err(|_| Error::Overflow {
            what: "ParamBuffSize",
        })?;
        let params = reader.take(size, "the parameter buffer")?.to_vec();
        reader.finish()?;
        Ok(Self {
            seq_num: word & SEQ_BITS,
            option_flag: word.to_le_bytes()[3],
            params,
        })
    }

    /// Writes the file; both layouts are the same bytes.
    pub fn write(&self, _layout: Layout) -> Result<Vec<u8>, Error> {
        if self.params.is_empty() {
            return Err(Error::Invalid {
                what: "ParamBuffSize",
                why: "the load refuses an empty parameter buffer",
            });
        }
        if self.seq_num > SEQ_BITS {
            return Err(Error::Overflow { what: "SeqNum" });
        }
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u32(VERSION);
        writer.u32(Writer::len32(self.params.len(), "ParamBuffSize")?);
        writer.u32(self.seq_num | u32::from(self.option_flag) << 24);
        writer.bytes.extend_from_slice(&self.params);
        Ok(writer.bytes)
    }

    /// The field table of `EAN_HEADER` and the buffer.
    pub fn field_table(_layout: Layout) -> Vec<FieldRow> {
        let row = |name, kind, offset, width: Option<usize>| FieldRow {
            record: "EAN_HEADER",
            name,
            kind,
            offset: Some(offset),
            width,
            member_offset: (offset < HEADER_SIZE).then_some(offset),
        };
        vec![
            row("Magic", "u32", 0, Some(4)),
            row("Version", "u32", 4, Some(4)),
            row("ParamBuffSize", "u32", 8, Some(4)),
            row("SeqNum", "u32 : 24", 12, Some(4)),
            row("OptionFlag", "u32 : 8", 12, Some(4)),
            FieldRow {
                record: "rEffectAnim",
                name: "mpParamBuff",
                kind: "u8[ParamBuffSize]",
                offset: Some(HEADER_SIZE),
                width: None,
                member_offset: None,
            },
        ]
    }
}

#[cfg(test)]
mod tests;
