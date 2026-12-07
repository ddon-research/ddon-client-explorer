//! rCollision reads, writes back in both layouts, crosses between them, computes its counts and
//! buffer size, picks a tree's nodes by its type, refuses what its write would not give back
//! and a grid, and keeps another version as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::collision::{
    self, Bvh, Collision, CollisionVersion, Id, Leaf, MaterialInfo, Mesh, NodeBinaryOptimize,
    NodeCommon, NodeQuad, Nodes, Part, Triangle, Vertex,
};
use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus, Word};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

const QUAD: NodeQuad = NodeQuad {
    status: 1,
    status0: 2,
    status1: 3,
    status2: 4,
    child_index: [5, 6, 7, 0xffff],
    padding: 0,
    node_aabb: [0.25; 24],
};

const BINARY: NodeBinaryOptimize = NodeBinaryOptimize {
    child_aabb: [-0.5; 16],
    common: NodeCommon {
        child_index: [1, 2],
        status: 3,
    },
};

fn bvh(nodes: Nodes) -> Bvh {
    Bvh {
        padding: 0,
        aabb: [-1.0, -2.0, -3.0, 0.0, 1.0, 2.0, 3.0, 0.0],
        leaf_num: 2,
        flg_basic_alloced_multiple: 1,
        flg_node_outside_allocate_memory: 0,
        nodes,
    }
}

fn part(id: u32) -> Part {
    Part {
        bv: [0.5; 8],
        bvh: Word(0),
        grid: Word(0),
        grid_regist_info: Word(0),
        leaf_index: Some(0),
        leaf_num: 0,
        triangle_index: Some(0),
        triangle_num: 0,
        vertex_index: Some(0),
        vertex_num: 0,
        id,
    }
}

/// A mesh of `parts` parts with quad trees of two nodes, a binary tree of one node for the
/// whole, and `count` of each record kind.
fn body(parts: usize, count: usize) -> Mesh {
    let parts: Vec<Part> = (0..parts)
        .map(|id| part(u32::try_from(id).expect("few parts")))
        .collect();
    let mut trees: Vec<Bvh> = parts
        .iter()
        .map(|_| bvh(Nodes::Quad(vec![QUAD; 2])))
        .collect();
    trees.push(bvh(Nodes::Binary(vec![BINARY])));
    Mesh {
        space_division_type_parts: 1,
        space_division_type_triangle: 1,
        total_modify_num: 0,
        total_aabb: [0.0, 0.0, 0.0, 0.0, 10.0, 10.0, 10.0, 0.0],
        parts,
        trees,
        triangles: vec![
            Triangle {
                normal: [0.0, 1.0, 0.0],
                vert_index: [0, 1, 2],
                material_index: 0,
                attribute: 0x8000_0001,
                adjust_param: [1, 2, 4],
                reserved: 0,
                physics_reserved: 7,
            };
            count
        ],
        vertices: vec![
            Vertex {
                x: 1.0,
                y: -2.0,
                z: 3.5,
                attribute: 9,
            };
            count
        ],
        materials: vec![
            MaterialInfo {
                attribute: 1,
                attr: [2, 3, 4, 5],
                pading: [0; 3],
            };
            count
        ],
        leaves: vec![
            Leaf {
                triangle_index: [0, 1],
                common_use_vertex_index: [1, 2],
                no_common_vertex_index: [0, 2],
                material_index: 0,
            };
            count
        ],
    }
}

fn mesh(parts: usize, count: usize) -> Collision {
    Collision {
        id: Id(0xff),
        version: CollisionVersion::V2011120600(body(parts, count)),
    }
}

fn with(body: Mesh) -> Collision {
    Collision {
        id: Id(0),
        version: CollisionVersion::V2011120600(body),
    }
}

