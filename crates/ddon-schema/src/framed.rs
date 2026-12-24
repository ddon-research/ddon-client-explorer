//! The framed classes: resource classes whose own `load(MtStream&)` wraps the stream in an
//! `MtDataReader`, compares a `u32` magic and a `u32` version with its constants, and then
//! reads the class's members (`rQuestMarkerInfo::load`, `rQuestMarkerInfo.cpp`).
//!
//! The members are read as an rTbl2 record's are ([`crate::tbl2`]): fixed-width
//! little-endian scalars through `MtDataReader` and `nDDOIO::readData`, an `MtVector3` as three
//! `f32`, a `res_ptr` as a class name and, when that is not empty, a path, a fixed array or a
//! nested class as its members' reads, and an `MtTypedArray<T>` (`nDDOIO::readMtArray`) as a
//! `u32` count and each element's `load`.
//!
//! Each class is a version enum generated from its sources by `cargo xtask tbl2`: its magic,
//! the version `load` compares (the one the season 2 build loads) over its members' record,
//! and the raw `Unknown`. Every value is read at its own width, so the PC and PS4 layouts are
//! the same bytes. [`UNREAD`] lists the framed classes the generator does not read, with the
//! statement that stops it or the module that reads the class.

#[rustfmt::skip]
mod classes;
pub mod season1;

pub use crate::area_info::{
    AreaInfo, AreaInfoEntryS1, AreaInfoV2, AreaInfoV2S1, RAreaInfoCAreaInfo,
};
pub(crate) use classes::with_framed;
pub use classes::*;
