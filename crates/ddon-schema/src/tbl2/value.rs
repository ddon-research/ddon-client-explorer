//! One field's value: read by its kind, written back the same, and checked against a kind.

use super::{Field, Kind, Table, Tbl2Class, by_class};
use crate::stream::{Reader, Writer};
use crate::{Error, Text};
use serde::{Deserialize, Serialize};

/// One value of a record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Value {
    U8(u8),
    S8(i8),
    /// A [`Kind::Bool`] or a [`Kind::Bool32`].
    Bool(bool),
    U16(u16),
    S16(i16),
    U32(u32),
    S32(i32),
    F32(#[serde(with = "crate::float")] f32),
    U64(u64),
    Vector3(#[serde(with = "crate::float::array")] [f32; 3]),
    String(Text),
    /// A [`Kind::Resource`]: `None` where the file names no resource.
    Resource(Option<ResourceRef>),
    /// A [`Kind::Words`]: the words; the count before them is their number.
    Words(Vec<u32>),
    /// A [`Kind::List`]: its records, each its element's values; the count is their number.
    List(Vec<Vec<Value>>),
    /// A [`Kind::Table`]: the embedded table's head and records.
    Table(Table),
}

/// A resource a `res_ptr` names: its class's name and its path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceRef {
    pub class: Text,
    pub path: Text,
}

const WHAT: &str = "a record's field";

impl Value {
    /// Whether the value is one `kind` holds.
    pub fn is(&self, kind: Kind) -> bool {
        match (self, kind) {
            (Self::List(records), Kind::List(list)) => {
                records.iter().all(|record| matches(record, list.fields))
            }
            (Self::Table(table), Kind::Table(class)) => by_class(class).is_some_and(|class| {
                matches(&table.head, class.head)
                    && table
                        .records
                        .iter()
                        .all(|record| matches(record, class.fields))
            }),
            (Self::U8(_), Kind::U8)
            | (Self::S8(_), Kind::S8)
            | (Self::Bool(_), Kind::Bool | Kind::Bool32)
            | (Self::U16(_), Kind::U16)
            | (Self::S16(_), Kind::S16)
            | (Self::U32(_), Kind::U32)
            | (Self::S32(_), Kind::S32)
            | (Self::F32(_), Kind::F32)
            | (Self::U64(_), Kind::U64)
            | (Self::Vector3(_), Kind::Vector3)
            | (Self::String(_), Kind::String)
            | (Self::Resource(_), Kind::Resource)
            | (Self::Words(_), Kind::Words) => true,
            _ => false,
        }
    }

    pub(super) fn read(kind: Kind, reader: &mut Reader<'_>) -> Result<Self, Error> {
        Ok(match kind {
            Kind::U8 => Self::U8(reader.u8(WHAT)?),
            Kind::S8 => Self::S8(i8::from_le_bytes([reader.u8(WHAT)?])),
            Kind::Bool => Self::Bool(boolean(reader, |reader| reader.u8(WHAT).map(u32::from))?),
            Kind::Bool32 => Self::Bool(boolean(reader, |reader| reader.u32(WHAT))?),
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
            Kind::Resource => {
                let class = reader.cstring("a resource's class")?;
                if class.is_empty() {
                    Self::Resource(None)
                } else {
                    let path = reader.cstring("a resource's path")?;
                    Self::Resource(Some(ResourceRef {
                        class: Text::from(class),
                        path: Text::from(path),
                    }))
                }
            }
            Kind::Words => {
                let count = counted(reader, 4, "a bit set's word count")?;
                let words = (0..count)
                    .map(|_| reader.u32("a bit set's word"))
                    .collect::<Result<_, _>>()?;
                Self::Words(words)
            }
            Kind::List(list) => {
                let count = counted(reader, 1, "a list's count")?;
                let records = (0..count)
                    .map(|_| read_record(list.fields, reader))
                    .collect::<Result<_, _>>()?;
                Self::List(records)
            }
            Kind::Table(class) => Self::Table(embedded(class)?.read_from(reader)?),
        })
    }

