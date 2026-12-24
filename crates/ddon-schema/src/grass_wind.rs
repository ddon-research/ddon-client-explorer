//! rGrassWind (`.grw`): a wind an effect list plays over grass: the class it drives, its
//! length in frames, its priority and flags, and named parameter sets, each a range and its
//! keys.
//!
//! `rGrassWind::load` (`rGrassWind.cpp`) reads raw from the stream: `rGrassWind::HEADER` (the
//! magic `GRW\0`, `version`, which must be `DATA_VERSION` 3396, and `dummy`, which it does not
//! compare), `mDTI`, `mMaxFrame` and `mPriority` (`u32` each), `mLoop` and `mAutoDeath` (one
//! byte each), then a `u32` count of parameter sets, each by `rGrassWind::cParamSet::load`: a
//! `u32` name length, the name with its NUL, `mMax` and `mMin` (`f32`), `mParamNum` (`u32`)
//! and that many `rGrassWind::cParams`, a `u32` key each, copied whole into `mpParams`.
//! `rGrassWind::save` and `cParamSet::save` write the same values in the same order.
//!
//! The writer computes every count and each name's length from what it holds. No value is a
//! pointer, so the PC and PS4 layouts are the same bytes.

use crate::core::model;
use crate::core::{
    FieldTable, FieldType, Ps4Route, ReadContext, Rest, position, refused, resource,
};
use crate::core::{at, stream_end};
use crate::tbl2::types::{F32, List};
use crate::{Error, Text};
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
use std::io::{Read, Seek, Write};

/// A grass wind file: the magic, then the version that selects its layout.
#[resource(
    class = "rGrassWind",
    ext = "grw",
    magic = 0x0057_5247_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rGrassWind")]
pub enum GrassWind {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 3396u16)]
    V3396(Wind),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u16, bytes: Rest },
}

/// Version 3396's members, in the load's order.
#[derive(FieldTable)]
#[field_table(record = "rGrassWind")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Wind {
    /// `HEADER::dummy`: the half-word after the version, which the load does not compare,
    /// kept as the file holds it.
    #[field(name = "dummy")]
    pub dummy: u16,
    /// `mDTI`: the id of the class the wind drives.
    #[field(name = "mDTI", member_offset = 0x94)]
    pub dti: u32,
    #[field(name = "mMaxFrame", member_offset = 0x90)]
    pub max_frame: u32,
    #[field(name = "mPriority", member_offset = 0x9c)]
    pub priority: u32,
    /// `mLoop`: the byte as the file holds it.
    #[field(name = "mLoop", kind = "bool", member_offset = 0x98)]
    pub looped: u8,
    /// `mAutoDeath`: the byte as the file holds it.
    #[field(name = "mAutoDeath", kind = "bool", member_offset = 0x99)]
    pub auto_death: u8,
    #[field(name = "mParamSetArray", member_offset = 0x70, elements)]
    pub param_sets: List<ParamSet>,
}

/// `rGrassWind::cParamSet`: one named series of keys and the range of its values.
#[derive(FieldTable)]
#[field_table(record = "rGrassWind::cParamSet")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParamSet {
    #[field(name = "mName", member_offset = 0x8)]
    pub name: CountedName,
    #[field(name = "mMax", member_offset = 0x10)]
    pub max: F32,
    #[field(name = "mMin", member_offset = 0x14)]
    pub min: F32,
    /// `mpParams`, counted by `mParamNum`: each `rGrassWind::cParams::mKey`, a word of
    /// `mSelect` (1 bit), `mValue` (16 bits) and `mFrameNo` (15 bits) from the lowest bit.
    #[field(name = "mpParams", kind = "u32 list", member_offset = 0x20)]
    pub keys: List<u32>,
}

/// A name as `cParamSet::load` reads it: a `u32` length, that many bytes and a NUL. The
/// writer computes the length from the name it holds.
#[model]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[serde(transparent)]
pub struct CountedName(pub Text);

impl BinRead for CountedName {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, (): ()) -> BinResult<Self> {
        let start = position(reader)?;
        let length = u32::read_options(reader, endian, ())?;
        let here = position(reader)?;
        let room = stream_end(reader)?.saturating_sub(here);
        if u64::from(length) >= room {
            let what = "a name's length";
            return Err(refused(
                start,
                Error::Truncated {
                    what,
                    at: at(start),
                },
            ));
        }
        let mut bytes = vec![0; usize::try_from(length).unwrap_or(usize::MAX)];
        reader.read_exact(&mut bytes).map_err(binrw::Error::Io)?;
        let end = position(reader)?;
        if u8::read_options(reader, endian, ())? != 0 {
            let what = "a name's terminator";
            return Err(refused(end, Error::NonZero { what, at: at(end) }));
        }
        Ok(Self(Text::from(bytes.as_slice())))
    }
}

impl BinWrite for CountedName {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        let pos = position(writer)?;
        let bytes = self.0.as_bytes();
        let what = "a name's length";
        u32::try_from(bytes.len())
            .map_err(|_| refused(pos, Error::Overflow { what }))?
            .write_options(writer, endian, ())?;
        writer.write_all(bytes).map_err(binrw::Error::Io)?;
        writer.write_all(&[0]).map_err(binrw::Error::Io)
    }
}

impl FieldType for CountedName {
    fn kind(_: ReadContext) -> &'static str {
        "counted string"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}
