#![expect(
    clippy::expect_used,
    reason = "test helpers fail the test through expect"
)]
//! `ddon_export::navmesh`: glTF/GLB export, sidecar and `--like` `.nav` byte-for-byte round-trip,
//! vertex and topology edits, node transform application, and malformed input refusals.

use ddon_client::core::Resource;
use ddon_client::navigation::{
    Area, AreaEntry, Geometry, LinkInfo, Mesh, NavigationMesh, Node, PathBase, QuadNode, QuadTree,
    Vertices, Wall,
};
use ddon_client::tbl2::types::{Bool, List};
use ddon_client::{Layout, Text};
use ddon_export::navmesh::{Container, ExportSource, ImportSource, Sidecar, export, import};
use rstest::rstest;

fn sample_nodes(empty_polys: bool) -> Vec<Node> {
    if empty_polys {
        return Vec::new();
    }
    vec![
        Node {
            index: 0,
            attributes: List(vec![64]),
            connect: Bool(true),
            dir: [0.0, 1.0, 0.0],
            length: 1.5,
            c_attributes: vec![7],
            polygon: List(vec![0, 1, 2, 3]),
            links: List(vec![LinkInfo {
                link_node_index: 1,
                attribute: 2,
                portal_number: 1,
                link_cost: 12.5,
                size: 50.0,
                height: -0.0,
            }]),
        },
        Node {
            index: 1,
            attributes: List(vec![32]),
            connect: Bool(false),
            dir: [0.0, 1.0, 0.0],
            length: 0.5,
            c_attributes: vec![],
            polygon: List(vec![1, 4, 2]),
            links: List(vec![]),
        },
    ]
}

fn sample_nav_bytes(walled: bool, empty_polys: bool) -> Vec<u8> {
    let positions = if empty_polys {
        vec![[0.0, 0.0, 0.0]]
    } else {
        vec![
            [0.0, 0.0, 0.0],
            [100.0, 0.0, 0.0],
            [100.0, 0.0, 100.0],
            [0.0, 0.0, 100.0],
            [200.0, 10.0, -0.0],
        ]
    };
    let walls = walled.then(|| {
        (0..positions.len())
            .map(|idx| Wall {
                near_wall: Bool(idx % 2 == 0),
                wall_distance: u16::try_from(idx + 3).expect("small index"),
            })
            .collect()
    });
    let nodes = sample_nodes(empty_polys);
    let node_infos = if empty_polys {
        vec![]
    } else {
        vec![
            ddon_client::navigation::NodeInfo {
                node_offset: 0,
                aabb: [0.0, 0.0, 0.0, 1.0, 100.0, 0.0, 100.0, 1.0],
            },
            ddon_client::navigation::NodeInfo {
                node_offset: 1,
                aabb: [100.0, 0.0, 0.0, 1.0, 200.0, 10.0, 100.0, 1.0],
            },
        ]
    };
    let mesh = Mesh {
        kind: 3,
        name: Text::from("st0200_nav"),
        vertices: Vertices { positions, walls },
        nodes,
        path_base: PathBase {
            areas: vec![Area {
                id: 1,
                name: Text::from("plaza"),
                attribute: 4,
                geometries: vec![Geometry::Aabb {
                    min: [0.0, 0.0, 0.0],
                    max: [200.0, 10.0, 100.0],
                }],
                first_index: 0,
                last_index: if empty_polys { 0 } else { 2 },
                parent_id: -1,
                children: vec![AreaEntry(2)],
                links: vec![AreaEntry(0)],
            }],
        },
        node_infos,
        quad_tree: QuadTree {
            nest: 4,
            region: [0.0, 0.0, 0.0, 1.0, 200.0, 10.0, 100.0, 1.0],
            nodes: vec![QuadNode {
                objects: List(if empty_polys {
                    vec![]
                } else {
                    vec![ddon_client::navigation::QuadObject { node: 0, param: 1 }]
                }),
            }],
        },
    };
    NavigationMesh::V33(mesh)
        .write(Layout::Pc)
        .expect("sample navmesh writes")
}

