//! rOccluder (`.occ`): a stage's occluders, each a quad that hides what lies behind it.
//!
//! `rOccluder::save` (`rOccluder.cpp`) writes its `HEADER` (`rOccluder.h`: the magic `OCC\0`,
//! `DATA_VERSION` as a `u16` and a `u16` `dummy` it leaves unset, zero in a file), then
//! `mOccluderCount` (`u32`) and each `cQuad` by `cQuad::save`: `mActive` (one byte), then
//! `mQuad` as memory holds it, four `MtVector3` of sixteen bytes each. `rOccluder::load` reads
//! the same and refuses another magic or version.
//!
//! The writer computes the count from the quads it holds. No value is a pointer, so the PC and
//! PS4 layouts are the same bytes.

use crate::core::model;
use crate::core::{FieldTable, FieldType, Ps4Route, ReadContext, Rest, Zeros, resource};
use crate::tbl2::types::{Array, Bool, F32, List};
use binrw::binrw;

/// An occluder file: the magic, then the version that selects its layout.
#[resource(
    class = "rOccluder",
    ext = "occ",
    magic = 0x0043_434f_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rOccluder")]
pub enum Occluder {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 3411u16)]
    V3411(Quads),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u16, bytes: Rest },
}

/// Version 3411's members: the rest of the header, then the quads.
#[derive(FieldTable)]
#[field_table(record = "rOccluder")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quads {
    #[field(name = "dummy", kind = "u16")]
    #[br(temp)]
    #[bw(calc = Zeros)]
    dummy: Zeros<2>,
    #[field(name = "mpOccluder", member_offset = 0x78, elements)]
    pub quads: List<Quad>,
}

/// `rOccluder::cQuad`: one occluder.
#[derive(FieldTable)]
#[field_table(record = "rOccluder::cQuad")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Quad {
    #[field(name = "mActive", member_offset = 0x50)]
    pub active: Bool,
    /// `mQuad`: the quad's four corners.
    #[field(name = "mQuad", kind = "vector3[4]", member_offset = 0x10)]
    pub quad: Array<Vector3, 4>,
}

/// An `MtVector3` as memory holds it: `x`, `y` and `z`, then four bytes no field holds. In a
/// document it is its three values.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[serde(transparent)]
pub struct Vector3 {
    pub xyz: Array<F32, 3>,
    #[br(temp)]
    #[bw(calc = Zeros)]
    padding: Zeros<4>,
}

impl FieldType for Vector3 {
    fn kind(_: ReadContext) -> &'static str {
        "vector3"
    }

    fn width(_: ReadContext) -> Option<usize> {
        Some(16)
    }
}
