//! Tests for Season 2 enrichment paths, GMD key lookup, StageId table, rMsgSet serial helpers,
//! and cross-field `(job_id, skill_no)` skill enrichment.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::Resource;
use ddon_client::enrich::{
    CLAN_FURNITURE_LAYOUT_NAME, EVENT_NAME, Enricher, FURNITURE_LAYOUT_NAMES, JOB_NAMES, NameKind,
    PARAMETER, PARAMETER_GUI_CMN, STAGE_LIST, STAGE_NAMES, custom_skill_names_for_job,
    normal_skill_names_for_job,
};
use ddon_client::gui_message::{GuiMessage, Index, Package};
use ddon_client::item_list::{ItemList, ItemParam, Items, Param};
use ddon_client::msg_set::{Groups, MsgData, MsgGroup, MsgSet, Slot};
use ddon_client::stage_list::{Info, StageList, Stages};
use ddon_client::tbl2::types::{Bool, List};
use ddon_client::{Layout, Text};
use rstest::rstest;
use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};
use std::collections::BTreeMap;

struct Record {
    shape: &'static str,
    field: &'static str,
    value: i64,
}

impl Serialize for Record {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut record = serializer.serialize_struct(self.shape, 1)?;
        record.serialize_field(self.field, &self.value)?;
        record.end()
    }
}

