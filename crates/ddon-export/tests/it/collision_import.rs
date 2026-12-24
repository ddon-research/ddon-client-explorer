#![expect(
    clippy::expect_used,
    reason = "test helpers fail the test through expect"
)]
//! `ddon_export::collision::import` and `distance`: round-tripping `.sbc` and `.col` files,
//! editing vertex positions, `_MATERIAL` / `_ATTRIBUTE`, indexed/unwelded meshes, node
//! transforms, BVH rebuilding, and rejecting malformed glTF inputs cleanly.

use ddon_client::Layout;
use ddon_client::collision::{Collision, CollisionVersion};
use ddon_client::core::Resource;
use ddon_client::obj_collision::{CollNode, CollNodes, CollisionTables, ObjCollision};
use ddon_client::tbl2::types::{Array, Bool, F32};
use ddon_client::tbl2::{AttackParam, CCollGeom, CollGeom, CollIndex, Tbl2Body};
use ddon_client_test::fixture::collision::{PartSpec, sbc};
use ddon_export::collision::{self, Container, ExportSource, ImportSource, Kind};
use rstest::rstest;

const ONE: PartSpec = PartSpec {
    vertices: 3,
    triangles: &[([0, 1, 2], 1, 0x8001_0002)],
};

const TWO: PartSpec = PartSpec {
    vertices: 4,
    triangles: &[([3, 1, 0], 0, 5), ([2, 2, 3], 1, 6)],
};

const EMPTY: PartSpec = PartSpec {
    vertices: 0,
    triangles: &[],
};

fn no_buffer(_: &str) -> Result<Vec<u8>, ddon_export::gltf_builder::BufferError> {
    Err(ddon_export::gltf_builder::BufferError::Missing(
        "no external buffer".to_owned(),
    ))
}

fn export_glb(bytes: &[u8], kind: Kind, stem: &str) -> Vec<u8> {
    collision::export(&ExportSource {
        bytes,
        kind,
        layout: Layout::Pc,
        stem,
        container: Container::Glb,
        name: stem,
    })
    .expect("collision export")
    .document
}

fn col_fixture(kinds: &[u8]) -> Vec<u8> {
    fn empty<R>() -> Tbl2Body<(), R> {
        Tbl2Body {
            head: (),
            records: Vec::new(),
        }
    }
    let geoms = kinds
        .iter()
        .copied()
        .map(|kind| CCollGeom {
            shape: kind,
            option: 0,
            scale_option: 0,
            priority: 0,
            layer: 0,
            dmy0: 0,
            index: 0,
            jnt0: 3,
            jnt1: -1,
            region_no: 0,
            range_check_base_jnt: -1,
            radius: F32(f32::from(kind) + 1.5),
            angle0_x: F32(0.0),
            angle0_y: F32(0.0),
            angle1_x: F32(0.0),
            angle1_y: F32(0.0),
            offset0: Array([F32(1.0); 3]),
            offset1: Array([F32(-2.0); 3]),
            extent: Array([F32(f32::from(kind) + 0.5), F32(2.0), F32(3.0)]),
            is_use_data: Bool(true),
        })
        .collect();
    ObjCollision::V110(CollisionTables {
        dmy: 0,
        index: CollIndex::V110(empty()),
        nodes: CollNodes::V110(Tbl2Body {
            head: (),
            records: vec![CollNode {
                geometry: CollGeom::V110(Tbl2Body {
                    head: (),
                    records: geoms,
                }),
                attr: 0,
                node_id: 9,
                index: 0,
                col_node_flag: 0,
                hit_collision_flag: 0,
            }],
        }),
        attack: AttackParam::V110(empty()),
    })
    .write(Layout::Pc)
    .expect("col writes")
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
    let mut json = root.to_vec().expect("json serializes");
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let bin_len = if blob.is_empty() { 0 } else { 8 + blob.len() };
    let total = u32::try_from(12 + 8 + json.len() + bin_len).expect("fits");
    gltf::binary::Glb {
        header: gltf::binary::Header {
            magic: *b"glTF",
            version: 2,
            length: total,
        },
        json: json.into(),
        bin: (!blob.is_empty()).then_some(blob.into()),
    }
    .to_vec()
    .expect("glb serializes")
}

