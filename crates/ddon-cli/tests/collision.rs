//! `collision export`: an rCollision mesh as one glTF mesh per part and one primitive per
//! collision material, each triangle's corners its own vertices with `_MATERIAL` and
//! `_ATTRIBUTE`, read back through the document's accessors; an `_h` or `_e` mesh named for its
//! layer; an rObjCollision's shapes as nodes with no mesh; a corner past its part refused by
//! name; and the command's files and lines.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::collision::{self, Container, ExportSource, Kind, Layer, Summary};
use ddon_cli::verify::{self, Files};
use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::collision::{
    Bvh, Collision, CollisionVersion, Id, MaterialInfo, Mesh, Nodes, Part, Triangle, Vertex,
};
use ddon_client::core::{Resource, Word};
use ddon_client::obj_collision::{CollNode, CollNodes, CollisionTables, ObjCollision};
use ddon_client::tbl2::types::{Array, Bool, F32};
use ddon_client::tbl2::{AttackParam, CCollGeom, CollGeom, CollIndex, Tbl2Body};
use ddon_client_fs::{ClientFolder, Unavailable};
use gltf::mesh::Semantic;
use rstest::rstest;
use std::path::Path;
use tempfile::TempDir;

/// A part's vertices and its triangles: the corners relative to the part, the material index
/// and the attribute word.
struct PartSpec {
    vertices: u16,
    triangles: &'static [([u16; 3], u16, u32)],
}

/// An `.sbc` file of `parts`, vertex `i` at (`i`, 2, −3), and two collision materials.
fn sbc(parts: &[PartSpec]) -> Vec<u8> {
    let tree = || Bvh {
        padding: 0,
        aabb: [0.0; 8],
        leaf_num: 0,
        flags: [0; 8],
        nodes: Nodes::Other {
            kind: 0,
            node_num: 0,
        },
    };
    let mut mesh = Mesh {
        space_division_type_parts: 0,
        space_division_type_triangle: 0,
        total_modify_num: 0,
        total_aabb: [0.0; 8],
        parts: Vec::new(),
        trees: vec![tree()],
        triangles: Vec::new(),
        vertices: Vec::new(),
        materials: vec![
            MaterialInfo {
                attribute: 7,
                attr: [1, 2, 3, 4],
                pading: [0; 3],
            };
            2
        ],
        leaves: Vec::new(),
    };
    let mut vertex = 0u16;
    for (id, spec) in (0u32..).zip(parts) {
        mesh.parts.push(Part {
            bv: [0.0; 8],
            bvh: Word(0),
            grid: Word(0),
            grid_regist_info: Word(0),
            leaf_index: None,
            leaf_num: 0,
            triangle_index: None,
            triangle_num: u16::try_from(spec.triangles.len()).expect("few triangles"),
            vertex_index: None,
            vertex_num: spec.vertices,
            id,
        });
        mesh.trees.insert(0, tree());
        for &(vert_index, material_index, attribute) in spec.triangles {
            mesh.triangles.push(Triangle {
                normal: [0.0, 1.0, 0.0],
                vert_index,
                material_index,
                attribute,
                adjust_param: [1, 2, 4],
                reserved: 0,
                physics_reserved: 0,
            });
        }
        for _ in 0..spec.vertices {
            mesh.vertices.push(Vertex {
                x: f32::from(vertex),
                y: 2.0,
                z: -3.0,
                attribute: 0,
            });
            vertex += 1;
        }
    }
    Collision {
        id: Id(0),
        version: CollisionVersion::V2011120600(mesh),
    }
    .write(Layout::Pc)
    .expect("writes")
}

/// A geometry record of shape `kind`.
fn geometry(kind: u8) -> CCollGeom {
    CCollGeom {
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
        radius: F32(f32::from(kind) + 0.5),
        angle0_x: F32(0.0),
        angle0_y: F32(0.0),
        angle1_x: F32(0.0),
        angle1_y: F32(0.0),
        offset0: Array([F32(1.0); 3]),
        offset1: Array([F32(-1.0); 3]),
        extent: Array([F32(f32::from(kind)), F32(2.0), F32(3.0)]),
        is_use_data: Bool(true),
    }
}

fn empty<R>() -> Tbl2Body<(), R> {
    Tbl2Body {
        head: (),
        records: vec![],
    }
}

