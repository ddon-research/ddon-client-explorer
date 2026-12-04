//! A layout group: `cGroupParam::load` and the parts it reads (`rLayoutGroupParam.h`), each
//! member's offset its offset in memory.
//!
//! `cGroupParam::load` reads `mDataCommon`, the ids (`mLayoutIDArray`: a `u32` count, then per
//! `cID` `mArea`, `mGroup`, `mSplitX` and `mSplitZ`, a `u32` each, `cID::load`), the load
//! condition's `mLotFlag`, `mDataLotFlag`, `mLayoutFlag`, `mGuardData`'s `mQuestNo` and
//! `mLayoutFlagNo`, `mRandomOnly`, `mStage`, `mLoadStageNo`, the set condition's `mAreaHit`, the
//! area hit shapes (`mAreaHitShapeList`, a `u32` count), `mSimpleEv`, `mSetMax` (an `s32` the
//! load keeps 8 bits of), the delete condition's `mLotFlag` and `mLayoutFlag`, the life areas
//! (`mLifeAreaArray`, a `u32` count, each `cLifeArea::load`: a `u32` count of area hit
//! shapes), `mKillAreaType` (`s32`, `KILL_AREA_TYPE`) and the kill areas (`mKillAreaList`, a
//! `u32` count of area hit shapes). Each condition bit is a `u32` the load compares with 0.
//!
//! `AreaHitShape::load` (`cAreaHit.h`) reads `mName` (a string to its NUL), `mCheckAngle`,
//! `mCheckRange` and `mCheckToward` (`f32`), `mAngleFlag` and `mTowardFlag` (a byte each), the
//! shape type (`s32`, `AREAHIT_SHAPE_TYPE_*`) and, for a type that allocates an `nZone` shape,
//! that shape's `loadBinary`, read as [`crate::zone`] reads a zone's shape. A type that
//! allocates none (none, or a dummy type) is followed by no shape.

use crate::core::FieldTable;
use crate::core::model;
use crate::tbl2::types::{Bool, Bool32, List};
use crate::zone::Shape;
use crate::{Error, Text};
use binrw::{BinRead, BinResult, binrw};

/// An area hit shape whose zone is not the one its shape type allocates.
pub const ZONE: Error = Error::Invalid {
    what: "AreaHitShape's zone",
    why: "its shape type allocates no zone shape or another kind",
};

/// `AREAHIT_SHAPE_TYPE_*` (`cAreaHit.h`) and the `nZone` shape type each allocates
/// (`AreaHitShape::load`, `AreaHitShape::getShapeType`): box, sphere, cylinder, cone, AABB and
/// OBB.
const ZONE_TYPES: [(i32, u32); 6] = [(1, 1), (2, 4), (3, 6), (6, 10), (8, 2), (9, 3)];

/// `mDataCommon`'s `mIsParts` bit: `cLayoutSetOm::createUnitOm` adds the group's
/// `mPartsOffset` to the position of each object it places where it is set.
pub const IS_PARTS: u32 = 0x1000_0000;
/// `mDataCommon`'s `mGroup` bits.
const GROUP_BITS: u32 = 0x1ff;

impl GroupParam {
    /// Whether the group's objects are placed at its `mPartsOffset` ([`IS_PARTS`]).
    pub const fn is_parts(&self) -> bool {
        self.data_common & IS_PARTS != 0
    }

    /// The group's number, `mDataCommon`'s `mGroup`.
    pub const fn group(&self) -> u32 {
        self.data_common & GROUP_BITS
    }
}

/// A `cGroupParam`, in the load's order.
#[derive(FieldTable)]
#[field_table(record = "cGroupParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct GroupParam {
    /// `mDataCommon`, the word of its bit fields.
    #[field(
        bits = "mGroup:9, mPriority:18, mIsDisableSplit:1, mIsParts:1, mHasMarkerPos:1",
        member_offset = 0x2c
    )]
    pub data_common: u32,
    /// `mLayoutIDArray`.
    #[field(
        name = "mLayoutIDArray",
        kind = "cID[count]",
        member_offset = 0x130,
        elements
    )]
    pub ids: List<Id>,
    /// `mLoadCondition.mLotFlag`.
    #[field(name = "mLoadCondition.mLotFlag", member_offset = 0x30)]
    pub load_lot_flag: Bool32,
    /// `mDataLotFlag`, the word of `mLotFlagNo`.
    #[field(bits = "mLotFlagNo:16", member_offset = 0x34)]
    pub data_lot_flag: u32,
    /// `mLoadCondition.mLayoutFlag`.
    #[field(name = "mLoadCondition.mLayoutFlag", member_offset = 0x30)]
    pub load_layout_flag: Bool32,
    #[field(name = "mGuardData.mQuestNo", member_offset = 0x38)]
    pub quest_no: u32,
    #[field(name = "mGuardData.mLayoutFlagNo", member_offset = 0x3c)]
    pub layout_flag_no: u32,
    /// `mLoadCondition.mRandomOnly`.
    #[field(name = "mLoadCondition.mRandomOnly", member_offset = 0x30)]
    pub random_only: Bool32,
    /// `mLoadCondition.mStage`.
    #[field(name = "mLoadCondition.mStage", member_offset = 0x30)]
    pub stage: Bool32,
    #[field(name = "mLoadStageNo", member_offset = 0x40)]
    pub load_stage_no: u32,
    /// `mSetCondition.mAreaHit`.
    #[field(name = "mSetCondition.mAreaHit", member_offset = 0x48)]
    pub area_hit: Bool32,
    /// `mAreaHitShapeList`.
    #[field(
        name = "mAreaHitShapeList",
        kind = "AreaHitShape[count]",
        member_offset = 0x50,
        elements
    )]
    pub area_hit_shapes: List<AreaHitShape>,
    /// `mSetCondition.mSimpleEv`.
    #[field(name = "mSetCondition.mSimpleEv", member_offset = 0x48)]
    pub simple_ev: Bool32,
    /// `mSetCondition.mSetMax`'s `s32`, as the file holds it.
    #[field(name = "mSetCondition.mSetMax", member_offset = 0x48)]
    pub set_max: i32,
    /// `mDeleteCondition.mLotFlag`.
    #[field(name = "mDeleteCondition.mLotFlag", member_offset = 0xb4)]
    pub delete_lot_flag: Bool32,
    /// `mDeleteCondition.mLayoutFlag`.
    #[field(name = "mDeleteCondition.mLayoutFlag", member_offset = 0xb4)]
    pub delete_layout_flag: Bool32,
    /// `mLifeAreaArray`.
    #[field(
        name = "mLifeAreaArray",
        kind = "cLifeArea[count]",
        member_offset = 0xb8,
        elements
    )]
    pub life_areas: List<LifeArea>,
    /// `mKillAreaType`: `KILL_AREA_ALL` (0) or `KILL_AREA_SHAPE` (1).
    #[field(name = "mKillAreaType", member_offset = 0xd8)]
    pub kill_area_type: i32,
    /// `mKillAreaList`.
    #[field(
        name = "mKillAreaList",
        kind = "AreaHitShape[count]",
        member_offset = 0xe0
    )]
    pub kill_areas: List<AreaHitShape>,
}

