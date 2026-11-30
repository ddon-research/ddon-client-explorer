//! A zone's layout elements: `nZone::cLayoutElement::loadBinary`
//! (`recompilation/src/XFramework/nZone.cpp:3316`) and each shape's `loadBinary`, the types
//! and member offsets DWARF's (`nZone.h`).
//!
//! An element holds `mPriority` (`s32`), its shape (none when the memory header's shape type
//! allocates none), `mContentsPoolID` and `mContentsPoolGroupID` (`s32`), `mIsEnable` (a byte
//! the load compares with 1), `mIndex`, `mLayoutGroupIndex`, `mIndexOfLayoutGroup` and
//! `mUniqueID` (`u32`), `mGroupID` (`s32`), and a byte that is 1 when an XFS extension object
//! follows (`mpExtendObj`, `MtSerializer::deserializeBinary`). `saveBinary` writes the same.
//!
//! Every shape starts with `mDecay` (`f32`) and `mIsNativeData` (a byte); then, by shape type
//! (`cLayoutElement::loadBeforeAllocateAlign16`, line 3265): Area `mHeight`, `mBottom`,
//! `mVertex[4]` (64 bytes), `mConcaveCrossPos` (16), `mFlgConvex` (a byte) and `mConcaveStatus`
//! (`u32`) (`ShapeInfoArea::loadBinary`, line 629); AABB `mAABB` (32), `mDecayY`, `mDecayZ` and
//! `mIsEnableExtendedDecay` (a byte) (line 130); OBB `mOBB` (80) and the same three (line 2244);
//! Sphere `mSphere` (16, line 2899); Capsule `mCapsule` (48, line 1409); Cylinder `mCylinder`
//! (48, line 1794); Point `mPos` (16, line 2750); Line `mLineSegment` (32, line 2038); Panel
//! `mVertex[4]` (64, line 2524); Cone `mHeight`, `mTopRadius`, `mPos` (16) and
//! `mBottomRadius` (line 1590); None and Global nothing more (`ShapeInfoBase::loadBinary`,
//! line 1212). The load turns its bytes into `bool`s and, for an Area of negative height,
//! moves `mBottom`; the model keeps the bytes and values the file holds.
//!
//! The vectors and volumes are read as their bytes and kept as `f32`s, bit for bit, their
//! padding lanes included.

use crate::stream::{Reader, Writer};
use crate::xfs::Xfs;
use crate::{Error, FieldRow, Layout};
use serde::{Deserialize, Serialize};

/// A `cLayoutElement`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayoutElement {
    pub priority: i32,
    pub shape: Shape,
    pub contents_pool_id: i32,
    pub contents_pool_group_id: i32,
    /// `mIsEnable`'s byte.
    pub is_enable: u8,
    pub index: u32,
    pub layout_group_index: u32,
    pub index_of_layout_group: u32,
    pub unique_id: u32,
    pub group_id: i32,
    /// `mpExtendObj`, an XFS graph when the byte before it is 1.
    pub extend: Option<Xfs>,
}

/// A `ShapeInfoBase` and what its shape type adds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    #[serde(with = "crate::float")]
    pub decay: f32,
    /// `mIsNativeData`'s byte.
    pub is_native_data: u8,
    pub kind: ShapeKind,
}

/// The shape types (`ShapeInfoBase::SHAPE_TYPE_*`, 0 to 11) and their own fields.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShapeKind {
    None,
    Area {
        #[serde(with = "crate::float")]
        height: f32,
        #[serde(with = "crate::float")]
        bottom: f32,
        #[serde(with = "crate::float::array")]
        vertex: [f32; 16],
        #[serde(with = "crate::float::array")]
        concave_cross_pos: [f32; 4],
        flg_convex: u8,
        concave_status: u32,
    },
    Aabb {
        #[serde(with = "crate::float::array")]
        aabb: [f32; 8],
        #[serde(flatten)]
        decay: ExtendedDecay,
    },
    Obb {
        #[serde(with = "crate::float::array")]
        obb: [f32; 20],
        #[serde(flatten)]
        decay: ExtendedDecay,
    },
    Sphere {
        #[serde(with = "crate::float::array")]
        sphere: [f32; 4],
    },
    Capsule {
        #[serde(with = "crate::float::array")]
        capsule: [f32; 12],
    },
    Cylinder {
        #[serde(with = "crate::float::array")]
        cylinder: [f32; 12],
    },
    Point {
        #[serde(with = "crate::float::array")]
        pos: [f32; 4],
    },
    Line {
        #[serde(with = "crate::float::array")]
        line_segment: [f32; 8],
    },
    Panel {
        #[serde(with = "crate::float::array")]
        vertex: [f32; 16],
    },
    Cone {
        #[serde(with = "crate::float")]
        height: f32,
        #[serde(with = "crate::float")]
        top_radius: f32,
        #[serde(with = "crate::float::array")]
        pos: [f32; 4],
        #[serde(with = "crate::float")]
        bottom_radius: f32,
    },
    Global,
}