#[rstest]
#[case::no_part(mesh(0, 0))]
#[case::one_part(mesh(1, 1))]
#[case::many_parts(mesh(3, 5))]
#[case::a_tree_without_nodes(with(Mesh { trees: vec![bvh(Nodes::Other { kind: 0, node_num: 7 })], ..body(0, 1) }))]
#[case::a_part_pointer(with(Mesh { parts: vec![Part { bvh: Word(1), ..part(0) }], ..body(1, 1) }))]
fn a_mesh_round_trips_and_crosses_layouts(#[case] mesh: Collision) {
    round_trip(&mesh);
    assert_eq!(
        mesh.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::pc(Layout::Pc, 0x50)]
#[case::ps4(Layout::Ps4, 0x60)]
fn the_writer_computes_the_counts_and_a_part_takes_the_layout_width(
    #[case] layout: Layout,
    #[case] part: usize,
) {
    let bytes = mesh(2, 1).write(layout).expect("writes");
    let trees = 3 * 0x40 + 2 * 2 * 0x70 + 0x50;
    assert_eq!(
        bytes.len(),
        0x54 + 2 * part + trees + 0x20 + 0x10 + 0x20 + 0xa
    );
    assert_eq!(&bytes[..4], b"SBC\xff");
    assert_eq!(
        word(&bytes, 0x10),
        0x0001_0002,
        "PartsInfoNum and MaterialInfoNum"
    );
    assert_eq!(word(&bytes, 0x14), 1, "TotalLeafNum");
    assert_eq!(word(&bytes, 0x50), 2 * 2 * 0x70 + 0x50, "the nodes' bytes");
    assert_eq!(word(&bytes, 0x54 + 2 * part), 0x4348_5642, "BVHC");
    assert_eq!(word(&bytes, 0x54 + 2 * part + 0x30), 2, "NodeNum");
    let id = 0x20 + 3 * layout.pointer_width() + 0x18;
    assert_eq!(word(&bytes, 0x54 + part + id), 1, "the second part's id");
}

/// `mesh(1, 1)` at the PC width: the part at 0x54, its tree at 0xa4, the whole's at 0x1c4, the
/// records from 0x254 to 0x2ae.
#[rstest]
#[case::empty(|_: Vec<u8>| Vec::new(), Error::Truncated { what: "rCollision", at: 0 })]
#[case::a_part_grid(
    |b: Vec<u8>| set_word(b, 0xc, 2),
    collision::GRID_REFUSED
)]
#[case::a_whole_grid(
    |b: Vec<u8>| set_word(b, 8, 2),
    collision::GRID_REFUSED
)]
#[case::a_buffer_size_off_by_one(
    |b: Vec<u8>| set_word(b, 0x50, 0x131),
    Error::Unexpected { what: "BroadPhaseInsideBufferSize", at: 0x50, found: 0x131, expected: 0x130 }
)]
#[case::not_a_tree(
    |b: Vec<u8>| set_word(b, 0xa4, 0),
    Error::Unexpected { what: "magic", at: 0xa4, found: 0, expected: 0x4348_5642 }
)]
#[case::another_tree_version(
    |b: Vec<u8>| set_word(b, 0xa8, 1),
    Error::Unexpected { what: "version", at: 0xa8, found: 1, expected: 0x77b1_7b24 }
)]
#[case::a_part_padding(
    |mut b: Vec<u8>| { b[0x54 + 0x32] = 1; b },
    Error::NonZero { what: "padding", at: 0x54 + 0x32 }
)]
#[case::a_header_padding(
    |mut b: Vec<u8>| { b[0x24] = 1; b },
    Error::NonZero { what: "padding", at: 0x24 }
)]
#[case::a_tree_header_s_padding(
    |mut b: Vec<u8>| { b[0xa4 + 0x3f] = 1; b },
    Error::NonZero { what: "padding", at: 0xa4 + 0x3f }
)]
#[case::a_binary_node_s_padding(
    |mut b: Vec<u8>| { b[0x204 + 0x45] = 0xcd; b },
    Error::NonZero { what: "padding", at: 0x204 + 0x45 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 0x2ae, count: 1 }
)]
fn a_malformed_file_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = mesh(1, 1).write(Layout::Pc).expect("writes");
    assert_eq!(Collision::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn another_id_is_refused() {
    let mut bytes = mesh(1, 1).write(Layout::Pc).expect("writes");
    bytes[0] = b'X';
    assert!(matches!(
        Collision::read(&bytes, Layout::Pc),
        Err(Error::Binary { at: Some(0), .. })
    ));
}

#[rstest]
#[case::a_missing_tree(|mesh: &mut Mesh| { mesh.trees.pop(); }, collision::TREES)]
#[case::a_quad_type_without_nodes(
    |mesh: &mut Mesh| mesh.trees[0].nodes = Nodes::Other { kind: 1, node_num: 3 },
    Error::Invalid { what: "a tree's type", why: "types 1 and 2 hold their nodes" }
)]
#[case::a_grid(|mesh: &mut Mesh| mesh.space_division_type_triangle = 2, collision::GRID_REFUSED)]
#[case::too_many_parts(
    |mesh: &mut Mesh| { mesh.parts = vec![part(0); 0x1_0000]; },
    Error::Overflow { what: "PartsInfoNum" }
)]
fn a_model_the_file_cannot_hold_is_refused(#[case] spoil: fn(&mut Mesh), #[case] expected: Error) {
    let mut body = body(1, 1);
    spoil(&mut body);
    assert_eq!(with(body).write(Layout::Pc), Err(expected));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let version = collision::VERSION + 1;
    let (read, bytes) = with_version(&mesh(1, 1), version);
    let expected = Collision {
        id: Id(0xff),
        version: CollisionVersion::Unknown {
            version,
            bytes: Rest(bytes[8..].to_vec()),
        },
    };
    assert_eq!(read.as_ref(), Ok(&expected));
    assert_eq!(
        expected.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(version)
    );
    assert_eq!(expected.write(Layout::Ps4), Ok(bytes));
}

