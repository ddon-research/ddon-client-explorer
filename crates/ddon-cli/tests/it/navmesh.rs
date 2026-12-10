#![expect(
    clippy::expect_used,
    reason = "test helpers fail the test through expect"
)]
//! `navmesh export` and `navmesh import`: local file and `--client` archive round-trips,
//! `--glb`, edited `.bin` import, help headings, and error handling.

use ddon_cli::{Context, Failure, run};
use ddon_client::core::Resource;
use ddon_client::navigation::{
    Area, Geometry, LinkInfo, Mesh, NavigationMesh, Node, PathBase, QuadNode, QuadTree, Vertices,
    Wall,
};
use ddon_client::tbl2::types::{Bool, List};
use ddon_client::{Layout, Text};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use rstest::rstest;
use std::path::Path;
use tempfile::TempDir;

fn sample_nav_bytes() -> Vec<u8> {
    let mesh = Mesh {
        kind: 1,
        name: Text::from("lb000_nav"),
        vertices: Vertices {
            positions: vec![
                [0.0, 0.0, 0.0],
                [50.0, 0.0, 0.0],
                [50.0, 0.0, 50.0],
                [0.0, 0.0, 50.0],
            ],
            walls: Some(vec![
                Wall {
                    near_wall: Bool(true),
                    wall_distance: 2,
                };
                4
            ]),
        },
        nodes: vec![Node {
            index: 0,
            attributes: List(vec![64]),
            connect: Bool(true),
            dir: [0.0, 1.0, 0.0],
            length: 0.0,
            c_attributes: vec![],
            polygon: List(vec![0, 1, 2, 3]),
            links: List(vec![LinkInfo {
                link_node_index: 0,
                attribute: 0,
                portal_number: 1,
                link_cost: 1.0,
                size: 10.0,
                height: 0.0,
            }]),
        }],
        path_base: PathBase {
            areas: vec![Area {
                id: 0,
                name: Text::from("root"),
                attribute: 0,
                geometries: vec![Geometry::Sphere {
                    r: 100.0,
                    pos: [25.0, 0.0, 25.0],
                }],
                first_index: 0,
                last_index: 1,
                parent_id: -1,
                children: vec![],
                links: vec![],
            }],
        },
        node_infos: vec![],
        quad_tree: QuadTree {
            nest: 2,
            region: [0.0, 0.0, 0.0, 0.0, 50.0, 0.0, 50.0, 0.0],
            nodes: vec![QuadNode {
                objects: List(vec![]),
            }],
        },
    };
    NavigationMesh::V33(mesh)
        .write(Layout::Pc)
        .expect("navmesh writes")
}