impl GroupParam {
    /// Every area hit shape the group holds: its own, its life areas' and its kill areas'.
    pub fn shapes(&self) -> impl Iterator<Item = &AreaHitShape> {
        self.area_hit_shapes
            .0
            .iter()
            .chain(
                self.life_areas
                    .0
                    .iter()
                    .flat_map(|life| life.shapes.0.iter()),
            )
            .chain(self.kill_areas.0.iter())
    }
}

/// `cGroupParam::cID`: a layout cell the group covers.
#[derive(FieldTable)]
#[field_table(record = "cGroupParam::cID")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Id {
    #[field(name = "mLayoutID.mArea", member_offset = 0x8)]
    pub area: u32,
    #[field(name = "mLayoutID.mGroup", member_offset = 0x8)]
    pub group: u32,
    #[field(name = "mSplitID.mSplitX", member_offset = 0xc)]
    pub split_x: u32,
    #[field(name = "mSplitID.mSplitZ", member_offset = 0xc)]
    pub split_z: u32,
}

/// `cGroupParam::cLifeArea`: the shapes a group's enemies stay inside.
#[derive(FieldTable)]
#[field_table(record = "cGroupParam::cLifeArea")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct LifeArea {
    #[field(name = "mShapeList", kind = "AreaHitShape[count]", member_offset = 0x8)]
    pub shapes: List<AreaHitShape>,
}

/// An `AreaHitShape`: a named trigger and its zone shape.
#[derive(FieldTable)]
#[field_table(record = "AreaHitShape")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct AreaHitShape {
    #[field(name = "mName", member_offset = 0x8)]
    pub name: Text,
    #[field(name = "mCheckAngle", member_offset = 0x10)]
    #[serde(with = "crate::float")]
    pub check_angle: f32,
    #[field(name = "mCheckRange", member_offset = 0x14)]
    #[serde(with = "crate::float")]
    pub check_range: f32,
    #[field(name = "mCheckToward", member_offset = 0x18)]
    #[serde(with = "crate::float")]
    pub check_toward: f32,
    #[field(name = "mAngleFlag", member_offset = 0x1c)]
    pub angle_flag: Bool,
    #[field(name = "mTowardFlag", member_offset = 0x1d)]
    pub toward_flag: Bool,
    /// The shape type, `AREAHIT_SHAPE_TYPE_*`: 0 for none.
    #[field(name = "type")]
    pub shape_type: i32,
    /// `mpZone`: the `nZone` shape, where the shape type allocates one.
    #[field(skip, elements = "Shape")]
    #[br(parse_with = read_zone, args(shape_type))]
    #[bw(assert(zone_matches(*shape_type, zone.as_ref()), ZONE))]
    pub zone: Option<Shape>,
}

impl AreaHitShape {
    /// The `AREAHIT_SHAPE_TYPE_*` that allocates `zone`'s kind, if one does.
    pub fn shape_type_of(zone: &Shape) -> Option<i32> {
        let kind = zone.kind.shape_type();
        ZONE_TYPES
            .into_iter()
            .find_map(|(area_hit, of)| (of == kind).then_some(area_hit))
    }
}

/// The `nZone` shape type `shape_type` allocates, if any.
fn zone_type(shape_type: i32) -> Option<u32> {
    ZONE_TYPES
        .into_iter()
        .find_map(|(area_hit, of)| (area_hit == shape_type).then_some(of))
}

/// Whether `zone` is the shape `shape_type` allocates.
fn zone_matches(shape_type: i32, zone: Option<&Shape>) -> bool {
    zone_type(shape_type) == zone.map(|zone| zone.kind.shape_type())
}

/// The zone shape the shape type allocates, read by its `loadBinary`.
#[binrw::parser(reader, endian)]
fn read_zone(shape_type: i32) -> BinResult<Option<Shape>> {
    zone_type(shape_type)
        .map(|zone_type| Shape::read_options(reader, endian, (zone_type,)))
        .transpose()
}
