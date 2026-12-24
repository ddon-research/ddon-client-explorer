//! The generic `rTbl2<T>` table: 161 of the game's resource classes.
//!
//! `rTbl2<T>::load` wraps the stream in an `MtDataReader` and calls `loadRoot`, which reads a
//! `u32` version, the class's `getDataVersion()` (`rTbl2.h`); the default `loadCore` reads a
//! `u32` count and calls the class's `loadData` once per record. A class that overrides
//! `loadCore` reads its own head first (the resource's own members, a magic word) and then the
//! records as the default does.
//!
//! An `rTable` class's `loadData(MtDataReader&)` reads its records the same way under another
//! header (`rEmEffectTable::loadData`): `rTable::mMagic` (`TBL\0`) as a `u32`, a `u16` version
//! it compares with the record class's `DATA_VERSION`, a `u16` it keeps (`dmy`), a `u32` count
//! and each record's `loadData(in, pObj)`.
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

/// The field type of a table class another class's records embed: a whole table, version
/// included, of variable width.
macro_rules! embedded {
    ($name:ident) => {
        impl crate::core::FieldType for $name {
            fn kind(_: crate::core::ReadContext) -> &'static str {
                "table"
            }

            fn width(_: crate::core::ReadContext) -> Option<usize> {
                None
            }
        }
    };
}
pub(crate) use embedded;

#[rustfmt::skip]
mod classes;
pub mod season1;
pub mod types;

pub(crate) use classes::with_tables;
pub use classes::*;
pub use types::{ResourceRef, Tbl2Body, rtable_rows, table_rows};

use serde::Serialize;

/// A table class the schema does not read yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Unread {
    pub class: &'static str,
    pub extension: &'static str,
    /// The statement or member that stops the generator.
    pub reason: &'static str,
}
