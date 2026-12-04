//! Enrichment through its public entries: a quest id named by its quest's message file, a stage
//! number by the stage list, each value placed by its path, a value no file names left unnamed,
//! and a translation's CSV read by message file and index.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::Resource;
use ddon_client::enrich::{
    Enricher, Enrichment, NameKind, Named, STAGE_LIST, STAGE_NAMES, Translated, Translation,
    TranslationError, Unnamed, quest_names,
};
use ddon_client::gui_message::{GuiMessage, Package};
use ddon_client::stage_list::{Info, StageList, Stages};
use ddon_client::tbl2::types::List;
use ddon_client::{Layout, Text};
use rstest::rstest;
use serde::Serialize;
use std::collections::BTreeMap;

/// A record of the event parameters' shape: the struct and field names the rules name.
#[derive(Serialize)]
struct CEventParam {
    stage: u32,
    quest_id: i64,
    other_id: u32,
}

#[derive(Serialize)]
struct Records {
    records: Vec<CEventParam>,
}

fn messages(texts: &[&str]) -> Vec<u8> {
    GuiMessage::V10302(Package {
        language_id: 1,
        update_time: 0,
        package_name: Text::from("names"),
        indices: vec![],
        hash_table: None,
        messages: texts.iter().copied().map(Text::from).collect(),
    })
    .write(Layout::Pc)
    .expect("writes")
}

/// A client folder with stage 200 named by message 1, quest 1's message file, and a quest 2
/// whose file holds no message.
fn folder() -> BTreeMap<String, Vec<u8>> {
    let stages = StageList::V34(Stages {
        stages: List(vec![Info {
            stage_no: 200,
            message_id: 1,
            ..Info::default()
        }]),
    })
    .write(Layout::Pc)
    .expect("writes");
    BTreeMap::from([
        (STAGE_LIST.to_owned(), stages),
        (STAGE_NAMES.to_owned(), messages(&["", "Lestania"])),
        (quest_names(1), messages(&["The Arisen", "its summary"])),
        (quest_names(2), messages(&[])),
    ])
}

fn enrich(class: &str, records: &[(u32, i64)]) -> Enrichment {
    let files = folder();
    let enricher = Enricher::new(|path: &str| files.get(path).cloned(), None);
    let records = Records {
        records: records
            .iter()
            .map(|&(stage, quest_id)| CEventParam {
                stage,
                quest_id,
                other_id: 200,
            })
            .collect(),
    };
    enricher.enrich(class, &records, "data")
}

fn named(kind: NameKind, name: &str, gmd: String, message: u32) -> Named {
    Named {
        kind,
        name: Text::from(name),
        gmd,
        message,
        japanese: None,
        english: None,
    }
}

