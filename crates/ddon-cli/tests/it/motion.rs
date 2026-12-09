//! `motion export` and `motion import` through the CLI's `run`: round-trip to glTF/GLB and back,
//! with and without a model rig, plus input refusal paths.
#![expect(
    clippy::expect_used,
    reason = "the test helpers fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_client_test::fixture::motion_lists::{bobbing, leg_document, lmt, motion, turning};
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
#[case::glb_with_model("out.glb", false, "travel")]
#[case::gltf_without_model("out.gltf", true, "in-place")]
fn motion_export_then_import_round_trips_byte_for_byte(
    #[case] out_name: &str,
    #[case] no_model: bool,
    #[case] root_mode: &str,
) {
    let temp = TempDir::new().expect("temporary folder");
    let lmt_path = temp.path().join("idle.lmt");
    let lmt_bytes = lmt(&[motion(vec![turning(), bobbing()])], &[Some(0)]);
    std::fs::write(&lmt_path, &lmt_bytes).expect("writes synthetic .lmt");

    let model_path = temp.path().join("leg.gltf");
    let model_arg = if no_model {
        "none".to_owned()
    } else {
        std::fs::write(&model_path, leg_document(None)).expect("writes leg .gltf");
        model_path.display().to_string()
    };

    let out_doc = temp.path().join("exported").join(out_name);
    let (res_export, out_export) = run_args(&[
        "motion",
        "export",
        text(&lmt_path),
        "--model",
        &model_arg,
        "--motions",
        "0",
        "--root",
        root_mode,
        "--out",
        text(&out_doc),
    ]);
    assert!(res_export.is_ok(), "{out_export} {res_export:?}");
    assert!(out_export.contains("motions 1"), "{out_export}");

    let sidecar = temp
        .path()
        .join("exported")
        .join(format!("{out_name}.ddon-motion.json"));
    let back_dir = temp.path().join("imported");
    let (res_import, out_import) = run_args(&[
        "motion",
        "import",
        text(&out_doc),
        "--sidecar",
        text(&sidecar),
        "--out-dir",
        text(&back_dir),
    ]);
    assert!(res_import.is_ok(), "{out_import} {res_import:?}");
    assert!(out_import.contains("identical"), "{out_import}");
    let back_bytes = std::fs::read(back_dir.join("idle.lmt")).expect("reads imported .lmt");
    assert_eq!(back_bytes, lmt_bytes);
}

#[rstest]
fn motion_commands_refuse_missing_inputs() {
    let temp = TempDir::new().expect("temporary folder");
    let missing = temp.path().join("missing.lmt");
    let out_glb = temp.path().join("out.glb");
    let (res, _) = run_args(&[
        "motion",
        "export",
        text(&missing),
        "--model",
        "none",
        "--out",
        text(&out_glb),
    ]);
    assert!(matches!(res, Err(Failure::Refused(_))), "{res:?}");

    let bad_sidecar = temp.path().join("bad.json");
    std::fs::write(&bad_sidecar, b"{not json").expect("writes invalid json");
    let (res_imp, _) = run_args(&[
        "motion",
        "import",
        text(&missing),
        "--sidecar",
        text(&bad_sidecar),
        "--out-dir",
        text(temp.path()),
    ]);
    assert!(matches!(res_imp, Err(Failure::Refused(_))), "{res_imp:?}");
}
