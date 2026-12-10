//! `collision export`: an rCollision mesh as one glTF mesh per part and one primitive per
//! collision material, each triangle's corners its own vertices with `_MATERIAL` and
//! `_ATTRIBUTE`, read back through the document's accessors; an `_h` or `_e` mesh named for its
//! layer; an rObjCollision's shapes as nodes with no mesh; a corner past its part refused by
//! name; and the command's files and lines.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::fixture::collision as collision_fixture;

use collision_fixture::{PartSpec, sbc};
use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::obj_collision::{CollNode, CollNodes, CollisionTables, ObjCollision};
use ddon_client::tbl2::types::{Array, Bool, F32};
use ddon_client::tbl2::{AttackParam, CCollGeom, CollGeom, CollIndex, Tbl2Body};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_export::collision::{self, Container, ExportSource, Kind, Layer, Summary};
use gltf::mesh::Semantic;
use rstest::rstest;
use std::path::Path;
use tempfile::TempDir;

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
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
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
    let extension = file.extension().unwrap_or_default().to_string_lossy();
    let bytes = match Kind::of_extension(&extension) {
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

#[rstest]
#[case::sbc_gltf_unedited("st0200_h00.sbc", "doc.gltf", "rebuilt.sbc", "-o")]
#[case::sbc_glb_unedited("m.sbc", "doc.glb", "rebuilt.sbc", "--out")]
#[case::col_glb_unedited("om000.col", "doc.glb", "rebuilt.col", "-o")]
fn collision_import_cli_round_trips(
    #[case] source_name: &str,
    #[case] doc_name: &str,
    #[case] out_name: &str,
    #[case] out_flag: &str,
) {
    let folder = TempDir::new().expect("a temporary folder");
    let source = folder.path().join(source_name);
    let extension = source.extension().unwrap_or_default().to_string_lossy();
    let original = match Kind::of_extension(&extension) {
        Some(Kind::Mesh) => sbc(&[ONE, TWO]),
        _ => col(&[0, 1, 2]),
    };
    std::fs::write(&source, &original).expect("source writes");

    let doc = folder.path().join(doc_name);
    let (res, lines) = run_args(&[
        "collision",
        "export",
        source.to_str().expect("UTF-8"),
        "--out",
        doc.to_str().expect("UTF-8"),
    ]);
    assert!(res.is_ok(), "{lines}");

    let out = folder.path().join(out_name);
    let (res, printed) = run_args(&[
        "collision",
        "import",
        source.to_str().expect("UTF-8"),
        doc.to_str().expect("UTF-8"),
        out_flag,
        out.to_str().expect("UTF-8"),
    ]);
    assert!(res.is_ok(), "{printed}");
    assert!(
        printed.contains(&format!("wrote\t{}", out.display())),
        "{printed}"
    );
    assert_eq!(std::fs::read(&out).expect("rebuilt reads"), original);
}

#[test]
fn collision_import_cli_rebuilds_edited_sbc_and_refuses_bad_extension() {
    let folder = TempDir::new().expect("a temporary folder");
    let source = folder.path().join("lb000_00_h00.sbc");
    std::fs::write(&source, sbc(&[ONE])).expect("source writes");

    let doc = folder.path().join("mesh.gltf");
    let (res, _) = run_args(&[
        "collision",
        "export",
        source.to_str().expect("UTF-8"),
        "--out",
        doc.to_str().expect("UTF-8"),
    ]);
    assert!(res.is_ok());

    // Shift vertex 0 x by +1000 cm in mesh.bin.
    let bin = folder.path().join("mesh.bin");
    let mut bin_bytes = std::fs::read(&bin).expect("bin reads");
    let x = f32::from_le_bytes(bin_bytes[0..4].try_into().expect("4 bytes")) + 1000.0;
    bin_bytes[0..4].copy_from_slice(&x.to_le_bytes());
    std::fs::write(&bin, bin_bytes).expect("bin writes");

    let out = folder.path().join("edited.sbc");
    let (res, printed) = run_args(&[
        "collision",
        "import",
        source.to_str().expect("UTF-8"),
        doc.to_str().expect("UTF-8"),
        "-o",
        out.to_str().expect("UTF-8"),
    ]);
    assert!(res.is_ok(), "{printed}");
    assert!(printed.contains("BVH rebuilt"), "{printed}");

    let reread = ddon_client::collision::Collision::read(
        &std::fs::read(&out).expect("edited reads"),
        Layout::Pc,
    )
    .expect("valid sbc");
    let ddon_client::collision::CollisionVersion::V2011120600(mesh) = reread.version else {
        assert!(matches!(
            reread.version,
            ddon_client::collision::CollisionVersion::V2011120600(_)
        ));
        return;
    };
    assert!(mesh.total_aabb[4] >= 1000.0);

    let wrong_out = folder.path().join("wrong.col");
    let (res, _) = run_args(&[
        "collision",
        "import",
        source.to_str().expect("UTF-8"),
        doc.to_str().expect("UTF-8"),
        "-o",
        wrong_out.to_str().expect("UTF-8"),
    ]);
    assert!(matches!(res, Err(Failure::Refused(_))));
    assert!(!wrong_out.exists());
}
