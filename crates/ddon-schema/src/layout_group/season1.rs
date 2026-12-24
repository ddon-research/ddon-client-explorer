//! `rLayoutGroupParamList` version 51, the season 1 build's layout groups: the magic, the
//! version, a `u32` the load reads before `mGroupList`, `mGroupList`, `groupNum`, then, when it
//! is not 0, `nLayoutGroupParam::NeedAllocCountInfo` as eleven `u32` totals and the groups.
//! Each group is `cGroupParam::load`'s season 2 reads followed by a `bool`; when it is not 0,
//! a `u32` count of points, each a vector (`readV3`) and an `f32`.

use super::GroupParam;
use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, count};
use crate::tbl2::types::{Array, F32, List};
use binrw::binrw;

/// `nLayoutGroupParam::NeedAllocCountInfo`'s length in version 51.
pub const NEED_ALLOC_V51: usize = 11;

/// Totals present where the file holds no group, or absent where it holds one.
const TOTALS_V51: Error = Error::Invalid {
    what: "nLayoutGroupParam::NeedAllocCountInfo",
    why: "is present exactly when the file holds a group",
};

/// A group's points present where its flag is 0, or absent where it is not.
const POINTS_V51: Error = Error::Invalid {
    what: "a group's points",
    why: "are present exactly when the flag before them is not 0",
};

/// Version 51's members: the header word, the group words, the totals and the groups.
#[derive(FieldTable)]
#[field_table(record = "rLayoutGroupParamList")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct GroupListV51 {
    /// The `u32` the load reads after the version, kept as the file holds it.
    #[field(name = "format_version")]
    pub format_version: u32,
    /// `mGroupList`: a word per group slot, negative as an `s32` for each slot whose group the
    /// file holds.
    #[field(name = "mGroupList", kind = "u32[count]")]
    pub group_list: List<u32>,
    #[field(name = "groupNum")]
    #[br(temp)]
    #[bw(try_calc = count(groups.len(), "groupNum"))]
    group_num: u32,
    /// `nLayoutGroupParam::NeedAllocCountInfo`, kept as the file holds it; absent when the
    /// file holds no group.
    #[field(skip)]
    #[br(if(group_num != 0))]
    #[bw(assert(totals.is_some() != groups.is_empty(), TOTALS_V51))]
    pub totals: Option<[u32; NEED_ALLOC_V51]>,
    /// `mpGroupParamBuff`: the groups, in `mGroupList`'s order.
    #[field(skip, elements)]
    #[br(count = group_num)]
    pub groups: Vec<GroupParamV51>,
}

/// `cGroupParam::load` in version 51: season 2's reads, then the flag and its points.
#[derive(FieldTable)]
#[field_table(record = "cGroupParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct GroupParamV51 {
    #[field(record)]
    pub group: GroupParam,
    /// The flag, kept as the file holds it; the points follow when it is not 0.
    #[field(name = "has_points")]
    pub has_points: u8,
    #[field(skip, elements = "GroupPointV51")]
    #[br(if(has_points != 0))]
    #[bw(assert(points.is_some() == (*has_points != 0), POINTS_V51))]
    pub points: Option<List<GroupPointV51>>,
}

/// One point of a group in version 51: a vector and an `f32`.
#[derive(FieldTable)]
#[field_table(record = "cGroupParam point")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct GroupPointV51 {
    #[field(name = "position", kind = "vector3")]
    pub position: Array<F32, 3>,
    #[field(name = "value")]
    pub value: F32,
}
