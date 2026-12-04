//! rMotionList (`.lmt`): a unit's motions.
//!
//! `rMotionList::load` (its types in `rMotionList.h` and `nMotion.h`) reads the whole file as
//! one block, `mpHdr`, checks `magic` (`LMT\0`) and `version` (`DATA_VERSION`, 67), and turns
//! each `pmotion` entry that is not 0 into a pointer, then the offsets inside each
//! `nMotion::MOTION_INFO` (its parameters, sequences and key frames). `MOTION_LIST_HDR` is
//! `magic`, `version`, `motion_num` and `motion_num` pointers, 4 bytes each on the PC.
//!
//! The motions after the table are kept as bytes in the PC layout, each table entry's offset
//! into them relative to their start. The PS4 layout is the PC image widened by
//! [`crate::pc32`]'s rMotionList rules (the offsets in every `MOTION_INFO`, `MOTION_PARAM`,
//! `SEQUENCE_INFO` and `KEYFRAME_INFO` to 8 bytes, the records moved by their growth), and a
//! PS4 file is read through the PC image it narrows to. A PC file whose motions carry four
//! zeros the PS4 layout cannot tell from its padding has no PS4 write ([`PS4_AMBIGUOUS`]).

pub mod codec;
pub mod curve;
pub mod param;
pub mod relayout;
pub mod track;

use crate::Error;
use crate::core::model;
use crate::core::{Ctx, FieldTable, Ps4Route, RelBounds, RelOffset, Rest, count, resource};
use crate::pc32::motion::CROSSING;
use binrw::binrw;
use track::Motion;

/// The refusal of a PS4 write that no PS4 reader could give back (see the module's text).
pub const PS4_AMBIGUOUS: Error = Error::Invalid {
    what: "the PS4 translation",
    why: crate::pc32::motion::AMBIGUOUS_WHY,
};

/// A motion list file: `magic`, then the version that selects its layout.
#[resource(
    class = "rMotionList",
    ext = "lmt",
    magic = 0x0054_4d4c_u32,
    ps4 = Ps4Route::ViaPc(&CROSSING),
    season2 = V67,
    region = V67.data
)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq, FieldTable)]
#[field_table(record = "MOTION_LIST_HDR", layout = "pc")]
pub enum MotionList {
    /// `rMotionList::DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 67u16)]
    V67(#[brw(args_raw = ctx)] Motions),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u16, bytes: Rest },
}

/// Version 67's table and motions.
#[derive(FieldTable)]
#[field_table(record = "MOTION_LIST_HDR", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: Ctx))]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Motions {
    #[field(member_offset = 6)]
    #[br(temp)]
    #[bw(try_calc = count(motions.len(), "motion_num"))]
    motion_num: u16,
    /// `pmotion`: each motion's offset in [`Motions::data`], `None` for a null pointer.
    #[field(name = "pmotion", kind = "u32[motion_num]", member_offset = 8)]
    #[br(count = motion_num, args { inner: bounds(ctx, motion_num.into(), None) })]
    #[bw(args_raw = bounds(ctx, motions.len(), Some(data.0.len())))]
    pub motions: Vec<RelOffset>,
    /// The motions, from the end of the table to the end of the file.
    #[field(skip)]
    pub data: Rest,
}

impl Motions {
    /// The motion at `index` of the table, `None` for a null entry or an index past the table.
    /// A motion that does not lie in [`Motions::data`] is refused by name.
    pub fn motion(&self, index: usize) -> Result<Option<Motion<'_>>, Error> {
        Motion::read(self, index)
    }
}

/// Where the motions lie: after the header and a table of `count` entries, `data` bytes long
/// when it is known (on write) or to the end of the file.
fn bounds(ctx: Ctx, count: usize, data: Option<usize>) -> RelBounds {
    let start = ctx.pointer_width().saturating_mul(count).saturating_add(8);
    let offset = |at: usize| u64::try_from(at).unwrap_or(u64::MAX);
    RelBounds::new(
        ctx,
        offset(start),
        data.map(|len| offset(start.saturating_add(len))),
        "pmotion",
    )
}
