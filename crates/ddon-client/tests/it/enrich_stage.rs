//! A layout's stage and area from its path, and the stages a warp or an AI FSM names, each
//! named with its area, through the enricher's public entry.

use crate::enrich::{Record, extra_tables};
use ddon_client::enrich::{Enricher, Enrichment, NameKind, Unnamed};
use rstest::rstest;

#[rstest]
#[case::a_warp_s_destination_stage("rLayout", "OmWarp", "stage_no")]
#[case::an_fsm_s_layout_stage("rAIFSM", "cFSMOrderParamSetLayout", "mStageNo")]
fn a_destination_stage_is_named_with_its_area(
    #[case] class: &str,
    #[case] shape: &'static str,
    #[case] field: &'static str,
) {
    let files = extra_tables();
    let enricher = Enricher::new(|path: &str| files.get(path).cloned(), None);
    let records = vec![
        Record {
            shape,
            field,
            value: 100,
        },
        Record {
            shape,
            field,
            value: 999,
        },
    ];
    let enrichment = enricher.enrich(class, &records, "data");
    let names: Vec<(&str, &str)> = enrichment
        .named
        .iter()
        .map(|(place, named)| {
            (
                place.as_str(),
                std::str::from_utf8(named.name.as_bytes()).unwrap_or(""),
            )
        })
        .collect();
    assert_eq!(
        names,
        [
            (format!("data[0].{field}").as_str(), "Hidell Catacombs"),
            (format!("data[0].{field}.area").as_str(), "Hidell Plains"),
        ]
    );
    assert_eq!(
        enrichment.unnamed,
        vec![Unnamed {
            kind: NameKind::Stage,
            path: format!("data[1].{field}"),
            value: 999,
        }]
    );
}

#[test]
fn a_warp_s_empty_destination_slots_are_left_alone() {
    let files = extra_tables();
    let enricher = Enricher::new(|path: &str| files.get(path).cloned(), None);
    let records: Vec<Record> = ["stage_no", "quest_no", "spot_id"]
        .into_iter()
        .map(|field| Record {
            shape: "OmWarp",
            field,
            value: 0,
        })
        .collect();
    assert_eq!(
        enricher.enrich("rLayout", &records, "data"),
        Enrichment::default()
    );
}

#[rstest]
#[case::a_layout_of_a_stage_with_an_area(
    "rLayout",
    Some("stage/st0100/lot/st0100_00m00n/scr/st0100/etc/st0100_00m00n_p23.lot"),
    vec![("stage", 100, Some("Hidell Catacombs")), ("area", 1, Some("Hidell Plains"))],
    vec![]
)]
#[case::a_layout_group_of_an_unlisted_stage(
    "rLayoutGroupParamList",
    Some("stage/st0999/st0999/scr/st0999/etc/st0999_s.gpl"),
    vec![("stage", 999, None)],
    vec![("stage", 999)]
)]
#[case::a_layout_of_no_stage_folder("rLayout", Some("quest/q00000005/lot/q5.lot"), vec![], vec![])]
#[case::a_layout_with_no_path("rLayout", None, vec![], vec![])]
#[case::another_class_s_stage_path(
    "rStageInfo",
    Some("stage/st0100/st0100/scr/st0100/etc/st0100.sti"),
    vec![],
    vec![]
)]
fn a_stage_file_s_stage_and_area_come_from_its_path(
    #[case] class: &str,
    #[case] file: Option<&str>,
    #[case] expected: Vec<(&str, i64, Option<&str>)>,
    #[case] unnamed: Vec<(&str, i128)>,
) {
    let files = extra_tables();
    let enricher = Enricher::new(|path: &str| files.get(path).cloned(), None);
    let records: Vec<Record> = vec![];
    let enrichment = enricher.enrich_file(class, file, &records, "data");
    let values: Vec<(&str, i64, Option<&str>)> = enrichment
        .file
        .iter()
        .map(|value| {
            (
                value.key,
                value.value,
                value
                    .name
                    .as_ref()
                    .map(|named| std::str::from_utf8(named.name.as_bytes()).unwrap_or("")),
            )
        })
        .collect();
    assert_eq!(values, expected);
    let left: Vec<(&str, i128)> = enrichment
        .unnamed
        .iter()
        .map(|value| (value.path.as_str(), value.value))
        .collect();
    assert_eq!(left, unnamed);
}
