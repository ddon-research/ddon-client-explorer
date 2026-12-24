//! rFreeF32Tbl (`.f2p`): floats found by a tag, one, three or four to a tag.
//!
//! `rFreeF32Tbl::load` (`rFreeF32Tbl.cpp`) reads `stHeader` (`rFreeF32Tbl.h`: `Version`, which
//! it refuses unless it is `DATA_VERSION`, and `TagNum`, `u32` each), then the rest of the file
//! behind it: `TagNum` `stTag`s (`Tag`, `Type` and `pVal`, a pointer the file holds as an
//! offset from the header's start and the load turns into an address), then the floats the
//! pointers name, which `getIndexF32` reads through them.
//!
//! The model keeps each tag's offset as the file holds it and the floats after the tags in the
//! file's order; the writer computes `TagNum`. A tag's pointer is four bytes in a PC file and
//! eight in a PS4 file, whose offsets differ with it, so the PS4 layout is refused by name.
#![expect(
    clippy::unit_arg,
    reason = "binrw passes the unit to a parser that takes no argument"
)]

use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, position, resource, stream_end};
use crate::tbl2::types::{F32, List};
use binrw::{BinRead, BinResult, binrw};

/// What a PS4 file is refused for.
pub const PS4_WHAT: &str = "rFreeF32Tbl's PS4 layout";
/// Why a PS4 file is refused.
pub const PS4_WHY: &str = "a tag's pointer is eight bytes there, and its offsets are not these";

/// The refusal of a PS4 file.
pub const PS4_REFUSED: Error = Error::Invalid {
    what: PS4_WHAT,
    why: PS4_WHY,
};

/// A float table file: the version that selects its layout.
#[resource(
    class = "rFreeF32Tbl",
    ext = "f2p",
    ps4 = Ps4Route::Refused { what: PS4_WHAT, why: PS4_WHY },
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rFreeF32Tbl::stHeader", version = "Version")]
pub enum FreeF32Tbl {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 2u32)]
    V2(Table),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 2's members: the tags, then the floats they name.
#[derive(FieldTable)]
#[field_table(record = "rFreeF32Tbl::stHeader")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    /// `Tags`, `TagNum` of them.
    #[field(name = "Tags", elements)]
    pub tags: List<Tag>,
    /// The floats after the tags, to the file's end.
    #[field(name = "the floats", kind = "f32[]")]
    #[br(parse_with = read_floats)]
    pub values: Vec<F32>,
}

/// `rFreeF32Tbl::stTag` as a PC file holds it.
#[derive(FieldTable)]
#[field_table(record = "rFreeF32Tbl::stTag")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tag {
    /// `Tag`: the value a lookup names the floats by.
    #[field(name = "Tag", member_offset = 0x0)]
    pub tag: u32,
    /// `Type`.
    #[field(name = "Type", member_offset = 0x4)]
    pub kind: u32,
    /// `pVal`: the offset of the tag's first float from the file's start.
    #[field(name = "pVal", member_offset = 0x8)]
    pub val: u32,
}

/// The floats from the stream's position to its end; bytes short of a float stay unread.
#[binrw::parser(reader, endian)]
fn read_floats() -> BinResult<Vec<F32>> {
    let room = stream_end(reader)?.saturating_sub(position(reader)?);
    (0..room / 4)
        .map(|_| F32::read_options(reader, endian, ()))
        .collect()
}
