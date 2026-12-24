//! rLayoutGroupParamList (`.gpl`): a stage part's layout groups, each with its load, set and
//! delete conditions, the layout cells it covers and its trigger shapes.
//!
//! `rLayoutGroupParamList::load` (`rLayoutGroupParam.h`) reads, through an `MtDataReader`: the
//! magic `gpl\0` and the version (64), then `mGroupList` (a `u32` count and that many `u32`
//! words, into an array of `GROUP_NUM` words) and the group count. At a group count of zero
//! the load ends there. Otherwise `nLayoutGroupParam::NeedAllocCountInfo` (nine `u32` totals)
//! sizes one buffer for every group's parts, and one `cGroupParam` ([`GroupParam`]) is read
//! for each of the first `GROUP_NUM` `mGroupList` words that is negative as an `s32`, in
//! order.
//!
//! The writer computes the group count and the totals from the groups; the reader refuses a
//! file whose values are not those the groups give, and the writer groups that are not one per
//! negative `mGroupList` word. Every value is read at its own width and no value is a pointer,
//! so the PS4 file is the PC file.

mod group;
mod season1;

pub use group::{AreaHitShape, GroupParam, IS_PARTS, Id, LifeArea, ZONE};
pub use season1::{GroupListV51, GroupParamV51, GroupPointV51, NEED_ALLOC_V51};

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, count, resource};
use crate::tbl2::types::List;
use crate::zone::ShapeKind;
use crate::{Error, wide};
use binrw::binrw;

/// The magic, `gpl\0`.
pub const MAGIC: u32 = 0x006c_7067;
/// The version the season 2 build loads.
pub const VERSION: u32 = 64;
/// `GROUP_NUM`: the `mGroupList` words the load scans for groups.
pub const GROUP_NUM: usize = 512;

/// Groups that are not one per negative `mGroupList` word.
pub const GROUPS: Error = Error::Invalid {
    what: "the groups",
    why: "one is read for each negative mGroupList word",
};

/// Totals that are not those the groups give.
pub const TOTALS: Error = Error::Invalid {
    what: "nLayoutGroupParam::NeedAllocCountInfo",
    why: "its totals are not those the groups give",
};

/// A layout group file: the magic, then the version that selects its layout.
#[resource(
    class = "rLayoutGroupParamList",
    ext = "gpl",
    magic = 0x006c_7067_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rLayoutGroupParamList")]
pub enum LayoutGroupParamList {
    /// Version 64, the version the season 2 build loads.
    #[brw(magic = 64u32)]
    V64(GroupList),
    /// The version the season 1 build loads (`rLayoutGroupParamList::load`).
    #[field(skip)]
    #[builds(from = 01010004, to = 01020003)]
    #[brw(magic = 51u32)]
    V51(GroupListV51),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl LayoutGroupParamList {
    /// The groups, for a file of the version with a layout.
    pub const fn list(&self) -> Option<&GroupList> {
        match self {
            Self::V64(list) => Some(list),
            Self::V51(_) | Self::Unknown { .. } => None,
        }
    }
}

/// Version 64's members: the group words, the totals and the groups.
#[derive(FieldTable)]
#[field_table(record = "rLayoutGroupParamList")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct GroupList {
    /// `mGroupList`: a word per group slot, negative as an `s32` for each slot whose group the
    /// file holds.
    #[field(name = "mGroupList", kind = "u32[count]", member_offset = 0x70)]
    pub group_list: List<u32>,
    /// `mGroupNum`.
    #[field(name = "groupNum", member_offset = 0x870)]
    #[br(temp, assert(group_num == 0 || u64::from(group_num) == loaded(&group_list), mismatch("groupNum", group_num.into(), loaded(&group_list))))]
    #[bw(try_calc = count(groups.len(), "groupNum"))]
    group_num: u32,
    #[field(skip, elements = "NeedAllocCountInfo")]
    #[br(temp, if(group_num != 0))]
    #[bw(try_calc = totals(groups))]
    totals: Option<NeedAllocCountInfo>,
    /// `mpGroupParamBuff`: the groups, in `mGroupList`'s order.
    #[field(skip, elements)]
    #[br(count = group_num, assert(totals_match(totals.as_ref(), &groups), TOTALS))]
    #[bw(assert(groups.is_empty() || wide(groups.len()) == loaded(group_list), GROUPS))]
    pub groups: Vec<GroupParam>,
}

