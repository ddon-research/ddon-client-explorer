//! rMotionList (`.lmt`): a unit's motions.
//!
//! `rMotionList::load` (its types in `rMotionList.h` and `nMotion.h`) reads the whole file as
//! one block, `mpHdr`, checks `magic` (`LMT\0`) and `version` (`DATA_VERSION`, 67), and turns
//! each `pmotion` entry that is not 0 into a pointer, then the offsets inside each
//! `nMotion::MOTION_INFO` (its parameters, sequences and key frames). `MOTION_LIST_HDR` is
//! `magic`, `version`, `motion_num` and `motion_num` pointers, 4 bytes each on the PC.
//!
//! The motions after the table are blocks in file order ([`region`]): each record and buffer an
//! offset reaches, the offsets kept as block numbers and written from where the blocks lie. The
//! PS4 layout is the PC image widened by `crate::pc32`'s rMotionList rules (the offsets in
//! every `MOTION_INFO`, `MOTION_PARAM`, `SEQUENCE_INFO` and `KEYFRAME_INFO` to 8 bytes, the
//! records moved by their growth), and a PS4 file is read through the PC image it narrows to. A
//! PC file whose motions carry four zeros the PS4 layout cannot tell from its padding has no
//! PS4 write ([`PS4_AMBIGUOUS`]).

pub mod codec;
pub mod curve;
pub mod param;
pub mod region;
pub mod relayout;
pub mod track;

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, ReadContext, Rest, count, resource};
use crate::pc32::motion::CROSSING;
use crate::{Error, Layout};
use binrw::binrw;
use region::MotionBlock;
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
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "MOTION_LIST_HDR", layout = "pc")]
pub enum MotionList {
    /// `rMotionList::DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 67u16)]
    V67(#[brw(args_raw = ctx)] Motions),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u16, bytes: Rest },
}

/// Version 67's table and motions.
#[derive(FieldTable)]
#[field_table(record = "MOTION_LIST_HDR", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Motions {
    #[field(member_offset = 6)]
    #[br(temp)]
    #[bw(try_calc = count(motions.len(), "motion_num"))]
    motion_num: u16,
    #[field(name = "pmotion", kind = "u32[motion_num]", member_offset = 8)]
    #[br(temp, count = motion_num)]
    #[bw(try_calc = region::table(motions, blocks, start(ctx, motions.len())))]
    pmotion: Vec<u32>,
    /// The motions' records and buffers, in file order, to the end of the file.
    #[field(skip)]
    #[br(parse_with = region::read_blocks, args(&pmotion))]
    #[bw(write_with = region::write_blocks)]
    pub blocks: Vec<MotionBlock>,
    /// `pmotion`: each entry's [`MotionBlock::Motion`] block in [`Motions::blocks`], `None` for
    /// a null pointer.
    #[field(skip)]
    #[br(try_calc = region::motion_numbers(&pmotion, &blocks, start(ctx, pmotion.len())))]
    #[bw(ignore)]
    pub motions: Vec<Option<u32>>,
}

impl Motions {
    /// The motion at `index` of the table, `None` for a null entry or an index past the table.
    pub fn motion(&self, index: usize) -> Result<Option<Motion<'_>>, Error> {
        Motion::read(self, index)
    }

    /// Each block's file offset in the PC layout.
    pub fn places(&self) -> Vec<u64> {
        region::places(
            &self.blocks,
            start(ReadContext::of_layout(Layout::Pc), self.motions.len()),
        )
    }
}

/// The file offset the motions start at: after the header and a table of `count` entries.
fn start(ctx: ReadContext, count: usize) -> u64 {
    crate::wide(ctx.pointer_width().saturating_mul(count).saturating_add(8))
}