#[rstest]
#[case::one_part(&[ONE])]
#[case::two_parts_shared_vertices(&[ONE, TWO])]
#[case::empty_part_between(&[ONE, EMPTY, ONE])]
#[case::empty_file(&[])]
fn unedited_sbc_imports_byte_for_byte(#[case] parts: &[PartSpec]) {
    let original = sbc(parts);
    let glb = export_glb(&original, Kind::Mesh, "test_h00");
    let imported = collision::import(&ImportSource {
        original: &original,
        kind: Kind::Mesh,
        layout: Layout::Pc,
        document: &glb,
        buffer: &no_buffer,
    })
    .expect("imports");
    assert!(imported.notes.is_empty(), "{:?}", imported.notes);
    assert_eq!(imported.bytes, original);
}

#[rstest]
#[case::empty(&[])]
#[case::one_shape(&[1])]
#[case::several_shapes(&[0, 1, 2, 3, 4, 5])]
fn unedited_col_imports_byte_for_byte(#[case] kinds: &[u8]) {
    let original = col_fixture(kinds);
    let glb = export_glb(&original, Kind::Object, "om000");
    let imported = collision::import(&ImportSource {
        original: &original,
        kind: Kind::Object,
        layout: Layout::Pc,
        document: &glb,
        buffer: &no_buffer,
    })
    .expect("imports");
    assert!(imported.notes.is_empty(), "{:?}", imported.notes);
    assert_eq!(imported.bytes, original);
}

fn edit_part0_mesh(root: &mut gltf::json::Root, blob: &mut Vec<u8>) {
    let prim0 = &mut root.meshes[0].primitives[0];
    let pos_idx = prim0.attributes
        [&gltf::json::validation::Checked::Valid(gltf::json::mesh::Semantic::Positions)]
        .value();
    let view_idx = root.accessors[pos_idx].buffer_view.expect("view").value();
    let pos_off = usize::try_from(
        root.buffer_views[view_idx]
            .byte_offset
            .unwrap_or_default()
            .0,
    )
    .expect("offset");
    for (i, val) in [500.0_f32, -250.0, 1000.0].iter().enumerate() {
        blob[pos_off + i * 4..pos_off + (i + 1) * 4].copy_from_slice(&val.to_le_bytes());
    }
    root.accessors[pos_idx].min = Some(serde_json::json!([0.0, -250.0, -3.0]));
    root.accessors[pos_idx].max = Some(serde_json::json!([500.0, 2.0, 1000.0]));

    let mat_idx = prim0.attributes[&gltf::json::validation::Checked::Valid(
        gltf::json::mesh::Semantic::Extras("MATERIAL".to_owned()),
    )]
        .value();
    let mat_view = root.accessors[mat_idx].buffer_view.expect("view").value();
    let mat_off = usize::try_from(
        root.buffer_views[mat_view]
            .byte_offset
            .unwrap_or_default()
            .0,
    )
    .expect("offset");
    for i in 0..3 {
        blob[mat_off + i * 4..mat_off + (i + 1) * 4].copy_from_slice(&0.0_f32.to_le_bytes());
    }

    let attr_idx = prim0.attributes[&gltf::json::validation::Checked::Valid(
        gltf::json::mesh::Semantic::Extras("ATTRIBUTE".to_owned()),
    )]
        .value();
    let attr_view = root.accessors[attr_idx].buffer_view.expect("view").value();
    let attr_off = usize::try_from(
        root.buffer_views[attr_view]
            .byte_offset
            .unwrap_or_default()
            .0,
    )
    .expect("offset");
    for i in 0..3 {
        let base = attr_off + i * 8;
        blob[base..base + 4].copy_from_slice(&66.0_f32.to_le_bytes());
        blob[base + 4..base + 8].copy_from_slice(&7.0_f32.to_le_bytes());
    }

    let idx_off = blob.len();
    for idx in [0u16, 1, 2] {
        blob.extend_from_slice(&idx.to_le_bytes());
    }
    let idx_view = root.push(gltf::json::buffer::View {
        buffer: gltf::json::Index::new(0),
        byte_length: gltf::json::validation::USize64::from(6usize),
        byte_offset: Some(gltf::json::validation::USize64::from(idx_off)),
        byte_stride: None,
        name: None,
        target: Some(gltf::json::validation::Checked::Valid(
            gltf::json::buffer::Target::ElementArrayBuffer,
        )),
        extensions: None,
        extras: None,
    });
    let idx_acc = root.push(gltf::json::Accessor {
        buffer_view: Some(idx_view),
        byte_offset: None,
        count: gltf::json::validation::USize64::from(3usize),
        component_type: gltf::json::validation::Checked::Valid(
            gltf::json::accessor::GenericComponentType(gltf::json::accessor::ComponentType::U16),
        ),
        extensions: None,
        extras: None,
        type_: gltf::json::validation::Checked::Valid(gltf::json::accessor::Type::Scalar),
        min: None,
        max: None,
        name: None,
        normalized: false,
        sparse: None,
    });
    root.meshes[0].primitives[0].indices = Some(idx_acc);
}

