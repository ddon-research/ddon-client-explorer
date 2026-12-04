//! [`Payload`] and [`SizedPayload`]: a buffer a load copies whole, kept as the bytes the file
//! holds.

use super::binary::{ReadContext, at, position, refused, stream_end};
use super::fields::FieldType;
use super::model;
use crate::{Error, wide};
use binrw::{BinRead, BinResult, BinWrite, Endian};
use std::io::{Read, Seek, Write};

/// A buffer a load copies whole from the stream: its bytes as the file holds them, with no
/// field of it read here. Its length comes from the fields before it ([`PayloadSize`]).
#[model]
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[serde(transparent)]
pub struct Payload(#[serde(with = "crate::bytes")] pub Vec<u8>);

/// The length the fields before a [`Payload`] give it, with the name a refusal calls it by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PayloadSize {
    /// The payload's name in a refusal.
    pub what: &'static str,
    /// Its length in bytes.
    pub length: u64,
}

impl PayloadSize {
    /// `count` records of `stride` bytes each.
    pub fn records(what: &'static str, count: u32, stride: u32) -> Self {
        Self {
            what,
            length: u64::from(count) * u64::from(stride),
        }
    }
}

/// Reads the bytes its size gives; a length past the end of the file is refused.
impl BinRead for Payload {
    type Args<'a> = PayloadSize;

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        _: Endian,
        size: PayloadSize,
    ) -> BinResult<Self> {
        let pos = position(reader)?;
        let room = stream_end(reader)?.saturating_sub(pos);
        let length = usize::try_from(size.length)
            .ok()
            .filter(|_| size.length <= room);
        let Some(length) = length else {
            let what = size.what;
            return Err(refused(pos, Error::Truncated { what, at: at(pos) }));
        };
        let mut bytes = vec![0; length];
        reader.read_exact(&mut bytes).map_err(binrw::Error::Io)?;
        Ok(Self(bytes))
    }
}

/// Writes the bytes; a payload of another length than its fields give is refused.
impl BinWrite for Payload {
    type Args<'a> = PayloadSize;

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        _: Endian,
        size: PayloadSize,
    ) -> BinResult<()> {
        if wide(self.0.len()) != size.length {
            let pos = position(writer)?;
            return Err(refused(
                pos,
                Error::Invalid {
                    what: size.what,
                    why: "its length is not the one the fields before it give",
                },
            ));
        }
        writer.write_all(&self.0).map_err(binrw::Error::Io)
    }
}

impl FieldType for Payload {
    fn kind(_: ReadContext) -> &'static str {
        "bytes"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}

/// A buffer a load copies whole after reading its size: a `u32` length in bytes and that many
/// bytes, kept as the file holds them. The writer computes the length from the bytes it holds.
#[model]
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[serde(transparent)]
pub struct SizedPayload(#[serde(with = "crate::bytes")] pub Vec<u8>);

/// The size's name in a refusal.
const SIZE: &str = "a buffer's size";

/// Reads the size and its bytes; a size past the end of the file is refused.
impl BinRead for SizedPayload {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, (): ()) -> BinResult<Self> {
        let start = position(reader)?;
        let length = u64::from(u32::read_options(reader, endian, ())?);
        let size = PayloadSize { what: SIZE, length };
        Payload::read_options(reader, endian, size)
            .map(|payload| Self(payload.0))
            .map_err(|_| {
                let (what, at) = (SIZE, at(start));
                refused(start, Error::Truncated { what, at })
            })
    }
}

impl BinWrite for SizedPayload {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        let pos = position(writer)?;
        u32::try_from(self.0.len())
            .map_err(|_| refused(pos, Error::Overflow { what: SIZE }))?
            .write_options(writer, endian, ())?;
        writer.write_all(&self.0).map_err(binrw::Error::Io)
    }
}

impl FieldType for SizedPayload {
    fn kind(_: ReadContext) -> &'static str {
        "sized bytes"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}
