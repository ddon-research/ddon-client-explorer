//! The server's catalogue: a table's records keyed by their id, by a pair of fields or by their
//! place, one file's records bare and many files' by path, a shared key and a file of another
//! class refused; season 2 builds 02030004..=02030010 read; two catalogues compared by value.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::Resource as _;
use ddon_client::server_catalog::{
    CatalogError, File, Key, Records, Source, TABLES, Table, differences, read_table,
    require_build, sha256,
};
use ddon_client::tbl2::types::Tbl2Body;
use ddon_client::tbl2::{CWarpLocation, WarpLocation};
use ddon_client::{BuildNumber, ClientBuild, Layout, Platform};
use rstest::rstest;
use serde_json::{Value, json};

/// A warp location of id `id` at stage `stage`.
fn warp(id: u32, stage: i32) -> CWarpLocation {
    CWarpLocation {
        id,
        sort_no: 1,
        area_id: 2,
        spot_id: 3,
        stage_no: stage,
        pos_no: 4,
        map_pos_x: 5,
        map_pos_y: 6,
        icon_type: 7,
    }
}

/// An `rWarpLocation` file of `records` at `path`.
fn file(path: &str, records: Vec<CWarpLocation>) -> File {
    let bytes = WarpLocation::V352(Tbl2Body { head: (), records })
        .write(Layout::Pc)
        .expect("the table writes");
    File {
        source: Source {
            archive: "base.arc".to_owned(),
            path: path.to_owned(),
            sha256: sha256(&bytes),
        },
        bytes,
    }
}

fn warp_table() -> &'static Table {
    TABLES
        .iter()
        .find(|table| table.extension == "wal")
        .expect("the catalogue reads rWarpLocation")
}

static BY_PLACE: Table = Table {
    name: "warp_by_place",
    extension: "wal",
    records: Records::List("records"),
    key: Key::Place,
    lead_only: false,
};

static BY_PAIR: Table = Table {
    name: "warp_by_pair",
    extension: "wal",
    records: Records::List("records"),
    key: Key::Pair("stage_no", "id"),
    lead_only: false,
};

/// The keys of a one-file table's value.
fn keys(value: &Value) -> Vec<String> {
    value
        .as_object()
        .expect("an object")
        .keys()
        .cloned()
        .collect()
}

#[rstest]
#[case::no_record(warp_table(), vec![], &[])]
#[case::one_by_id(warp_table(), vec![warp(7, 1)], &["7"])]
#[case::many_by_id(warp_table(), vec![warp(9, 1), warp(10, 1), warp(8, 2)], &["10", "8", "9"])]
#[case::by_place(&BY_PLACE, vec![warp(9, 1), warp(9, 1)], &["0", "1"])]
#[case::by_a_pair(&BY_PAIR, vec![warp(9, 1), warp(9, -2)], &["-2/9", "1/9"])]
fn a_file_s_records_are_keyed_by_the_table_s_key(
    #[case] table: &'static Table,
    #[case] records: Vec<CWarpLocation>,
    #[case] expected: &[&str],
) {
    let count = records.len();
    let read = read_table(table, &[file("etc\\warp.wal", records)]).expect("reads");
    assert_eq!(keys(&read.value), expected);
    assert_eq!(read.records, count);
    assert_eq!(read.sources.len(), 1);
}

#[test]
fn a_record_holds_its_fields_as_the_schema_names_them() {
    let read =
        read_table(warp_table(), &[file("etc\\warp.wal", vec![warp(7, -1)])]).expect("reads");
    assert_eq!(
        read.value["7"],
        json!({
            "id": 7, "sort_no": 1, "area_id": 2, "spot_id": 3, "stage_no": -1, "pos_no": 4,
            "map_pos_x": 5, "map_pos_y": 6, "icon_type": 7,
        })
    );
}

#[test]
fn many_files_are_keyed_by_path_then_by_id() {
    let files = [
        file("a\\one.wal", vec![warp(1, 1)]),
        file("b\\two.wal", vec![warp(1, 2), warp(2, 2)]),
    ];
    let read = read_table(warp_table(), &files).expect("reads");
    assert_eq!(keys(&read.value), ["a\\one.wal", "b\\two.wal"]);
    assert_eq!(keys(&read.value["b\\two.wal"]), ["1", "2"]);
    assert_eq!(read.records, 3);
    assert_eq!(read.sources[1].sha256, files[1].source.sha256);
}

