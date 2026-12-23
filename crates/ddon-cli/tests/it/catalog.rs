//! `catalog export` over a fake client folder of one warp location table and one start position
//! file: the tables and the manifest written, the client's build refused by name outside season 2 (02030004..=02030010), and
//! `--check` passing on the catalogue it wrote and failing on a changed value.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client::core::Resource as _;
use ddon_client::tbl2::types::Tbl2Body;
use ddon_client::tbl2::{CWarpLocation, WarpLocation};
use ddon_client::{Layout, dti};
use ddon_client_fs::ClientFolder;
use ddon_client_fs::verify::Files;
use rstest::rstest;
use serde_json::Value;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// The warp location table's path in its archive.
const WARP: &str = "etc\\warp\\warp_location";

/// A fake client whose `dlinfo/versionlist` records `build`, its `rom` holding an archive of
/// one warp location table of the warps 7 and 9 and one start position file of two positions;
/// its native folder.
fn client(root: &Path, build: &str) -> PathBuf {
    let rom = root.join("nativePC/rom");
    std::fs::create_dir_all(&rom).expect("the folders are made");
    std::fs::create_dir_all(root.join("dlinfo")).expect("the folder is made");
    std::fs::write(root.join("dlinfo/versionlist"), format!("{build}\n"))
        .expect("the versionlist writes");
    let warp = |id| CWarpLocation {
        id,
        sort_no: 0,
        area_id: 0,
        spot_id: 0,
        stage_no: 1,
        pos_no: 0,
        map_pos_x: 0,
        map_pos_y: 0,
        icon_type: 0,
    };
    let table = WarpLocation::V352(Tbl2Body {
        head: (),
        records: vec![warp(7), warp(9)],
    })
    .write(Layout::Pc)
    .expect("the table writes");
    let mut archive = ResourceArchive::new(Ciphering::Plain);
    let name = EntryName {
        path: WARP,
        type_id: dti::type_id_of_class("rWarpLocation").expect("a class the DTI table holds"),
        quality: 2,
    };
    archive
        .entries
        .push(Entry::new(name, &table).expect("the entry compresses"));
    let positions = ddon_client_test::fixture::start_pos::two_positions()
        .write(Layout::Pc)
        .expect("the start positions write");
    let name = EntryName {
        path: "scr\\st0100\\etc\\st0100",
        type_id: dti::type_id_of_class("rStartPos").expect("a class the DTI table holds"),
        quality: 2,
    };
    archive
        .entries
        .push(Entry::new(name, &positions).expect("the entry compresses"));
    archive.relayout().expect("the archive lays out");
    let bytes = Archive::Resources(archive)
        .write(&Cipher::pc().expect("the PC key suits Blowfish"))
        .expect("the archive writes");
    std::fs::write(rom.join("base.arc"), bytes).expect("the archive is written");
    root.join("nativePC")
}

/// A run of `catalog export` and its output lines.
struct Ran {
    result: Result<(), Failure>,
    lines: Vec<String>,
}

/// `catalog export <native> --out <out>`, with `--check` where asked.
fn export(native: &Path, out: &Path, check: bool) -> Ran {
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::resolve(None, Path::is_dir),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut args = vec![
        "ddon-client-explorer".to_owned(),
        "catalog".to_owned(),
        "export".to_owned(),
        native.display().to_string(),
        "--out".to_owned(),
        out.display().to_string(),
    ];
    if check {
        args.push("--check".to_owned());
    }
    let mut output = Vec::new();
    let result = run(args, &context, &mut output);
    let lines = String::from_utf8(output)
        .expect("UTF-8")
        .lines()
        .map(str::to_owned)
        .collect();
    Ran { result, lines }
}

fn json(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).expect("the file is written")).expect("JSON")
}

/// A fake client of build 02030004 and a catalogue folder beside it.
fn folders() -> (TempDir, PathBuf, PathBuf) {
    let root = tempfile::tempdir().expect("a temporary folder");
    let native = client(root.path(), "02030004");
    let out = root.path().join("catalog");
    (root, native, out)
}

