//! rNavigationMesh: a mesh of no node, one and many reads and writes back with the counts and
//! totals the writer computes, its accessors give the vertices and polygons, the data checks
//! name an index past its list, another version is kept as bytes, and a truncated file, a total
//! the nodes do not give and walls not one per vertex are refused by name.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::navigation::{
    Area, AreaEntry, Geometry, LinkInfo, Mesh, NavigationMesh, Node, PathBase, QuadNode,
    QuadObject, QuadTree, Vertices, WALLS, Wall, Warning,
};
use ddon_client::tbl2::types::{Bool, List};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn link(target: i32) -> LinkInfo {
    LinkInfo {
        link_node_index: target,
        attribute: 0,
        portal_number: 2,
        link_cost: 2.583_335,
        size: 0.0,
        height: -0.0,
    }
}

fn node(index: i32, polygon: &[i32], links: &[i32]) -> Node {
    Node {
        index,
        attributes: List(vec![64]),
        connect: Bool(false),
        dir: [0.0, 0.0, 1.0],
        length: 0.0,
        c_attributes: vec![],
        polygon: List(polygon.to_vec()),
        links: List(links.iter().map(|&target| link(target)).collect()),
    }
}

fn path_base(nodes: u16) -> PathBase {
    PathBase {
        areas: vec![Area {
            id: 0,
            name: Text::from("root"),
            attribute: 0,
            geometries: vec![
                Geometry::Aabb {
                    min: [-1.5, 0.0, -2.0],
                    max: [3.0, 4.0, 5.0],
                },
                Geometry::Sphere {
                    r: 1.0,
                    pos: [0.0; 3],
                },
                Geometry::Other { kind: 7 },
            ],
            first_index: 0,
            last_index: nodes,
            parent_id: -1,
            children: vec![AreaEntry(1)],
            links: vec![],
        }],
    }
}

fn quad_tree(objects: &[u32]) -> QuadTree {
    QuadTree {
        nest: 7,
        region: [-10.0, -1.0, -10.0, 0.0, 10.0, 1.0, 10.0, 0.0],
        nodes: vec![
            QuadNode {
                objects: List(vec![]),
            },
            QuadNode {
                objects: List(
                    objects
                        .iter()
                        .map(|&node| QuadObject { node, param: node })
                        .collect(),
                ),
            },
        ],
    }
}

fn walls(count: usize) -> Vec<Wall> {
    vec![
        Wall {
            near_wall: Bool(true),
            wall_distance: 3,
        };
        count
    ]
}

fn mesh(vertices: usize, nodes: Vec<Node>, walled: bool) -> Mesh {
    let positions: Vec<[f32; 3]> = (0..vertices)
        .map(|n| [f32::from(u16::try_from(n).expect("few")), 11_659.0, -0.0])
        .collect();
    let count = u16::try_from(nodes.len()).expect("few");
    let objects: Vec<u32> = (0..u32::from(count)).collect();
    Mesh {
        kind: 0,
        name: Text::from("new Navigation"),
        vertices: Vertices {
            walls: walled.then(|| walls(vertices)),
            positions,
        },
        nodes,
        path_base: path_base(count),
        node_infos: vec![],
        quad_tree: quad_tree(&objects),
    }
}

fn one() -> Mesh {
    mesh(3, vec![node(0, &[0, 1, 2], &[])], true)
}

fn many() -> Mesh {
    mesh(
        4,
        vec![
            node(0, &[0, 1, 2], &[1]),
            node(1, &[1, 2, 3], &[0, 2]),
            node(2, &[2, 3, 0], &[1]),
        ],
        true,
    )
}

#[rstest]
#[case::no_node(mesh(0, vec![], false), 0, 0)]
#[case::one(one(), 1, 4)]
#[case::many(many(), 3, 3 * 4 + 6 * 4)]
#[case::a_link_to_itself(mesh(3, vec![node(0, &[0, 1, 2], &[0])], false), 1, 4 + 6)]
#[case::no_walls(mesh(3, vec![node(0, &[0, 1, 2], &[])], false), 1, 4)]
fn a_mesh_round_trips(#[case] mesh: Mesh, #[case] nodes: u32, #[case] words: u32) {
    let model = NavigationMesh::V33(mesh);
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, 0), 0x0056_414e, "the magic");
    assert_eq!(word(&bytes, 12), words, "attributeBuffer");
    assert_eq!(word(&bytes, 16 + 4 + 14 + 1 + 4), nodes, "mNumberOfNode");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn the_accessors_give_the_vertices_and_each_node_s_polygon() {
    let mesh = many();
    assert_eq!(mesh.vertices().len(), 4);
    assert_eq!(mesh.vertices()[1], [1.0, 11_659.0, -0.0]);
    let polygons = mesh.polygons();
    let indices: Vec<&[i32]> = polygons.iter().map(|polygon| polygon.indices).collect();
    assert_eq!(indices, [&[0, 1, 2][..], &[1, 2, 3], &[2, 3, 0]]);
    assert!(polygons.iter().all(|polygon| polygon.attributes == [64]));
}

