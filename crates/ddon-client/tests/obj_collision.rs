//! rObjCollision: its three tables, rCollNode's records with their geometry tables, its
//! versions, the refusal of an embedded table of another version, and its field table.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::obj_collision::{self, CollNode, CollNodes, CollisionTables, ObjCollision};
use ddon_client::tbl2::types::{Array, Bool, F32};
use ddon_client::tbl2::{AttackParam, CCollGeom, CollGeom, CollIndex, Tbl2Body};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn empty<H: Default, R>() -> Tbl2Body<H, R> {
    Tbl2Body {
        head: H::default(),
        records: vec![],
    }
}

fn node(id: u16) -> CollNode {
    CollNode {
        geometry: CollGeom::V110(empty()),
        attr: 7,
        node_id: id,
        index: id + 1,
        col_node_flag: u32::MAX,
        hit_collision_flag: 1,
    }
}

fn tables(nodes: u16) -> CollisionTables {
    CollisionTables {
        dmy: 0,
        index: CollIndex::V110(empty()),
        nodes: CollNodes::V110(Tbl2Body {
            head: (),
            records: (0..nodes).map(node).collect(),
        }),
        attack: AttackParam::V110(empty()),
    }
}

fn collision(nodes: u16) -> ObjCollision {
    ObjCollision::V110(tables(nodes))
}

#[rstest]
#[case::no_node(0)]
#[case::one_node(1)]
#[case::many_nodes(4)]
fn a_collision_round_trips_the_same_in_both_layouts(#[case] nodes: u16) {
    let model = collision(nodes);
    let pc = round_trip(&model);
    assert_eq!(model.write(Layout::Ps4), Ok(pc.clone()));
    assert_eq!(pc.len(), 8 + 8 + 8 + usize::from(nodes) * (8 + 16) + 8);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn the_file_is_the_header_then_each_table_with_its_version() {
    let bytes = collision(1).write(Layout::Pc).expect("writes");
    let words: Vec<u32> = (0..7).map(|index| word(&bytes, index * 4)).collect();
    // magic, version and dmy, rCollIndex (110, 0), rCollNode (110, 1), rCollGeom (110, …).
    assert_eq!(words, [0x004c_4f43, 110, 110, 0, 110, 1, 110]);
}

#[rstest]
#[case::another_version(111)]
#[case::an_earlier_version(109)]
fn another_version_reads_and_writes_back_as_bytes(#[case] version: u16) {
    // `dmy` is 0, so the version's word is the version.
    let (read, bytes) = with_version(&collision(1), version.into());
    let read = read.expect("reads");
    assert_eq!(
        read,
        ObjCollision::Unknown {
            version,
            bytes: Rest(bytes[6..].to_vec())
        }
    );
    assert_eq!(
        read.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(version.into())
    );
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

/// The refusal of the embedded table `what` of another version.
fn other_version(what: &'static str) -> Error {
    Error::Invalid {
        what,
        why: "an embedded table of a version with no layout here",
    }
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rObjCollision", at: 0 })]
#[case::another_index_version(|b: Vec<u8>| set_word(b, 8, 111), other_version("rCollIndex's table"))]
#[case::another_node_version(|b: Vec<u8>| set_word(b, 0x10, 111), other_version("rCollNode's table"))]
#[case::another_geometry_version(|b: Vec<u8>| set_word(b, 0x18, 111), other_version("rCollGeom's table"))]
#[case::another_attack_version(|b: Vec<u8>| set_word(b, 0x30, 111), other_version("rAttackParam's table"))]
#[case::a_node_past_the_file(|b: Vec<u8>| set_word(b, 0x14, 2), Error::Truncated { what: "rObjCollision", at: 0 })]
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

#[rstest]
#[case::another_index_version(
    CollisionTables { index: CollIndex::Unknown { version: 111, bytes: Rest(vec![]) }, ..tables(0) },
    other_version("rCollIndex's table")
)]
#[case::another_node_version(
    CollisionTables { nodes: CollNodes::Unknown { version: 111, bytes: Rest(vec![]) }, ..tables(0) },
    other_version("rCollNode's table")
)]
#[case::another_attack_version(
    CollisionTables { attack: AttackParam::Unknown { version: 111, bytes: Rest(vec![]) }, ..tables(0) },
    other_version("rAttackParam's table")
)]
fn a_collision_whose_tables_no_reader_gives_back_is_refused(
    #[case] model: CollisionTables,
    #[case] expected: Error,
) {
    assert_eq!(ObjCollision::V110(model).write(Layout::Pc), Err(expected));
}

