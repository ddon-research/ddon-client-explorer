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

use crate::core::{Ctx, FieldTable, KNOWN_VERSION, Ps4Route, Rest, resource};
use crate::tbl2::{AttackParam, CollGeom, CollIndex, Tbl2Body, embedded};
use crate::{Error, Layout};
use binrw::binrw;
use serde::{Deserialize, Serialize};

/// The context the embedded tables are read and written in: both layouts are the same bytes.
const TABLES: Ctx = Ctx::new(Layout::Pc);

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
    season2 = V110
)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FieldTable)]
#[field_table(record = "rObjCollision")]
pub enum ObjCollision {
    /// `rObjCollision::DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 110u16)]
    V110(CollisionTables),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u16, bytes: Rest },
}

/// Version 110's `u16` after the version, and its three tables.
#[derive(FieldTable)]
#[field_table(record = "rObjCollision")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CollNodes {
    /// rCollNode's `getDataVersion()`, the version the season 2 build loads.
    #[brw(magic = 110u32)]
    V110(Tbl2Body<(), CollNode>),
    /// A version with no layout here, kept as bytes.
    Unknown {
        #[br(assert(version != 110, KNOWN_VERSION))]
        version: u32,
        bytes: Rest,
    },
}

/// `cCollNode`: its geometry table and its own members.
#[derive(FieldTable)]
#[field_table(record = "cCollNode")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
