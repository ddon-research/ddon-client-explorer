//! rObjCollision (`.col`): an object's collision, three tables in one file.
//!
//! `rObjCollision::load` reads, through an `MtDataReader`, the magic `COL\0` (`mMagic`, `u32`),
//! the version (`DATA_VERSION`, 110, `u16`) and a `u16` it does not use, then three tables by
//! their `loadRoot` (`rTbl2<T>::loadRoot`, `rTbl2.h`: a version that must be the class's, then
//! `loadCore`): rCollIndex's, rCollNode's and rAttackParam's. rCollIndex and rAttackParam are
//! [`crate::tbl2`] classes; rCollNode's `loadData` reads a whole rCollGeom table (another
//! [`crate::tbl2`] class) and then `mAttr`, `mNodeID`, `mIndex`, `mColNodeFlag` and
//! `mHitCollisionFlag` (`rCollNode.h`), so its table is declared here. No record holds a
//! pointer: the PC and PS4 layouts are the same bytes.
//!
//! An embedded table has no length of its own, so one of a version with no layout here could
//! only be kept by reading to the end of the file: it is refused, naming the table.

use crate::core::model;
use crate::core::{FieldTable, KNOWN_VERSION, Ps4Route, ReadContext, Rest, resource};
use crate::tbl2::{AttackParam, CollGeom, CollIndex, Tbl2Body, embedded};
use crate::{Error, Layout};
use binrw::binrw;

/// The context the embedded tables are read and written in: both layouts are the same bytes.
const TABLES: ReadContext = ReadContext::of_layout(Layout::Pc);

/// The refusal of an embedded table, named `what`, of a version with no layout here.
const fn other_version(what: &'static str) -> Error {
    Error::Invalid {
        what,
        why: "an embedded table of a version with no layout here",
    }
}

/// An object collision file: `mMagic`, then the version that selects its layout.
#[resource(
    class = "rObjCollision",
    ext = "col",
    magic = 0x004c_4f43_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rObjCollision")]
pub enum ObjCollision {
    /// `rObjCollision::DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 110u16)]
    V110(CollisionTables),
    /// `rObjCollision::DATA_VERSION`, the version the season 1 build loads (`rObjCollision::load`).
    #[field(skip)]
    #[builds(from = 01010004, to = 01020003)]
    #[brw(magic = 105u16)]
    V105(CollisionTables),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u16, bytes: Rest },
}

/// A collision file's `u16` after the version (`dmy`), and its three tables (versions 105 and 110).
#[derive(FieldTable)]
#[field_table(record = "rObjCollision")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CollisionTables {
    /// The `u16` after the version (`dmy`), which the load does not use.
    pub dmy: u16,
    /// rCollIndex's table.
    #[field(name = "mpCollIndex", member_offset = 0x70)]
    #[brw(args_raw = TABLES)]
    #[br(assert(!matches!(index, CollIndex::Unknown { .. }), other_version("rCollIndex's table")))]
    #[bw(assert(!matches!(index, CollIndex::Unknown { .. }), other_version("rCollIndex's table")))]
    pub index: CollIndex,
    /// rCollNode's table.
    #[field(name = "mpCollNode", member_offset = 0x78, elements = "CollNode")]
    #[br(assert(!matches!(nodes, CollNodes::Unknown { .. }), other_version("rCollNode's table")))]
    #[bw(assert(!matches!(nodes, CollNodes::Unknown { .. }), other_version("rCollNode's table")))]
    pub nodes: CollNodes,
    /// rAttackParam's table.
    #[field(name = "mpAttackParam", member_offset = 0x80)]
    #[brw(args_raw = TABLES)]
    #[br(assert(!matches!(attack, AttackParam::Unknown { .. }), other_version("rAttackParam's table")))]
    #[bw(assert(!matches!(attack, AttackParam::Unknown { .. }), other_version("rAttackParam's table")))]
    pub attack: AttackParam,
}

/// rCollNode's table: `rTbl2<cCollNode>::loadRoot`'s version, then `loadCore`'s count and
/// records.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum CollNodes {
    /// rCollNode's `getDataVersion()`, the version the season 2 build loads.
    #[brw(magic = 110u32)]
    V110(Tbl2Body<(), CollNode>),
    /// rCollNode's `getDataVersion()`, the version the season 1 build loads.
    #[brw(magic = 105u32)]
    V105(Tbl2Body<(), CollNode>),
    /// A version with no layout here, kept as bytes.
    Unknown {
        #[br(assert(!matches!(version, 105 | 110), KNOWN_VERSION))]
        version: u32,
        bytes: Rest,
    },
}

