//! `export --enrich` through the CLI's `run`: an object parameter table's `cResPath`s are named
//! by the entries of the client folder's archives, each with its class and its document beside
//! the archive, and an id no archive entry has is reported unnamed.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, run};
use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client::dti::ResPathId;
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use rstest::rstest;
use serde_json::Value;
use std::path::Path;
use tempfile::TempDir;

const R_MODEL: u32 = 0x58a1_5856;
const HELD: &str = r"om\om0001\model\om0001";
const NOT_HELD: &str = r"om\om0002\model\om0002";

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("the folder");
    std::fs::write(path, bytes).expect("the file");
}

fn text(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 temporary path")
}

/// A resource archive holding one model at [`HELD`].
fn archive() -> Vec<u8> {
    let mut archive = ResourceArchive::new(Ciphering::Plain);
    let name = EntryName {
        path: HELD,
        type_id: R_MODEL,
        quality: 2,
    };
    archive
        .entries
        .push(Entry::new(name, b"MOD\0").expect("the entry compresses"));
    archive.relayout().expect("the archive lays out");
    Archive::Resources(archive)
        .write(&Cipher::pc().expect("the PC key suits Blowfish"))
        .expect("the archive writes")
}

/// An object parameter table of one record per model: each record 351 bytes, `mOmID` then
/// `mrModel` first, the rest zero.
fn om_params(models: &[ResPathId]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(b"TBL\0");
    bytes.extend(56u16.to_le_bytes());
    bytes.extend(0u16.to_le_bytes());
    bytes.extend(u32::try_from(models.len()).expect("a count").to_le_bytes());
    for (om_id, model) in (1i32..).zip(models) {
        let mut record = vec![0u8; 351];
        record[..4].copy_from_slice(&om_id.to_le_bytes());
        record[4..12].copy_from_slice(&model.0.to_le_bytes());
        bytes.extend(record);
    }
    bytes
}

#[rstest]
#[case::a_model_the_archives_hold(
    HELD,
    Some("obj/om/om/om0001/model/om0001.mod.json"),
    "enriched\t1\n"
)]
#[case::a_model_no_archive_holds(NOT_HELD, None, "enriched\t0\nunnamed\tresource\t")]
fn an_object_s_resources_are_named_by_the_archives(
    #[case] model: &str,
    #[case] document: Option<&str>,
    #[case] report: &str,
) {
    let root = TempDir::new().expect("a temporary folder");
    let rom = root.path().join("rom");
    write(&rom.join("obj/om.arc"), &archive());
    let table = rom.join("obj/om/pmparam.omp");
    write(
        &table,
        &om_params(&[ResPathId::of(R_MODEL, model.as_bytes())]),
    );
    let out = root.path().join("out");
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut printed = Vec::new();
    let args = [
        "ddon-client-explorer",
        "export",
        text(&table),
        "--to",
        "json",
        "--out",
        text(&out),
        "--enrich",
        text(&rom),
    ];
    let result = run(args.into_iter(), &context, &mut printed);
    let printed = String::from_utf8(printed).expect("UTF-8");
    assert!(result.is_ok(), "{printed}");
    assert!(printed.starts_with(report), "{printed}");
    let exported: Value =
        serde_json::from_slice(&std::fs::read(out.join("pmparam.omp.json")).expect("the document"))
            .expect("JSON");
    let named = &exported["enriched"]["data.class.om_param_table.V56.records[0].model"];
    assert_eq!(
        named["document"].as_str(),
        document,
        "{}",
        exported["enriched"]
    );
    if document.is_some() {
        assert_eq!(named["class"].as_str(), Some("rModel"));
        assert_eq!(named["name"].as_str(), Some(HELD));
    }
}