#[rstest]
#[case::a_stage_and_a_quest(
    "rEventParam",
    &[(200, 1)],
    &[
        ("data.records[0].quest_id", named(NameKind::Quest, "The Arisen", quest_names(1), 0)),
        ("data.records[0].stage", named(NameKind::Stage, "Lestania", STAGE_NAMES.to_owned(), 1)),
    ],
    &[]
)]
#[case::many_records(
    "rEventParam",
    &[(200, 1), (200, 1)],
    &[
        ("data.records[0].quest_id", named(NameKind::Quest, "The Arisen", quest_names(1), 0)),
        ("data.records[0].stage", named(NameKind::Stage, "Lestania", STAGE_NAMES.to_owned(), 1)),
        ("data.records[1].quest_id", named(NameKind::Quest, "The Arisen", quest_names(1), 0)),
        ("data.records[1].stage", named(NameKind::Stage, "Lestania", STAGE_NAMES.to_owned(), 1)),
    ],
    &[]
)]
#[case::no_record("rEventParam", &[], &[], &[])]
#[case::another_class("rItemList", &[(200, 1)], &[], &[])]
#[case::a_quest_with_no_file(
    "rEventParam",
    &[(200, 3)],
    &[("data.records[0].stage", named(NameKind::Stage, "Lestania", STAGE_NAMES.to_owned(), 1))],
    &[("data.records[0].quest_id", NameKind::Quest, 3)]
)]
#[case::a_quest_file_without_its_message(
    "rEventParam",
    &[(200, 2)],
    &[("data.records[0].stage", named(NameKind::Stage, "Lestania", STAGE_NAMES.to_owned(), 1))],
    &[("data.records[0].quest_id", NameKind::Quest, 2)]
)]
#[case::a_negative_id_and_a_stage_not_listed(
    "rEventParam",
    &[(0, -1)],
    &[],
    &[("data.records[0].stage", NameKind::Stage, 0), ("data.records[0].quest_id", NameKind::Quest, -1)]
)]
fn a_value_is_named_where_a_file_names_it(
    #[case] class: &str,
    #[case] records: &[(u32, i64)],
    #[case] expected: &[(&str, Named)],
    #[case] unnamed: &[(&str, NameKind, i128)],
) {
    let enrichment = enrich(class, records);
    let expected: BTreeMap<String, Named> = expected
        .iter()
        .map(|(path, named)| ((*path).to_owned(), named.clone()))
        .collect();
    assert_eq!(enrichment.named, expected);
    let unnamed: Vec<Unnamed> = unnamed
        .iter()
        .map(|&(path, kind, value)| Unnamed {
            kind,
            path: path.to_owned(),
            value,
        })
        .collect();
    assert_eq!(enrichment.unnamed, unnamed);
}

const HEADER: &str = "#Index,Key,MsgJp,MsgEn,GmdPath,ArcPath,ArcName,ReadIndex\n";

#[rstest]
#[case::one_row(
    "0,Q,竜,The Dragon,ui\\00_message\\quest_info\\q00000001_00.gmd,\\quest\\q00000001.arc,q00000001.arc,0\n",
    "quest/q00000001/ui/00_message/quest_info/q00000001_00.gmd",
    0,
    Some(("竜", "The Dragon"))
)]
#[case::a_text_over_lines(
    "1,,\"一行\n二行\",\"one, \"\"two\"\"\nthree\",ui\\a.gmd,\\ui\\x.arc,x.arc,4\n",
    "ui/x/ui/a.gmd",
    4,
    Some(("一行\n二行", "one, \"two\"\nthree"))
)]
#[case::another_case_in_the_path(
    "0,K,ja,en,UI\\A.gmd,\\UI\\X.ARC,X.ARC,2\n",
    "ui/x/ui/a.gmd",
    2,
    Some(("ja", "en"))
)]
#[case::another_index("0,K,ja,en,ui\\a.gmd,\\ui\\x.arc,x.arc,2\n", "ui/x/ui/a.gmd", 3, None)]
#[case::an_index_not_a_number(
    "0,K,ja,en,ui\\a.gmd,\\ui\\x.arc,x.arc,-\n",
    "ui/x/ui/a.gmd",
    0,
    None
)]
#[case::no_row("", "ui/x/ui/a.gmd", 0, None)]
fn a_translation_gives_a_message_s_text_by_file_and_index(
    #[case] rows: &str,
    #[case] path: &str,
    #[case] index: u32,
    #[case] expected: Option<(&str, &str)>,
) {
    let translation = Translation::read(format!("{HEADER}{rows}").as_bytes()).expect("reads");
    let expected = expected.map(|(japanese, english)| Translated {
        japanese: japanese.to_owned(),
        english: english.to_owned(),
    });
    assert_eq!(translation.text(path, index), expected.as_ref());
}

#[rstest]
#[case::no_index_column("MsgJp,MsgEn,GmdPath,ArcPath\n", TranslationError::Column("ReadIndex"))]
#[case::empty("", TranslationError::Column("MsgJp"))]
fn a_translation_without_its_columns_is_refused(
    #[case] csv: &str,
    #[case] expected: TranslationError,
) {
    assert_eq!(Translation::read(csv.as_bytes()), Err(expected));
}
