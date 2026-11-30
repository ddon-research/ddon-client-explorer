//! The generic `rTbl2<T>` table: 161 of the game's resource classes.
//!
//! `rTbl2<T>::load` wraps the stream in an `MtDataReader` and calls `loadRoot`, which reads a
//! `u32` version and fails unless it equals the class's `getDataVersion()`; the default
//! `loadCore` reads a `u32` count and calls the class's `loadData` once per record
//! (`recompilation/src/DD_ONLINE/prog/rTbl2.h`; the client docs' `reference/formats/rtbl2.md`).
//! A class that overrides `loadCore` reads its own head first (the resource's own members, a
//! magic word) and then the records as the default does.
//!
//! Each record is the reads `loadData` makes, in its order, through `MtDataReader` and
//! `nDDOIO::readData` (`recompilation/src/generated/shared/nDDOIO.h`): fixed-width
//! little-endian scalars, a `bool` as one byte, an `MtVector3` as three `f32`
//! (`MtDataReader::readV3`), an `MtString` as a NUL-terminated string
//! (`MtDataReader::readString`), a `cBitSet<N>` as a word count and the words
//! (`readDataArray`), a `res_ptr<T>` as a class name and, when that is not empty, a path; a
//! fixed array or a nested class as its members' reads, in order; an `MtTypedArray<T>` or a
//! counted loop as a `u32` count and each element's `load`; a table the record's constructor
//! allocates and `loadData` reads with `loadRoot` as that class's whole table, its version
//! included ([`Kind::Table`]).
//!
//! The PC and PS4 layouts are the same bytes: every value is read at its own width, and no
//! record holds a pointer. [`CLASSES`] is generated from the reconstruction's sources by
//! `cargo xtask tbl2`, each class cited to them; [`UNREAD`] lists the table classes it cannot
//! read yet, with the statement that stops it.

#[rustfmt::skip]
mod classes;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_embedded;
#[cfg(test)]
mod tests_variable;
mod value;

pub use classes::{CLASSES, UNREAD};
pub use value::{ResourceRef, Value};

use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow, Layout};
use serde::{Deserialize, Serialize};
pub(crate) use value::{read_record, write_record};

/// What one read takes from the stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    U8,
    S8,
    /// One byte, 0 or 1 (`readData(bool&)` reads `readU8() != 0`; another byte would not
    /// survive the round trip, so it is refused).
    Bool,
    /// `readU32() != 0`: four bytes, 0 or 1.
    Bool32,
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
    /// `res_ptr<T>`: a class name to a NUL and, when it is not empty, the path to a NUL.
    Resource,
    /// `cBitSet<N>`: a `u32` word count and the words; the writer counts the words it holds.
    Words,
    /// A counted list: a `u32` count and its records.
    List(List),
    /// An `rTbl2` table of the named class embedded in the record (`loadRoot` on a member the
    /// record's constructor allocates): the class's version, head, count and records.
    Table(&'static str),
}

/// A counted list's records: its element class and the reads of each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct List {
    pub element: &'static str,
    pub fields: &'static [Field],
}

impl Kind {
    /// The type's name in the field table.
    pub const fn name(self) -> &'static str {
        match self {
            Self::U8 => "u8",
            Self::S8 => "s8",
            Self::Bool => "bool",
            Self::Bool32 => "bool32",
            Self::U16 => "u16",
            Self::S16 => "s16",
            Self::U32 => "u32",
            Self::S32 => "s32",
            Self::F32 => "f32",
            Self::U64 => "u64",
            Self::Vector3 => "vector3",
            Self::String => "string",
            Self::Resource => "resource",
            Self::Words => "words",
            Self::List(_) => "list",
            Self::Table(_) => "table",
        }
    }

    /// The width on disk, `None` for a variable one.
    pub const fn width(self) -> Option<usize> {
        match self {
            Self::U8 | Self::S8 | Self::Bool => Some(1),
            Self::U16 | Self::S16 => Some(2),
            Self::U32 | Self::S32 | Self::F32 | Self::Bool32 => Some(4),
            Self::U64 => Some(8),
            Self::Vector3 => Some(12),
            Self::String | Self::Resource | Self::Words | Self::List(_) | Self::Table(_) => None,
        }
    }
}

/// One read of a record: the member it fills, as the source names it, and its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Field {
    /// The member's path: `mID`, `mPos.x`, `mHp_Cor[3]`; a temporary's name where the read
    /// value is not stored as it is.
    pub name: &'static str,
    pub kind: Kind,
    /// DWARF's member offset in the record class, where the path resolves to one.
    pub member_offset: Option<usize>,
}

/// A table class: its record type, extension, version, the head its `loadCore` reads and the
/// reads of its `loadData`.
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
    /// The reads of an overriding `loadCore` before the record count; empty for the default.
    pub head: &'static [Field],
    /// `loadData`'s reads, in order.
    pub fields: &'static [Field],
}

