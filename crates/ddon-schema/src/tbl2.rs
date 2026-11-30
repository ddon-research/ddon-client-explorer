//! The generic `rTbl2<T>` table: 160 of the game's 291 resource classes.
//!
//! `rTbl2<T>::load` wraps the stream in an `MtDataReader` and calls `loadRoot`, which reads a
//! `u32` version and fails unless it equals the class's `getDataVersion()`; the default
//! `loadCore` reads a `u32` count and calls the class's `loadData` once per record
//! (`recompilation/src/DD_ONLINE/prog/rTbl2.h`; the client docs' `reference/formats/rtbl2.md`).
//! Each record is the fields `loadData` reads, in its order, through `nDDOIO::readData`
//! (`recompilation/src/generated/shared/nDDOIO.h`): fixed-width little-endian scalars, a
//! `bool` as one byte, an `MtVector3` as three `f32` (`MtDataReader::readV3`), an `MtString`
//! as a NUL-terminated string (`MtDataReader::readString`).
//!
//! The PC and PS4 layouts are the same bytes: every value is read at its own width, and no
//! record holds a pointer. [`classes`] lists the classes whose `loadData` this module reads,
//! each with its source; a class that overrides `loadCore` reads its own head first and is E3's.

mod classes;
#[cfg(test)]
mod tests;

pub use classes::CLASSES;

use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow, Layout, Text};
use serde::{Deserialize, Serialize};

/// The type of one field of a record, as `loadData` reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    U8,
    S8,
    /// One byte, 0 or 1 (`readData(bool&)` reads `readU8() != 0`; another byte would not
    /// survive the round trip, so it is refused).
    Bool,
    U16,
    S16,
    U32,
    S32,
    F32,
    /// A `u64`, or a value of its width: `cResPath`'s id, a `u64` bit set.
    U64,
    /// `MtVector3`: three `f32`.
    Vector3,
    /// `MtString`: the bytes to a NUL.
    String,
}

impl Kind {
    /// The type's name in the field table.
    pub const fn name(self) -> &'static str {
        match self {
            Self::U8 => "u8",
            Self::S8 => "s8",
            Self::Bool => "bool",
            Self::U16 => "u16",
            Self::S16 => "s16",
            Self::U32 => "u32",
            Self::S32 => "s32",
            Self::F32 => "f32",
            Self::U64 => "u64",
            Self::Vector3 => "vector3",
            Self::String => "string",
        }
    }

    /// The width on disk, `None` for a string.
    pub const fn width(self) -> Option<usize> {
        match self {
            Self::U8 | Self::S8 | Self::Bool => Some(1),
            Self::U16 | Self::S16 => Some(2),
            Self::U32 | Self::S32 | Self::F32 => Some(4),
            Self::U64 => Some(8),
            Self::Vector3 => Some(12),
            Self::String => None,
        }
    }
}

/// One value of a record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Value {
    U8(u8),
    S8(i8),
    Bool(bool),
    U16(u16),
    S16(i16),
    U32(u32),
    S32(i32),
    F32(f32),
    U64(u64),
    Vector3([f32; 3]),
    String(Text),
}

impl Value {
    /// The value's type.
    pub const fn kind(&self) -> Kind {
        match self {
            Self::U8(_) => Kind::U8,
            Self::S8(_) => Kind::S8,
            Self::Bool(_) => Kind::Bool,
            Self::U16(_) => Kind::U16,
            Self::S16(_) => Kind::S16,
            Self::U32(_) => Kind::U32,
            Self::S32(_) => Kind::S32,
            Self::F32(_) => Kind::F32,
            Self::U64(_) => Kind::U64,
            Self::Vector3(_) => Kind::Vector3,
            Self::String(_) => Kind::String,
        }
    }

    fn read(kind: Kind, reader: &mut Reader<'_>) -> Result<Self, Error> {
        const WHAT: &str = "a record's field";
        Ok(match kind {
            Kind::U8 => Self::U8(reader.u8(WHAT)?),
            Kind::S8 => Self::S8(i8::from_le_bytes([reader.u8(WHAT)?])),
            Kind::Bool => {
                let at = reader.at();
                match reader.u8(WHAT)? {
                    0 => Self::Bool(false),
                    1 => Self::Bool(true),
                    found => {
                        return Err(Error::Unexpected {
                            what: "a bool",
                            at,
                            found: found.into(),
                            expected: 1,
                        });
                    }
                }
            }
            Kind::U16 => Self::U16(reader.u16(WHAT)?),
            Kind::S16 => Self::S16(i16::from_le_bytes(reader.u16(WHAT)?.to_le_bytes())),
            Kind::U32 => Self::U32(reader.u32(WHAT)?),
            Kind::S32 => Self::S32(i32::from_le_bytes(reader.u32(WHAT)?.to_le_bytes())),
            Kind::F32 => Self::F32(reader.f32(WHAT)?),
            Kind::U64 => Self::U64(reader.u64(WHAT)?),
            Kind::Vector3 => {
                Self::Vector3([reader.f32(WHAT)?, reader.f32(WHAT)?, reader.f32(WHAT)?])
            }
            Kind::String => Self::String(Text::from(reader.cstring(WHAT)?)),
        })
    }