#[test]
fn edited_sbc_position_material_attribute_and_indexed_mesh_rebuilds_bvh() {
    let original = sbc(&[ONE, TWO]);
    let glb = export_glb(&original, Kind::Mesh, "st0200_h00");
    let edited_glb = rewrite_glb(&glb, edit_part0_mesh);

    let imported = collision::import(&ImportSource {
        original: &original,
        kind: Kind::Mesh,
        layout: Layout::Pc,
        document: &edited_glb,
        buffer: &no_buffer,
    })
    .expect("edited sbc imports");
    assert!(imported.notes.iter().any(|n| n.contains("BVH rebuilt")));

    let col = Collision::read(&imported.bytes, Layout::Pc).expect("rebuilt sbc reads");
    let CollisionVersion::V2011120600(mesh) = &col.version else {
        assert!(matches!(col.version, CollisionVersion::V2011120600(_)));
        return;
    };
    assert_eq!(mesh.parts.len(), 2);
    assert_eq!(mesh.parts[0].leaf_num, 1);
    assert_eq!(mesh.parts[1].leaf_num, 2);
    assert_eq!(mesh.leaves.len(), 3);
    // TotalAABB and part 0 BV enclose the moved vertex [500, -250, 1000].
    assert!(mesh.total_aabb[0] <= 1.0 && mesh.total_aabb[4] >= 500.0);
    assert!(mesh.total_aabb[1] <= -250.0 && mesh.total_aabb[5] >= 2.0);
    assert!(mesh.total_aabb[2] <= -3.0 && mesh.total_aabb[6] >= 1000.0);
    assert_eq!(mesh.triangles[0].material_index, 0);
    assert_eq!(mesh.triangles[0].attribute, 0x0007_0042);
    // Unedited part 1 kept its shared 4 vertices!
    assert_eq!(mesh.parts[1].vertex_num, 4);

    // Distance between edited_glb and imported.bytes is 0.
    let dist = collision::distance(
        &ImportSource {
            original: &imported.bytes,
            kind: Kind::Mesh,
            layout: Layout::Pc,
            document: &edited_glb,
            buffer: &no_buffer,
        },
        &imported.bytes,
    )
    .expect("distance");
    assert_eq!(dist.largest, 0.0);
}

#[test]
fn v105_col_import_preserves_version_on_write_back() {
    fn empty<R>() -> Tbl2Body<(), R> {
        Tbl2Body {
            head: (),
            records: Vec::new(),
        }
    }
    let original = ObjCollision::V105(CollisionTables {
        dmy: 0,
        index: CollIndex::V105(empty()),
        nodes: CollNodes::V105(Tbl2Body {
            head: (),
            records: vec![CollNode {
                geometry: CollGeom::V105(Tbl2Body {
                    head: (),
                    records: vec![CCollGeom {
                        shape: 0,
                        option: 0,
                        scale_option: 0,
                        priority: 0,
                        layer: 0,
                        dmy0: 0,
                        index: 0,
                        jnt0: 3,
                        jnt1: -1,
                        region_no: 0,
                        range_check_base_jnt: -1,
                        radius: F32(1.5),
                        angle0_x: F32(0.0),
                        angle0_y: F32(0.0),
                        angle1_x: F32(0.0),
                        angle1_y: F32(0.0),
                        offset0: Array([F32(1.0); 3]),
                        offset1: Array([F32(-2.0); 3]),
                        extent: Array([F32(0.5), F32(2.0), F32(3.0)]),
                        is_use_data: Bool(true),
                    }],
                }),
                attr: 0,
                node_id: 9,
                index: 0,
                col_node_flag: 0,
                hit_collision_flag: 0,
            }],
        }),
        attack: AttackParam::V105(empty()),
    })
    .write(Layout::Pc)
    .expect("v105 col writes");
    let glb = export_glb(&original, Kind::Object, "om000_s1");
    let imported = collision::import(&ImportSource {
        original: &original,
        kind: Kind::Object,
        layout: Layout::Pc,
        document: &glb,
        buffer: &no_buffer,
    })
    .expect("v105 col imports");
    assert!(imported.notes.is_empty(), "{:?}", imported.notes);
    assert_eq!(imported.bytes, original);
    assert!(matches!(
        ObjCollision::read(&imported.bytes, Layout::Pc).expect("rereads"),
        ObjCollision::V105(_)
    ));
}

