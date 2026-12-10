//! `mod init` and `mod add`: creating and updating `mod.json` with auto-computed SHA-256
//! hashes, building and checking the resulting mod.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::catalog::ResourceId;
use ddon_client::core::Resource;
use ddon_client::tbl2::types::F32;
use ddon_client::tbl2::{AdjustParam, CAdjustParam, Tbl2Body};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_export::document::{self, TextForm};
use ddon_export::mod_manifest::ModManifest;
use rstest::rstest;
use sha2::{Digest, Sha256};
use std::path::Path;
use tempfile::TempDir;

const ARCHIVE: &str = "stage/st0100.arc";
const TABLE_ENTRY: &str = "param/adjust.ajp";

fn run_with_client(args: &[&str], client_env: ClientFolder) -> (Result<(), Failure>, String) {
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: client_env,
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

fn run_args(args: &[&str]) -> (Result<(), Failure>, String) {
    run_with_client(args, ClientFolder::Unavailable(Unavailable::NotNamed))
}

fn text(path: &Path) -> &str {
    path.to_str().expect("UTF-8 path")
}

fn adjust_bytes(param: f32) -> Vec<u8> {
    AdjustParam::V256(Tbl2Body {
        head: (),
        records: vec![CAdjustParam { param: F32(param) }],
    })
    .write(Layout::Pc)
    .expect("adjust writes")
}

fn write_synthetic_client() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let build = "02030004".parse().expect("valid build");
    let adjust = adjust_bytes(1.5);
    let client = SyntheticClient::pc(Some(build)).archive(
        ARCHIVE,
        &[ArchiveEntry {
            path: "param\\adjust",
            class: AdjustParam::CLASS,
            bytes: adjust,
        }],
    );
    for file in client.install_files() {
        let dest = dir.path().join(&file.path);
        std::fs::create_dir_all(dest.parent().expect("parent")).expect("mkdir");
        std::fs::write(dest, &file.bytes).expect("write");
    }
    dir
}

fn export_adjust_doc(param: f32) -> Vec<u8> {
    document::export(
        &ResourceId::AdjustParam.info(),
        &adjust_bytes(param),
        Layout::Pc,
        TextForm::Json,
        "p",
    )
    .expect("export")
    .document
}

fn client_native(dir: &TempDir) -> std::path::PathBuf {
    dir.path().join("nativePC")
}

#[rstest]
#[case::from_client_flag(true, false, false)]
#[case::from_client_env(false, true, false)]
#[case::from_client_build_flag(false, false, true)]
fn mod_init_writes_valid_manifest(
    #[case] pass_client: bool,
    #[case] use_env: bool,
    #[case] pass_build: bool,
) {
    let client = write_synthetic_client();
    let native = client_native(&client);
    let mod_dir = tempfile::tempdir().expect("tempdir");
    let mut args = vec!["mod", "init", "--out", text(mod_dir.path())];
    if pass_client {
        args.extend(["--client", text(&native)]);
    }
    if pass_build {
        args.extend(["--client-build", "02030004"]);
    }
    let env = if use_env {
        ClientFolder::resolve(Some(native.as_os_str().to_owned()), Path::is_dir)
    } else {
        ClientFolder::Unavailable(Unavailable::NotNamed)
    };
    let (result, output) = run_with_client(&args, env);
    assert!(result.is_ok(), "{result:?}: {output}");
    assert!(output.contains("client 02030004"), "{output}");
    let raw = std::fs::read(mod_dir.path().join("mod.json")).expect("mod.json");
    let manifest = ModManifest::from_json_slice(&raw).expect("valid ModManifest");
    assert_eq!(manifest.client, "02030004");
    assert_eq!(manifest.files, []);
}

#[test]
fn mod_init_without_client_or_build_is_refused() {
    let mod_dir = tempfile::tempdir().expect("tempdir");
    let (result, _) = run_args(&["mod", "init", "-o", text(mod_dir.path())]);
    assert!(matches!(result, Err(Failure::Refused(_))), "{result:?}");
}

#[test]
fn mod_init_updates_existing_manifest_preserving_files() {
    let client = write_synthetic_client();
    let native = client_native(&client);
    let mod_dir = tempfile::tempdir().expect("tempdir");
    let doc = mod_dir.path().join("adjust.ajp.json");
    std::fs::write(&doc, export_adjust_doc(2.5)).expect("write doc");

    let (r1, o1) = run_args(&[
        "mod",
        "init",
        "--client-build",
        "02030003",
        "-o",
        text(mod_dir.path()),
    ]);
    assert!(r1.is_ok(), "{o1}");
    let (r2, o2) = run_args(&[
        "mod",
        "add",
        text(mod_dir.path()),
        "--archive",
        ARCHIVE,
        "--entry",
        TABLE_ENTRY,
        "--file",
        text(&doc),
        "--client",
        text(&native),
    ]);
    assert!(r2.is_ok(), "{o2}");
    let (r3, o3) = run_args(&[
        "mod",
        "init",
        "--client",
        text(&native),
        "-o",
        text(mod_dir.path()),
    ]);
    assert!(r3.is_ok(), "{o3}");

    let raw = std::fs::read(mod_dir.path().join("mod.json")).expect("mod.json");
    let manifest = ModManifest::from_json_slice(&raw).expect("valid ModManifest");
    assert_eq!(manifest.client, "02030004");
    assert_eq!(manifest.files.len(), 1);
}