#[test]
fn the_field_table_is_the_header_the_tables_and_the_nodes_members() {
    let rows = ObjCollision::field_table(Layout::Pc);
    assert_eq!(ObjCollision::field_table(Layout::Ps4), rows);
    let at = |record, name| {
        let row = row(&rows, record, name);
        (row.kind, row.offset, row.width, row.member_offset)
    };
    assert_eq!(
        at("rObjCollision", "version"),
        ("u16", Some(4), Some(2), None)
    );
    assert_eq!(at("rObjCollision", "dmy"), ("u16", Some(6), Some(2), None));
    assert_eq!(
        at("rObjCollision", "mpCollIndex"),
        ("table", Some(8), None, Some(0x70))
    );
    assert_eq!(
        at("rObjCollision", "mpAttackParam"),
        ("table", None, None, Some(0x80))
    );
    assert_eq!(
        at("cCollNode", "mpCollGeom"),
        ("table", Some(0), None, None)
    );
    assert_eq!(
        at("cCollNode", "mNodeID"),
        ("u16", None, Some(2), Some(0x10))
    );
    assert_eq!(rows.len(), 6 + 6);
}

/// A geometry record of shape `kind`, its values numbered from `kind`.
fn geometry(kind: u8) -> CCollGeom {
    let value = f32::from(kind);
    CCollGeom {
        shape: kind,
        option: 0,
        scale_option: 0,
        priority: 0,
        layer: 0,
        dmy0: 0,
        index: 0,
        jnt0: i16::from(kind),
        jnt1: -1,
        region_no: 0,
        range_check_base_jnt: -1,
        radius: F32(value + 0.5),
        angle0_x: F32(0.0),
        angle0_y: F32(0.0),
        angle1_x: F32(0.0),
        angle1_y: F32(0.0),
        offset0: Array([F32(value); 3]),
        offset1: Array([F32(-value); 3]),
        extent: Array([F32(value), F32(2.0), F32(3.0)]),
        is_use_data: Bool(true),
    }
}

/// A collision of one node per entry, each with geometry records of those kinds.
fn shaped(nodes: &[&[u8]]) -> ObjCollision {
    let mut tables = tables(0);
    tables.nodes = CollNodes::V110(Tbl2Body {
        head: (),
        records: nodes
            .iter()
            .zip(0u16..)
            .map(|(kinds, id)| CollNode {
                geometry: CollGeom::V110(Tbl2Body {
                    head: (),
                    records: kinds.iter().copied().map(geometry).collect(),
                }),
                ..node(id + 10)
            })
            .collect(),
    });
    ObjCollision::V110(tables)
}

#[rstest]
#[case::no_node(shaped(&[]), Ok(vec![]))]
#[case::a_node_without_geometry(shaped(&[&[]]), Ok(vec![]))]
#[case::each_kind(
    shaped(&[&[0, 1], &[], &[2, 3, 4]]),
    Ok(vec![(0, 10, 0, 0), (0, 10, 1, 1), (2, 12, 0, 2), (2, 12, 1, 3), (2, 12, 2, 4)])
)]
#[case::another_version(
    ObjCollision::Unknown { version: 111, bytes: Rest(vec![]) },
    Err(obj_collision::NO_LAYOUT)
)]
#[case::a_geometry_table_of_another_version(
    {
        let mut model = shaped(&[&[0]]);
        if let ObjCollision::V110(tables) = &mut model
            && let CollNodes::V110(nodes) = &mut tables.nodes
        {
            nodes.records[0].geometry = CollGeom::Unknown { version: 111, bytes: Rest(vec![]) };
        }
        model
    },
    Err(obj_collision::NO_LAYOUT)
)]
fn a_collision_lists_each_geometry_record_as_a_shape(
    #[case] model: ObjCollision,
    #[case] expected: Result<Vec<(usize, u16, usize, u8)>, Error>,
) {
    let shapes = model.shapes();
    let placed = shapes.as_ref().map(|shapes| {
        shapes
            .iter()
            .map(|shape| (shape.node, shape.node_id, shape.geometry, shape.kind))
            .collect::<Vec<_>>()
    });
    assert_eq!(placed, expected.as_ref().cloned());
    for shape in shapes.iter().flatten() {
        let value = f32::from(shape.kind);
        assert_eq!(shape.radius, value + 0.5);
        assert_eq!(shape.offsets, [[value; 3], [-value; 3]]);
        assert_eq!(shape.extent, [value, 2.0, 3.0]);
        assert_eq!(shape.joints, [i16::from(shape.kind), -1]);
    }
}