    /// Writes the value as `kind` stores it (a bool's width, a list's fields).
    fn write(&self, kind: Kind, writer: &mut Writer) -> Result<(), Error> {
        match self {
            Self::U8(value) => writer.u8(*value),
            Self::S8(value) => writer.bytes.extend_from_slice(&value.to_le_bytes()),
            Self::Bool(value) if kind == Kind::Bool => writer.u8(u8::from(*value)),
            Self::Bool(value) => writer.u32(u32::from(*value)),
            Self::U16(value) => writer.u16(*value),
            Self::S16(value) => writer.bytes.extend_from_slice(&value.to_le_bytes()),
            Self::U32(value) => writer.u32(*value),
            Self::S32(value) => writer.bytes.extend_from_slice(&value.to_le_bytes()),
            Self::F32(value) => writer.f32(*value),
            Self::U64(value) => writer.u64(*value),
            Self::Vector3(vector) => vector.iter().for_each(|value| writer.f32(*value)),
            Self::String(text) => writer.cstring(text.as_bytes(), "a record's string")?,
            Self::Resource(None) => writer.u8(0),
            Self::Resource(Some(resource)) => {
                if resource.class.as_bytes().is_empty() {
                    return Err(Error::Invalid {
                        what: "a resource's class",
                        why: "an empty class name reads back as no resource",
                    });
                }
                writer.cstring(resource.class.as_bytes(), "a resource's class")?;
                writer.cstring(resource.path.as_bytes(), "a resource's path")?;
            }
            Self::Words(words) => {
                writer.u32(Writer::len32(words.len(), "a bit set's word count")?);
                for word in words {
                    writer.u32(*word);
                }
            }
            Self::List(records) => {
                writer.u32(Writer::len32(records.len(), "a list's count")?);
                if let Kind::List(list) = kind {
                    for record in records {
                        write_record(record, list.fields, writer)?;
                    }
                }
            }
            Self::Table(table) => {
                if let Kind::Table(class) = kind {
                    embedded(class)?.write_to(table, writer)?;
                }
            }
        }
        Ok(())
    }
}

/// The class of an embedded table, which the generator only emits for a class it reads.
fn embedded(class: &str) -> Result<&'static Tbl2Class, Error> {
    by_class(class).ok_or(Error::Invalid {
        what: "an embedded table",
        why: "its class is not one the schema reads",
    })
}

/// A bool stored as 0 or 1; any other value would not survive the round trip.
fn boolean(
    reader: &mut Reader<'_>,
    read: impl FnOnce(&mut Reader<'_>) -> Result<u32, Error>,
) -> Result<bool, Error> {
    let at = reader.at();
    match read(reader)? {
        0 => Ok(false),
        1 => Ok(true),
        found => Err(Error::Unexpected {
            what: "a bool",
            at,
            found: found.into(),
            expected: 1,
        }),
    }
}

/// A `u32` count of items at least `width` bytes each, refused when the rest of the file could
/// not hold them.
fn counted(reader: &mut Reader<'_>, width: usize, what: &'static str) -> Result<u32, Error> {
    let at = reader.at();
    let count = reader.u32(what)?;
    let fits = usize::try_from(count)
        .ok()
        .and_then(|count| count.checked_mul(width))
        .is_some_and(|bytes| bytes <= reader.remaining());
    if fits {
        Ok(count)
    } else {
        Err(Error::Truncated { what, at })
    }
}

/// Whether a record's values are the fields' kinds, in order.
pub(super) fn matches(record: &[Value], fields: &[Field]) -> bool {
    record.len() == fields.len()
        && record
            .iter()
            .zip(fields)
            .all(|(value, field)| value.is(field.kind))
}

/// One record: each field's value, in order.
pub(crate) fn read_record(fields: &[Field], reader: &mut Reader<'_>) -> Result<Vec<Value>, Error> {
    fields
        .iter()
        .map(|field| Value::read(field.kind, reader))
        .collect()
}

/// One record's values, which must be the fields' kinds.
pub(crate) fn write_record(
    record: &[Value],
    fields: &[Field],
    writer: &mut Writer,
) -> Result<(), Error> {
    if !matches(record, fields) {
        return Err(Error::Invalid {
            what: "a record",
            why: "its values are not the class's fields",
        });
    }
    record
        .iter()
        .zip(fields)
        .try_for_each(|(value, field)| value.write(field.kind, writer))
}