/// A `.col` file of one node holding a record of each kind.
fn col(kinds: &[u8]) -> Vec<u8> {
    ObjCollision::V110(CollisionTables {
        dmy: 0,
        index: CollIndex::V110(empty()),
        nodes: CollNodes::V110(Tbl2Body {
            head: (),
            records: vec![CollNode {
                geometry: CollGeom::V110(Tbl2Body {
                    head: (),
                    records: kinds.iter().copied().map(geometry).collect(),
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
    .expect("writes")
}

fn exported(bytes: &[u8], kind: Kind, stem: &str) -> Result<collision::Exported, String> {
    collision::export(&ExportSource {
        bytes,
        kind,
        layout: Layout::Pc,
        stem,
        container: Container::Glb,
        name: "out",
    })
    .map_err(|error| error.0)
}

/// A primitive read back: its mesh's name, and per corner its position, `_MATERIAL` and
/// `_ATTRIBUTE`.
#[derive(Debug, PartialEq)]
struct Read {
    mesh: String,
    material: Option<String>,
    corners: Vec<([f32; 3], f32, [f32; 2])>,
}

fn read_back(document: &[u8]) -> Vec<Read> {
    let gltf = gltf::Gltf::from_slice(document).expect("the document validates");
    let blob = gltf.blob.clone().unwrap_or_default();
    let mut read = Vec::new();
    for mesh in gltf.meshes() {
        for primitive in mesh.primitives() {
            let positions: Vec<[f32; 3]> = primitive
                .reader(|_| Some(&blob))
                .read_positions()
                .expect("positions")
                .collect();
            let named = |name: &str| {
                primitive
                    .get(&Semantic::Extras(name.to_owned()))
                    .expect("the attribute")
            };
            let materials = gltf::accessor::Iter::<f32>::new(named("MATERIAL"), |_| Some(&blob))
                .expect("`_MATERIAL` reads");
            let words = gltf::accessor::Iter::<[f32; 2]>::new(named("ATTRIBUTE"), |_| Some(&blob))
                .expect("`_ATTRIBUTE` reads");
            let corners = positions
                .into_iter()
                .zip(materials)
                .zip(words)
                .map(|((position, material), word)| (position, material, word))
                .collect();
            read.push(Read {
                mesh: mesh.name().unwrap_or_default().to_owned(),
                material: primitive.material().name().map(str::to_owned),
                corners,
            });
        }
    }
    read
}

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

fn corner(x: u16, material: u16, word: u32) -> ([f32; 3], f32, [f32; 2]) {
    let [low, high] = [word & 0xffff, word >> 16].map(|half| u16::try_from(half).expect("a half"));
    (
        [f32::from(x), 2.0, -3.0],
        f32::from(material),
        [f32::from(low), f32::from(high)],
    )
}

fn primitive(mesh: &str, material: u16, corners: &[(u16, u32)]) -> Read {
    Read {
        mesh: mesh.to_owned(),
        material: Some(format!("collision_material_{material}")),
        corners: corners
            .iter()
            .map(|&(x, word)| corner(x, material, word))
            .collect(),
    }
}

#[rstest]
#[case::one_part(&[ONE], vec![
    primitive("part_0", 1, &[(0, 0x8001_0002), (1, 0x8001_0002), (2, 0x8001_0002)]),
])]
#[case::two_parts_relative(&[ONE, TWO], vec![
    primitive("part_0", 1, &[(0, 0x8001_0002), (1, 0x8001_0002), (2, 0x8001_0002)]),
    primitive("part_1", 0, &[(6, 5), (4, 5), (3, 5)]),
    primitive("part_1", 1, &[(5, 6), (5, 6), (6, 6)]),
])]
#[case::an_empty_part(&[ONE, EMPTY, ONE], vec![
    primitive("part_0", 1, &[(0, 0x8001_0002), (1, 0x8001_0002), (2, 0x8001_0002)]),
    primitive("part_2", 1, &[(3, 0x8001_0002), (4, 0x8001_0002), (5, 0x8001_0002)]),
])]
#[case::no_part(&[], vec![])]
fn a_mesh_exports_a_primitive_per_part_and_material(
    #[case] parts: &[PartSpec],
    #[case] expected: Vec<Read>,
) {
    let bytes = sbc(parts);
    let exported = exported(&bytes, Kind::Mesh, "lb000_00_h00").expect("exports");
    assert_eq!(read_back(&exported.document), expected);
    let vertices = parts.iter().map(|part| usize::from(part.vertices)).sum();
    let triangles = parts.iter().map(|part| part.triangles.len()).sum();
    assert_eq!(
        exported.summary,
        Summary {
            parts: parts.len(),
            triangles,
            vertices,
            materials: 2,
            shapes: 0,
            layer: Some(Layer::Scroll),
        }
    );
    assert!(exported.buffer.is_none());
}

#[rstest]
#[case::scroll("lb000_00_h00", Some(Layer::Scroll))]
#[case::effect("lb000_00_e01", Some(Layer::Effect))]
#[case::another_letter("lb000_00_w00", None)]
#[case::no_digits("lb000_00_h", None)]
#[case::not_only_digits("lb000_00_h0x", None)]
#[case::no_underscore("h00", None)]
fn a_mesh_s_stem_names_its_layer(#[case] stem: &str, #[case] layer: Option<Layer>) {
    assert_eq!(Layer::of(stem), layer);
    let exported = exported(&sbc(&[ONE]), Kind::Mesh, stem).expect("exports");
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("validates");
    let root = gltf
        .scenes()
        .next()
        .expect("a scene")
        .nodes()
        .next()
        .expect("a root");
    let extras: serde_json::Value =
        serde_json::from_str(root.extras().as_ref().expect("extras").get()).expect("JSON");
    let named = layer.map(|layer| match layer {
        Layer::Scroll => "scroll collision",
        Layer::Effect => "effect collision",
    });
    assert_eq!(extras.get("layer").and_then(|value| value.as_str()), named);
    assert_eq!(root.name(), Some(stem));
}

