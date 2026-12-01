//! A zone's layout elements: `nZone::cLayoutElement::loadBinary` and each shape's
//! `loadBinary` (`nZone.h`), each member's offset its offset in memory.
//!
//! An element holds `mPriority` (`s32`), its shape (none when the memory header's shape type
//! allocates none), `mContentsPoolID` and `mContentsPoolGroupID` (`s32`), `mIsEnable` (a byte
//! the load compares with 1), `mIndex`, `mLayoutGroupIndex`, `mIndexOfLayoutGroup` and
//! `mUniqueID` (`u32`), `mGroupID` (`s32`), and a byte that is 1 when an XFS extension object
//! follows (`mpExtendObj`, `MtSerializer::deserializeBinary`). `saveBinary` writes the same.
//!
//! Every shape starts with `mDecay` (`f32`) and `mIsNativeData` (a byte); then, by shape type
//! (`cLayoutElement::loadBeforeAllocateAlign16`): Area `mHeight`, `mBottom`, `mVertex[4]` (64
//! bytes), `mConcaveCrossPos` (16), `mFlgConvex` (a byte) and `mConcaveStatus` (`u32`)
//! (`ShapeInfoArea::loadBinary`); AABB `mAABB` (32), `mDecayY`, `mDecayZ` and
//! `mIsEnableExtendedDecay` (a byte); OBB `mOBB` (80) and the same three; Sphere `mSphere`
//! (16); Capsule `mCapsule` (48); Cylinder `mCylinder` (48); Point `mPos` (16); Line
//! `mLineSegment` (32); Panel `mVertex[4]` (64); Cone `mHeight`, `mTopRadius`, `mPos` (16) and
//! `mBottomRadius`; None and Global nothing more (`ShapeInfoBase::loadBinary`). The load turns
//! its bytes into `bool`s and, for an Area of negative height, moves `mBottom`; the model keeps
//! the bytes and values the file holds.
//!
//! The vectors and volumes are kept as `f32`s, bit for bit, their padding lanes included.

use crate::core::{Ctx, FieldTable};
use crate::tbl2::types::Bool;
use crate::xfs::{Xfs, read_graph, write_graph};
use binrw::{BinResult, binrw};
use serde::{Deserialize, Serialize};

/// A `cLayoutElement`.
#[derive(FieldTable)]
#[field_table(record = "cLayoutElement")]
#[binrw]
#[brw(little)]
#[br(import(shape_type: u32, ctx: Ctx))]
#[bw(import(ctx: Ctx))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayoutElement {
    #[field(name = "mPriority", member_offset = 0x10)]
    pub priority: i32,
    #[field(record)]
    #[br(args(shape_type))]
    pub shape: Shape,
    #[field(name = "mContentsPoolID", member_offset = 0x20)]
    pub contents_pool_id: i32,
    #[field(name = "mContentsPoolGroupID", member_offset = 0x24)]
    pub contents_pool_group_id: i32,
    /// `mIsEnable`'s byte.
    #[field(name = "mIsEnable", kind = "bool", member_offset = 0x28)]
    pub is_enable: u8,
    #[field(name = "mIndex", member_offset = 0x2c)]
    pub index: u32,
    #[field(name = "mLayoutGroupIndex", member_offset = 0x30)]
    pub layout_group_index: u32,
    #[field(name = "mIndexOfLayoutGroup", member_offset = 0x34)]
    pub index_of_layout_group: u32,
    #[field(name = "mUniqueID", member_offset = 0x40)]
    pub unique_id: u32,
    #[field(name = "mGroupID", member_offset = 0x44)]
    pub group_id: i32,
    #[field(skip)]
    #[br(temp)]
    #[bw(calc = Bool(extend.is_some()))]
    enable_extend: Bool,
    /// `mpExtendObj`, an XFS graph when the byte before it is 1.
    #[field(name = "mpExtendObj", kind = "XFS", member_offset = 0x38)]
    #[br(parse_with = read_extend, args(enable_extend.0, ctx))]
    #[bw(write_with = write_extend, args(ctx))]
    pub extend: Option<Xfs>,
}

