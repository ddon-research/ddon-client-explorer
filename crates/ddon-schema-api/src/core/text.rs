//! [`Text`] in a record: the bytes to a NUL, and the unit record with no fields.

use super::binary::{ReadContext, position, refused};
use super::fields::{FieldTable, FieldType};
use crate::{Error, FieldRow, Layout, Text};
use binrw::{BinRead, BinResult, BinWrite, Endian};
use std::io::{Read, Seek, Write};

/// `MtDataReader::readString`: the bytes to a NUL.
impl BinRead for Text {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, _: Endian, (): ()) -> BinResult<Self> {
        let mut bytes = Vec::new();
        loop {
            let byte = u8::read_options(reader, Endian::Little, ())?;
            if byte == 0 {
                return Ok(Self::from(bytes.as_slice()));
            }
            bytes.push(byte);
        }
    }
}

impl BinWrite for Text {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(&self, writer: &mut W, _: Endian, (): ()) -> BinResult<()> {
        let pos = position(writer)?;
        if self.as_bytes().contains(&0) {
            return Err(refused(
                pos,
                Error::Invalid {
                    what: "a string",
                    why: "a string holds a NUL",
                },
            ));
        }
        writer
            .write_all(self.as_bytes())
            .map_err(binrw::Error::Io)?;
        writer.write_all(&[0]).map_err(binrw::Error::Io)
    }
}

impl FieldType for Text {
    fn kind(_: ReadContext) -> &'static str {
        "string"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}

impl FieldTable for () {
    fn field_table(_: Layout) -> Vec<FieldRow> {
        Vec::new()
    }
}
