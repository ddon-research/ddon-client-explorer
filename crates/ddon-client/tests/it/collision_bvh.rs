//! rCollision BVH and AABB recomputation: single-triangle, multi-part, moved-vertex,
//! invalidated-box, stale-topology, empty/degenerate, and JSON document round-trip tests.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::Layout;
use ddon_client::collision::{
    self, Bvh, Collision, CollisionVersion, Id, MaterialInfo, Mesh, NodeQuad, Nodes, Part,
    Triangle, Vertex,
};
use ddon_client::core::{Resource, Rest, Word};
use rstest::rstest;

fn empty_quad_bvh() -> Bvh {
    Bvh {
        padding: 0,
        aabb: [0.0; 8],
        leaf_num: 0,
        flg_basic_alloced_multiple: 0,
        flg_node_outside_allocate_memory: 0,
        nodes: Nodes::Quad(Vec::new()),
    }
}

type PartInput<'a> = (&'a [[f32; 3]], &'a [[u16; 3]]);

/// Builds a quad-BVH-ready `Collision` from parts' `(positions, triangles)` without populated
/// leaves, bounds, or BVH nodes.
fn mesh_from_parts(specs: &[PartInput<'_>]) -> Collision {
    let mut parts = Vec::with_capacity(specs.len());
    let mut trees = Vec::with_capacity(specs.len() + 1);
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for (id, &(verts, tris)) in specs.iter().enumerate() {
        parts.push(Part {
            bv: [0.0; 8],
            bvh: Word(0),
            grid: Word(0),
            grid_regist_info: Word(0),
            leaf_index: None,
            leaf_num: 0,
            triangle_index: None,
            triangle_num: u16::try_from(tris.len()).expect("few triangles"),
            vertex_index: None,
            vertex_num: u16::try_from(verts.len()).expect("few vertices"),
            id: u32::try_from(id).expect("few parts"),
        });
        trees.push(empty_quad_bvh());
        for &[x, y, z] in verts {
            vertices.push(Vertex {
                x,
                y,
                z,
                attribute: 0,
            });
        }
        for &vert_index in tris {
            triangles.push(Triangle {
                normal: [0.0, 1.0, 0.0],
                vert_index,
                material_index: 0,
                attribute: 0,
                adjust_param: [0; 3],
                reserved: 0,
                physics_reserved: 0,
            });
        }
    }
    trees.push(empty_quad_bvh());
    Collision {
        id: Id(0),
        version: CollisionVersion::V2011120600(Mesh {
            space_division_type_parts: 0,
            space_division_type_triangle: 0,
            total_modify_num: 0,
            total_aabb: [0.0; 8],
            parts,
            trees,
            triangles,
            vertices,
            materials: vec![MaterialInfo {
                attribute: 1,
                attr: [0; 4],
                pading: [0; 3],
            }],
            leaves: Vec::new(),
        }),
    }
}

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

fn contains_point(aabb: [f32; 8], point: [f32; 3]) -> bool {
    (0..3).all(|axis| point[axis] >= aabb[axis] && point[axis] <= aabb[4 + axis])
}

fn contains_box(outer: [f32; 8], inner: [f32; 8]) -> bool {
    (0..3).all(|axis| inner[axis] >= outer[axis] && inner[4 + axis] <= outer[4 + axis])
}

fn slot_box(node: &NodeQuad, slot: usize) -> [f32; 8] {
    [
        node.node_aabb[slot],
        node.node_aabb[4 + slot],
        node.node_aabb[8 + slot],
        0.0,
        node.node_aabb[12 + slot],
        node.node_aabb[16 + slot],
        node.node_aabb[20 + slot],
        0.0,
    ]
}

fn verify_quad_tree(nodes: &[NodeQuad], items: &[[f32; 8]], tree_aabb: [f32; 8]) {
    if items.is_empty() {
        assert_eq!(nodes, []);
        return;
    }
    assert_ne!(nodes, []);
    let mut visited_items = vec![false; items.len()];
    let mut stack = vec![(0usize, tree_aabb)];
    while let Some((idx, expected_parent)) = stack.pop() {
        let node = &nodes[idx];
        assert_eq!((node.status & 0x0f) & ((node.status >> 4) & 0x0f), 0);
        for slot in 0..4 {
            let box_s = slot_box(node, slot);
            let is_int = ((node.status >> slot) & 1) != 0;
            let is_leaf = ((node.status >> (4 + slot)) & 1) != 0;
            if is_int || is_leaf {
                assert!(contains_box(expected_parent, box_s));
            }
            if is_int {
                stack.push((usize::from(node.child_index[slot]), box_s));
            } else if is_leaf {
                let leaf_idx = usize::from(node.child_index[slot]);
                visited_items[leaf_idx] = true;
                assert!(contains_box(box_s, items[leaf_idx]));
            }
        }
    }
    assert!(visited_items.into_iter().all(|hit| hit));
}

fn as_mesh(collision: &Collision) -> &Mesh {
    match &collision.version {
        CollisionVersion::V2011120600(mesh) => Some(mesh),
        CollisionVersion::Unknown { .. } => None,
    }
    .expect("expected version 2011120600")
}

fn as_quad(nodes: &Nodes) -> &[NodeQuad] {
    match nodes {
        Nodes::Quad(nodes) => Some(nodes.as_slice()),
        _ => None,
    }
    .expect("expected quad nodes")
}

#[rstest]
#[case::empty_mesh(&[], [0.0; 8])]
#[case::single_triangle(
    &[(&[[0.0, 1.0, -2.0], [3.0, 4.0, 5.0], [-1.0, 0.0, 2.0]][..], &[[0, 1, 2]][..])],
    [-1.0, 0.0, -2.0, 0.0, 3.0, 4.0, 5.0, 0.0]
)]
#[case::degenerate_point_triangle(
    &[(&[[5.0, -3.0, 2.0]][..], &[[0, 0, 0]][..])],
    [5.0, -3.0, 2.0, 0.0, 5.0, -3.0, 2.0, 0.0]
)]
#[case::empty_part_between_non_empty(
    &[
        (&[[10.0, 10.0, 10.0], [12.0, 12.0, 12.0], [11.0, 13.0, 10.0]][..], &[[0, 1, 2]][..]),
        (&[][..], &[][..]),
        (&[[20.0, 20.0, 20.0], [22.0, 21.0, 23.0], [21.0, 20.0, 21.0]][..], &[[0, 1, 2]][..]),
    ],
    [10.0, 10.0, 10.0, 0.0, 22.0, 21.0, 23.0, 0.0]
)]
#[case::multi_part_many_triangles(
    &[
        (
            &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [2.0, 0.0, 0.0], [3.0, 1.0, 0.0], [4.0, 2.0, 1.0]][..],
            &[[0, 1, 2], [1, 2, 3], [2, 3, 4], [3, 4, 5], [0, 3, 5]][..],
        ),
        (&[[-5.0, -2.0, -1.0], [-4.0, -2.0, -1.0], [-5.0, -1.0, 0.0]][..], &[[0, 1, 2]][..]),
        (&[[10.0, 5.0, 2.0], [11.0, 5.0, 2.0], [10.0, 6.0, 3.0]][..], &[[0, 1, 2]][..]),
        (&[[30.0, 0.0, 0.0], [31.0, 0.0, 0.0], [30.0, 1.0, 0.0]][..], &[[0, 1, 2]][..]),
        (&[[50.0, 10.0, -4.0], [52.0, 11.0, -3.0], [51.0, 12.0, -2.0]][..], &[[0, 1, 2]][..]),
    ],
    [-5.0, -2.0, -4.0, 0.0, 52.0, 12.0, 3.0, 0.0]
)]
fn writing_a_quad_mesh_rebuilds_bvh_and_bounds(
    #[case] specs: &[PartInput<'_>],
    #[case] expected_total: [f32; 8],
) {
    let original = mesh_from_parts(specs);
    let bytes = original.write(Layout::Pc).expect("writes");
    let read = Collision::read(&bytes, Layout::Pc).expect("reads back");
    let mesh = as_mesh(&read);
    assert_eq!(mesh.total_aabb, expected_total);
    assert!(parts_hold(mesh));
    assert_eq!(mesh.trees.last().expect("whole tree").aabb, expected_total);
    for (p, part) in mesh.parts.iter().enumerate() {
        assert_eq!(usize::from(part.leaf_num), usize::from(part.triangle_num));
        assert_eq!(mesh.trees[p].aabb, part.bv);
        let l_start = usize::try_from(part.leaf_index.expect("leaf_index")).expect("fits");
        let t_start = usize::try_from(part.triangle_index.expect("tri_index")).expect("fits");
        let v_start = usize::try_from(part.vertex_index.expect("vert_index")).expect("fits");
        let leaf_boxes: Vec<[f32; 8]> = mesh.leaves[l_start..l_start + usize::from(part.leaf_num)]
            .iter()
            .map(|leaf| {
                let tri = &mesh.triangles[t_start + usize::from(leaf.triangle_index[0])];
                let mut aabb = [
                    f32::INFINITY,
                    f32::INFINITY,
                    f32::INFINITY,
                    0.0,
                    f32::NEG_INFINITY,
                    f32::NEG_INFINITY,
                    f32::NEG_INFINITY,
                    0.0,
                ];
                for &vi in &tri.vert_index {
                    let v = &mesh.vertices[v_start + usize::from(vi)];
                    for (axis, coord) in [v.x, v.y, v.z].into_iter().enumerate() {
                        aabb[axis] = aabb[axis].min(coord);
                        aabb[4 + axis] = aabb[4 + axis].max(coord);
                    }
                }
                aabb
            })
            .collect();
        let nodes = as_quad(&mesh.trees[p].nodes);
        verify_quad_tree(nodes, &leaf_boxes, part.bv);
    }
    // Writing the already-built mesh again is byte-for-byte identical.
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::move_vertex_outside_original_bounds(
    |mesh: &mut Mesh| {
        mesh.vertices[5].x = 1_234.0;
        mesh.vertices[5].y = -987.0;
        mesh.vertices[5].z = 4_321.0;
    },
    [1_234.0, -987.0, 4_321.0]
)]
#[case::invalidate_total_aabb_and_node_boxes(
    |mesh: &mut Mesh| {
        mesh.vertices[5].x = 500.0;
        mesh.total_aabb = [0.0; 8];
        mesh.parts[0].bv = [0.0; 8];
        if let Nodes::Quad(nodes) = &mut mesh.trees[0].nodes {
            for node in nodes {
                node.node_aabb = [0.0; 24];
            }
        }
    },
    [500.0, 2.0, 1.0]
)]
#[case::add_triangle_with_stale_leaves_rebuilds_on_write(
    |mesh: &mut Mesh| {
        mesh.vertices.insert(
            6,
            Vertex {
                x: 888.0,
                y: 777.0,
                z: 666.0,
                attribute: 0,
            },
        );
        mesh.triangles.insert(
            5,
            Triangle {
                normal: [0.0, 1.0, 0.0],
                vert_index: [0, 5, 6],
                material_index: 0,
                attribute: 0,
                adjust_param: [0; 3],
                reserved: 0,
                physics_reserved: 0,
            },
        );
        mesh.parts[0].vertex_num += 1;
        mesh.parts[0].triangle_num += 1;
        mesh.parts[1].triangle_index = None;
        mesh.parts[1].vertex_index = None;
    },
    [888.0, 777.0, 666.0]
)]
fn a_moved_vertex_or_stale_bvh_recomputes_on_write(
    #[case] mutate: fn(&mut Mesh),
    #[case] checked_point: [f32; 3],
) {
    let mut base = mesh_from_parts(&[
        (
            &[
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [2.0, 0.0, 0.0],
                [3.0, 1.0, 0.0],
                [4.0, 2.0, 1.0],
            ],
            &[[0, 1, 2], [1, 2, 3], [2, 3, 4], [3, 4, 5], [0, 3, 5]],
        ),
        (
            &[[-5.0, -2.0, -1.0], [-4.0, -2.0, -1.0], [-5.0, -1.0, 0.0]],
            &[[0, 1, 2]],
        ),
    ]);
    base.rebuild_bvh().expect("builds");
    let built_bytes = base.write(Layout::Pc).expect("writes");
    let mut edited = Collision::read(&built_bytes, Layout::Pc).expect("reads");
    let mesh = match &mut edited.version {
        CollisionVersion::V2011120600(mesh) => Some(mesh),
        CollisionVersion::Unknown { .. } => None,
    }
    .expect("expected version 2011120600");
    mutate(mesh);

    let rewritten = edited.write(Layout::Pc).expect("recomputes on write");
    let read = Collision::read(&rewritten, Layout::Pc).expect("reads recomputed");
    let mesh = as_mesh(&read);
    assert!(parts_hold(mesh));
    assert_eq!(
        usize::from(mesh.parts[0].leaf_num),
        usize::from(mesh.parts[0].triangle_num)
    );
    assert!(contains_point(mesh.total_aabb, checked_point));
    assert!(contains_point(mesh.parts[0].bv, checked_point));
    assert!(contains_point(mesh.trees[0].aabb, checked_point));
    assert!(contains_point(mesh.trees[2].aabb, checked_point));
    let whole_nodes = as_quad(&mesh.trees[2].nodes);
    verify_quad_tree(
        whole_nodes,
        &[mesh.parts[0].bv, mesh.parts[1].bv],
        mesh.trees[2].aabb,
    );
}