#[rstest]
#[case::glb_walled_sidecar(Container::Glb, true, false, true)]
#[case::gltf_unwalled_sidecar(Container::Gltf, false, false, true)]
#[case::glb_like_without_sidecar(Container::Glb, true, false, false)]
#[case::empty_polys_glb(Container::Glb, false, true, true)]
fn navmesh_round_trips_byte_for_byte(
    #[case] container: Container,
    #[case] walled: bool,
    #[case] empty_polys: bool,
    #[case] use_sidecar: bool,
) {
    let original = sample_nav_bytes(walled, empty_polys);
    let exported = export(&ExportSource {
        bytes: &original,
        layout: Layout::Pc,
        stem: "st0200_nav",
        source_path: "scr/st0200/etc/st0200_nav.nav",
        container,
        name: "out",
    })
    .expect("navmesh exports");

    let gltf = ddon_export::gltf_read::from_slice(&exported.document).expect("valid glTF");
    assert_eq!(gltf.scenes().count(), 1);
    if !empty_polys {
        assert_eq!(exported.summary.triangles, 3);
        assert_eq!(exported.summary.nodes, 2);
        assert_eq!(exported.summary.links, 1);
    }

    let bin = exported.buffer.clone();
    let buffer_loader = |uri: &str| {
        if uri == "out.bin" {
            bin.clone().ok_or_else(|| {
                ddon_export::gltf_builder::BufferError::Missing("missing bin".to_owned())
            })
        } else {
            Err(ddon_export::gltf_builder::BufferError::Missing(format!(
                "unexpected uri {uri}"
            )))
        }
    };
    let sidecar_json = serde_json::to_vec(&exported.sidecar).expect("sidecar serializes");
    let sidecar: Sidecar = serde_json::from_slice(&sidecar_json).expect("sidecar deserializes");

    let imported = import(&ImportSource {
        document: &exported.document,
        buffer: &buffer_loader,
        sidecar: use_sidecar.then_some(&sidecar),
        base_nav: (!use_sidecar).then_some(original.as_slice()),
        layout: Layout::Pc,
    })
    .expect("navmesh imports");

    assert!(imported.identical);
    assert_eq!(imported.bytes, original);
}

#[test]
fn navmesh_import_applies_vertex_edit_and_updates_aabbs() {
    let original = sample_nav_bytes(true, false);
    let mut exported = export(&ExportSource {
        bytes: &original,
        layout: Layout::Pc,
        stem: "st0200_nav",
        source_path: "st0200_nav.nav",
        container: Container::Gltf,
        name: "mesh",
    })
    .expect("exports");

    // Shift vertex 4's Y coordinate by +50.0 in mesh.bin (5th vertex * 12 bytes + 4 bytes).
    let bin = exported.buffer.as_mut().expect("gltf has .bin");
    let offset = 4 * 12 + 4;
    let y = f32::from_le_bytes(bin[offset..offset + 4].try_into().expect("4 bytes")) + 50.0;
    bin[offset..offset + 4].copy_from_slice(&y.to_le_bytes());

    let buffer_loader = |uri: &str| {
        if uri == "mesh.bin" {
            Ok(bin.clone())
        } else {
            Err(ddon_export::gltf_builder::BufferError::Missing(format!(
                "unexpected {uri}"
            )))
        }
    };
    let imported = import(&ImportSource {
        document: &exported.document,
        buffer: &buffer_loader,
        sidecar: Some(&exported.sidecar),
        base_nav: None,
        layout: Layout::Pc,
    })
    .expect("imports edited vertices");

    assert!(!imported.identical);
    assert!(
        imported
            .notes
            .iter()
            .any(|n| n.contains("vertex positions"))
    );
    let reread = NavigationMesh::read(&imported.bytes, Layout::Pc).expect("valid nav");
    let mesh = reread.mesh().expect("V33");
    assert_eq!(mesh.vertices.positions[4][1], 60.0);
    assert_eq!(mesh.nodes[0].links.0.len(), 1);
    assert_eq!(mesh.node_infos[1].aabb[5], 60.0);
    assert_eq!(mesh.quad_tree.region[5], 60.0);
}