    fn write(&self, writer: &mut Writer) -> Result<(), Error> {
        match self {
            Self::U8(value) => writer.u8(*value),
            Self::S8(value) => writer.bytes.extend_from_slice(&value.to_le_bytes()),
            Self::Bool(value) => writer.u8(u8::from(*value)),
            Self::U16(value) => writer.u16(*value),
            Self::S16(value) => writer.bytes.extend_from_slice(&value.to_le_bytes()),
            Self::U32(value) => writer.u32(*value),
            Self::S32(value) => writer.bytes.extend_from_slice(&value.to_le_bytes()),
            Self::F32(value) => writer.f32(*value),
            Self::U64(value) => writer.u64(*value),
            Self::Vector3(vector) => vector.iter().for_each(|value| writer.f32(*value)),
            Self::String(text) => writer.cstring(text.as_bytes(), "a record's string")?,
        }
        Ok(())
    }
}

/// One field of a class's record: its name and type as the source gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Field {
    pub name: &'static str,
    pub kind: Kind,
    /// DWARF's member offset in the record class.
    pub member_offset: usize,
}

/// A table class: its record type, extension, version and the fields `loadData` reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Tbl2Class {
    /// The resource class, `rAchievement`.
    pub class: &'static str,
    /// Its record type `T`, `cAchievementData`.
    pub element: &'static str,
    /// `getExt()`, without the dot.
    pub extension: &'static str,
    /// `getDataVersion()`.
    pub version: u32,
    /// `loadData`'s reads, in order.
    pub fields: &'static [Field],
}

/// A table file's contents: its records, each the values of its class's fields in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Table {
    pub records: Vec<Vec<Value>>,
}

impl Tbl2Class {
    /// Reads a table file in `layout`: the version must be the class's, and the file must end
    /// with the last record.
    pub fn read(&self, bytes: &[u8], _layout: Layout) -> Result<Table, Error> {
        let mut reader = Reader::new(bytes);
        let version = reader.u32("the version")?;
        if version != self.version {
            return Err(Error::Unexpected {
                what: "the version",
                at: 0,
                found: version.into(),
                expected: self.version.into(),
            });
        }
        let count = reader.u32("the record count")?;
        // The count comes from the file: reserve no more than its bytes could hold.
        let mut records = Vec::with_capacity(usize::try_from(count).unwrap_or(0).min(bytes.len()));
        for _ in 0..count {
            let record = self
                .fields
                .iter()
                .map(|field| Value::read(field.kind, &mut reader))
                .collect::<Result<_, _>>()?;
            records.push(record);
        }
        reader.finish()?;
        Ok(Table { records })
    }

    /// Writes `table` in `layout`: the version, the count and each record, whose values must
    /// have the class's fields' types.
    pub fn write(&self, table: &Table, _layout: Layout) -> Result<Vec<u8>, Error> {
        let mut writer = Writer::default();
        writer.u32(self.version);
        writer.u32(Writer::len32(table.records.len(), "the record count")?);
        for record in &table.records {
            let kinds = record.iter().map(Value::kind);
            if !kinds.eq(self.fields.iter().map(|field| field.kind)) {
                return Err(Error::Invalid {
                    what: "a record",
                    why: "its values are not the class's fields",
                });
            }
            record
                .iter()
                .try_for_each(|value| value.write(&mut writer))?;
        }
        Ok(writer.bytes)
    }

    /// The field table: the file's head, then the record's fields from the record's start.
    pub fn field_table(&self, _layout: Layout) -> Vec<FieldRow> {
        let head = [("version", 0), ("count", 4)].map(|(name, offset)| FieldRow {
            record: "rTbl2",
            name,
            kind: "u32",
            offset: Some(offset),
            width: Some(4),
            member_offset: None,
        });
        let mut offset = Some(0);
        let fields = self.fields.iter().map(|field| {
            let width = field.kind.width();
            let row = FieldRow {
                record: self.element,
                name: field.name,
                kind: field.kind.name(),
                offset,
                width,
                member_offset: Some(field.member_offset),
            };
            offset = offset.zip(width).map(|(offset, width)| offset + width);
            row
        });
        head.into_iter().chain(fields).collect()
    }
}

/// The class whose files have `extension`, if this module reads it.
pub fn by_extension(extension: &str) -> Option<&'static Tbl2Class> {
    CLASSES.iter().find(|class| class.extension == extension)
}
