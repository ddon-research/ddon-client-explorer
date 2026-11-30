//! rObjCollision (`.col`): an object's collision, three tables in one file, 1,383 loose files on
//! the PC client.
//!
//! `rObjCollision::load` (`recompilation/src/DD_ONLINE/prog/rObjCollision.cpp:51`) reads,
//! through an `MtDataReader`, the magic `COL\0` (`mMagic`, `u32`), the version
//! (`DATA_VERSION`, 110, `u16`) and a `u16` it does not use, then three tables by their
//! `loadRoot` (`rTbl2<T>::loadRoot`, `rTbl2.h:147`: a version that must be the class's, then
//! `loadCore`): rCollIndex's, rCollNode's and rAttackParam's. rCollIndex and rAttackParam are
//! [`crate::tbl2`] classes; rCollNode's `loadData` (`rCollNode.cpp:62`) reads a whole
//! rCollGeom table (another [`crate::tbl2`] class) and then `mAttr`, `mNodeID`, `mIndex`,
//! `mColNodeFlag` and `mHitCollisionFlag` (`rCollNode.h`'s DWARF types), so it is read here.
//! No record holds a pointer: the PC and PS4 layouts are the same bytes.

use crate::core::{Ctx, FieldTable, Parsed, Ps4Route, Resource, version16};
use crate::stream::{Reader, Writer};
use crate::tbl2::{self, Table, Tbl2Class};
use crate::{Error, FieldRow, Layout, expect};
use serde::{Deserialize, Serialize};

/// `mMagic`, `COL\0`.
pub const MAGIC: u32 = 0x004c_4f43;
/// `rObjCollision::DATA_VERSION`, and rCollNode's `getDataVersion()`.
pub const VERSION: u16 = 110;

/// An object collision file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjCollision {
    /// The `u16` after the version (`dmy`).
    pub dmy: u16,
    /// rCollIndex's table.
    pub index: Table,
    /// rCollNode's records.
    pub nodes: Vec<CollNode>,
    /// rAttackParam's table.
    pub attack: Table,
}

/// `cCollNode`: its geometry table and its own members.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CollNode {
    /// rCollGeom's table.
    pub geometry: Table,
    pub attr: u32,
    pub node_id: u16,
    pub index: u16,
    pub col_node_flag: u32,
    pub hit_collision_flag: u32,
}

/// The table class whose files have `extension`, which [`tbl2::CLASSES`] lists.
fn class(extension: &str) -> Result<&'static Tbl2Class, Error> {
    tbl2::by_extension(extension).ok_or(Error::Invalid {
        what: "a table class",
        why: "rTbl2's classes do not list it",
    })
}

impl ObjCollision {
    /// Reads a `.col` file; both layouts are the same bytes.
    fn read_file(bytes: &[u8], _layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("the magic")?;
        expect("the magic", 0, magic.into(), MAGIC.into())?;
        let version = reader.u16("the version")?;
        expect("the version", 4, version.into(), VERSION.into())?;
        let dmy = reader.u16("dmy")?;
        let index = class("coll_idx")?.read_from(&mut reader)?;
        let at = reader.at();
        let version = reader.u32("rCollNode's version")?;
        expect("rCollNode's version", at, version.into(), VERSION.into())?;
        let count = reader.u32("rCollNode's count")?;
        let geometry = class("coll_geom")?;
        let mut nodes = Vec::new();
        for _ in 0..count {
            nodes.push(CollNode {
                geometry: geometry.read_from(&mut reader)?,
                attr: reader.u32("mAttr")?,
                node_id: reader.u16("mNodeID")?,
                index: reader.u16("mIndex")?,
                col_node_flag: reader.u32("mColNodeFlag")?,
                hit_collision_flag: reader.u32("mHitCollisionFlag")?,
            });
        }
        let attack = class("atk")?.read_from(&mut reader)?;
        reader.finish()?;
        Ok(Self {
            dmy,
            index,
            nodes,
            attack,
        })
    }

    /// Writes the file; both layouts are the same bytes.
    fn write_file(&self, _layout: Layout) -> Result<Vec<u8>, Error> {
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u16(VERSION);
        writer.u16(self.dmy);
        class("coll_idx")?.write_to(&self.index, &mut writer)?;
        writer.u32(VERSION.into());
        writer.u32(Writer::len32(self.nodes.len(), "rCollNode's count")?);
        let geometry = class("coll_geom")?;
        for node in &self.nodes {
            geometry.write_to(&node.geometry, &mut writer)?;
            writer.u32(node.attr);
            writer.u16(node.node_id);
            writer.u16(node.index);
            writer.u32(node.col_node_flag);
            writer.u32(node.hit_collision_flag);
        }
        class("atk")?.write_to(&self.attack, &mut writer)?;
        Ok(writer.bytes)
    }