#[rstest]
#[case::clean(many(), vec![])]
#[case::a_link_to_itself(mesh(3, vec![node(0, &[0, 1, 2], &[0])], false), vec![])]
#[case::a_vertex_past_the_vertices(
    mesh(3, vec![node(0, &[0, 1, 3], &[])], false),
    vec![Warning::Vertex { node: 0, index: 3 }]
)]
#[case::a_negative_vertex(
    mesh(3, vec![node(0, &[-1, 1, 2], &[])], false),
    vec![Warning::Vertex { node: 0, index: -1 }]
)]
#[case::a_link_past_the_nodes(
    mesh(3, vec![node(0, &[0, 1, 2], &[0, 1])], false),
    vec![Warning::Link { node: 0, link: 1, target: 1 }]
)]
#[case::a_link_to_no_node(
    mesh(3, vec![node(0, &[0, 1, 2], &[-1])], false),
    vec![Warning::Link { node: 0, link: 0, target: -1 }]
)]
fn the_data_checks_name_each_index_past_its_list(
    #[case] mesh: Mesh,
    #[case] expected: Vec<Warning>,
) {
    assert_eq!(mesh.warnings(), expected);
}

#[test]
fn a_quad_tree_object_past_the_nodes_is_named() {
    let mut mesh = one();
    mesh.quad_tree = quad_tree(&[0, 5]);
    assert_eq!(
        mesh.warnings(),
        [Warning::Object {
            cell: 1,
            object: 1,
            target: 5
        }]
    );
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&NavigationMesh::V33(one()), 34);
    let model = read.expect("reads");
    assert_eq!(
        model,
        NavigationMesh::Unknown {
            version: 34,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(34)
    );
    assert_eq!(model.mesh(), None);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

fn refusal(spoil: fn(Vec<u8>) -> Vec<u8>) -> Result<NavigationMesh, Error> {
    let bytes = NavigationMesh::V33(one()).write(Layout::Pc)?;
    NavigationMesh::read(&spoil(bytes), Layout::Pc)
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rNavigationMesh", at: 0 })]
#[case::cut_in_the_nodes(
    |mut b: Vec<u8>| { b.truncate(120); b },
    Error::Truncated { what: "rNavigationMesh", at: 0 }
)]
#[case::a_vertex_count_past_the_end(
    |b: Vec<u8>| set_word(b, 16 + 4 + 14 + 1, 1000),
    Error::Truncated { what: "mNumberOfVertex", at: 47 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 285, count: 1 }
)]
#[case::an_attribute_buffer_the_nodes_do_not_give(
    |b: Vec<u8>| set_word(b, 12, 5),
    Error::Field {
        record: "rNavigationMesh".to_owned(),
        field: "mCoreHeader.attributeBuffer",
        why: "is 5, not the computed 4".to_owned(),
    }
)]
#[case::a_name_length_not_the_name_s(
    |b: Vec<u8>| set_word(b, 16, 3),
    Error::Field {
        record: "rNavigationMesh".to_owned(),
        field: "the name's length",
        why: "is 3, not the computed 14".to_owned(),
    }
)]
fn a_malformed_mesh_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    assert_eq!(refusal(spoil), Err(expected));
}

#[test]
fn walls_not_one_per_vertex_are_refused() {
    let mut mesh = one();
    mesh.vertices.walls = Some(walls(2));
    assert_eq!(NavigationMesh::V33(mesh).write(Layout::Pc), Err(WALLS));
}

#[rstest]
#[case::the_header("rNavigationMesh", "mCoreHeader.attributeBuffer", Some(0x8c))]
#[case::a_node("rNavigationMesh::nodeData", "mIndex", Some(0x8))]
#[case::a_link("rNavigationMesh::nodeData::LinkInfo", "mLinkCost", Some(0xc))]
#[case::an_area("rAIPathBase::HierarchyArea", "mParentID", Some(0x2c))]
#[case::a_quad_tree_object("cAITreeBase::Node::ObjectList", "mParam", Some(0x0))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    let rows = NavigationMesh::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).member_offset, member_offset);
}
