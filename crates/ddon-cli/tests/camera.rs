//! `camera export` and `camera import`: a camera list written as glTF cameras with its
//! sidecar, and built again from the two, byte for byte when nothing was edited.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_client_test::fixture::camera_lists::two_cuts;
use rstest::rstest;
use std::path::Path;
use tempfile::TempDir;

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

fn text(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 temporary path")
}

#[rstest]
#[case::a_text_document("cameras.gltf", Some("cameras.bin"))]
#[case::a_binary_container("cameras.glb", None)]
fn an_unedited_export_imports_to_the_same_list(
    #[case] document: &str,
    #[case] buffer: Option<&str>,
) {
    let folder = TempDir::new().expect("a temporary folder");
    let list = folder.path().join("ev000.lcm");
    let bytes = two_cuts();
    std::fs::write(&list, &bytes).expect("a file");
    let gltf = folder.path().join("out").join(document);
    let (exported, out) = run_args(&["camera", "export", text(&list), "--out", text(&gltf)]);
    assert!(exported.is_ok(), "{exported:?}\n{out}");
    assert!(out.contains("list\tev000\tcuts 2\t"), "{out}");
    let sidecar = folder
        .path()
        .join("out")
        .join(format!("{document}.ddon-camera.json"));
    assert!(sidecar.is_file(), "{out}");
    assert_eq!(
        buffer.map(|name| folder.path().join("out").join(name).is_file()),
        buffer.map(|_| true)
    );
    let built = folder.path().join("built");
    let (imported, out) = run_args(&[
        "camera",
        "import",
        text(&gltf),
        "--sidecar",
        text(&sidecar),
        "--out-dir",
        text(&built),
    ]);
    assert!(imported.is_ok(), "{imported:?}\n{out}");
    assert!(out.contains("\tidentical"), "{out}");
    assert_eq!(
        std::fs::read(built.join("ev000.lcm")).expect("the list is written"),
        bytes
    );
}

#[test]
fn a_list_that_does_not_read_is_refused() {
    let folder = TempDir::new().expect("a temporary folder");
    let list = folder.path().join("broken.lcm");
    std::fs::write(&list, b"LCM").expect("a file");
    let gltf = folder.path().join("cameras.gltf");
    let (result, out) = run_args(&["camera", "export", text(&list), "--out", text(&gltf)]);
    assert!(matches!(result, Err(Failure::Refused(_))), "{result:?}");
    assert_eq!(out, "");
    assert!(!gltf.exists());
}