/// A table class the schema does not read yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Unread {
    pub class: &'static str,
    pub extension: &'static str,
    /// The statement or member that stops the generator.
    pub reason: &'static str,
}

/// A table file's contents: the head's values, then its records, each the values of its
/// class's fields in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Table {
    #[serde(default)]
    pub head: Vec<Value>,
    pub records: Vec<Vec<Value>>,
}

const fn f(name: &'static str, kind: Kind, member_offset: Option<usize>) -> Field {
    Field {
        name,
        kind,
        member_offset,
    }
}

const fn list(
    name: &'static str,
    element: &'static str,
    member_offset: Option<usize>,
    fields: &'static [Field],
) -> Field {
    f(name, Kind::List(List { element, fields }), member_offset)
}

const fn class(
    class: &'static str,
    element: &'static str,
    extension: &'static str,
    version: u32,
    head: &'static [Field],
    fields: &'static [Field],
) -> Tbl2Class {
    Tbl2Class {
        class,
        element,
        extension,
        version,
        head,
        fields,
    }
}

impl Tbl2Class {
    /// Reads a table file in `layout`: the version must be the class's, and the file must end
    /// with the last record.
    pub fn read(&self, bytes: &[u8], _layout: Layout) -> Result<Table, Error> {
        let mut reader = Reader::new(bytes);
        let table = self.read_from(&mut reader)?;
        reader.finish()?;
        Ok(table)
    }

    /// The table at the reader: `rTbl2<T>::loadRoot`, which a file holds alone and a record
    /// may embed.
    pub(crate) fn read_from(&self, reader: &mut Reader<'_>) -> Result<Table, Error> {
        let at = reader.at();
        let version = reader.u32("the version")?;
        if version != self.version {
            return Err(Error::Unexpected {
                what: "the version",
                at,
                found: version.into(),
                expected: self.version.into(),
            });
        }
        let head = read_record(self.head, reader)?;
        let count = reader.u32("the record count")?;
        // The count comes from the file: reserve no more than its bytes could hold.
        let room = reader.remaining();
        let mut records = Vec::with_capacity(usize::try_from(count).unwrap_or(0).min(room));
        for _ in 0..count {
            records.push(read_record(self.fields, reader)?);
        }
        Ok(Table { head, records })
    }

    /// Writes `table` in `layout`: the version, the head, the count and each record, whose
    /// values must have the class's fields' kinds.
    pub fn write(&self, table: &Table, _layout: Layout) -> Result<Vec<u8>, Error> {
        let mut writer = Writer::default();
        self.write_to(table, &mut writer)?;
        Ok(writer.bytes)
    }

    /// The table at the writer's end.
    pub(crate) fn write_to(&self, table: &Table, writer: &mut Writer) -> Result<(), Error> {
        writer.u32(self.version);
        write_record(&table.head, self.head, writer)?;
        writer.u32(Writer::len32(table.records.len(), "the record count")?);
        for record in &table.records {
            write_record(record, self.fields, writer)?;
        }
        Ok(())
    }

    /// The field table: the file's head, then the record's fields from the record's start,
    /// then each list's element fields from the element's start.
    pub fn field_table(&self, _layout: Layout) -> Vec<FieldRow> {
        let version = FieldRow {
            record: "rTbl2",
            name: "version",
            kind: "u32",
            offset: Some(0),
            width: Some(4),
            member_offset: None,
        };
        let mut rows = vec![version];
        let count_at = rows_of(self.class, self.head, Some(4), &mut rows);
        rows.push(FieldRow {
            record: "rTbl2",
            name: "count",
            kind: "u32",
            offset: count_at,
            width: Some(4),
            member_offset: None,
        });
        rows_of(self.element, self.fields, Some(0), &mut rows);
        rows
    }
}

/// The rows of `fields` from `offset`, and each list's element after them; the offset after
/// the last field.
fn rows_of(
    record: &'static str,
    fields: &[Field],
    mut offset: Option<usize>,
    rows: &mut Vec<FieldRow>,
) -> Option<usize> {
    let mut lists = Vec::new();
    for field in fields {
        let width = field.kind.width();
        rows.push(FieldRow {
            record,
            name: field.name,
            kind: field.kind.name(),
            offset,
            width,
            member_offset: field.member_offset,
        });
        offset = offset.zip(width).map(|(offset, width)| offset + width);
        if let Kind::List(list) = field.kind {
            lists.push(list);
        }
    }
    for list in lists {
        rows_of(list.element, list.fields, Some(0), rows);
    }
    offset
}

/// The class named `class`, if this module reads it.
pub fn by_class(class: &str) -> Option<&'static Tbl2Class> {
    CLASSES.iter().find(|table| table.class == class)
}

/// The class whose files have `extension`, if this module reads it.
pub fn by_extension(extension: &str) -> Option<&'static Tbl2Class> {
    CLASSES.iter().find(|class| class.extension == extension)
}
