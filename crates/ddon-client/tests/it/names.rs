//! The names of the client's ids: a table's ids joined with the messages that name them, in the
//! table's order; an empty message kept; the enemies by id with the groups that list them; the
//! quests whose message file the client holds; a space whose table is absent named; the rows
//! written as a TSV, read back, and compared by value.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::Resource;
use ddon_client::enrich::{
    AREA_NAMES, AREA_STAGES, ENEMY_GROUPS, ENEMY_NAMES, ITEM_LIST, NPC_LEDGER, STAGE_LIST,
    STAGE_NAMES, quest_names,
};
use ddon_client::framed::AreaInfoStage;
use ddon_client::gui_message::{GuiMessage, Index, Package};
use ddon_client::names::{
    AREA_LIST, COLUMNS, Difference, LAND_LIST, Names, Row, Space, TsvError, Unread, differences,
    from_tsv, names, to_tsv,
};
use ddon_client::stage_list::StageList;
use ddon_client::tbl2::EnemyGroup;
use ddon_client::{Layout, Text};
use rstest::rstest;
use serde::de::DeserializeOwned;
use serde_json::json;
use std::collections::BTreeMap;

/// A message file of `texts`, each key naming its message's index.
fn gmd(texts: &[&str], keys: &[(&str, u32)]) -> Vec<u8> {
    GuiMessage::V10302(Package {
        language_id: 1,
        update_time: 0,
        package_name: Text::from("names"),
        indices: keys
            .iter()
            .map(|&(name, index)| Index {
                index,
                same_hash_different_name: None,
                hash_a: None,
                hash_b: None,
                name: Text::from(name),
                link: None,
            })
            .collect(),
        hash_table: None,
        messages: texts.iter().copied().map(Text::from).collect(),
    })
    .write(Layout::Pc)
    .expect("writes")
}

fn written<T: Resource + DeserializeOwned>(values: &serde_json::Value) -> Vec<u8> {
    serde_json::from_value::<T>(values.clone())
        .expect("a model's values")
        .write(Layout::Pc)
        .expect("writes")
}

/// A client of three stages (200 in areas 1 and 2, then 100 in none, then 300 named by an
/// empty message), two enemy groups (group 2 of enemies 0x010101 and 0x010100, group 1 of
/// enemy 0x010100) and quest 7; no item list, NPC ledger, area list or land list.
fn client() -> BTreeMap<String, Vec<u8>> {
    let stage = |stage_no: u32, stage_type: u32, message_id: u32| {
        json!({"stage_no": stage_no, "stage_type": stage_type, "recommend_level": 0,
            "message_id": message_id, "version": 0})
    };
    let group = |id: u32, message: u32, enemies: &[u32]| {
        let enemies: Vec<_> = enemies.iter().map(|id| json!({"em_id": id})).collect();
        json!({"enemy_group_id": id, "msg_index": message, "em_list": enemies})
    };
    BTreeMap::from([
        (
            STAGE_LIST.to_owned(),
            written::<StageList>(
                &json!({"V34": {"stages": [stage(200, 4, 1), stage(100, 3, 0), stage(300, 1, 2)]}}),
            ),
        ),
        (
            STAGE_NAMES.to_owned(),
            gmd(
                &["Lestania", "The White Dragon Temple", ""],
                &[
                    ("STAGE_NAME_1", 0),
                    ("STAGE_NAME_2", 1),
                    ("STAGE_NAME_3", 2),
                ],
            ),
        ),
        (
            AREA_STAGES.to_owned(),
            written::<AreaInfoStage>(&json!({"V2": {"area_info_stage": [
                {"stage_no": 200, "area_id": 1}, {"stage_no": 200, "area_id": 2}
            ]}})),
        ),
        (
            AREA_NAMES.to_owned(),
            gmd(&["Hidell Plains"], &[("AREA_NAME_1", 0)]),
        ),
        (
            ENEMY_GROUPS.to_owned(),
            written::<EnemyGroup>(&json!({"V1": {"head": null, "records": [
                group(2, 1, &[0x01_0101, 0x01_0100]), group(1, 0, &[0x01_0100])
            ]}})),
        ),
        (
            ENEMY_NAMES.to_owned(),
            gmd(&["Goblin", "Goblin Fighter"], &[]),
        ),
        (
            quest_names(7),
            gmd(&["The Arisen", "its summary"], &[("q00000007_00_2", 0)]),
        ),
    ])
}

/// The names of [`client`], quest 7's file and another among its paths.
fn named() -> Names {
    let files = client();
    let read = |path: &str| files.get(path).cloned();
    let paths = [quest_names(7), "quest/q00000008/ui/other.gmd".to_owned()];
    names(&read, &paths)
}

/// A row of `cells`, the columns after them empty.
fn row(cells: &[&str]) -> Row {
    let mut row = Row {
        cells: Default::default(),
    };
    for (cell, value) in row.cells.iter_mut().zip(cells) {
        (*value).clone_into(cell);
    }
    row
}

