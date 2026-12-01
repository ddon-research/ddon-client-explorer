//! rEffectAnim (`.ean`): an effect's texture animation sequences, 11,125 loose files on the PC
//! client.
//!
//! `rEffectAnim::load` (its types in `rEffectAnim.h`) reads the whole file, checks
//! `EAN_HEADER` (16 bytes: `Magic` `EAN\0`, `Version` 0x20120224, `ParamBuffSize`, and a word
//! of `SeqNum : 24` and `OptionFlag : 8`), refuses a `ParamBuffSize` of zero, and copies
//! `ParamBuffSize` bytes from byte 16 into `mpParamBuff`; `rEffectAnim::save` writes the header
//! and those bytes, nothing more, so a byte after them is refused here.
//!
//! The buffer is the game's `mSeqIndexArray` (the union over `mpParamBuff`): `SeqNum`
//! `SEQ_INDEX`es (0x20 bytes: `SeqPatTopOffset`, `SeqPatNum : 16`, `DefaultAnimFlag : 16`,
//! two `MtPoint`s and four 16-bit fields), then the `SEQ_PAT`s (0x18 bytes: `U`, `V`, `W`, `H`
//! as `s16`s and `U0` to `V1` as `f32`s) each index's `SeqPatTopOffset` and `SeqPatNum` range
//! over. In all 11,125 PC files the ranges follow the indices one after another in index order
//! and fill the buffer, so the model keeps each sequence's own fields and its patterns, and the
//! writer computes `SeqNum`, the offsets, the counts and the size; the reader refuses a buffer
//! laid out otherwise. The records are fixed-width (no pointer), so the two layouts are the
//! same bytes.

use crate::Error;
use crate::core::{
    Bits, FieldTable, Ps4Route, Rest, bit_field, count, pack_bits, position, refused, resource,
    stream_end,
};
use binrw::{BinRead, BinResult, BinWrite, binrw};
use serde::{Deserialize, Serialize};

/// `sizeof(SEQ_INDEX)` and `sizeof(SEQ_PAT)`.
const INDEX_SIZE: usize = 0x20;
const PAT_SIZE: usize = 0x18;

/// An effect animation file: `Magic`, then the version that selects its layout.
#[resource(
    class = "rEffectAnim",
    ext = "ean",
    magic = 0x004e_4145_u32,
    ps4 = Ps4Route::Same,
    season2 = V20120224
)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FieldTable)]
#[field_table(record = "EAN_HEADER", magic = "Magic", version = "Version")]
pub enum EffectAnim {
    /// `EAN_HEADER::Version`, the version the season 2 build loads.
    #[brw(magic = 0x2012_0224_u32)]
    V20120224(Anim),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 0x20120224's header after `Version`, and its sequences.
#[derive(FieldTable)]
#[field_table(record = "EAN_HEADER")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Anim {
    #[field(name = "ParamBuffSize", member_offset = 8)]
    #[br(temp, assert(param_buff_size != 0, EMPTY))]
    #[bw(try_calc = buffer_size(sequences))]
    param_buff_size: u32,
    #[field(bits = "SeqNum:24, OptionFlag:8", member_offset = 0xc)]
    #[br(temp)]
    #[bw(try_calc = seq_word(sequences, *option_flag))]
    seq_word: u32,
    /// `OptionFlag`, the header word's top 8 bits.
    #[field(skip)]
    #[br(calc = bit_field(seq_word, 24, 8))]
    #[bw(ignore)]
    pub option_flag: u8,
    /// `mSeqIndexArray`; the load refuses an empty buffer, so at least one.
    #[field(
        name = "mSeqIndexArray",
        kind = "SEQ_INDEX[SeqNum] SEQ_PAT[]",
        elements = "SeqHead, SeqPat"
    )]
    #[br(parse_with = read_sequences, args(param_buff_size, bit_field(seq_word, 0, 24)))]
    #[bw(write_with = write_sequences)]
    pub sequences: Vec<Sequence>,
}

/// A `SEQ_INDEX` and its `SEQ_PAT`s.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sequence {
    pub index: SeqIndex,
    /// The patterns, `SeqPatNum` of them.
    pub pats: Vec<SeqPat>,
}

/// `SEQ_INDEX` as the buffer holds it: the offset and count the writer computes, then the
/// sequence's own fields.
#[derive(FieldTable)]
#[field_table(record = "SEQ_INDEX")]
#[binrw]
#[brw(little)]
struct SeqHead {
    #[field(name = "SeqPatTopOffset")]
    seq_pat_top_offset: u32,
    #[field(name = "SeqPatNum", kind = "u32 : 16")]
    seq_pat_num: u16,
    #[field(record)]
    index: SeqIndex,
}

/// `SEQ_INDEX` after `SeqPatTopOffset` and `SeqPatNum`; the 16-bit fields of each word are
/// `u16`s, low half first.
#[derive(FieldTable)]
#[field_table(record = "SEQ_INDEX")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeqIndex {
    #[field(name = "DefaultAnimFlag", kind = "u32 : 16")]
    pub default_anim_flag: u16,
    /// An `MtPoint`: `x`, `y`.
    #[field(name = "DefaultPatCenter", kind = "MtPoint")]
    pub default_pat_center: [i32; 2],
    /// An `MtPoint`: `x`, `y`.
    #[field(name = "ConPatBasePoint", kind = "MtPoint")]
    pub con_pat_base_point: [i32; 2],
    #[field(name = "ConPatColNum", kind = "u32 : 16")]
    pub con_pat_col_num: u16,
    #[field(name = "ConPatTotalNum", kind = "u32 : 16")]
    pub con_pat_total_num: u16,
    #[field(name = "ConPatSizeW", kind = "u32 : 16")]
    pub con_pat_size_w: u16,
    #[field(name = "ConPatSizeH", kind = "u32 : 16")]
    pub con_pat_size_h: u16,
}