#[rstest]
#[case::pc(Layout::Pc, 0x2c)]
#[case::ps4(Layout::Ps4, 0x38)]
fn the_field_table_takes_the_layout_width(#[case] layout: Layout, #[case] leaf_index: usize) {
    let rows = Collision::field_table(layout);
    let leaf = row(&rows, "PartsInfo", "LeafIndex");
    assert_eq!(
        (leaf.offset, leaf.member_offset),
        (Some(leaf_index), Some(0x38))
    );
    assert_eq!(row(&rows, "Header", "Version").offset, Some(4));
    assert_eq!(row(&rows, "Header", "TotalAABB").offset, Some(0x30));
    let common = row(&rows, "NodeBinaryOptimize", "NodeCommon");
    assert_eq!((common.offset, common.width), (Some(0x40), Some(0x10)));
}

/// The mesh's parts with their range starts left out.
fn strip_parts(mesh: &mut Mesh) {
    for part in &mut mesh.parts {
        part.leaf_index = None;
        part.triangle_index = None;
        part.vertex_index = None;
    }
}

/// Whether each part of a mesh read back starts its ranges where the one before it ends,
/// inside the lists.
fn parts_hold(mesh: &Mesh) -> bool {
    let (mut leaf, mut triangle, mut vertex) = (0u32, 0u32, 0u32);
    for part in &mesh.parts {
        if (part.leaf_index, part.triangle_index, part.vertex_index)
            != (Some(leaf), Some(triangle), Some(vertex))
        {
            return false;
        }
        leaf += u32::from(part.leaf_num);
        triangle += u32::from(part.triangle_num);
        vertex += u32::from(part.vertex_num);
    }
    [
        (leaf, mesh.leaves.len()),
        (triangle, mesh.triangles.len()),
        (vertex, mesh.vertices.len()),
    ]
    .into_iter()
    .all(|(end, len)| usize::try_from(end).is_ok_and(|end| end <= len))
}

/// Three parts of one leaf, one triangle and one vertex each, over three of each.
fn ranged() -> Mesh {
    let mut mesh = body(3, 3);
    for part in &mut mesh.parts {
        (part.leaf_num, part.triangle_num, part.vertex_num) = (1, 1, 1);
    }
    strip_parts(&mut mesh);
    mesh
}