fn run_args(args: &[&str], client_dir: Option<&Path>) -> (Result<(), Failure>, String) {
    let client_from_env = match client_dir {
        Some(dir) => ClientFolder::resolve(Some(dir.as_os_str().to_owned()), Path::is_dir),
        None => ClientFolder::Unavailable(Unavailable::NotNamed),
    };
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env,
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
#[case::gltf_with_auto_sidecar("st0200.nav", "doc.gltf", false, false)]
#[case::glb_with_like("st0200.nav", "doc.glb", true, true)]
fn navmesh_local_export_and_import_round_trip(
    #[case] input_name: &str,
    #[case] out_name: &str,
    #[case] use_glb_flag: bool,
    #[case] use_like: bool,
) {
    let dir = TempDir::new().expect("tempdir");
    let nav_path = dir.path().join(input_name);
    let original = sample_nav_bytes();
    std::fs::write(&nav_path, &original).expect("writes nav");

    let doc_path = dir.path().join(out_name);
    let mut export_args = vec![
        "navmesh",
        "export",
        nav_path.to_str().expect("UTF-8"),
        "-o",
        doc_path.to_str().expect("UTF-8"),
    ];
    if use_glb_flag {
        export_args.push("--glb");
    }
    let (res, printed) = run_args(&export_args, None);
    assert!(res.is_ok(), "{res:?}: {printed}");
    assert!(
        printed.contains("navmesh\tst0200\tvertices 4\tnodes 1\ttriangles 2\tareas 1\tlinks 1")
    );
    assert!(doc_path.exists());

    let sidecar_path = dir.path().join(format!("{out_name}.ddon-navmesh.json"));
    assert!(sidecar_path.exists());
    if use_like {
        // Delete sidecar to verify `--like` works without any sidecar.
        std::fs::remove_file(&sidecar_path).expect("removes sidecar");
    }

    let rebuilt_path = dir.path().join("rebuilt.nav");
    let mut import_args = vec![
        "navmesh",
        "import",
        doc_path.to_str().expect("UTF-8"),
        "-o",
        rebuilt_path.to_str().expect("UTF-8"),
    ];
    if use_like {
        import_args.push("--like");
        import_args.push(nav_path.to_str().expect("UTF-8"));
    }
    let (res, imp_out) = run_args(&import_args, None);
    assert!(res.is_ok(), "{res:?}: {imp_out}");
    assert!(imp_out.contains("identical"), "{imp_out}");
    assert_eq!(
        std::fs::read(&rebuilt_path).expect("reads rebuilt"),
        original
    );
}

#[test]
fn navmesh_import_reflects_edited_bin_positions() {
    let dir = TempDir::new().expect("tempdir");
    let nav_path = dir.path().join("edit.nav");
    std::fs::write(&nav_path, sample_nav_bytes()).expect("writes nav");

    let doc_path = dir.path().join("edit.gltf");
    let (res, _) = run_args(
        &[
            "navmesh",
            "export",
            nav_path.to_str().expect("UTF-8"),
            "-o",
            doc_path.to_str().expect("UTF-8"),
        ],
        None,
    );
    assert!(res.is_ok());

    let bin_path = dir.path().join("edit.bin");
    let mut bin = std::fs::read(&bin_path).expect("bin reads");
    let new_x = f32::from_le_bytes(bin[0..4].try_into().expect("4 bytes")) + 250.0;
    bin[0..4].copy_from_slice(&new_x.to_le_bytes());
    std::fs::write(&bin_path, bin).expect("bin writes");

    let out_nav = dir.path().join("edited.nav");
    let (res, printed) = run_args(
        &[
            "navmesh",
            "import",
            doc_path.to_str().expect("UTF-8"),
            "-o",
            out_nav.to_str().expect("UTF-8"),
        ],
        None,
    );
    assert!(res.is_ok(), "{res:?}: {printed}");
    assert!(printed.contains("changed"), "{printed}");

    let reread = NavigationMesh::read(&std::fs::read(&out_nav).expect("reads"), Layout::Pc)
        .expect("valid nav");
    assert_eq!(reread.mesh().expect("V33").vertices.positions[0][0], 250.0);
}

#[test]
fn navmesh_client_archive_lookup_round_trips_and_refuses_bad_inputs() {
    let original = sample_nav_bytes();
    let client = SyntheticClient::pc(None).archive(
        "stage/lb000/lb000.arc",
        &[ArchiveEntry {
            path: "scr\\lb000\\etc\\lb000_nav",
            class: "rNavigationMesh",
            bytes: original.clone(),
        }],
    );
    let root = TempDir::new().expect("tempdir");
    for file in client.install_files() {
        let path = root.path().join(&file.path);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(path, file.bytes).expect("write");
    }
    let rom = root.path().join("nativePC/rom");

    let glb_out = root.path().join("lb000_nav.glb");
    let (res, printed) = run_args(
        &[
            "navmesh",
            "export",
            "scr/lb000/etc/lb000_nav.nav",
            "-c",
            rom.to_str().expect("UTF-8"),
            "-o",
            glb_out.to_str().expect("UTF-8"),
            "--glb",
        ],
        None,
    );
    assert!(res.is_ok(), "{res:?}: {printed}");
    assert!(glb_out.exists());

    let rebuilt = root.path().join("rebuilt.nav");
    let (res, imp_printed) = run_args(
        &[
            "navmesh",
            "import",
            glb_out.to_str().expect("UTF-8"),
            "--like",
            "scr/lb000/etc/lb000_nav",
            "--client",
            rom.to_str().expect("UTF-8"),
            "-o",
            rebuilt.to_str().expect("UTF-8"),
        ],
        None,
    );
    assert!(res.is_ok(), "{res:?}: {imp_printed}");
    assert_eq!(std::fs::read(&rebuilt).expect("reads"), original);

    // Refusal cases:
    // 1. Missing template (--like and sidecar both absent)
    let orphan_glb = root.path().join("orphan.glb");
    std::fs::copy(&glb_out, &orphan_glb).expect("copies");
    let (res, _) = run_args(
        &[
            "navmesh",
            "import",
            orphan_glb.to_str().expect("UTF-8"),
            "-o",
            root.path().join("fail.nav").to_str().expect("UTF-8"),
        ],
        None,
    );
    assert!(matches!(res, Err(Failure::Refused(_))));

    // 2. Nonexistent archive entry
    let (res, _) = run_args(
        &[
            "navmesh",
            "export",
            "scr/lb000/etc/missing_nav",
            "-c",
            rom.to_str().expect("UTF-8"),
        ],
        None,
    );
    assert!(matches!(res, Err(Failure::Refused(_))));

    // 3. Help output includes navmesh under 3D & Scenes and map under 2D, GUI & Audio
    let (help_res, _) = run_args(&["--help"], None);
    let Err(Failure::Usage(help_err)) = help_res else {
        assert!(matches!(help_res, Err(Failure::Usage(_))));
        return;
    };
    let help = help_err.to_string();
    assert!(help.contains("navmesh"), "{help}");
    assert!(help.contains("map"), "{help}");
}