#[test]
fn navmesh_import_rebuilds_edited_topology_and_node_transform() {
    let original = sample_nav_bytes(true, false);
    let exported = export(&ExportSource {
        bytes: &original,
        layout: Layout::Pc,
        stem: "st0200_nav",
        source_path: "st0200_nav.nav",
        container: Container::Glb,
        name: "mesh",
    })
    .expect("exports");

    // Rewrite GLB mesh node translation and drop the second primitive to test topology rebuild.
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("valid glb");
    let mut root = gltf.document.into_json();
    let blob = gltf.blob.expect("glb blob");
    let mesh_node = root
        .nodes
        .iter_mut()
        .find(|node| node.mesh.is_some())
        .expect("mesh node");
    mesh_node.translation = Some([10.0, 20.0, 30.0]);
    root.meshes[0].primitives.truncate(1);
    let mut json = root.to_vec().expect("json");
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let glb = gltf::binary::Glb {
        header: gltf::binary::Header {
            magic: *b"glTF",
            version: 2,
            length: u32::try_from(12 + 8 + json.len() + 8 + blob.len()).expect("len"),
        },
        json: json.into(),
        bin: Some(blob.into()),
    }
    .to_vec()
    .expect("glb writes");

    let no_buf = |_: &str| {
        Err(ddon_export::gltf_builder::BufferError::Missing(
            "no external buffer".to_owned(),
        ))
    };
    let imported = import(&ImportSource {
        document: &glb,
        buffer: &no_buf,
        sidecar: None,
        base_nav: Some(&original),
        layout: Layout::Pc,
    })
    .expect("rebuilds edited topology");

    assert!(!imported.identical);
    let reread = NavigationMesh::read(&imported.bytes, Layout::Pc).expect("valid nav");
    let mesh = reread.mesh().expect("V33");
    assert_eq!(mesh.nodes.len(), 2);
    assert!(mesh.warnings().is_empty(), "{:?}", mesh.warnings());
    assert_eq!(mesh.vertices.positions[0], [10.0, 20.0, 30.0]);
    assert_eq!(
        mesh.vertices.walls.as_ref().map(Vec::len),
        Some(mesh.vertices.positions.len())
    );
}

#[test]
fn navmesh_export_refuses_bad_version_and_out_of_range_index() {
    let bad_nav = NavigationMesh::Unknown {
        version: 99,
        bytes: ddon_client::core::Rest(vec![1, 2, 3]),
    }
    .write(Layout::Pc)
    .expect("writes unknown");
    assert!(
        export(&ExportSource {
            bytes: &bad_nav,
            layout: Layout::Pc,
            stem: "bad",
            source_path: "bad.nav",
            container: Container::Glb,
            name: "bad",
        })
        .is_err()
    );

    let bad_index_nav = NavigationMesh::V33(Mesh {
        kind: 0,
        name: Text::from("bad_idx"),
        vertices: Vertices {
            positions: vec![[0.0, 0.0, 0.0]],
            walls: None,
        },
        nodes: vec![Node {
            index: 0,
            attributes: List(vec![]),
            connect: Bool(true),
            dir: [0.0, 1.0, 0.0],
            length: 0.0,
            c_attributes: vec![],
            polygon: List(vec![0, 1, 2]),
            links: List(vec![]),
        }],
        path_base: PathBase::default(),
        node_infos: vec![],
        quad_tree: QuadTree::default(),
    })
    .write(Layout::Pc)
    .expect("writes");
    let index_err = export(&ExportSource {
        bytes: &bad_index_nav,
        layout: Layout::Pc,
        stem: "bad_idx",
        source_path: "bad_idx.nav",
        container: Container::Glb,
        name: "bad_idx",
    })
    .expect_err("out-of-range index refused");
    assert!(index_err.0.contains("past the mesh's 1 vertices"));
}