fn keyed_gmd(texts: &[&str], keys: &[(&str, u32)]) -> Vec<u8> {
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

#[test]
fn furniture_layout_falls_back_to_clan_furniture_layout_name() {
    let files = BTreeMap::from([
        (
            FURNITURE_LAYOUT_NAMES.to_owned(),
            keyed_gmd(&["Table Type"], &[("FURNITURE_LAYOUT_NAME_1", 0)]),
        ),
        (
            CLAN_FURNITURE_LAYOUT_NAME.to_owned(),
            keyed_gmd(&["", "Clan Banner"], &[("CLAN_FURNITURE_LAYOUT_NAME_2", 1)]),
        ),
    ]);
    let enricher = Enricher::new(|path: &str| files.get(path).cloned(), None);
    let records = vec![
        Record {
            shape: "CFurnitureLayout",
            field: "gmd_idx",
            value: 0,
        },
        Record {
            shape: "CFurnitureLayout",
            field: "gmd_idx",
            value: 1,
        },
    ];
    let enrichment = enricher.enrich("rFurnitureLayout", &records, "data");
    let first = enrichment.named.get("data[0].gmd_idx").expect("first");
    assert_eq!(first.name, Text::from("Table Type"));
    assert_eq!(first.gmd.as_deref(), Some(FURNITURE_LAYOUT_NAMES));
    assert_eq!(first.key, Some(Text::from("FURNITURE_LAYOUT_NAME_1")));

    let second = enrichment.named.get("data[1].gmd_idx").expect("second");
    assert_eq!(second.name, Text::from("Clan Banner"));
    assert_eq!(second.gmd.as_deref(), Some(CLAN_FURNITURE_LAYOUT_NAME));
    assert_eq!(second.key, Some(Text::from("CLAN_FURNITURE_LAYOUT_NAME_2")));
}

#[rstest]
#[case::menu_cmn(PARAMETER, "Physical Attack")]
#[case::gui_cmn(PARAMETER_GUI_CMN, "Magick Attack")]
fn parameter_name_resolves_menu_and_gui_cmn_paths(#[case] path: &str, #[case] expected: &str) {
    let files = BTreeMap::from([(
        path.to_owned(),
        keyed_gmd(&["", expected], &[("param_key_1", 1)]),
    )]);
    let enricher = Enricher::new(|p: &str| files.get(p).cloned(), None);
    let msg = enricher.parameter_name(1).expect("parameter message");
    assert_eq!(msg.text, Text::from(expected));
    assert_eq!(msg.key, Some(Text::from("param_key_1")));
    assert_eq!(
        enricher.message_key(path, 1),
        Some(Text::from("param_key_1"))
    );
    assert_eq!(enricher.message_key(path, 99), None);

    let via_kind = enricher
        .message(NameKind::Parameter, 1)
        .expect("via NameKind::Parameter");
    assert_eq!(via_kind.text, Text::from(expected));
}

#[test]
fn event_name_resolves_by_stem_and_by_id() {
    let files = BTreeMap::from([(
        EVENT_NAME.to_owned(),
        keyed_gmd(
            &["Arrival at Lestania", "Dragon Battle"],
            &[("EVENT_NAME_ st0100ev010", 0), ("EVENT_NAME_5", 1)],
        ),
    )]);
    let enricher = Enricher::new(|p: &str| files.get(p).cloned(), None);
    let by_path = enricher
        .event_name("event\\st0100\\ev010\\fsm\\st0100ev010")
        .expect("event by path");
    assert_eq!(by_path.text, Text::from("Arrival at Lestania"));
    let by_id = enricher.message(NameKind::Event, 5).expect("event by id");
    assert_eq!(by_id.text, Text::from("Dragon Battle"));
}

#[test]
fn stage_id_resolves_distinct_from_stage_no() {
    let slt = StageList::V34(Stages {
        stages: List(vec![Info {
            stage_no: 200,
            message_id: 1,
            ..Info::default()
        }]),
    })
    .write(Layout::Pc)
    .expect("writes");
    let gmd = keyed_gmd(&["", "Lestania"], &[("STAGE_NAME_2", 1)]);
    let files = BTreeMap::from([(STAGE_LIST.to_owned(), slt), (STAGE_NAMES.to_owned(), gmd)]);
    let enricher = Enricher::new(|p: &str| files.get(p).cloned(), None);

    let by_no = enricher.message(NameKind::Stage, 200).expect("stage_no");
    assert_eq!(by_no.text, Text::from("Lestania"));
    assert_eq!(by_no.key, Some(Text::from("STAGE_NAME_2")));

    let by_id = enricher.message(NameKind::StageId, 2).expect("stage_id");
    assert_eq!(by_id.text, Text::from("Lestania"));
    assert_eq!(by_id.index, 1);
    assert!(enricher.message(NameKind::StageId, 200).is_none());
}

#[test]
fn msg_set_group_and_message_serial_helpers_resolve_messages() {
    let mss_path = "npc/n1313/ui/00_message/npc/base/n1313.mss";
    let gmd_path = "npc/n1313/ui/00_message/npc/base/n1313.gmd";
    let mss = MsgSet::V3(Groups {
        groups: vec![
            Slot(None),
            Slot(Some(MsgGroup {
                group_serial: 13816,
                npc_id: 1313,
                group_name_serial: 0,
                group_type: 41,
                name_disp_off: Bool(false),
                messages: vec![
                    Slot(Some(MsgData {
                        msg_serial: 254_852,
                        gmd_index: 0,
                        msg_type: 0,
                        jump_group_serial: 0,
                        disp_type: 0,
                        disp_time: 0,
                        set_motion: 0,
                        voice_req_no: -1,
                        talk_face_type: 0,
                    })),
                    Slot(None),
                    Slot(Some(MsgData {
                        msg_serial: 254_853,
                        gmd_index: 1,
                        msg_type: 0,
                        jump_group_serial: 0,
                        disp_type: 0,
                        disp_time: 0,
                        set_motion: 0,
                        voice_req_no: -1,
                        talk_face_type: 0,
                    })),
                ],
            })),
        ],
    })
    .write(Layout::Pc)
    .expect("writes");
    let gmd = keyed_gmd(&["First line", "Second line"], &[]);
    let files = BTreeMap::from([(mss_path.to_owned(), mss), (gmd_path.to_owned(), gmd)]);
    let enricher = Enricher::new(|p: &str| files.get(p).cloned(), None);

    let group = enricher.msg_group(mss_path, 13816).expect("group");
    assert_eq!(group.len(), 2);
    assert_eq!(group[0].text, Text::from("First line"));
    assert_eq!(group[1].text, Text::from("Second line"));
    assert!(enricher.msg_group(mss_path, 99999).is_none());

    let single = enricher.msg_serial(mss_path, 254_853).expect("serial");
    assert_eq!(single.text, Text::from("Second line"));
    assert_eq!(single.index, 1);
    assert!(enricher.msg_serial(mss_path, 1).is_none());
}

fn skill_files() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        (JOB_NAMES.to_owned(), keyed_gmd(&["None", "Fighter"], &[])),
        (
            normal_skill_names_for_job(1),
            keyed_gmd(&["Guard Break"], &[("NORMAL_SKILL_NAME_01_13", 0)]),
        ),
        (
            custom_skill_names_for_job(1),
            keyed_gmd(&["Blink Strike"], &[("CUSTOM_SKILL_NAME_01_8", 0)]),
        ),
    ])
}

