//! The generic `rTbl2<T>` table: 161 of the game's resource classes.
//!
//! `rTbl2<T>::load` wraps the stream in an `MtDataReader` and calls `loadRoot`, which reads a
//! `u32` version, the class's `getDataVersion()` (`rTbl2.h`); the default `loadCore` reads a
//! `u32` count and calls the class's `loadData` once per record. A class that overrides
//! `loadCore` reads its own head first (the resource's own members, a magic word) and then the
//! records as the default does.
//!
//! Each record is the reads `loadData` makes, in its order, through `MtDataReader` and
//! `nDDOIO::readData` (`nDDOIO.h`): fixed-width little-endian scalars, a `bool` as one byte, an
//! `MtVector3` as three `f32` (`MtDataReader::readV3`), an `MtString` as a NUL-terminated
//! string (`MtDataReader::readString`), a `cBitSet<N>` as a word count and the words
//! (`readDataArray`), a `res_ptr<T>` as a class name and, when that is not empty, a path; a
//! fixed array or a nested class as its members' reads, in order; an `MtTypedArray<T>` or a
//! counted loop as a `u32` count and each element's `load`; a table the record's constructor
//! allocates and `loadData` reads with `loadRoot` as that class's whole table, its version
//! included.
//!
//! The PC and PS4 layouts are the same bytes: every value is read at its own width, and no
//! record holds a pointer. Each class is a type of its own, generated from its sources by
//! `cargo xtask tbl2`: a version enum over [`Tbl2Body`], its records binrw structs with their
//! fields named as the sources name them ([`types`]'s values). [`UNREAD`] lists the table
//! classes the generator cannot read yet, with the statement that stops it.
//!
//! [`Field`], [`Kind`] and [`Value`] read a record by a table of its reads, for the classes
//! whose records are kept that way.

/// The field type of a table class another class's records embed: a whole table, version
/// included, of variable width.
macro_rules! embedded {
    ($name:ident) => {
        impl crate::core::FieldType for $name {
            fn kind(_: crate::core::Ctx) -> &'static str {
                "table"
            }

            fn width(_: crate::core::Ctx) -> Option<usize> {
                None
            }
        }
    };
}
pub(crate) use embedded;

#[rustfmt::skip]
mod classes;
pub mod types;
mod value;

pub(crate) use classes::with_tables;
pub use classes::*;
pub use types::{Tbl2Body, table_rows};
pub use value::{ResourceRef, Value};

use serde::Serialize;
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
            Self::String | Self::Resource | Self::Words | Self::List(_) => None,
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
    /// The member's offset in the record class in memory, where the path resolves to one.
    pub member_offset: Option<usize>,
}

/// A table class the schema does not read yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Unread {
    pub class: &'static str,
    pub extension: &'static str,
    /// The statement or member that stops the generator.
    pub reason: &'static str,
}
