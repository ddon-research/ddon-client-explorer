//! rMagicCommandList (`.mgcc`): the chant commands, each a list of stick directions for the
//! easy, the normal and the hard input.
//!
//! `rMagicCommandList::load` (`rMagicCommand.cpp`) reads a `u32` count and that many
//! `cMagicCommandList`, comparing no magic and no version. `cMagicCommandList::importBinary`
//! reads `mMagicCommandListEasy`, `mMagicCommandListNormal` and `mMagicCommandListHard`, each
//! a `u32` count and that many `cMagicCommand`, whose `importBinary` reads `mDegree`, one
//! float. `rMagicCommandList::save` and `exportBinary` write them in that order.
//!
//! The writer computes every count. No value is a pointer, so the PC and PS4 layouts are the
//! same bytes.

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, resource};
use crate::tbl2::types::{F32, List};
use binrw::binrw;

/// A chant command file: the command lists, behind their count.
#[resource(class = "rMagicCommandList", ext = "mgcc", ps4 = Ps4Route::Same)]
#[derive(FieldTable)]
#[field_table(record = "rMagicCommandList")]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MagicCommandList {
    /// `mMagicCommandList`: the command lists, in the file's order.
    #[field(name = "mMagicCommandList", member_offset = 0x70, elements)]
    pub lists: List<CommandList>,
}

/// `cMagicCommandList` as a file holds it: the commands of each difficulty.
#[derive(FieldTable)]
#[field_table(record = "cMagicCommandList")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommandList {
    #[field(name = "mMagicCommandListEasy", member_offset = 0x8, elements)]
    pub easy: List<MagicCommand>,
    #[field(name = "mMagicCommandListNormal", member_offset = 0x28, elements)]
    pub normal: List<MagicCommand>,
    #[field(name = "mMagicCommandListHard", member_offset = 0x48, elements)]
    pub hard: List<MagicCommand>,
}

/// `cMagicCommand` as a file holds it.
#[derive(FieldTable)]
#[field_table(record = "cMagicCommand")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MagicCommand {
    /// `mDegree`: the stick's direction, in degrees.
    #[field(name = "mDegree", member_offset = 0x8)]
    pub degree: F32,
}