#[test]
fn mod_add_updates_existing_entry_and_builds_end_to_end() {
    let client = write_synthetic_client();
    let native = client_native(&client);
    let mod_dir = tempfile::tempdir().expect("tempdir");
    let doc1 = mod_dir.path().join("adjust.ajp.json");
    let doc2 = mod_dir.path().join("sub/adjust2.ajp.json");
    std::fs::create_dir_all(doc2.parent().expect("parent")).expect("mkdir");
    std::fs::write(&doc1, export_adjust_doc(2.0)).expect("write doc1");
    std::fs::write(&doc2, export_adjust_doc(3.5)).expect("write doc2");

    let env = ClientFolder::resolve(Some(native.as_os_str().to_owned()), Path::is_dir);
    let (r_init, o_init) =
        run_with_client(&["mod", "init", "-o", text(mod_dir.path())], env.clone());
    assert!(r_init.is_ok(), "{o_init}");

    // Add via DDON_CLIENT_DIR env and relative --file
    let (r_add1, o_add1) = run_with_client(
        &[
            "mod",
            "add",
            text(mod_dir.path()),
            "--archive",
            ARCHIVE,
            "--entry",
            TABLE_ENTRY,
            "--file",
            "adjust.ajp.json",
        ],
        env.clone(),
    );
    assert!(r_add1.is_ok(), "{o_add1}");
    assert!(o_add1.starts_with("added\t"), "{o_add1}");

    // Update same (archive, entry) with --file sub/adjust2.ajp.json
    let (r_add2, o_add2) = run_with_client(
        &[
            "mod",
            "add",
            text(mod_dir.path()),
            "--archive",
            ARCHIVE,
            "--entry",
            TABLE_ENTRY,
            "--file",
            text(&doc2),
        ],
        env,
    );
    assert!(r_add2.is_ok(), "{o_add2}");
    assert!(o_add2.starts_with("updated\t"), "{o_add2}");

    let raw = std::fs::read(mod_dir.path().join("mod.json")).expect("mod.json");
    let manifest = ModManifest::from_json_slice(&raw).expect("valid ModManifest");
    assert_eq!(manifest.files.len(), 1);
    assert_eq!(manifest.files[0].document, "sub/adjust2.ajp.json");
    let expected_sha = base16ct::lower::encode_string(&Sha256::digest(adjust_bytes(1.5)));
    assert_eq!(manifest.files[0].base_sha256, expected_sha);

    let out_dir = tempfile::tempdir().expect("tempdir");
    let rom = client.path().join("nativePC/rom");
    let (r_build, o_build) = run_args(&[
        "mod",
        "build",
        text(mod_dir.path()),
        "--client",
        text(&rom),
        "-o",
        text(out_dir.path()),
    ]);
    assert!(r_build.is_ok(), "{r_build:?}: {o_build}");
    let (r_check, o_check) = run_args(&[
        "mod",
        "check",
        text(mod_dir.path()),
        text(out_dir.path()),
        "--client",
        text(&rom),
    ]);
    assert!(r_check.is_ok(), "{r_check:?}: {o_check}");
}

#[test]
fn mod_add_refuses_missing_file_or_outside_file() {
    let client = write_synthetic_client();
    let native = client_native(&client);
    let mod_dir = tempfile::tempdir().expect("tempdir");
    let outside = tempfile::tempdir().expect("tempdir");
    let outside_file = outside.path().join("outside.ajp.json");
    std::fs::write(&outside_file, export_adjust_doc(2.0)).expect("write");

    let (r_init, _) = run_args(&[
        "mod",
        "init",
        "--client",
        text(&native),
        "-o",
        text(mod_dir.path()),
    ]);
    assert!(r_init.is_ok());

    let (r_missing, _) = run_args(&[
        "mod",
        "add",
        text(mod_dir.path()),
        "--archive",
        ARCHIVE,
        "--entry",
        TABLE_ENTRY,
        "--file",
        "nonexistent.json",
        "--client",
        text(&native),
    ]);
    assert!(
        matches!(r_missing, Err(Failure::Refused(_))),
        "{r_missing:?}"
    );

    let (r_outside, _) = run_args(&[
        "mod",
        "add",
        text(mod_dir.path()),
        "--archive",
        ARCHIVE,
        "--entry",
        TABLE_ENTRY,
        "--file",
        text(&outside_file),
        "--client",
        text(&native),
    ]);
    assert!(
        matches!(r_outside, Err(Failure::Refused(_))),
        "{r_outside:?}"
    );
}