/// A `ShapeInfoBase` and what its shape type adds.
#[derive(FieldTable)]
#[field_table(record = "ShapeInfoBase")]
#[binrw]
#[brw(little)]
#[br(import(shape_type: u32))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    #[field(name = "mDecay", member_offset = 0x8)]
    #[serde(with = "crate::float")]
    pub decay: f32,
    /// `mIsNativeData`'s byte.
    #[field(name = "mIsNativeData", kind = "bool", member_offset = 0xc)]
    pub is_native_data: u8,
    #[field(record)]
    #[br(args(shape_type))]
    pub kind: ShapeKind,
}

/// The shape types (`ShapeInfoBase::SHAPE_TYPE_*`, 0 to 11) and their own fields.
#[derive(FieldTable)]
#[field_table(record = "ShapeInfoBase")]
#[binrw]
#[brw(little)]
#[br(import(shape_type: u32))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShapeKind {
    #[br(pre_assert(shape_type == 0))]
    None,
    #[br(pre_assert(shape_type == 1))]
    Area(Area),
    #[br(pre_assert(shape_type == 2))]
    Aabb(Aabb),
    #[br(pre_assert(shape_type == 3))]
    Obb(Obb),
    #[br(pre_assert(shape_type == 4))]
    Sphere(Sphere),
    #[br(pre_assert(shape_type == 5))]
    Capsule(Capsule),
    #[br(pre_assert(shape_type == 6))]
    Cylinder(Cylinder),
    #[br(pre_assert(shape_type == 7))]
    Point(Point),
    #[br(pre_assert(shape_type == 8))]
    Line(Line),
    #[br(pre_assert(shape_type == 9))]
    Panel(Panel),
    #[br(pre_assert(shape_type == 10))]
    Cone(Cone),
    #[br(pre_assert(shape_type == 11))]
    Global,
}

/// The shape types the memory header may name: one past the last allocates no shape.
pub(super) const SHAPE_TYPES: u32 = 12;

impl ShapeKind {
    /// The memory header's `mShapeType` for the shape.
    pub const fn shape_type(&self) -> u32 {
        match self {
            Self::None => 0,
            Self::Area(_) => 1,
            Self::Aabb(_) => 2,
            Self::Obb(_) => 3,
            Self::Sphere(_) => 4,
            Self::Capsule(_) => 5,
            Self::Cylinder(_) => 6,
            Self::Point(_) => 7,
            Self::Line(_) => 8,
            Self::Panel(_) => 9,
            Self::Cone(_) => 10,
            Self::Global => 11,
        }
    }
}

/// `ShapeInfoArea`'s own fields.
#[derive(FieldTable)]
#[field_table(record = "ShapeInfoArea")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Area {
    #[field(name = "mHeight", member_offset = 0x10)]
    #[serde(with = "crate::float")]
    pub height: f32,
    #[field(name = "mBottom", member_offset = 0x14)]
    #[serde(with = "crate::float")]
    pub bottom: f32,
    #[field(name = "mVertex", kind = "MtVector3[4]", member_offset = 0x20)]
    #[serde(with = "crate::float::array")]
    pub vertex: [f32; 16],
    #[field(name = "mConcaveCrossPos", kind = "MtVector3", member_offset = 0x60)]
    #[serde(with = "crate::float::array")]
    pub concave_cross_pos: [f32; 4],
    /// `mFlgConvex`'s byte.
    #[field(name = "mFlgConvex", kind = "bool", member_offset = 0x1c)]
    pub flg_convex: u8,
    #[field(name = "mConcaveStatus", member_offset = 0x18)]
    pub concave_status: u32,
}

