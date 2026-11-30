use super::{BVH_MAGIC, Bvh, Collision, LEAF, MAIN_VERSION, MATERIAL, Part, TRIANGLE, VERTEX};
use crate::core::{FieldTable, Resource};
use crate::record::{Member, Record, size};
use crate::stream::Reader;
use crate::{Error, Layout};
use rstest::rstest;

/// `count` records of `members`, each byte `byte`.
fn records(members: &[Member], byte: u8, count: usize) -> Vec<Record> {
    let bytes = vec![byte; size(members).expect("a known size") * count];
    let mut reader = Reader::new(&bytes);
    (0..count)
        .map(|_| Record::read(&mut reader, members).expect("reads"))
        .collect()
}

#[test]
fn the_records_have_their_sizes() {
    for (members, bytes) in [
        (&TRIANGLE[..], 0x20),
        (&VERTEX, 0x10),
        (&MATERIAL, 0x20),
        (&LEAF, 0xa),
    ] {
        assert_eq!(size(members), Ok(bytes));
    }
    assert_eq!(size(&super::NODE_QUAD), Ok(0x70));
    assert_eq!(size(&super::NODE_BINARY), Ok(0x50));
}

fn bvh(kind: u32, node_num: u32) -> Bvh {
    let mut bvh = Bvh {
        kind,
        padding: 0,
        aabb: [-1.0, -2.0, -3.0, 0.0, 1.0, 2.0, 3.0, 0.0],
        node_num,
        leaf_num: 2,
        flags: [1, 0, 0, 0, 0, 0, 0, 0],
        nodes: vec![],
    };
    if let Some(members) = bvh.node_members() {
        bvh.nodes = records(members, 0x5a, usize::try_from(node_num).expect("small"));
    }
    bvh
}

fn part(id: u32) -> Part {
    Part {
        bv: [0.5; 8],
        leaf_index: 1,
        leaf_num: 2,
        triangle_index: 3,
        triangle_num: 4,
        vertex_index: 5,
        vertex_num: 6,
        id,
    }
}

/// A mesh of `parts` parts with quad trees, a binary tree for the whole, and `records` of each
/// record kind.
fn mesh(parts: usize, count: usize) -> Collision {
    let parts: Vec<Part> = (0..parts)
        .map(|id| part(u32::try_from(id).expect("few parts")))
        .collect();
    let mut trees: Vec<Bvh> = parts.iter().map(|_| bvh(1, 2)).collect();
    trees.push(bvh(2, 1));
    Collision {
        id_reserved: 0,
        version: MAIN_VERSION + 1,
        space_division_type_parts: 1,
        space_division_type_triangle: 1,
        total_modify_num: 0,
        total_aabb: [0.0, 0.0, 0.0, 0.0, 10.0, 10.0, 10.0, 0.0],
        parts,
        trees,
        triangles: records(&TRIANGLE, 1, count),
        vertices: records(&VERTEX, 2, count),
        materials: records(&MATERIAL, 3, count),
        leaves: records(&LEAF, 4, count),
    }
}

#[rstest]
#[case::no_part(mesh(0, 0))]
#[case::one_part(mesh(1, 1))]
#[case::many_parts(mesh(3, 5))]
#[case::a_tree_without_nodes(Collision { trees: vec![bvh(0, 7)], ..mesh(0, 1) })]
fn a_mesh_round_trips_and_crosses_layouts(#[case] mesh: Collision) {
    for layout in Layout::ALL {
        let bytes = mesh.write(layout).expect("writes");
        let read = Collision::read(&bytes, layout).expect("reads");
        assert_eq!(read, mesh, "{layout}");
        assert_eq!(read.write(layout), Ok(bytes), "{layout}");
    }
    let pc = mesh.write(Layout::Pc).expect("writes");
    let ps4 = Collision::read(&pc, Layout::Pc)
        .and_then(|read| read.write(Layout::Ps4))
        .expect("crosses to the PS4");
    let back = Collision::read(&ps4, Layout::Ps4).and_then(|read| read.write(Layout::Pc));
    assert_eq!(back, Ok(pc));
}