#[test]
fn the_export_writes_the_table_keyed_by_id_and_the_manifest() {
    let (_root, native, out) = folders();
    let ran = export(&native, &out, false);
    assert!(ran.result.is_ok(), "{:?}", ran.lines);
    assert!(
        ran.lines
            .contains(&"table\twarp_location\t2 records\t1 files".to_owned()),
        "{:?}",
        ran.lines
    );
    assert!(
        ran.lines
            .contains(&"table\tstart_position\t2 records\t1 files".to_owned()),
        "{:?}",
        ran.lines
    );
    let table = json(&out.join("warp_location.json"));
    assert_eq!(table["7"]["id"], 7);
    assert_eq!(table["9"]["stage_no"], 1);
    let manifest = json(&out.join("manifest.json"));
    assert_eq!(manifest["build"], "02030004");
    let source = &manifest["tables"]["warp_location"]["sources"][0];
    assert_eq!(source["archive"], "base.arc");
    assert_eq!(source["sha256"].as_str().map(str::len), Some(64));
    assert!(manifest["refused"]["item_list"].is_string());
}

/// A value of the written catalogue changed before the check: the file, the place in it, the
/// new value.
struct Change {
    file: &'static str,
    place: &'static str,
    value: i64,
}

#[rstest]
#[case::unchanged(None, &[], 0)]
#[case::a_changed_value(Some(Change { file: "warp_location.json", place: "/9/stage_no", value: 2 }), &["differs\twarp_location.json\t/9/stage_no: 1 became 2"], 1)]
#[case::a_changed_position(Some(Change { file: "start_position.json", place: "/1/Ang", value: 2 }), &["differs\tstart_position.json\t/1/Ang: -0.5 became 2"], 1)]
#[case::a_changed_manifest(Some(Change { file: "manifest.json", place: "/tables/warp_location/records", value: 3 }), &["differs\tmanifest.json\t/tables/warp_location/records: 2 became 3"], 1)]
fn the_check_compares_the_catalogue_by_value(
    #[case] change: Option<Change>,
    #[case] differs: &[&str],
    #[case] count: usize,
) {
    let (_root, native, out) = folders();
    assert!(export(&native, &out, false).result.is_ok());
    if let Some(Change { file, place, value }) = change {
        let path = out.join(file);
        let mut catalogue = json(&path);
        *catalogue.pointer_mut(place).expect("the place is written") = value.into();
        std::fs::write(&path, catalogue.to_string()).expect("the file is rewritten");
    }
    let ran = export(&native, &out, true);
    let found: Vec<&str> = ran
        .lines
        .iter()
        .map(String::as_str)
        .filter(|line| line.starts_with("differs\t"))
        .collect();
    assert_eq!(found, differs);
    assert!(ran.lines.contains(&format!("check\t{count} differences")));
    match count {
        0 => assert!(ran.result.is_ok()),
        _ => assert!(matches!(ran.result, Err(Failure::Findings(n)) if n == count)),
    }
}

#[test]
fn build_02030010_exports_and_checks() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let native = client(root.path(), "02030010");
    let out = root.path().join("catalog");
    let ran = export(&native, &out, false);
    assert!(ran.result.is_ok(), "{:?}", ran.lines);
    let manifest = json(&out.join("manifest.json"));
    assert_eq!(manifest["build"], "02030010");
    let checked = export(&native, &out, true);
    assert!(checked.result.is_ok(), "{:?}", checked.lines);
    assert!(checked.lines.contains(&"check\t0 differences".to_owned()));
}

#[rstest]
#[case::before_season_2("02030003")]
#[case::after_season_2("02030011")]
#[case::season_1("01000000")]
fn another_build_is_refused_by_name(#[case] build: &str) {
    let root = tempfile::tempdir().expect("a temporary folder");
    let native = client(root.path(), build);
    let out = root.path().join("catalog");
    let ran = export(&native, &out, false);
    assert!(
        matches!(&ran.result, Err(Failure::Refused(reason)) if reason.contains(build)),
        "{:?}",
        ran.result
    );
    assert!(!out.exists());
}