/// The AABB's and OBB's `mDecayY`, `mDecayZ` and `mIsEnableExtendedDecay`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExtendedDecay {
    #[serde(with = "crate::float")]
    pub decay_y: f32,
    #[serde(with = "crate::float")]
    pub decay_z: f32,
    /// `mIsEnableExtendedDecay`'s byte.
    pub is_enable_extended_decay: u8,
}

impl ExtendedDecay {
    fn read(reader: &mut Reader<'_>) -> Result<Self, Error> {
        Ok(Self {
            decay_y: reader.f32("mDecayY")?,
            decay_z: reader.f32("mDecayZ")?,
            is_enable_extended_decay: reader.u8("mIsEnableExtendedDecay")?,
        })
    }

    fn write(self, writer: &mut Writer) {
        writer.f32(self.decay_y);
        writer.f32(self.decay_z);
        writer.u8(self.is_enable_extended_decay);
    }
}

impl ShapeKind {
    /// The memory header's `mShapeType` for the shape.
    pub const fn shape_type(&self) -> u32 {
        match self {
            Self::None => 0,
            Self::Area { .. } => 1,
            Self::Aabb { .. } => 2,
            Self::Obb { .. } => 3,
            Self::Sphere { .. } => 4,
            Self::Capsule { .. } => 5,
            Self::Cylinder { .. } => 6,
            Self::Point { .. } => 7,
            Self::Line { .. } => 8,
            Self::Panel { .. } => 9,
            Self::Cone { .. } => 10,
            Self::Global => 11,
        }
    }

    fn read(reader: &mut Reader<'_>, shape_type: u32) -> Result<Self, Error> {
        Ok(match shape_type {
            0 => Self::None,
            1 => Self::Area {
                height: reader.f32("mHeight")?,
                bottom: reader.f32("mBottom")?,
                vertex: reader.f32s("mVertex")?,
                concave_cross_pos: reader.f32s("mConcaveCrossPos")?,
                flg_convex: reader.u8("mFlgConvex")?,
                concave_status: reader.u32("mConcaveStatus")?,
            },
            2 => Self::Aabb {
                aabb: reader.f32s("mAABB")?,
                decay: ExtendedDecay::read(reader)?,
            },
            3 => Self::Obb {
                obb: reader.f32s("mOBB")?,
                decay: ExtendedDecay::read(reader)?,
            },
            4 => Self::Sphere {
                sphere: reader.f32s("mSphere")?,
            },
            5 => Self::Capsule {
                capsule: reader.f32s("mCapsule")?,
            },
            6 => Self::Cylinder {
                cylinder: reader.f32s("mCylinder")?,
            },
            7 => Self::Point {
                pos: reader.f32s("mPos")?,
            },
            8 => Self::Line {
                line_segment: reader.f32s("mLineSegment")?,
            },
            9 => Self::Panel {
                vertex: reader.f32s("mVertex")?,
            },
            10 => Self::Cone {
                height: reader.f32("mHeight")?,
                top_radius: reader.f32("mTopRadius")?,
                pos: reader.f32s("mPos")?,
                bottom_radius: reader.f32("mBottomRadius")?,
            },
            11 => Self::Global,
            _ => {
                return Err(Error::Invalid {
                    what: "mShapeType",
                    why: "the load allocates no shape for it; no file was seen with one",
                });
            }
        })
    }

    fn write(&self, writer: &mut Writer) {
        match self {
            Self::None | Self::Global => {}
            Self::Area {
                height,
                bottom,
                vertex,
                concave_cross_pos,
                flg_convex,
                concave_status,
            } => {
                writer.f32(*height);
                writer.f32(*bottom);
                writer.f32s(vertex);
                writer.f32s(concave_cross_pos);
                writer.u8(*flg_convex);
                writer.u32(*concave_status);
            }
            Self::Aabb { aabb, decay } => {
                writer.f32s(aabb);
                decay.write(writer);
            }
            Self::Obb { obb, decay } => {
                writer.f32s(obb);
                decay.write(writer);
            }
            Self::Sphere { sphere: values } | Self::Point { pos: values } => writer.f32s(values),
            Self::Capsule { capsule: values } | Self::Cylinder { cylinder: values } => {
                writer.f32s(values);
            }
            Self::Line { line_segment } => writer.f32s(line_segment),
            Self::Panel { vertex } => writer.f32s(vertex),
            Self::Cone {
                height,
                top_radius,
                pos,
                bottom_radius,
            } => {
                writer.f32(*height);
                writer.f32(*top_radius);
                writer.f32s(pos);
                writer.f32(*bottom_radius);
            }
        }
    }
}