/// A box shape's own fields (`ShapeInfoAABB`, `ShapeInfoOBB`): its volume, then `mDecayY`,
/// `mDecayZ` and `mIsEnableExtendedDecay`'s byte, each at its offset in the class.
macro_rules! box_shape {
    ($(
        $(#[$doc:meta])*
        $name:ident = $record:literal, $field:ident: [f32; $len:literal]
            => $member:literal as $kind:literal, $decay_y:literal, $decay_z:literal, $flag:literal;
    )*) => {$(
        $(#[$doc])*
        #[derive(FieldTable)]
        #[field_table(record = $record)]
        #[binrw]
        #[brw(little)]
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        pub struct $name {
            #[field(name = $member, kind = $kind, member_offset = 0x10)]
            #[serde(with = "crate::float::array")]
            pub $field: [f32; $len],
            #[field(name = "mDecayY", member_offset = $decay_y)]
            #[serde(with = "crate::float")]
            pub decay_y: f32,
            #[field(name = "mDecayZ", member_offset = $decay_z)]
            #[serde(with = "crate::float")]
            pub decay_z: f32,
            #[field(name = "mIsEnableExtendedDecay", kind = "bool", member_offset = $flag)]
            pub is_enable_extended_decay: u8,
        }
    )*};
}

box_shape! {
    /// `ShapeInfoAABB`'s own fields.
    Aabb = "ShapeInfoAABB", aabb: [f32; 8] => "mAABB" as "MtAABB", 0x30, 0x34, 0x38;
    /// `ShapeInfoOBB`'s own fields.
    Obb = "ShapeInfoOBB", obb: [f32; 20] => "mOBB" as "MtOBB", 0x60, 0x64, 0x68;
}

/// A shape of one volume at 0x10 in its class.
macro_rules! volume_shape {
    ($(
        $(#[$doc:meta])*
        $name:ident = $record:literal, $field:ident: [f32; $len:literal]
            => $member:literal as $kind:literal;
    )*) => {$(
        $(#[$doc])*
        #[derive(FieldTable)]
        #[field_table(record = $record)]
        #[binrw]
        #[brw(little)]
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        pub struct $name {
            #[field(name = $member, kind = $kind, member_offset = 0x10)]
            #[serde(with = "crate::float::array")]
            pub $field: [f32; $len],
        }
    )*};
}

volume_shape! {
    /// `ShapeInfoSphere`'s own field.
    Sphere = "ShapeInfoSphere", sphere: [f32; 4] => "mSphere" as "MtSphere";
    /// `ShapeInfoCapsule`'s own field.
    Capsule = "ShapeInfoCapsule", capsule: [f32; 12] => "mCapsule" as "MtCapsule";
    /// `ShapeInfoCylinder`'s own field.
    Cylinder = "ShapeInfoCylinder", cylinder: [f32; 12] => "mCylinder" as "MtCylinder";
    /// `ShapeInfoPoint`'s own field.
    Point = "ShapeInfoPoint", pos: [f32; 4] => "mPos" as "MtVector3";
    /// `ShapeInfoLine`'s own field.
    Line = "ShapeInfoLine", line_segment: [f32; 8] => "mLineSegment" as "MtLineSegment";
    /// `ShapeInfoPanel`'s own field.
    Panel = "ShapeInfoPanel", vertex: [f32; 16] => "mVertex" as "MtVector3[4]";
}

/// `ShapeInfoCone`'s own fields.
#[derive(FieldTable)]
#[field_table(record = "ShapeInfoCone")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cone {
    #[field(name = "mHeight", member_offset = 0x10)]
    #[serde(with = "crate::float")]
    pub height: f32,
    #[field(name = "mTopRadius", member_offset = 0x14)]
    #[serde(with = "crate::float")]
    pub top_radius: f32,
    #[field(name = "mPos", kind = "MtVector3", member_offset = 0x20)]
    #[serde(with = "crate::float::array")]
    pub pos: [f32; 4],
    #[field(name = "mBottomRadius", member_offset = 0x30)]
    #[serde(with = "crate::float")]
    pub bottom_radius: f32,
}

/// The extension graph where the byte before it is 1.
#[binrw::parser(reader, endian)]
fn read_extend(enabled: bool, ctx: Ctx) -> BinResult<Option<Xfs>> {
    if enabled {
        read_graph(reader, endian, (ctx,)).map(Some)
    } else {
        Ok(None)
    }
}

/// The extension graph, if there is one.
#[binrw::writer(writer, endian)]
#[expect(
    clippy::ref_option,
    reason = "binrw's writer takes the field by reference"
)]
fn write_extend(extend: &Option<Xfs>, ctx: Ctx) -> BinResult<()> {
    match extend {
        Some(xfs) => write_graph(xfs, writer, endian, (ctx,)),
        None => Ok(()),
    }
}