#[test]
fn skill_name_helper_resolves_normal_and_custom_skills() {
    let files = skill_files();
    let enricher = Enricher::new(|p: &str| files.get(p).cloned(), None);

    let normal = enricher.skill_name(1, 13).expect("normal skill");
    assert_eq!(normal.text, Text::from("Guard Break"));
    let custom = enricher.skill_name(1, 8).expect("custom skill");
    assert_eq!(custom.text, Text::from("Blink Strike"));
    assert!(enricher.skill_name(1, 999).is_none());
}

#[test]
fn item_list_skill_learn_enriches_job_and_skill_cross_fields() {
    let files = skill_files();
    let enricher = Enricher::new(|p: &str| files.get(p).cloned(), None);

    let items = ItemList::V58(Items {
        items: vec![ItemParam {
            item_id: 1,
            name_id: 0,
            category2: 0,
            price: 0,
            sort_no: 0,
            name_sort_no: 0,
            attack_status: 0,
            is_use_job: 0,
            flag: 0,
            icon_no: 0,
            is_use_lv: 0,
            category: 1,
            stack_max: 1,
            rank: 1,
            grade: 0,
            icon_col_no: 0,
            params: List(vec![
                Param {
                    kind_type: 1,
                    param1: 200,
                    param2: 0,
                    param3: 0,
                },
                Param {
                    kind_type: 130,
                    param1: 1,
                    param2: 13,
                    param3: 0,
                },
                Param {
                    kind_type: 130,
                    param1: 1,
                    param2: 8,
                    param3: 0,
                },
            ]),
            vs_enemy: List(vec![]),
            weapon: None,
            protector: None,
        }],
    });
    let enrichment = enricher.enrich("rItemList", &items, "data");
    // kind_type == 1 (`HP_RECOVER`) must not be treated as (job_id, skill_no).
    assert!(
        !enrichment
            .named
            .contains_key("data.V58.items[0].params[0].param1")
    );
    assert!(
        !enrichment
            .named
            .contains_key("data.V58.items[0].params[0].param2")
    );

    let job = enrichment
        .named
        .get("data.V58.items[0].params[1].param1")
        .expect("param1 job");
    assert_eq!(job.kind, NameKind::Job);
    assert_eq!(job.name, Text::from("Fighter"));

    let skill1 = enrichment
        .named
        .get("data.V58.items[0].params[1].param2")
        .expect("param2 normal skill");
    assert_eq!(skill1.kind, NameKind::Skill);
    assert_eq!(skill1.name, Text::from("Guard Break"));
    assert_eq!(skill1.key, Some(Text::from("NORMAL_SKILL_NAME_01_13")));

    let skill2 = enrichment
        .named
        .get("data.V58.items[0].params[2].param2")
        .expect("param2 custom skill");
    assert_eq!(skill2.kind, NameKind::Skill);
    assert_eq!(skill2.name, Text::from("Blink Strike"));
    assert_eq!(skill2.key, Some(Text::from("CUSTOM_SKILL_NAME_01_8")));
}