#[test]
fn a_corner_past_its_part_is_refused_by_name() {
    const PAST: PartSpec = PartSpec {
        vertices: 2,
        triangles: &[([0, 1, 2], 0, 0)],
    };
    let refused = exported(&sbc(&[ONE, PAST, ONE]), Kind::Mesh, "m");
    assert_eq!(
        refused.err(),
        Some(
            "part 1's triangle 0: vert_index names vertex 2, past the part's 2 vertices".to_owned()
        )
    );
}

#[rstest]
#[case::no_shape(&[])]
#[case::one_kind(&[1])]
#[case::each_kind(&[0, 1, 2, 3, 4, 5])]
fn an_object_collision_exports_its_shapes_as_nodes(#[case] kinds: &[u8]) {
    let exported = exported(&col(kinds), Kind::Object, "om000").expect("exports");
    assert_eq!(exported.summary.shapes, kinds.len());
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("validates");
    assert_eq!(gltf.meshes().count(), 0);
    let root = gltf
        .scenes()
        .next()
        .expect("a scene")
        .nodes()
        .next()
        .expect("a root");
    let shapes: Vec<(u64, f64)> = root
        .children()
        .map(|node| {
            assert!(node.mesh().is_none());
            let extras: serde_json::Value =
                serde_json::from_str(node.extras().as_ref().expect("extras").get()).expect("JSON");
            assert_eq!(extras["node_id"], 9);
            assert_eq!(extras["offset1"], serde_json::json!([-1.0, -1.0, -1.0]));
            assert_eq!(extras["joints"], serde_json::json!([3, -1]));
            (
                extras["shape"].as_u64().expect("a kind"),
                extras["extent"][0].as_f64().expect("an extent"),
            )
        })
        .collect();
    let expected: Vec<(u64, f64)> = kinds
        .iter()
        .map(|&kind| (u64::from(kind), f64::from(kind)))
        .collect();
    assert_eq!(shapes, expected);
}

fn run_args(args: &[&str]) -> (Result<(), Failure>, String) {
    let context = Context {
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: verify::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut out = Vec::new();
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let result = run(argv, &context, &mut out);
    (result, String::from_utf8(out).expect("UTF-8"))
}

#[rstest]
#[case::gltf_mesh("lb000_00_e00.sbc", "out.gltf", &["out.gltf", "out.bin"],
    "collision\tlb000_00_e00\tparts 1\ttriangles 1\tvertices 3\tmaterials 2\teffect collision\n")]
#[case::glb_mesh("m.sbc", "out.glb", &["out.glb"],
    "collision\tm\tparts 1\ttriangles 1\tvertices 3\tmaterials 2\n")]
#[case::glb_shapes("om000.col", "out.glb", &["out.glb"], "collision\tom000\tshapes 2\n")]
fn the_command_writes_the_document_and_prints_its_counts(
    #[case] input: &str,
    #[case] output: &str,
    #[case] written: &[&str],
    #[case] summary: &str,
) {
    let folder = TempDir::new().expect("a temporary folder");
    let file = folder.path().join(input);
    let bytes = match Kind::of(&file) {
        Some(Kind::Mesh) => sbc(&[ONE]),
        _ => col(&[0, 1]),
    };
    std::fs::write(&file, bytes).expect("the file writes");
    let out = folder.path().join(output);
    let (result, printed) = run_args(&[
        "collision",
        "export",
        file.to_str().expect("UTF-8"),
        "--out",
        out.to_str().expect("UTF-8"),
    ]);
    assert!(result.is_ok(), "{result:?}");
    let lines = written
        .iter()
        .map(|name| format!("wrote\t{}\n", folder.path().join(name).display()))
        .collect::<Vec<_>>()
        .concat();
    assert_eq!(printed, format!("{lines}{summary}"));
    let document = std::fs::read(&out).expect("the document reads");
    let gltf = gltf::Gltf::from_slice(&document).expect("the document validates");
    assert_eq!(gltf.scenes().count(), 1);
}

#[rstest]
#[case::another_extension("m.mod", "not an .sbc or a .col file")]
#[case::not_a_collision("m.sbc", "the magic")]
fn the_command_refuses_what_it_cannot_export(#[case] input: &str, #[case] why: &str) {
    let folder = TempDir::new().expect("a temporary folder");
    let file = folder.path().join(input);
    std::fs::write(&file, b"no collision").expect("the file writes");
    let out = folder.path().join("out.glb");
    let (result, _) = run_args(&[
        "collision",
        "export",
        file.to_str().expect("UTF-8"),
        "--out",
        out.to_str().expect("UTF-8"),
    ]);
    match result {
        Err(Failure::Refused(message)) => assert!(message.contains(why), "{message}"),
        other => assert!(other.is_err(), "refused: {other:?}"),
    }
    assert!(!out.exists());
}