#[test]
fn edited_col_node_transform_and_extras_update_shape() {
    let original = col_fixture(&[0, 1]);
    let glb = export_glb(&original, Kind::Object, "om000");
    let edited_glb = rewrite_glb(&glb, |root, _| {
        // Translate the first shape node by (+10, 0, -5) and scale by (2, 2, 2).
        root.nodes[0].translation = Some([10.0, 0.0, -5.0]);
        root.nodes[0].scale = Some([2.0, 2.0, 2.0]);
    });
    let imported = collision::import(&ImportSource {
        original: &original,
        kind: Kind::Object,
        layout: Layout::Pc,
        document: &edited_glb,
        buffer: &no_buffer,
    })
    .expect("edited col imports");
    assert_eq!(imported.notes, vec!["1 of 2 shapes updated".to_owned()]);

    let reread = ObjCollision::read(&imported.bytes, Layout::Pc).expect("reads back");
    let shapes = reread.shapes().expect("shapes");
    // Original offset0 was [1, 1, 1]; scaled by 2 and translated by (10, 0, -5) => [12, 2, -3].
    assert_eq!(shapes[0].offsets[0], [12.0, 2.0, -3.0]);
    assert_eq!(shapes[0].radius, 3.0);
    assert_eq!(shapes[1].offsets[0], [1.0, 1.0, 1.0]);
}

#[derive(Clone, Copy)]
enum BadSbc {
    MalformedGltf,
    MissingPositions,
    IndexOutOfRange,
    NonMatchingPartCount,
    UnknownPartName,
    MissingMaterialBuffer,
}

#[rstest]
#[case::malformed_gltf(BadSbc::MalformedGltf, "does not read")]
#[case::missing_positions(BadSbc::MissingPositions, "POSITION")]
#[case::index_out_of_range(BadSbc::IndexOutOfRange, "out of range")]
#[case::non_matching_part_count(BadSbc::NonMatchingPartCount, "no mesh for part 1")]
#[case::unknown_part_name(BadSbc::UnknownPartName, "names no part")]
#[case::missing_material_buffer(BadSbc::MissingMaterialBuffer, "no external buffer")]
fn malformed_sbc_import_fails_cleanly(#[case] case: BadSbc, #[case] why: &str) {
    let original = match case {
        BadSbc::NonMatchingPartCount => sbc(&[ONE, TWO]),
        _ => sbc(&[ONE]),
    };
    let doc = match case {
        BadSbc::MalformedGltf => b"not gltf".to_vec(),
        BadSbc::NonMatchingPartCount => export_glb(&sbc(&[ONE]), Kind::Mesh, "m"),
        BadSbc::MissingPositions => {
            rewrite_glb(&export_glb(&original, Kind::Mesh, "m"), |root, _| {
                root.meshes[0].primitives[0].attributes.remove(
                    &gltf::json::validation::Checked::Valid(gltf::json::mesh::Semantic::Positions),
                );
            })
        }
        BadSbc::IndexOutOfRange => {
            rewrite_glb(&export_glb(&original, Kind::Mesh, "m"), |root, blob| {
                let idx_off = blob.len();
                for idx in [0u16, 1, 99] {
                    blob.extend_from_slice(&idx.to_le_bytes());
                }
                let view = root.push(gltf::json::buffer::View {
                    buffer: gltf::json::Index::new(0),
                    byte_length: gltf::json::validation::USize64::from(6usize),
                    byte_offset: Some(gltf::json::validation::USize64::from(idx_off)),
                    byte_stride: None,
                    name: None,
                    target: None,
                    extensions: None,
                    extras: None,
                });
                let acc = root.push(gltf::json::Accessor {
                    buffer_view: Some(view),
                    byte_offset: None,
                    count: gltf::json::validation::USize64::from(3usize),
                    component_type: gltf::json::validation::Checked::Valid(
                        gltf::json::accessor::GenericComponentType(
                            gltf::json::accessor::ComponentType::U16,
                        ),
                    ),
                    extensions: None,
                    extras: None,
                    type_: gltf::json::validation::Checked::Valid(
                        gltf::json::accessor::Type::Scalar,
                    ),
                    min: None,
                    max: None,
                    name: None,
                    normalized: false,
                    sparse: None,
                });
                root.meshes[0].primitives[0].indices = Some(acc);
            })
        }
        BadSbc::UnknownPartName => {
            rewrite_glb(&export_glb(&original, Kind::Mesh, "m"), |root, _| {
                root.nodes[0].name = Some("Cube".to_owned());
                root.meshes[0].name = Some("Cube".to_owned());
                root.meshes[0].extras = None;
            })
        }
        BadSbc::MissingMaterialBuffer => {
            let mut gltf = collision::export(&ExportSource {
                bytes: &original,
                kind: Kind::Mesh,
                layout: Layout::Pc,
                stem: "m",
                container: Container::Gltf,
                name: "missing",
            })
            .expect("exports")
            .document;
            // Keep document JSON referencing missing.bin while no_buffer rejects it.
            let _ = &mut gltf;
            gltf
        }
    };
    let err = collision::import(&ImportSource {
        original: &original,
        kind: Kind::Mesh,
        layout: Layout::Pc,
        document: &doc,
        buffer: &no_buffer,
    })
    .expect_err("must fail cleanly");
    assert!(err.0.contains(why), "expected '{why}' in '{}'", err.0);
}