/// `nLayoutGroupParam::NeedAllocCountInfo`: how many of each part every group holds together.
#[derive(FieldTable)]
#[field_table(record = "nLayoutGroupParam::NeedAllocCountInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NeedAllocCountInfo {
    #[field(name = "IdTotalNum", member_offset = 0x0)]
    pub id_total_num: u32,
    #[field(name = "LifeAreaTotalNum", member_offset = 0x4)]
    pub life_area_total_num: u32,
    #[field(name = "AreaHitShapeTotalNum", member_offset = 0x8)]
    pub area_hit_shape_total_num: u32,
    #[field(name = "ShapeInfoAreaTotalNum", member_offset = 0xc)]
    pub shape_info_area_total_num: u32,
    #[field(name = "ShapeInfoSphereTotalNum", member_offset = 0x10)]
    pub shape_info_sphere_total_num: u32,
    #[field(name = "ShapeInfoCylinderTotalNum", member_offset = 0x14)]
    pub shape_info_cylinder_total_num: u32,
    #[field(name = "ShapeInfoConeTotalNum", member_offset = 0x18)]
    pub shape_info_cone_total_num: u32,
    #[field(name = "ShapeInfoAABBTotalNum", member_offset = 0x1c)]
    pub shape_info_aabb_total_num: u32,
    #[field(name = "ShapeInfoOBBTotalNum", member_offset = 0x20)]
    pub shape_info_obb_total_num: u32,
}

impl NeedAllocCountInfo {
    /// The totals `groups` give: their ids, life areas, area hit shapes (their own, their life
    /// areas' and their kill areas') and each kind of zone shape those hold.
    pub fn of(groups: &[GroupParam]) -> Result<Self, Error> {
        let mut ids = 0;
        let mut life_areas = 0;
        let mut shapes = 0;
        let mut kinds = [0usize; 6];
        for group in groups {
            ids += group.ids.0.len();
            life_areas += group.life_areas.0.len();
            for shape in group.shapes() {
                shapes += 1;
                let kind = match shape.zone.as_ref().map(|zone| &zone.kind) {
                    Some(ShapeKind::Area(_)) => Some(0),
                    Some(ShapeKind::Sphere(_)) => Some(1),
                    Some(ShapeKind::Cylinder(_)) => Some(2),
                    Some(ShapeKind::Cone(_)) => Some(3),
                    Some(ShapeKind::Aabb(_)) => Some(4),
                    Some(ShapeKind::Obb(_)) => Some(5),
                    _ => None,
                };
                if let Some(slot) = kind.and_then(|kind| kinds.get_mut(kind)) {
                    *slot += 1;
                }
            }
        }
        let [area, sphere, cylinder, cone, aabb, obb] = kinds;
        Ok(Self {
            id_total_num: count(ids, "IdTotalNum")?,
            life_area_total_num: count(life_areas, "LifeAreaTotalNum")?,
            area_hit_shape_total_num: count(shapes, "AreaHitShapeTotalNum")?,
            shape_info_area_total_num: count(area, "ShapeInfoAreaTotalNum")?,
            shape_info_sphere_total_num: count(sphere, "ShapeInfoSphereTotalNum")?,
            shape_info_cylinder_total_num: count(cylinder, "ShapeInfoCylinderTotalNum")?,
            shape_info_cone_total_num: count(cone, "ShapeInfoConeTotalNum")?,
            shape_info_aabb_total_num: count(aabb, "ShapeInfoAABBTotalNum")?,
            shape_info_obb_total_num: count(obb, "ShapeInfoOBBTotalNum")?,
        })
    }
}

/// The groups the load reads: one per negative word among the first `GROUP_NUM`.
fn loaded(group_list: &List<u32>) -> u64 {
    wide(
        group_list
            .0
            .iter()
            .take(GROUP_NUM)
            .filter(|word| word.cast_signed() < 0)
            .count(),
    )
}

/// The totals the file holds before the groups: none when it holds no group.
fn totals(groups: &[GroupParam]) -> Result<Option<NeedAllocCountInfo>, Error> {
    if groups.is_empty() {
        Ok(None)
    } else {
        NeedAllocCountInfo::of(groups).map(Some)
    }
}

/// Whether the file's totals are those its groups give.
fn totals_match(file: Option<&NeedAllocCountInfo>, groups: &[GroupParam]) -> bool {
    totals(groups).is_ok_and(|computed| computed.as_ref() == file)
}

/// The refusal of a value the rest of the file does not give.
fn mismatch(field: &'static str, found: u64, computed: u64) -> Error {
    Error::Field {
        record: "rLayoutGroupParamList".to_owned(),
        field,
        why: format!("is {found}, not the computed {computed}"),
    }
}