/// `cCollNode`: its geometry table and its own members.
#[derive(FieldTable)]
#[field_table(record = "cCollNode")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CollNode {
    /// rCollGeom's table.
    #[field(name = "mpCollGeom")]
    #[brw(args_raw = TABLES)]
    #[br(assert(!matches!(geometry, CollGeom::Unknown { .. }), other_version("rCollGeom's table")))]
    #[bw(assert(!matches!(geometry, CollGeom::Unknown { .. }), other_version("rCollGeom's table")))]
    pub geometry: CollGeom,
    #[field(name = "mAttr", member_offset = 0x1c)]
    pub attr: u32,
    #[field(name = "mNodeID", member_offset = 0x10)]
    pub node_id: u16,
    #[field(name = "mIndex", member_offset = 0x12)]
    pub index: u16,
    #[field(name = "mColNodeFlag", member_offset = 0x14)]
    pub col_node_flag: u32,
    #[field(name = "mHitCollisionFlag", member_offset = 0x18)]
    pub hit_collision_flag: u32,
}

embedded!(CollIndex);
embedded!(CollNodes);
embedded!(CollGeom);
embedded!(AttackParam);

/// `cCollGeom::mShape` geometry kind.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ObjCollisionShapeKind {
    /// Sphere (`0`).
    Sphere,
    /// Capsule (`1`).
    Capsule,
    /// Box (`2`).
    Box,
    /// An unrecognized shape kind code.
    Other(u8),
}

impl ObjCollisionShapeKind {
    /// Maps a raw `mShape` byte to [`ObjCollisionShapeKind`].
    #[must_use]
    pub const fn of(raw: u8) -> Self {
        match raw {
            0 => Self::Sphere,
            1 => Self::Capsule,
            2 => Self::Box,
            other => Self::Other(other),
        }
    }

    /// Returns the raw `mShape` byte.
    #[must_use]
    pub const fn to_raw(self) -> u8 {
        match self {
            Self::Sphere => 0,
            Self::Capsule => 1,
            Self::Box => 2,
            Self::Other(other) => other,
        }
    }
}

/// One geometry record of a node: its shape's kind and extents.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// The node's position in rCollNode's table.
    pub node: usize,
    /// The node's `mNodeID`.
    pub node_id: u16,
    /// The record's position in the node's rCollGeom table.
    pub geometry: usize,
    /// `mShape`: the shape's kind.
    pub kind: u8,
    /// `mRadius`.
    pub radius: f32,
    /// `mOffset0` and `mOffset1`.
    pub offsets: [[f32; 3]; 2],
    /// `mExtent`.
    pub extent: [f32; 3],
    /// `mJnt0` and `mJnt1`: the joints the shape follows.
    pub joints: [i16; 2],
}

impl Shape {
    /// Decoded shape kind ([`ObjCollisionShapeKind`]).
    #[must_use]
    pub const fn kind_enum(&self) -> ObjCollisionShapeKind {
        ObjCollisionShapeKind::of(self.kind)
    }
}

/// The refusal of an object collision whose version, or an embedded table's, has no layout
/// here.
pub const NO_LAYOUT: Error = Error::Invalid {
    what: "an object collision",
    why: "its version, or an embedded table's, has no layout here",
};

impl ObjCollision {
    /// Every node's geometry records as shapes, in the tables' order; a version with no layout
    /// here is refused.
    pub fn shapes(&self) -> Result<Vec<Shape>, Error> {
        let (Self::V110(tables) | Self::V105(tables)) = self else {
            return Err(NO_LAYOUT);
        };
        let (CollNodes::V110(nodes) | CollNodes::V105(nodes)) = &tables.nodes else {
            return Err(NO_LAYOUT);
        };
        let mut shapes = Vec::new();
        for (node_at, node) in nodes.records.iter().enumerate() {
            let (CollGeom::V110(geometry) | CollGeom::V105(geometry)) = &node.geometry else {
                return Err(NO_LAYOUT);
            };
            shapes.extend(
                geometry
                    .records
                    .iter()
                    .enumerate()
                    .map(|(at, record)| Shape {
                        node: node_at,
                        node_id: node.node_id,
                        geometry: at,
                        kind: record.shape,
                        radius: record.radius.0,
                        offsets: [
                            record.offset0.0.map(|value| value.0),
                            record.offset1.0.map(|value| value.0),
                        ],
                        extent: record.extent.0.map(|value| value.0),
                        joints: [record.jnt0, record.jnt1],
                    }),
            );
        }
        Ok(shapes)
    }
}