const STAGE_FILE: &str = "ui/gui_cmn/ui/00_message/common/stage_list.gmd";
const ENEMY_FILE: &str = "ui/gui_cmn/ui/00_message/enemy/enemy_name.gmd";

#[rstest]
#[case::a_stage_in_an_area(row(&[
    "stages", "200", "STAGE_NAME_2", STAGE_FILE, "The White Dragon Temple", "", "", "4", "", "",
    "", "1", "Hidell Plains",
]))]
#[case::a_stage_in_no_area(row(&[
    "stages", "100", "STAGE_NAME_1", STAGE_FILE, "Lestania", "", "", "3",
]))]
#[case::a_stage_named_by_an_empty_message(row(&[
    "stages", "300", "STAGE_NAME_3", STAGE_FILE, "", "", "", "1",
]))]
#[case::an_enemy_group(row(&[
    "enemy-groups", "2", "", ENEMY_FILE, "Goblin Fighter", "", "", "", "", "2",
]))]
#[case::an_enemy_two_groups_list(row(&[
    "enemies", "0x010100", "", ENEMY_FILE, "Goblin Fighter", "", "", "", "", "", "2,1",
]))]
#[case::a_quest(row(&[
    "quests", "00000007", "q00000007_00_2", "quest/q00000007/ui/00_message/quest_info/q00000007_00.gmd",
    "The Arisen",
]))]
fn an_id_s_row_joins_its_table_and_its_message(#[case] expected: Row) {
    let names = named();
    let found = names
        .rows
        .iter()
        .find(|row| (row.space(), row.id()) == (expected.space(), expected.id()))
        .expect("the id has a row");
    assert_eq!(found, &expected);
}

#[test]
fn the_rows_keep_the_spaces_order_then_the_table_s() {
    let names = named();
    let ids: Vec<(&str, &str)> = names
        .rows
        .iter()
        .map(|row| (row.space(), row.id()))
        .collect();
    assert_eq!(
        ids,
        [
            ("stages", "200"),
            ("stages", "100"),
            ("stages", "300"),
            ("enemy-groups", "2"),
            ("enemy-groups", "1"),
            ("enemies", "0x010100"),
            ("enemies", "0x010101"),
            ("quests", "00000007"),
        ]
    );
}

#[test]
fn a_space_whose_table_is_absent_is_named() {
    assert_eq!(
        named().unread,
        [
            Unread {
                space: Space::Areas,
                path: AREA_LIST
            },
            Unread {
                space: Space::Lands,
                path: LAND_LIST
            },
            Unread {
                space: Space::Items,
                path: ITEM_LIST
            },
            Unread {
                space: Space::Npcs,
                path: NPC_LEDGER
            },
        ]
    );
}

#[rstest]
#[case::no_row(vec![])]
#[case::one(vec![row(&["jobs", "0", "JOB_NAME_0", "f", "None"])])]
#[case::a_text_with_a_tab(vec![row(&["items", "1", "", "", "a\\tb"]), row(&["items", "2"])])]
fn the_rows_read_back_from_their_tsv(#[case] rows: Vec<Row>) {
    assert_eq!(from_tsv(&to_tsv(&rows)), Ok(rows));
}

#[rstest]
#[case::no_header("", TsvError::Header)]
#[case::another_header("space\tid\n", TsvError::Header)]
#[case::a_line_short_of_cells(
    &format!("{}\nitems\t1\n", COLUMNS.join("\t")),
    TsvError::Cells { line: 2, cells: 2 }
)]
fn a_tsv_of_other_columns_is_refused(#[case] text: &str, #[case] error: TsvError) {
    assert_eq!(from_tsv(text), Err(error));
}

#[rstest]
#[case::the_same(vec![row(&["jobs", "1", "", "", "Fighter"])], vec![])]
#[case::a_changed_name(
    vec![row(&["jobs", "1", "", "", "Seeker"])],
    vec![Difference::Cell {
        space: "jobs".to_owned(), id: "1".to_owned(), column: "en",
        expected: "Fighter".to_owned(), found: "Seeker".to_owned(),
    }]
)]
#[case::an_absent_row(vec![], vec![Difference::Absent { space: "jobs".to_owned(), id: "1".to_owned() }])]
#[case::a_row_not_expected(
    vec![row(&["jobs", "1", "", "", "Fighter"]), row(&["jobs", "2"])],
    vec![Difference::NotExpected { space: "jobs".to_owned(), id: "2".to_owned() }]
)]
fn two_sets_of_rows_compare_by_value(#[case] found: Vec<Row>, #[case] expected: Vec<Difference>) {
    let rows = [row(&["jobs", "1", "", "", "Fighter"])];
    assert_eq!(differences(&rows, &found), expected);
}