#[test]
fn navmesh_import_refuses_malformed_gltf_missing_template_and_nan() {
    let original = sample_nav_bytes(false, false);
    let no_buf = |_: &str| {
        Err(ddon_export::gltf_builder::BufferError::Missing(
            "missing".to_owned(),
        ))
    };
    assert!(
        import(&ImportSource {
            document: b"not gltf",
            buffer: &no_buf,
            sidecar: None,
            base_nav: Some(&original),
            layout: Layout::Pc,
        })
        .is_err()
    );

    let exported = export(&ExportSource {
        bytes: &original,
        layout: Layout::Pc,
        stem: "st0200_nav",
        source_path: "st0200_nav.nav",
        container: Container::Glb,
        name: "mesh",
    })
    .expect("exports");

    assert!(
        import(&ImportSource {
            document: &exported.document,
            buffer: &no_buf,
            sidecar: None,
            base_nav: None,
            layout: Layout::Pc,
        })
        .is_err()
    );

    // Non-finite position in glb is refused.
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("valid");
    let mut blob = gltf.blob.expect("blob");
    blob[0..4].copy_from_slice(&f32::NAN.to_le_bytes());
    let mut json = gltf.document.into_json().to_vec().expect("json");
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let bad_glb = gltf::binary::Glb {
        header: gltf::binary::Header {
            magic: *b"glTF",
            version: 2,
            length: u32::try_from(12 + 8 + json.len() + 8 + blob.len()).expect("len"),
        },
        json: json.into(),
        bin: Some(blob.into()),
    }
    .to_vec()
    .expect("glb");
    let nan_err = import(&ImportSource {
        document: &bad_glb,
        buffer: &no_buf,
        sidecar: Some(&exported.sidecar),
        base_nav: None,
        layout: Layout::Pc,
    })
    .expect_err("NaN refused");
    assert!(nan_err.0.contains("non-finite"));

    let mut wrong_sidecar = exported.sidecar.clone();
    wrong_sidecar.format = "wrong-format".to_owned();
    assert!(
        import(&ImportSource {
            document: &exported.document,
            buffer: &no_buf,
            sidecar: Some(&wrong_sidecar),
            base_nav: None,
            layout: Layout::Pc,
        })
        .is_err()
    );
}

fn rewrite_glb(glb: &[u8], edit: impl FnOnce(&mut gltf::json::Root, &mut Vec<u8>)) -> Vec<u8> {
    let parsed = gltf::Gltf::from_slice(glb).expect("valid glb");
    let mut root = parsed.document.into_json();
    let mut blob = parsed.blob.unwrap_or_default();
    edit(&mut root, &mut blob);
    while !blob.len().is_multiple_of(4) {
        blob.push(0);
    }
    if let Some(buf) = root.buffers.first_mut() {
        buf.byte_length = gltf::json::validation::USize64::from(blob.len());
    }
    let mut json = root.to_vec().expect("json");
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    gltf::binary::Glb {
        header: gltf::binary::Header {
            magic: *b"glTF",
            version: 2,
            length: u32::try_from(12 + 8 + json.len() + 8 + blob.len()).expect("len"),
        },
        json: json.into(),
        bin: (!blob.is_empty()).then(|| blob.into()),
    }
    .to_vec()
    .expect("glb")
}