#[rstest]
#[case::grow_a_part(|mesh: &mut Mesh| {
    mesh.parts[0].leaf_num = 2;
    mesh.leaves.push(mesh.leaves[0]);
}, None)]
#[case::remove_a_part(|mesh: &mut Mesh| { mesh.parts.remove(0); mesh.trees.remove(0); }, None)]
#[case::a_leaf_range_one_past_the_leaves(
    |mesh: &mut Mesh| mesh.parts[2].leaf_num = 2,
    Some(Error::Field {
        record: "the parts' leaf".to_owned(),
        field: "ranges",
        why: "hold 4 items, past the 3 the list holds".to_owned(),
    })
)]
#[case::a_triangle_index_that_disagrees(
    |mesh: &mut Mesh| mesh.parts[1].triangle_index = Some(0),
    Some(Error::Field {
        record: "part 1".to_owned(),
        field: "TriangleIndex",
        why: "is 0, not the computed 1".to_owned(),
    })
)]
fn an_edited_mesh_writes_part_ranges_it_can_follow(
    #[case] edit: fn(&mut Mesh),
    #[case] refused: Option<Error>,
) {
    let mut mesh = ranged();
    edit(&mut mesh);
    let written = with(mesh).write(Layout::Pc);
    match refused {
        Some(refused) => assert_eq!(written, Err(refused)),
        None => {
            match Collision::read(&written.expect("writes"), Layout::Pc).map(|read| read.version) {
                Ok(CollisionVersion::V2011120600(read)) => assert!(parts_hold(&read), "{read:?}"),
                other => assert!(other.is_err(), "reads back as version 2011120600"),
            }
        }
    }
}

#[test]
fn a_mesh_without_its_part_starts_writes_the_same_bytes() {
    let bytes = with(ranged()).write(Layout::Pc).expect("writes");
    let mut read = Collision::read(&bytes, Layout::Pc).expect("reads");
    if let CollisionVersion::V2011120600(mesh) = &mut read.version {
        assert!(parts_hold(mesh));
        strip_parts(mesh);
    }
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

/// A mesh of parts, each of `vertex_num` vertices and the triangles its corners name relative
/// to the part; vertex `i` lies at x = `i`, and a triangle's material is its part's place.
fn parted(parts: &[(u16, &[[u16; 3]])]) -> Mesh {
    let mut mesh = body(parts.len(), 0);
    let mut vertex = 0u16;
    for (at, (part, (vertex_num, triangles))) in mesh.parts.iter_mut().zip(parts).enumerate() {
        part.vertex_num = *vertex_num;
        part.triangle_num = u16::try_from(triangles.len()).expect("few triangles");
        for corners in *triangles {
            mesh.triangles.push(Triangle {
                normal: [0.0, 1.0, 0.0],
                vert_index: *corners,
                material_index: u16::try_from(at).expect("few parts"),
                attribute: 0x8000_0000 | u32::from(vertex),
                adjust_param: [1, 2, 4],
                reserved: 0,
                physics_reserved: 0,
            });
        }
        for _ in 0..*vertex_num {
            mesh.vertices.push(Vertex {
                x: f32::from(vertex),
                y: 0.5,
                z: -1.0,
                attribute: 0,
            });
            vertex += 1;
        }
    }
    strip_parts(&mut mesh);
    mesh
}

/// Each part's vertex range and its triangles' corners in the whole vertex list.
type Resolved = Vec<(std::ops::Range<usize>, Vec<[usize; 3]>)>;

#[rstest]
#[case::no_part(parted(&[]), Ok(vec![]))]
#[case::one_part(parted(&[(3, &[[0, 1, 2]])]), Ok(vec![(0..3, vec![[0, 1, 2]])]))]
#[case::two_parts_relative(
    parted(&[(3, &[[0, 1, 2]]), (4, &[[2, 1, 0], [3, 3, 0]])]),
    Ok(vec![(0..3, vec![[0, 1, 2]]), (3..7, vec![[5, 4, 3], [6, 6, 3]])])
)]
#[case::an_empty_part(
    parted(&[(3, &[[0, 1, 2]]), (0, &[]), (3, &[[0, 1, 2]])]),
    Ok(vec![(0..3, vec![[0, 1, 2]]), (3..3, vec![]), (3..6, vec![[3, 4, 5]])])
)]
#[case::a_corner_one_past_its_part(
    parted(&[(3, &[[0, 1, 2]]), (2, &[[0, 1, 2]]), (1, &[])]),
    Err(Error::Field {
        record: "part 1's triangle 0".to_owned(),
        field: "vert_index",
        why: "names vertex 2, past the part's 2 vertices".to_owned(),
    })
)]
#[case::a_range_one_past_the_vertices(
    Mesh { vertices: vec![], ..parted(&[(1, &[])]) },
    Err(Error::Field {
        record: "the parts' vertex".to_owned(),
        field: "ranges",
        why: "hold 1 items, past the 0 the list holds".to_owned(),
    })
)]
#[case::a_stored_start_past_the_vertices(
    {
        let mut mesh = parted(&[(1, &[])]);
        mesh.parts[0].vertex_index = Some(1);
        mesh
    },
    Err(Error::Field {
        record: "part 0".to_owned(),
        field: "VertexIndex",
        why: "1 and 1 items run past the 1 the list holds".to_owned(),
    })
)]
fn a_mesh_s_parts_resolve_their_corners(
    #[case] mesh: Mesh,
    #[case] expected: Result<Resolved, Error>,
) {
    let parts = with(mesh).parts();
    let resolved = parts.as_ref().map(|parts| {
        parts
            .iter()
            .map(|part| {
                let corners = part
                    .triangles
                    .iter()
                    .map(|triangle| triangle.corners)
                    .collect();
                (part.vertices.clone(), corners)
            })
            .collect::<Resolved>()
    });
    assert_eq!(resolved, expected.as_ref().cloned());
    for (at, part) in parts.iter().flatten().enumerate() {
        assert_eq!(part.positions.len(), part.vertices.len());
        for triangle in &part.triangles {
            let xs = triangle.positions.map(|position| position[0]);
            #[expect(clippy::cast_precision_loss, reason = "a few vertices")]
            let expected = triangle.corners.map(|corner| corner as f32);
            assert_eq!(xs, expected);
            assert_eq!(usize::from(triangle.material), at);
            assert_eq!(triangle.adjust_param, [1, 2, 4]);
        }
    }
}