/// `SEQ_PAT`: the union's `U`, `V`, `W` and `H` (its other member, `Rect`, is the same bytes),
/// then the texture coordinates.
#[derive(FieldTable)]
#[field_table(record = "SEQ_PAT")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeqPat {
    #[field(name = "U")]
    pub u: i16,
    #[field(name = "V")]
    pub v: i16,
    #[field(name = "W")]
    pub w: i16,
    #[field(name = "H")]
    pub h: i16,
    #[field(name = "U0")]
    #[serde(with = "crate::float")]
    pub u0: f32,
    #[field(name = "V0")]
    #[serde(with = "crate::float")]
    pub v0: f32,
    #[field(name = "U1")]
    #[serde(with = "crate::float")]
    pub u1: f32,
    #[field(name = "V1")]
    #[serde(with = "crate::float")]
    pub v1: f32,
}

/// The load's refusal of an empty parameter buffer.
pub const EMPTY: Error = Error::Invalid {
    what: "ParamBuffSize",
    why: "the load refuses an empty parameter buffer",
};

/// `ParamBuffSize`: the indices and every pattern, refused for no sequence.
fn buffer_size(sequences: &[Sequence]) -> Result<u32, Error> {
    if sequences.is_empty() {
        return Err(EMPTY);
    }
    let pats: usize = sequences.iter().map(|sequence| sequence.pats.len()).sum();
    let size = INDEX_SIZE
        .checked_mul(sequences.len())
        .zip(PAT_SIZE.checked_mul(pats))
        .and_then(|(indices, pats)| indices.checked_add(pats))
        .ok_or(Error::Overflow {
            what: "ParamBuffSize",
        })?;
    count(size, "ParamBuffSize")
}

/// The header word: `SeqNum` in 24 bits and `OptionFlag` in 8.
fn seq_word(sequences: &[Sequence], option_flag: u8) -> Result<u32, Error> {
    pack_bits(&[
        Bits {
            name: "SeqNum",
            value: count(sequences.len(), "SeqNum")?,
            width: 24,
        },
        Bits {
            name: "OptionFlag",
            value: option_flag.into(),
            width: 8,
        },
    ])
}

/// `pos` as a byte offset in an [`Error`].
fn at(pos: u64) -> usize {
    usize::try_from(pos).unwrap_or(usize::MAX)
}

/// The buffer's sequences: `seq_num` indices, then each one's patterns in index order, filling
/// `size` bytes.
#[binrw::parser(reader, endian)]
fn read_sequences(size: u32, seq_num: u32) -> BinResult<Vec<Sequence>> {
    let start = position(reader)?;
    let end = start + u64::from(size);
    let truncated = refused(
        start,
        Error::Truncated {
            what: "the parameter buffer",
            at: at(start),
        },
    );
    let indices = u64::from(seq_num) * INDEX_SIZE as u64;
    if end > stream_end(reader)? || indices > u64::from(size) {
        return Err(truncated);
    }
    let mut heads = Vec::new();
    for _ in 0..seq_num {
        heads.push(SeqHead::read_options(reader, endian, ())?);
    }
    let pats: u64 = heads.iter().map(|head| u64::from(head.seq_pat_num)).sum();
    let filled = indices + pats * PAT_SIZE as u64;
    if filled > u64::from(size) {
        return Err(truncated);
    }
    let mut sequences = Vec::with_capacity(heads.len());
    for (number, head) in (0u64..).zip(heads) {
        let here = position(reader)?;
        if u64::from(head.seq_pat_top_offset) != here - start {
            let index_at = start + number * INDEX_SIZE as u64;
            return Err(refused(
                index_at,
                Error::Unexpected {
                    what: "SeqPatTopOffset",
                    at: at(index_at),
                    found: head.seq_pat_top_offset.into(),
                    expected: here - start,
                },
            ));
        }
        let mut pats = Vec::with_capacity(head.seq_pat_num.into());
        for _ in 0..head.seq_pat_num {
            pats.push(SeqPat::read_options(reader, endian, ())?);
        }
        sequences.push(Sequence {
            index: head.index,
            pats,
        });
    }
    let here = position(reader)?;
    if here == end {
        Ok(sequences)
    } else {
        Err(refused(
            here,
            Error::Trailing {
                at: at(here),
                count: at(end - here),
            },
        ))
    }
}

/// The indices, each with its patterns' offset and count, then every pattern.
#[binrw::writer(writer, endian)]
fn write_sequences(sequences: &Vec<Sequence>) -> BinResult<()> {
    let mut top = INDEX_SIZE * sequences.len();
    for sequence in sequences {
        let pos = position(writer)?;
        let overflow = |what| refused(pos, Error::Overflow { what });
        let head = SeqHead {
            seq_pat_top_offset: count(top, "SeqPatTopOffset")
                .map_err(|_| overflow("SeqPatTopOffset"))?,
            seq_pat_num: count(sequence.pats.len(), "SeqPatNum")
                .map_err(|_| overflow("SeqPatNum"))?,
            index: sequence.index.clone(),
        };
        head.write_options(writer, endian, ())?;
        top += PAT_SIZE * sequence.pats.len();
    }
    for pat in sequences.iter().flat_map(|sequence| &sequence.pats) {
        pat.write_options(writer, endian, ())?;
    }
    Ok(())
}