#[rstest]
#[case::a_shared_id(
    vec![file("etc\\warp.wal", vec![warp(3, 1), warp(3, 2)])],
    CatalogError::SharedKey { path: "etc\\warp.wal".to_owned(), key: "3".to_owned() }
)]
#[case::too_short(
    vec![File { bytes: Vec::new(), ..file("etc\\warp.wal", vec![]) }],
    CatalogError::Read { path: "etc\\warp.wal".to_owned(), why: String::new() }
)]
fn a_table_that_does_not_key_is_refused(#[case] files: Vec<File>, #[case] expected: CatalogError) {
    let error = read_table(warp_table(), &files).expect_err("refused");
    match (error, expected) {
        (CatalogError::Read { path, .. }, CatalogError::Read { path: expected, .. }) => {
            assert_eq!(path, expected);
        }
        (error, expected) => assert_eq!(error, expected),
    }
}

fn build(number: Option<u32>) -> ClientBuild {
    ClientBuild {
        platform: Platform::Pc,
        number: number.and_then(BuildNumber::new),
    }
}

#[rstest]
#[case::before_season_2(
    Some(2_030_003),
    Some(
        "the client is build 02030003; the catalogue reads season 2 builds 02030004..=02030010 only"
    )
)]
#[case::season_2_02030004(Some(2_030_004), None)]
#[case::season_2_02030010(Some(2_030_010), None)]
#[case::a_later_build(
    Some(2_030_011),
    Some(
        "the client is build 02030011; the catalogue reads season 2 builds 02030004..=02030010 only"
    )
)]
#[case::an_earlier_season(
    Some(1_000_000),
    Some(
        "the client is build 01000000; the catalogue reads season 2 builds 02030004..=02030010 only"
    )
)]
#[case::none_recorded(
    None,
    Some(
        "the client is build none recorded; the catalogue reads season 2 builds 02030004..=02030010 only"
    )
)]
fn only_season_2_builds_are_read(#[case] number: Option<u32>, #[case] refusal: Option<&str>) {
    let found = require_build(build(number))
        .err()
        .map(|error| error.to_string());
    assert_eq!(found.as_deref(), refusal);
}

#[rstest]
#[case::the_same(json!({"7": {"id": 7}}), json!({"7": {"id": 7}}), &[])]
#[case::a_changed_value(json!({"7": {"id": 7, "lv": 1}}), json!({"7": {"id": 7, "lv": 2}}), &["/7/lv: 1 became 2"])]
#[case::an_absent_record(json!({"7": {}, "8": {}}), json!({"7": {}}), &["/8: absent"])]
#[case::a_record_not_expected(json!({"7": {}}), json!({"7": {}, "a/b": {}}), &["/a~1b: not expected"])]
#[case::a_list_item(json!({"l": [1, 2]}), json!({"l": [1, 3]}), &["/l/1: 2 became 3"])]
#[case::a_list_of_another_length(json!({"l": [1]}), json!({"l": [1, 2]}), &["/l: [1] became [1,2]"])]
fn two_catalogues_compare_by_value(
    #[case] expected: Value,
    #[case] found: Value,
    #[case] places: &[&str],
) {
    assert_eq!(differences(&expected, &found), places);
}

#[test]
fn the_start_positions_are_their_file_s_info_objects_by_place() {
    let table = TABLES
        .iter()
        .find(|table| table.name == "start_position")
        .expect("the catalogue reads rStartPos");
    let bytes = ddon_client_test::fixture::start_pos::two_positions()
        .write(Layout::Pc)
        .expect("the start positions write");
    let file = File {
        source: Source {
            archive: "stage.arc".to_owned(),
            path: "scr\\st0100\\etc\\st0100.stp".to_owned(),
            sha256: sha256(&bytes),
        },
        bytes,
    };
    let read = read_table(table, &[file]).expect("reads");
    assert_eq!(keys(&read.value), ["0", "1"]);
    assert_eq!(read.records, 2);
    assert_eq!(
        read.value["0"],
        json!({
            "Pos": [100.0, 5.0, -20.0, 0.0], "Ang": 1.5, "OfsPos": [1.0, 0.0, -1.0, 0.0],
            "OfsAng": 0.25,
        })
    );
    assert_eq!(read.value["1"]["Ang"], -0.5);
}