impl LayoutElement {
    /// One element whose memory header gives `shape_type`.
    pub(super) fn read(reader: &mut Reader<'_>, shape_type: u32) -> Result<Self, Error> {
        let priority = reader.s32("mPriority")?;
        let decay = reader.f32("mDecay")?;
        let is_native_data = reader.u8("mIsNativeData")?;
        let kind = ShapeKind::read(reader, shape_type)?;
        Ok(Self {
            priority,
            shape: Shape {
                decay,
                is_native_data,
                kind,
            },
            contents_pool_id: reader.s32("mContentsPoolID")?,
            contents_pool_group_id: reader.s32("mContentsPoolGroupID")?,
            is_enable: reader.u8("mIsEnable")?,
            index: reader.u32("mIndex")?,
            layout_group_index: reader.u32("mLayoutGroupIndex")?,
            index_of_layout_group: reader.u32("mIndexOfLayoutGroup")?,
            unique_id: reader.u32("mUniqueID")?,
            group_id: reader.s32("mGroupID")?,
            extend: if reader.bool("EnableExtend")? {
                Some(Xfs::read_from(reader, Layout::Pc)?)
            } else {
                None
            },
        })
    }

    pub(super) fn write(&self, writer: &mut Writer) -> Result<(), Error> {
        writer.s32(self.priority);
        writer.f32(self.shape.decay);
        writer.u8(self.shape.is_native_data);
        self.shape.kind.write(writer);
        writer.s32(self.contents_pool_id);
        writer.s32(self.contents_pool_group_id);
        writer.u8(self.is_enable);
        writer.u32(self.index);
        writer.u32(self.layout_group_index);
        writer.u32(self.index_of_layout_group);
        writer.u32(self.unique_id);
        writer.s32(self.group_id);
        writer.bool(self.extend.is_some());
        if let Some(extend) = &self.extend {
            extend.write_to(writer, Layout::Pc)?;
        }
        Ok(())
    }
}

/// The field table of `cLayoutElement` and the shapes, their offsets in memory DWARF's.
pub(super) fn field_table() -> Vec<FieldRow> {
    let row = |record, name, kind, width, member| FieldRow {
        record,
        name,
        kind,
        offset: None,
        width: Some(width),
        member_offset: Some(member),
    };
    vec![
        row("cLayoutElement", "mPriority", "s32", 4, 0x10),
        row("cLayoutElement", "mContentsPoolID", "s32", 4, 0x20),
        row("cLayoutElement", "mContentsPoolGroupID", "s32", 4, 0x24),
        row("cLayoutElement", "mIsEnable", "bool", 1, 0x28),
        row("cLayoutElement", "mIndex", "u32", 4, 0x2c),
        row("cLayoutElement", "mLayoutGroupIndex", "u32", 4, 0x30),
        row("cLayoutElement", "mIndexOfLayoutGroup", "u32", 4, 0x34),
        row("cLayoutElement", "mUniqueID", "u32", 4, 0x40),
        row("cLayoutElement", "mGroupID", "s32", 4, 0x44),
        FieldRow {
            record: "cLayoutElement",
            name: "mpExtendObj",
            kind: "XFS",
            offset: None,
            width: None,
            member_offset: Some(0x38),
        },
        row("ShapeInfoBase", "mDecay", "f32", 4, 0x8),
        row("ShapeInfoBase", "mIsNativeData", "bool", 1, 0xc),
        row("ShapeInfoArea", "mHeight", "f32", 4, 0x10),
        row("ShapeInfoArea", "mBottom", "f32", 4, 0x14),
        row("ShapeInfoArea", "mVertex", "MtVector3[4]", 0x40, 0x20),
        row("ShapeInfoArea", "mConcaveCrossPos", "MtVector3", 0x10, 0x60),
        row("ShapeInfoArea", "mFlgConvex", "bool", 1, 0x1c),
        row("ShapeInfoArea", "mConcaveStatus", "u32", 4, 0x18),
        row("ShapeInfoAABB", "mAABB", "MtAABB", 0x20, 0x10),
        row("ShapeInfoAABB", "mDecayY", "f32", 4, 0x30),
        row("ShapeInfoAABB", "mDecayZ", "f32", 4, 0x34),
        row("ShapeInfoAABB", "mIsEnableExtendedDecay", "bool", 1, 0x38),
        row("ShapeInfoOBB", "mOBB", "MtOBB", 0x50, 0x10),
        row("ShapeInfoOBB", "mDecayY", "f32", 4, 0x60),
        row("ShapeInfoOBB", "mDecayZ", "f32", 4, 0x64),
        row("ShapeInfoOBB", "mIsEnableExtendedDecay", "bool", 1, 0x68),
        row("ShapeInfoSphere", "mSphere", "MtSphere", 0x10, 0x10),
        row("ShapeInfoCapsule", "mCapsule", "MtCapsule", 0x30, 0x10),
        row("ShapeInfoCylinder", "mCylinder", "MtCylinder", 0x30, 0x10),
        row("ShapeInfoPoint", "mPos", "MtVector3", 0x10, 0x10),
        row("ShapeInfoLine", "mLineSegment", "MtLineSegment", 0x20, 0x10),
        row("ShapeInfoPanel", "mVertex", "MtVector3[4]", 0x40, 0x10),
        row("ShapeInfoCone", "mHeight", "f32", 4, 0x10),
        row("ShapeInfoCone", "mTopRadius", "f32", 4, 0x14),
        row("ShapeInfoCone", "mPos", "MtVector3", 0x10, 0x20),
        row("ShapeInfoCone", "mBottomRadius", "f32", 4, 0x30),
    ]
}
