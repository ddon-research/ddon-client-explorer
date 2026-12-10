//! `gui export` and `gui import`: JSON and YAML round-trips, value edits, count-changing
//! rebuilds, `--sprites`, and refusals.

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::gui::Gui;
use ddon_client_fs::ClientFolder;
use ddon_client_fs::verify::Files;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::gui_screen::{K, P, ScreenBuilder};
use rstest::rstest;
use std::path::Path;

fn sample_bytes() -> Vec<u8> {
    let mut builder = ScreenBuilder::new().view_size([1280, 720]);
    builder.instance("Null", "cGUIInstNull", &[], None);
    let root = builder.animation(3, "anim", &[("DEFAULT", 99)]);
    builder.instance(
        "inst",
        "cGUIInstAnimation",
        &[("AnimationId", P::Int(3))],
        Some(0),
    );
    let poly = builder.object(
        root,
        "box",
        "cGUIObjPolygon",
        &[
            ("PosX", P::Float(10.0)),
            ("Size", P::Vector([32.0, 32.0, 0.0, 0.0])),
        ],
    );
    builder.keyed(poly, 0, "PosX", &[K(0, 3, P::Float(10.0))]);
    builder.bytes()
}

fn empty_context(client: ClientFolder) -> Context {
    Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: client,
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    }
}

#[rstest]
#[case::json(false, "gui_test.gui.json")]
#[case::yaml(true, "gui_test.gui.yaml")]
fn loose_gui_exports_and_imports_byte_identical(#[case] yaml: bool, #[case] doc_name: &str) {
    let dir = tempfile::tempdir().expect("tempdir");
    let src = dir.path().join("gui_test.gui");
    let raw = sample_bytes();
    std::fs::write(&src, &raw).expect("writes source");
    let out_dir = dir.path().join("exported");
    let mut args = vec![
        "ddon-client-explorer".to_owned(),
        "gui".to_owned(),
        "export".to_owned(),
        src.to_string_lossy().into_owned(),
        "--out".to_owned(),
        out_dir.to_string_lossy().into_owned(),
        "--sprites".to_owned(),
    ];
    if yaml {
        args.push("--yaml".to_owned());
    }
    let ctx = empty_context(ClientFolder::resolve(None, Path::is_dir));
    let mut stdout = Vec::new();
    run(args, &ctx, &mut stdout).expect("gui export succeeds");
    let text = String::from_utf8_lossy(&stdout);
    assert!(text.contains("sprites\t0\t"), "{text}");
    assert!(out_dir.join("sprites/sprites.json").is_file());

    let doc_path = out_dir.join(doc_name);
    assert!(doc_path.is_file());
    let imported_path = dir.path().join("reimported.gui");
    let mut import_out = Vec::new();
    run(
        [
            "ddon-client-explorer",
            "gui",
            "import",
            src.to_str().expect("utf8"),
            doc_path.to_str().expect("utf8"),
            "-o",
            imported_path.to_str().expect("utf8"),
        ],
        &ctx,
        &mut import_out,
    )
    .expect("gui import succeeds");
    let import_text = String::from_utf8_lossy(&import_out);
    assert!(import_text.contains("\tidentical\n"), "{import_text}");
    assert_eq!(std::fs::read(&imported_path).expect("reads back"), raw);
}

#[test]
fn archive_gui_exports_edits_counts_and_reimports() {
    let raw = sample_bytes();
    let client = SyntheticClient::pc(None).archive(
        "ui/uGUITest.arc",
        &[ArchiveEntry {
            path: "ui\\01_hud\\test",
            class: "rGUI",
            bytes: raw.clone(),
        }],
    );
    let root = tempfile::tempdir().expect("tempdir");
    for file in client.install_files() {
        let path = root.path().join(&file.path);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(path, file.bytes).expect("write");
    }
    let rom = root.path().join("nativePC/rom");
    let ctx = empty_context(ClientFolder::resolve(
        Some(rom.clone().into_os_string()),
        Path::is_dir,
    ));
    let out_dir = root.path().join("export");
    let mut stdout = Vec::new();
    run(
        [
            "ddon-client-explorer",
            "gui",
            "export",
            "ui/01_hud/test",
            "--client",
            rom.to_str().expect("utf8"),
            "--out",
            out_dir.to_str().expect("utf8"),
        ],
        &ctx,
        &mut stdout,
    )
    .expect("gui export from archive succeeds");

    let doc_path = out_dir.join("test.gui.json");
    let mut doc: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&doc_path).expect("reads doc")).expect("json");
    // Add a key to `box`'s `PosX` animated param.
    doc["animations"][0]["objects"][0]["children"][0]["sequences"][0]["params"][0]["keys"]
        .as_array_mut()
        .expect("keys")
        .push(serde_json::json!({
            "frame": 30,
            "mode": "linear",
            "value": 55.0
        }));
    let edited_doc = root.path().join("edited.gui.json");
    std::fs::write(&edited_doc, serde_json::to_vec_pretty(&doc).expect("json")).expect("writes");

    let src_gui = root.path().join("src.gui");
    std::fs::write(&src_gui, &raw).expect("writes src");
    let out_gui = root.path().join("out.gui");
    let mut import_out = Vec::new();
    run(
        [
            "ddon-client-explorer",
            "gui",
            "import",
            src_gui.to_str().expect("utf8"),
            edited_doc.to_str().expect("utf8"),
            "-o",
            out_gui.to_str().expect("utf8"),
        ],
        &ctx,
        &mut import_out,
    )
    .expect("gui import succeeds");
    let import_text = String::from_utf8_lossy(&import_out);
    assert!(import_text.contains("\trebuilt\n"), "{import_text}");

    let screen =
        match Gui::read(&std::fs::read(&out_gui).expect("reads"), Layout::Pc).expect("valid gui") {
            Gui::V21f13(screen) => Some(screen),
            Gui::Unknown { .. } => None,
        }
        .expect("expected V21f13");
    assert_eq!(screen.sections.keys.len(), 2);
}

#[test]
fn gui_import_refuses_bad_extension() {
    let dir = tempfile::tempdir().expect("tempdir");
    let src = dir.path().join("a.gui");
    std::fs::write(&src, sample_bytes()).expect("writes");
    let bad_doc = dir.path().join("doc.txt");
    std::fs::write(&bad_doc, b"{}").expect("writes");
    let out_gui = dir.path().join("out.gui");
    let ctx = empty_context(ClientFolder::resolve(None, Path::is_dir));
    let mut out = Vec::new();
    let err = run(
        [
            "ddon-client-explorer",
            "gui",
            "import",
            src.to_str().expect("utf8"),
            bad_doc.to_str().expect("utf8"),
            "-o",
            out_gui.to_str().expect("utf8"),
        ],
        &ctx,
        &mut out,
    )
    .expect_err("must refuse");
    assert!(matches!(err, Failure::Refused(_)), "{err:?}");
}