#[test]
fn navmesh_import_welds_distinct_accessors() {
    let original = sample_nav_bytes(true, false);
    let exported = export(&ExportSource {
        bytes: &original,
        layout: Layout::Pc,
        stem: "st0200_nav",
        source_path: "st0200_nav.nav",
        container: Container::Glb,
        name: "mesh",
    })
    .expect("exports");
    let no_buf = |_: &str| {
        Err(ddon_export::gltf_builder::BufferError::Missing(
            "missing".to_owned(),
        ))
    };

    // Duplicate POSITION accessor for primitive 1 so weld_primitive_triangles runs.
    let multi_acc = rewrite_glb(&exported.document, |root, _| {
        let pos_acc = root.meshes[0].primitives[0]
            .attributes
            .get(&gltf::json::validation::Checked::Valid(
                gltf::mesh::Semantic::Positions,
            ))
            .copied()
            .expect("pos accessor");
        let cloned_acc = root.accessors[pos_acc.value()].clone();
        let new_idx = root.push(cloned_acc);
        root.meshes[0].primitives[1].attributes.insert(
            gltf::json::validation::Checked::Valid(gltf::mesh::Semantic::Positions),
            new_idx,
        );
    });
    let welded = import(&ImportSource {
        document: &multi_acc,
        buffer: &no_buf,
        sidecar: Some(&exported.sidecar),
        base_nav: None,
        layout: Layout::Pc,
    })
    .expect("welds multi-accessor primitives");
    assert_eq!(
        NavigationMesh::read(&welded.bytes, Layout::Pc)
            .expect("valid")
            .mesh()
            .expect("V33")
            .warnings(),
        Vec::new()
    );
}

#[test]
fn navmesh_import_refuses_bad_hierarchy_mode_and_indices() {
    let original = sample_nav_bytes(true, false);
    let exported = export(&ExportSource {
        bytes: &original,
        layout: Layout::Pc,
        stem: "st0200_nav",
        source_path: "st0200_nav.nav",
        container: Container::Glb,
        name: "mesh",
    })
    .expect("exports");
    let no_buf = |_: &str| {
        Err(ddon_export::gltf_builder::BufferError::Missing(
            "missing".to_owned(),
        ))
    };

    // Cycle in node hierarchy is refused.
    let cycled = rewrite_glb(&exported.document, |root, _| {
        let idx0 = gltf::json::Index::new(0);
        root.nodes[0].children = Some(vec![idx0]);
    });
    assert!(
        import(&ImportSource {
            document: &cycled,
            buffer: &no_buf,
            sidecar: Some(&exported.sidecar),
            base_nav: None,
            layout: Layout::Pc,
        })
        .is_err()
    );

    // Non-Triangles primitive mode is refused.
    let lines = rewrite_glb(&exported.document, |root, _| {
        root.meshes[0].primitives[0].mode =
            gltf::json::validation::Checked::Valid(gltf::mesh::Mode::Lines);
    });
    assert!(
        import(&ImportSource {
            document: &lines,
            buffer: &no_buf,
            sidecar: Some(&exported.sidecar),
            base_nav: None,
            layout: Layout::Pc,
        })
        .is_err()
    );

    // Missing mesh primitives when template had triangles is refused.
    let no_meshes = rewrite_glb(&exported.document, |root, _| {
        for node in &mut root.nodes {
            node.mesh = None;
        }
    });
    assert!(
        import(&ImportSource {
            document: &no_meshes,
            buffer: &no_buf,
            sidecar: Some(&exported.sidecar),
            base_nav: None,
            layout: Layout::Pc,
        })
        .is_err()
    );

    // Out-of-range triangle index is refused.
    let oob_idx = rewrite_glb(&exported.document, |root, blob| {
        let acc = root.meshes[0].primitives[0].indices.expect("indices");
        let view = root.accessors[acc.value()].buffer_view.expect("view");
        let off = root.buffer_views[view.value()]
            .byte_offset
            .map_or(0, |v| usize::try_from(v.0).expect("offset"));
        blob[off..off + 4].copy_from_slice(&999u32.to_le_bytes());
    });
    assert!(
        import(&ImportSource {
            document: &oob_idx,
            buffer: &no_buf,
            sidecar: Some(&exported.sidecar),
            base_nav: None,
            layout: Layout::Pc,
        })
        .is_err()
    );
}