#[test]
fn explicit_recompute_bounds_tightens_inward_edit_and_document_round_trips() {
    let mut collision = mesh_from_parts(&[(
        &[[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [0.0, 100.0, 0.0]],
        &[[0, 1, 2]],
    )]);
    collision.rebuild_bvh().expect("builds");
    if let CollisionVersion::V2011120600(mesh) = &mut collision.version {
        mesh.vertices[1].x = 10.0;
        mesh.vertices[2].y = 20.0;
    }
    collision.recompute_bounds().expect("tightens");
    if let CollisionVersion::V2011120600(mesh) = &collision.version {
        assert_eq!(mesh.total_aabb, [0.0, 0.0, 0.0, 0.0, 10.0, 20.0, 0.0, 0.0]);
    }

    let mut document = serde_json::to_value(&collision).expect("serializes");
    document["version"]["V2011120600"]["vertices"][1]["x"] = serde_json::json!(9_000.0);
    let back: Collision = serde_json::from_value(document).expect("deserializes");
    let bytes = back
        .write(Layout::Pc)
        .expect("writes with recomputed bounds");
    let reread = Collision::read(&bytes, Layout::Pc).expect("reads back");
    let mesh = as_mesh(&reread);
    assert!(contains_point(mesh.total_aabb, [9_000.0, 0.0, 0.0]));
}

#[test]
fn explicit_recompute_bounds_and_rebuild_bvh_handle_refusal_cases() {
    let mut unknown = Collision {
        id: Id(0),
        version: CollisionVersion::Unknown {
            version: 1,
            bytes: Rest(vec![]),
        },
    };
    assert_eq!(unknown.recompute_bounds(), Err(collision::NO_LAYOUT));
    assert_eq!(unknown.rebuild_bvh(), Err(collision::NO_LAYOUT));

    let mut grid = mesh_from_parts(&[]);
    if let CollisionVersion::V2011120600(mesh) = &mut grid.version {
        mesh.space_division_type_parts = 2;
    }
    assert_eq!(grid.recompute_bounds(), Err(collision::GRID_REFUSED));
    assert_eq!(grid.rebuild_bvh(), Err(collision::GRID_REFUSED));
}
