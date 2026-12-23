//! Conformance checks against the season 2 `02030010` client folder named by
//! `DDON_CLIENT_02030010_DIR`. Without that variable every row reports `unavailable`.

use crate::support::run_cli;
use ddon_client::container::{Archive, Cipher};
use ddon_client::server_catalog;
use ddon_client_fs::{ClientDirs, ClientFolder, Unavailable};
use std::path::Path;

const CLIENT_02030010_VAR: &str = "DDON_CLIENT_02030010_DIR";

fn client_02030010_dirs() -> Option<ClientDirs> {
    let raw = std::env::var_os(CLIENT_02030010_VAR);
    match ClientFolder::resolve(raw, Path::is_dir) {
        ClientFolder::Available(dirs) => Some(dirs),
        ClientFolder::Unavailable(Unavailable::NotNamed) => {
            eprintln!("conformance: client_02030010: unavailable ({CLIENT_02030010_VAR} is not set)");
            None
        }
        ClientFolder::Unavailable(reason) => {
            eprintln!("conformance: client_02030010: unavailable ({CLIENT_02030010_VAR}: {reason})");
            None
        }
    }
}

#[test]
fn build_and_added_archives_round_trip_on_02030010() {
    let Some(dirs) = client_02030010_dirs() else {
        return;
    };
    let build = dirs
        .build(|path| std::fs::read(path), None)
        .expect("client build reads");
    assert_eq!(
        build.number.map(|n| n.to_string()).as_deref(),
        Some("02030010")
    );
    assert!(server_catalog::require_build(build).is_ok());

    let cipher = Cipher::pc().expect("PC cipher");
    for rel in [
        "armor/ao270029_00.arc",
        "quest/q60200004.arc",
        "event/st0100/st0100ev155.arc",
    ] {
        let path = dirs.rom.join(rel);
        let original = std::fs::read(&path).expect("archive reads");
        let archive = Archive::read(&original, &cipher).expect("archive parses");
        let rewritten = archive.write(&cipher).expect("archive writes");
        assert_eq!(rewritten, original, "{rel} round-trip differs");
    }
}

#[test]
fn export_and_import_02030010_itemlist_round_trips() {
    let Some(dirs) = client_02030010_dirs() else {
        return;
    };
    let input = dirs.rom.join("base/etc/itemlist.ipa");
    let original = std::fs::read(&input).expect("itemlist reads");
    let temp = tempfile::tempdir().expect("tempdir");
    let doc_dir = temp.path().join("doc");
    let out_dir = temp.path().join("out");

    let (exported, out) = run_cli(&[
        "export",
        input.to_str().expect("utf8"),
        "--to",
        "json",
        "-o",
        doc_dir.to_str().expect("utf8"),
    ]);
    assert!(exported.is_ok(), "{exported:?}\n{out}");

    let doc = doc_dir.join("itemlist.ipa.json");
    let (imported, out) = run_cli(&[
        "import",
        doc.to_str().expect("utf8"),
        "-o",
        out_dir.to_str().expect("utf8"),
    ]);
    assert!(imported.is_ok(), "{imported:?}\n{out}");

    let rebuilt = std::fs::read(out_dir.join("itemlist.ipa")).expect("rebuilt itemlist");
    assert_eq!(rebuilt, original);
}

#[test]
fn cli_client_command_reports_02030010() {
    let Some(dirs) = client_02030010_dirs() else {
        return;
    };
    let mut ctx = crate::support::context();
    ctx.client_from_env = ClientFolder::Available(dirs);
    let mut out = Vec::new();
    let result = ddon_cli::run(["ddon-client-explorer", "client"], &ctx, &mut out);
    let text = String::from_utf8(out).expect("UTF-8");
    assert!(result.is_ok(), "{result:?}\n{text}");
    assert!(text.contains("02030010"), "{text}");
}