#[rstest]
#[case::pc(Layout::Pc, 0x50)]
#[case::ps4(Layout::Ps4, 0x60)]
fn a_part_takes_the_layout_width(#[case] layout: Layout, #[case] part: usize) {
    let bytes = mesh(2, 1).write(layout).expect("writes");
    let trees = 3 * 0x40 + 2 * 2 * 0x70 + 0x50;
    assert_eq!(
        bytes.len(),
        0x54 + 2 * part + trees + 0x20 + 0x10 + 0x20 + 0xa
    );
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"));
    assert_eq!(&bytes[..4], b"SBC\0");
    assert_eq!(word(0x50), 2 * 2 * 0x70 + 0x50, "the nodes' bytes");
    assert_eq!(word(0x54 + 2 * part), BVH_MAGIC);
    let id = 0x20 + 3 * layout.pointer_width() + 0x18;
    assert_eq!(word(0x54 + part + id), 1, "the second part's id");
}

fn set_u32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// `mesh(1, 1)` at the PC width: the part at 0x54, its tree at 0xa4, the whole's at 0x1c4.
#[rstest]
#[case::empty(|_: Vec<u8>| Vec::new(), Error::Truncated { what: "Id", at: 0 })]
#[case::not_sbc(
    |mut bytes: Vec<u8>| { bytes[0] = b'X'; bytes },
    Error::Invalid { what: "Id", why: "it is not `SBC`" }
)]
#[case::another_version(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 4, MAIN_VERSION - 100); bytes },
    Error::Unexpected { what: "Version", at: 4, found: u64::from(MAIN_VERSION - 100), expected: MAIN_VERSION.into() }
)]
#[case::a_grid(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 8, 2); bytes },
    Error::Invalid { what: "a space-division type", why: "a grid (`cGridCollision`) is not read here: no PC file has one" }
)]
#[case::a_buffer_size_off_by_one(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 0x50, 0x131); bytes },
    Error::Unexpected { what: "BroadPhaseInsideBufferSize", at: 0x50, found: 0x131, expected: 0x130 }
)]
#[case::a_part_pointer(
    |mut bytes: Vec<u8>| { bytes[0x54 + 0x20] = 1; bytes },
    Error::NonZero { what: "PartsInfo's pointers", at: 0x74 }
)]
#[case::not_a_tree(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 0xa4, 0); bytes },
    Error::Unexpected { what: "BVH magic", at: 0xa4, found: 0, expected: BVH_MAGIC.into() }
)]
#[case::a_trailing_byte(
    |mut bytes: Vec<u8>| { bytes.push(0); bytes },
    Error::Trailing { at: 0x54 + 0x50 + 2 * 0x40 + 2 * 0x70 + 0x50 + 0x5a, count: 1 }
)]
fn a_malformed_file_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = mesh(1, 1).write(Layout::Pc).expect("writes");
    assert_eq!(Collision::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::a_missing_tree(
    |mesh: &mut Collision| { mesh.trees.pop(); },
    Error::Invalid { what: "the trees", why: "there is not one per part and one for the whole" }
)]
#[case::nodes_of_another_count(
    |mesh: &mut Collision| mesh.trees[0].node_num = 3,
    Error::Invalid { what: "a tree's nodes", why: "they are not NodeNum nodes, or the type reads none" }
)]
#[case::a_partial_record(
    |mesh: &mut Collision| { mesh.leaves[0].0.pop(); },
    Error::Invalid { what: "a record", why: "it does not hold one value per member of its type" }
)]
#[case::another_version(
    |mesh: &mut Collision| mesh.version = 1,
    Error::Invalid { what: "Version", why: "less its last two digits it is not 2011120600" }
)]
fn a_model_the_file_cannot_hold_is_refused(
    #[case] spoil: fn(&mut Collision),
    #[case] expected: Error,
) {
    let mut mesh = mesh(1, 1);
    spoil(&mut mesh);
    assert_eq!(mesh.write(Layout::Pc), Err(expected));
}

#[test]
fn a_mesh_exports_to_json_and_back_with_its_field_table() {
    let mesh = mesh(1, 1);
    let json = serde_json::to_string(&mesh).expect("serializes");
    assert_eq!(
        serde_json::from_str::<Collision>(&json).expect("and back"),
        mesh
    );
    for (layout, at) in [(Layout::Pc, 0x2c), (Layout::Ps4, 0x38)] {
        let table = Collision::field_table(layout);
        let leaf = table
            .iter()
            .find(|row| row.name == "LeafIndex")
            .expect("a row");
        assert_eq!((leaf.offset, leaf.member_offset), (Some(at), Some(0x38)));
    }
}