#[derive(Clone, Copy)]
enum BadCol {
    InvalidShapeKind,
    NegativeRadius,
    MissingShape,
    MeshOnShapeNode,
}

#[rstest]
#[case::invalid_shape_kind(BadCol::InvalidShapeKind, "invalid shape kind")]
#[case::negative_radius(BadCol::NegativeRadius, "invalid radius")]
#[case::missing_shape(BadCol::MissingShape, "missing 1 shape")]
#[case::mesh_on_shape_node(BadCol::MeshOnShapeNode, "holds a mesh")]
fn malformed_col_import_fails_cleanly(#[case] case: BadCol, #[case] why: &str) {
    let original = col_fixture(&[0, 1]);
    let doc = match case {
        BadCol::InvalidShapeKind => {
            rewrite_glb(&export_glb(&original, Kind::Object, "om"), |root, _| {
                let mut extras: serde_json::Value =
                    serde_json::from_str(root.nodes[0].extras.as_ref().expect("extras").get())
                        .expect("json");
                extras["shape"] = serde_json::json!(99);
                root.nodes[0].extras = Some(
                    serde_json::value::RawValue::from_string(extras.to_string()).expect("raw"),
                );
            })
        }
        BadCol::NegativeRadius => {
            rewrite_glb(&export_glb(&original, Kind::Object, "om"), |root, _| {
                let mut extras: serde_json::Value =
                    serde_json::from_str(root.nodes[0].extras.as_ref().expect("extras").get())
                        .expect("json");
                extras["radius"] = serde_json::json!(-5.0);
                root.nodes[0].extras = Some(
                    serde_json::value::RawValue::from_string(extras.to_string()).expect("raw"),
                );
            })
        }
        BadCol::MissingShape => export_glb(&col_fixture(&[0]), Kind::Object, "om"),
        BadCol::MeshOnShapeNode => {
            rewrite_glb(&export_glb(&original, Kind::Object, "om"), |root, _| {
                let mesh = root.push(gltf::json::Mesh {
                    extensions: None,
                    extras: None,
                    name: Some("bad".to_owned()),
                    primitives: Vec::new(),
                    weights: None,
                });
                root.nodes[0].mesh = Some(mesh);
            })
        }
    };
    let err = collision::import(&ImportSource {
        original: &original,
        kind: Kind::Object,
        layout: Layout::Pc,
        document: &doc,
        buffer: &no_buffer,
    })
    .expect_err("must fail cleanly");
    assert!(err.0.contains(why), "expected '{why}' in '{}'", err.0);
}