    /// The field table: the header and `cCollNode`'s members after its geometry table (the
    /// three tables' fields are their [`crate::tbl2`] classes').
    fn fields(_layout: Layout) -> Vec<FieldRow> {
        let row = |record, name, kind, offset, width, member| FieldRow {
            record,
            name,
            kind,
            offset,
            width: Some(width),
            member_offset: member,
        };
        vec![
            row("rObjCollision", "magic", "u32", Some(0), 4, None),
            row("rObjCollision", "version", "u16", Some(4), 2, None),
            row("rObjCollision", "dmy", "u16", Some(6), 2, None),
            row("cCollNode", "mAttr", "u32", None, 4, Some(0x1c)),
            row("cCollNode", "mNodeID", "u16", None, 2, Some(0x10)),
            row("cCollNode", "mIndex", "u16", None, 2, Some(0x12)),
            row("cCollNode", "mColNodeFlag", "u32", None, 4, Some(0x14)),
            row("cCollNode", "mHitCollisionFlag", "u32", None, 4, Some(0x18)),
        ]
    }
}

impl Resource for ObjCollision {
    const CLASS: &'static str = "rObjCollision";
    const EXTENSION: &'static str = "col";
    const PS4: Ps4Route = Ps4Route::Same;
    const SEASON2_VERSION: Option<u32> = Some(version16(VERSION));

    fn parse(bytes: &[u8], ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_file(bytes, ctx.layout)?, bytes))
    }

    fn emit(&self, ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_file(ctx.layout)
    }
}

impl FieldTable for ObjCollision {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        Self::fields(layout)
    }
}

#[cfg(test)]
mod tests {
    use super::{CollNode, ObjCollision, VERSION};
    use crate::core::{FieldTable, Resource};
    use crate::tbl2::Table;
    use crate::{Error, Layout};
    use rstest::rstest;

    fn empty() -> Table {
        Table {
            head: vec![],
            records: vec![],
        }
    }

    fn node(id: u16) -> CollNode {
        CollNode {
            geometry: empty(),
            attr: 7,
            node_id: id,
            index: id + 1,
            col_node_flag: u32::MAX,
            hit_collision_flag: 1,
        }
    }

    fn collision(nodes: u16) -> ObjCollision {
        ObjCollision {
            dmy: 0,
            index: empty(),
            nodes: (0..nodes).map(node).collect(),
            attack: empty(),
        }
    }

    #[rstest]
    #[case::no_node(collision(0))]
    #[case::one_node(collision(1))]
    #[case::many_nodes(collision(4))]
    fn a_collision_round_trips_in_both_layouts(#[case] model: ObjCollision) {
        let pc = model.write(Layout::Pc).expect("writes");
        assert_eq!(pc.len(), 8 + 8 + 8 + model.nodes.len() * (8 + 16) + 8);
        for client in Layout::ALL {
            let read = ObjCollision::read(&pc, client).expect("reads");
            assert_eq!(read, model);
            assert_eq!(read.write(client).as_ref(), Ok(&pc));
        }
        let json = serde_json::to_string(&model).expect("serializes");
        assert_eq!(
            serde_json::from_str::<ObjCollision>(&json).expect("and back"),
            model
        );
        assert_eq!(ObjCollision::field_table(Layout::Pc).len(), 8);
    }

    #[rstest]
    #[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "the magic", at: 0 })]
    #[case::another_version(
        |mut b: Vec<u8>| { b[4] = 111; b },
        Error::Unexpected { what: "the version", at: 4, found: 111, expected: VERSION.into() }
    )]
    #[case::another_node_version(
        |mut b: Vec<u8>| { b[0x10] = 111; b },
        Error::Unexpected { what: "rCollNode's version", at: 0x10, found: 111, expected: VERSION.into() }
    )]
    #[case::a_trailing_byte(
        |mut b: Vec<u8>| { b.push(0); b },
        Error::Trailing { at: 0x38, count: 1 }
    )]
    fn a_malformed_collision_is_refused(
        #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
        #[case] expected: Error,
    ) {
        let bytes = collision(1).write(Layout::Pc).expect("writes");
        assert_eq!(ObjCollision::read(&spoil(bytes), Layout::Pc), Err(expected));
    }
}