#[test]
fn a_mesh_read_back_resolves_its_parts_from_its_stored_starts() {
    let mesh = with(parted(&[(3, &[[0, 1, 2]]), (3, &[[2, 1, 0]])]));
    let bytes = mesh.write(Layout::Pc).expect("writes");
    let read = Collision::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(read.parts(), mesh.parts());
}

#[test]
fn a_collision_of_another_version_has_no_parts() {
    let other = Collision {
        id: Id(0),
        version: CollisionVersion::Unknown {
            version: 1,
            bytes: Rest(vec![]),
        },
    };
    assert_eq!(other.parts(), Err(collision::NO_LAYOUT));
}

#[rstest]
#[case::as_many_as_declared("adjust_param", 3, "common_use_vertex_index", 2, true)]
#[case::an_edge_code_short("adjust_param", 2, "common_use_vertex_index", 2, false)]
#[case::a_vertex_number_over("adjust_param", 3, "no_common_vertex_index", 3, false)]
fn a_triangle_s_edge_codes_and_a_leaf_s_vertices_are_integers_in_a_document(
    #[case] triangle_field: &str,
    #[case] codes: usize,
    #[case] leaf_field: &str,
    #[case] vertices: usize,
    #[case] reads: bool,
) {
    let mut document = serde_json::to_value(mesh(1, 1)).expect("serializes");
    let body = &mut document["version"]["V2011120600"];
    assert_eq!(
        body["triangles"][0]["adjust_param"],
        serde_json::json!([1, 2, 4])
    );
    assert_eq!(
        body["leaves"][0]["no_common_vertex_index"],
        serde_json::json!([0, 2])
    );
    body["triangles"][0][triangle_field] = serde_json::json!(vec![6; codes]);
    body["leaves"][0][leaf_field] = serde_json::json!(vec![5; vertices]);
    let back = serde_json::from_value::<Collision>(document);
    assert_eq!(back.is_ok(), reads);
    if let Ok(Collision {
        version: CollisionVersion::V2011120600(back),
        ..
    }) = back
    {
        assert_eq!(back.triangles[0].adjust_param, [6; 3]);
        assert_eq!(back.leaves[0].common_use_vertex_index, [5; 2]);
    }
}
