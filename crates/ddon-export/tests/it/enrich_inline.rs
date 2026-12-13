//! A document exported to be read: each name an enricher placing its names inline gives a value
//! is written beside the value's field in the same record (an enum value's enumerator, a flag
//! set's enumerators as a list, a message's text, an item's name and description, a stage's
//! name), each `null` field is left out, a name whose field the record already has or whose
//! place is no field is refused, and the import refuses the document, naming `--enrich`.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::Resource;
use ddon_client::document::{Enrich, Enriched, Inline, Placement};
use ddon_client::enrich::{
    ACHIEVEMENT_INFO, ACHIEVEMENT_NAMES, AREA_NAMES, AREA_STAGES, Enricher, ITEM_INFO, ITEM_LIST,
    ITEM_NAMES, STAGE_LIST, STAGE_NAMES, Translation,
};
use ddon_client::framed::{AreaInfoStage, AreaInfoStageV2, RAreaInfoStageCAreaInfoStage};
use ddon_client::gui_message::{GuiMessage, Index, Package};
use ddon_client::item_list::{ItemList, ItemParam, Items, Param};
use ddon_client::layout_group::{GroupList, LayoutGroupParamList};
use ddon_client::msg_set::{Groups, MsgData, MsgGroup, MsgSet, Slot};
use ddon_client::quest_text::{QuestText, TextData, Texts};
use ddon_client::stage_list::{Info, StageList, Stages};
use ddon_client::tbl2::types::{List, Tbl2Body};
use ddon_client::tbl2::{
    Achievement, AcquirementNormalSkillData, CAchievementData, RAcquirementCNormalSkillData,
};
use ddon_client::{ClientBuild, Layout, Platform, Text, catalog};
use ddon_export::document::{self, ClientEnricher, DocumentError, TextForm, Views};
use rstest::rstest;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The build the synthetic files are of: the Windows client, no number.
const PC: ClientBuild = ClientBuild {
    platform: Platform::Pc,
    number: None,
};

/// A message file holding `messages`.
fn messages(messages: &[&str]) -> Vec<u8> {
    GuiMessage::V10302(Package {
        language_id: 1,
        update_time: 0,
        package_name: Text::from("names"),
        indices: vec![],
        hash_table: None,
        messages: messages.iter().copied().map(Text::from).collect(),
    })
    .write(Layout::Pc)
    .expect("writes")
}

/// An item list of one usable item: id 34, named by message 0, flags 5 (sell, unusable in the
/// lobby), category 1 (a usable item), one parameter of kind 1 (HP recovery).
fn item_list() -> Vec<u8> {
    let item = ItemParam {
        item_id: 34,
        name_id: 0,
        category2: 1,
        price: 7,
        sort_no: 1,
        name_sort_no: 4215,
        attack_status: 0,
        is_use_job: 0,
        flag: 5,
        icon_no: 427,
        is_use_lv: 0,
        category: 1,
        stack_max: 10,
        rank: 1,
        grade: 0,
        icon_col_no: 1,
        params: List(vec![Param {
            kind_type: 1,
            param1: 200,
            param2: 0,
            param3: 0,
        }]),
        vs_enemy: List(vec![]),
        weapon: None,
        protector: None,
    };
    ItemList::V58(Items { items: vec![item] })
        .write(Layout::Pc)
        .expect("writes")
}

/// A stage list of stage 200, named by message 1.
fn stage_list() -> Vec<u8> {
    StageList::V34(Stages {
        stages: List(vec![Info {
            stage_no: 200,
            message_id: 1,
            ..Info::default()
        }]),
    })
    .write(Layout::Pc)
    .expect("writes")
}

/// A client folder of the item list, the stage list and their message files, its names placed
/// inline.
fn enricher(translation: Option<Translation>) -> ClientEnricher {
    let files = BTreeMap::from([
        (ITEM_LIST.to_owned(), item_list()),
        (ITEM_NAMES.to_owned(), messages(&["Healing Potion"])),
        (ITEM_INFO.to_owned(), messages(&["Recovers health."])),
        (STAGE_LIST.to_owned(), stage_list()),
        (STAGE_NAMES.to_owned(), messages(&["", "Lestania"])),
    ]);
    let read: ddon_export::document::ClientReader = Box::new(move |path| files.get(path).cloned());
    Enricher::new(read, translation).with_placement(Placement::Inline)
}

/// The document of `bytes`, a file of `class`, through `views`, in `form`.
fn exported<E: Enrich>(
    class: &str,
    bytes: &[u8],
    form: TextForm,
    views: &ddon_client::document::Views<'_, E>,
) -> Result<Vec<u8>, DocumentError> {
    let format = catalog::by_class(class).expect("a class the schema reads");
    ddon_client::document::export_viewed(format, bytes, PC, form, "s.pixels", views)
        .map(|exported| exported.document)
}

/// The views naming values through `enricher`.
const fn named(enricher: &ClientEnricher) -> Views<'_> {
    Views {
        effect: None,
        enricher: Some(enricher),
        file: None,
    }
}

/// The record of the item list's first item, and its text.
fn first_item(views: &Views<'_>) -> (Value, String) {
    let text = String::from_utf8(
        exported("rItemList", &item_list(), TextForm::Json, views).expect("exports"),
    )
    .expect("UTF-8");
    let document: Value = serde_json::from_str(&text).expect("JSON");
    let item = document["data"]["class"]["item_list"]["V58"]["items"][0].clone();
    (item, text)
}

#[rstest]
#[case::an_item_s_name("item_id_name", json!("Healing Potion"))]
#[case::an_item_s_description("item_id_description", json!("Recovers health."))]
#[case::a_message_s_text("name_id_text", json!("Healing Potion"))]
#[case::an_enum_value("category_name", json!("CATEGORY_USE_ITEM"))]
#[case::a_flag_set("flag_names", json!(["FLAG_TYPE_SELL", "FLAG_TYPE_UNUSE_LOBBY"]))]
#[case::a_value_in_a_list_s_record("params", json!([{
    "kind_type": 1, "kind_type_name": "HP_RECOVER", "param1": 200, "param2": 0, "param3": 0
}]))]
#[case::a_raw_value_kept("flag", json!(5))]
fn each_name_is_a_field_beside_its_value(#[case] field: &str, #[case] expected: Value) {
    let enricher = enricher(None);
    let (item, _) = first_item(&named(&enricher));
    assert_eq!(item[field], expected, "{item}");
}

#[test]
fn a_name_follows_the_field_it_explains() {
    let enricher = enricher(None);
    let (_, text) = first_item(&named(&enricher));
    let order = [
        "\"item_id\"",
        "\"item_id_name\"",
        "\"item_id_description\"",
        "\"name_id\"",
        "\"name_id_text\"",
        "\"category2\"",
    ];
    let places: Vec<Option<usize>> = order.iter().map(|key| text.find(key)).collect();
    assert!(places.iter().all(Option::is_some), "{places:?}");
    assert!(places.is_sorted(), "{places:?}");
}

#[rstest]
#[case::inline(Some(Placement::Inline), &["vs_enemy"][..], &["weapon", "protector"][..])]
#[case::keyed(Some(Placement::Keyed), &["vs_enemy", "weapon", "protector"][..], &[][..])]
#[case::plain(None, &["vs_enemy", "weapon", "protector"][..], &[][..])]
fn a_null_field_is_left_out_only_inline(
    #[case] placement: Option<Placement>,
    #[case] present: &[&str],
    #[case] absent: &[&str],
) {
    let enricher = enricher(None).with_placement(placement.unwrap_or(Placement::Keyed));
    let views = match placement {
        Some(_) => named(&enricher),
        None => Views::default(),
    };
    let (item, _) = first_item(&views);
    let fields = item.as_object().expect("a record");
    for field in present {
        assert!(fields.contains_key(*field), "{field} in {item}");
    }
    for field in absent {
        assert!(!fields.contains_key(*field), "{field} in {item}");
    }
}

#[test]
fn a_stage_number_is_named_with_the_translation_beside() {
    let csv = "#Index,Key,MsgJp,MsgEn,GmdPath,ArcPath,ArcName,ReadIndex\n\
        0,STAGE_NAME_1,\"レスタニア\",Lestania,ui\\00_message\\common\\stage_list.gmd,\\ui\\gui_cmn.arc,gui_cmn.arc,1\n";
    let translation = Translation::read(csv.as_bytes()).expect("reads");
    let enricher = enricher(Some(translation));
    let document: Value = serde_json::from_slice(
        &exported(
            "rStageList",
            &stage_list(),
            TextForm::Json,
            &named(&enricher),
        )
        .expect("exports"),
    )
    .expect("JSON");
    let stage = &document["data"]["class"]["stage_list"]["V34"]["stages"][0];
    assert_eq!(
        (
            &stage["stage_no_name"],
            &stage["stage_no_name_japanese"],
            &stage["stage_no_name_english"],
        ),
        (&json!("Lestania"), &json!("レスタニア"), &json!("Lestania")),
        "{stage}"
    );
    assert!(document.get("enriched") == Some(&json!(true)), "{document}");
}

#[rstest]
#[case::json(TextForm::Json)]
#[case::yaml(TextForm::Yaml)]
fn the_import_refuses_an_inline_document_naming_enrich(#[case] form: TextForm) {
    let enricher = enricher(None);
    let document = exported("rItemList", &item_list(), form, &named(&enricher)).expect("exports");
    let refused = document::import(&document, form, None, |_| {
        Err(std::io::Error::other("no pixels"))
    });
    let error = refused.err().map_or_default(|error| error.to_string());
    assert!(error.contains("--enrich"), "{error}");
}

/// A name that writes one field of its own key, its value the field it explains.
#[derive(Serialize, schemars::JsonSchema)]
struct Beside(String);

impl Inline for Beside {
    fn fields(&self, key: &str) -> Vec<(String, Value)> {
        vec![(self.0.clone(), Value::from(key))]
    }
}

/// An enricher giving each place its field, inline.
struct Fixed(&'static [(&'static str, &'static str)]);

impl Enrich for Fixed {
    type Named = Beside;
    type Unnamed = ();

    fn placement(&self) -> Placement {
        Placement::Inline
    }

    fn enrich<T: Serialize + ?Sized>(
        &self,
        _class: &str,
        _file: Option<&str>,
        _data: &T,
        _root: &str,
    ) -> Enriched<Beside, ()> {
        Enriched {
            named: self
                .0
                .iter()
                .map(|&(place, field)| (place.to_owned(), Beside(field.to_owned())))
                .collect(),
            file: Vec::new(),
            unnamed: Vec::new(),
        }
    }
}

const STAGE_NO: &str = "data.class.stage_list.V34.stages[0].stage_no";

#[rstest]
#[case::a_new_field(&[(STAGE_NO, "stage_no_meaning")], Ok("stage_no_meaning"))]
#[case::a_field_the_record_has(&[(STAGE_NO, "message_id")], Err("message_id"))]
#[case::a_field_another_name_wrote(
    &[(STAGE_NO, "twice"), ("data.class.stage_list.V34.stages[0].stage_type", "twice")],
    Err("twice")
)]
#[case::a_place_that_is_no_field(&[("data.class.stage_list.V34.nowhere", "x")], Err("nowhere"))]
fn a_name_s_field_is_new_and_its_place_a_field(
    #[case] names: &'static [(&'static str, &'static str)],
    #[case] expected: Result<&str, &str>,
) {
    let fixed = Fixed(names);
    let views = ddon_client::document::Views {
        effect: None,
        enricher: Some(&fixed),
        file: None,
    };
    let result = exported("rStageList", &stage_list(), TextForm::Json, &views);
    match expected {
        Ok(field) => {
            let document: Value = serde_json::from_slice(&result.expect("exports")).expect("JSON");
            let stage = &document["data"]["class"]["stage_list"]["V34"]["stages"][0];
            assert_eq!(stage[field], json!("stage_no"), "{stage}");
        }
        Err(named) => {
            let error = result.err().map_or_default(|error| error.to_string());
            assert!(error.contains(named), "{error}");
        }
    }
}

/// An empty layout group file.
fn layout_group() -> Vec<u8> {
    LayoutGroupParamList::V64(GroupList {
        group_list: List(vec![]),
        groups: vec![],
    })
    .write(Layout::Pc)
    .expect("writes")
}

/// The enricher of [`enricher`]'s folder with stage 200's area, area 3, named by its key.
fn enricher_with_areas(translation: Option<Translation>) -> ClientEnricher {
    let files = BTreeMap::from([
        (STAGE_LIST.to_owned(), stage_list()),
        (STAGE_NAMES.to_owned(), messages(&["", "Lestania"])),
        (
            AREA_STAGES.to_owned(),
            AreaInfoStage::V2(Box::new(AreaInfoStageV2 {
                area_info_stage: List(vec![RAreaInfoStageCAreaInfoStage {
                    stage_no: 200,
                    area_id: 3,
                }]),
            }))
            .write(Layout::Pc)
            .expect("writes"),
        ),
        (
            AREA_NAMES.to_owned(),
            GuiMessage::V10302(Package {
                language_id: 1,
                update_time: 0,
                package_name: Text::from("areas"),
                indices: vec![Index {
                    index: 0,
                    same_hash_different_name: None,
                    hash_a: None,
                    hash_b: None,
                    name: Text::from("AREA_NAME_3"),
                    link: None,
                }],
                hash_table: None,
                messages: vec![Text::from("Mysree Forest")],
            })
            .write(Layout::Pc)
            .expect("writes"),
        ),
    ]);
    let read: ddon_export::document::ClientReader = Box::new(move |path| files.get(path).cloned());
    Enricher::new(read, translation).with_placement(Placement::Inline)
}

#[rstest]
#[case::a_named_stage_and_area(
    Some("stage/st0200/st0200/scr/st0200/etc/st0200_s.gpl"),
    json!({"stage": 200, "_stage_name": "Lestania", "_stage_name_japanese": "レスタニア",
           "_stage_name_english": "Lestania", "area": 3, "_area_name": "Mysree Forest"})
)]
#[case::an_unlisted_stage(
    Some("stage/st0201/st0201/scr/st0201/etc/st0201_s.gpl"),
    json!({"stage": 201})
)]
#[case::no_stage_in_the_path(Some("quest/q00000005/etc/q5.gpl"), json!({}))]
#[case::no_path(None, json!({}))]
fn a_layout_group_s_stage_is_written_before_its_values(
    #[case] file: Option<&str>,
    #[case] expected: Value,
) {
    let csv = "#Index,Key,MsgJp,MsgEn,GmdPath,ArcPath,ArcName,ReadIndex\n\
        1,STAGE_NAME_1,\"レスタニア\",Lestania,ui\\00_message\\common\\stage_list.gmd,\\ui\\gui_cmn.arc,gui_cmn.arc,1\n";
    let translation = Translation::read(csv.as_bytes()).expect("reads");
    let enricher = enricher_with_areas(Some(translation));
    let views = Views {
        effect: None,
        enricher: Some(&enricher),
        file,
    };
    let text = String::from_utf8(
        exported(
            "rLayoutGroupParamList",
            &layout_group(),
            TextForm::Json,
            &views,
        )
        .expect("exports"),
    )
    .expect("UTF-8");
    let document: Value = serde_json::from_str(&text).expect("JSON");
    let top: serde_json::Map<String, Value> = document
        .as_object()
        .expect("an object")
        .iter()
        .filter(|(key, _)| {
            key.as_str() == "stage" || key.as_str() == "area" || key.starts_with('_')
        })
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    assert_eq!(Value::Object(top), expected, "{text}");
    let has_file_values = !expected.as_object().expect("an object").is_empty();
    assert_eq!(
        document.get("enriched") == Some(&json!(true)),
        has_file_values,
        "{text}"
    );
    let data = text.find("\"data\"").expect("the values");
    assert!(
        ["\"stage\"", "\"_stage_name\"", "\"area\""]
            .iter()
            .filter_map(|key| text.find(key))
            .all(|at| at < data),
        "{text}"
    );
}

#[rstest]
#[case::json(TextForm::Json)]
#[case::yaml(TextForm::Yaml)]
fn zero_name_inline_export_omits_enriched_and_round_trips(#[case] form: TextForm) {
    let empty = Fixed(&[]);
    let views = ddon_client::document::Views {
        effect: None,
        enricher: Some(&empty),
        file: None,
    };
    let bytes = item_list();
    let zero_doc = exported("rItemList", &bytes, form, &views).expect("exports");
    let text = String::from_utf8(zero_doc.clone()).expect("UTF-8");
    assert!(!text.contains("enriched"), "{text}");

    let imported = document::import(&zero_doc, form, None, |_| {
        Err(std::io::Error::other("no pixels"))
    })
    .expect("zero-name document round-trips");
    assert_eq!(imported.bytes, bytes);

    let one_name = Fixed(&[("data.class.item_list.V58.items[0].item_id", "item_id_note")]);
    let named_views = ddon_client::document::Views {
        effect: None,
        enricher: Some(&one_name),
        file: None,
    };
    let named_doc = exported("rItemList", &bytes, form, &named_views).expect("exports");
    let named_text = String::from_utf8(named_doc.clone()).expect("UTF-8");
    assert!(named_text.contains("enriched"), "{named_text}");
    let refused = document::import(&named_doc, form, None, |_| {
        Err(std::io::Error::other("no pixels"))
    });
    assert!(
        refused
            .err()
            .is_some_and(|err| err.to_string().contains("--enrich"))
    );
}

#[test]
fn item_description_carries_japanese_and_english_after_description() {
    let csv = "#Index,Key,MsgJp,MsgEn,GmdPath,ArcPath,ArcName,ReadIndex\n\
        0,ITEM_NAME_0,回復薬,Healing Potion,ui\\00_message\\common\\item_name.gmd,\\ui\\gui_cmn.arc,gui_cmn.arc,0\n\
        0,ITEM_INFO_0,体力を回復する。,Recovers health.,ui\\00_message\\common\\item_info.gmd,\\ui\\item_info.arc,item_info.arc,0\n";
    let translation = Translation::read(csv.as_bytes()).expect("reads");
    let enricher = enricher(Some(translation));
    let (item, text) = first_item(&named(&enricher));
    assert_eq!(item["item_id_name"], json!("Healing Potion"));
    assert_eq!(item["item_id_name_japanese"], json!("回復薬"));
    assert_eq!(item["item_id_name_english"], json!("Healing Potion"));
    assert_eq!(item["item_id_description"], json!("Recovers health."));
    assert_eq!(
        item["item_id_description_japanese"],
        json!("体力を回復する。")
    );
    assert_eq!(
        item["item_id_description_english"],
        json!("Recovers health.")
    );
    let order = [
        "\"item_id\"",
        "\"item_id_name\"",
        "\"item_id_name_japanese\"",
        "\"item_id_name_english\"",
        "\"item_id_description\"",
        "\"item_id_description_japanese\"",
        "\"item_id_description_english\"",
    ];
    let places: Vec<Option<usize>> = order.iter().map(|key| text.find(key)).collect();
    assert!(places.iter().all(Option::is_some), "{places:?}");
    assert!(places.is_sorted(), "{places:?}");
}

fn translation_fixture_enricher() -> ClientEnricher {
    let normal_skill_name = "ui/gui_cmn/ui/00_message/skill/normal_skill_name_01.gmd";
    let normal_skill_info =
        "skill/normal_skill_data_01/ui/00_message/skill/normal_skill_info_01.gmd";
    let normal_skill_cmd =
        "skill/normal_skill_data_01/ui/00_message/skill/normal_skill_command_01.gmd";
    let mss_gmd = "npc/n0001/ui/00_message/talk.gmd";
    let qtd_gmd = "quest/q00000001/ui/00_message/quest_info/q00000001_00.gmd";
    let files = BTreeMap::from([
        (ACHIEVEMENT_NAMES.to_owned(), messages(&["First Step"])),
        (ACHIEVEMENT_INFO.to_owned(), messages(&["Clear quest 1."])),
        (normal_skill_name.to_owned(), messages(&["Slash"])),
        (
            normal_skill_info.to_owned(),
            messages(&["Swift sword slash."]),
        ),
        (normal_skill_cmd.to_owned(), messages(&["Press attack."])),
        (mss_gmd.to_owned(), messages(&["Hello!"])),
        (qtd_gmd.to_owned(), messages(&["Defeat the dragon."])),
    ]);
    let csv = "#Index,Key,MsgJp,MsgEn,GmdPath,ArcPath,ArcName,ReadIndex\n\
        0,ACH_0,最初の一歩,First Step,ui\\00_message\\achievement\\achievement_name.gmd,\\ui\\gui_cmn.arc,gui_cmn.arc,0\n\
        0,ACHI_0,クエスト1をクリア,Clear quest 1.,ui\\00_message\\achievement\\achievement_info.gmd,\\ui\\uGUIAchievement.arc,uGUIAchievement.arc,0\n\
        0,SKN_0,斬撃,Slash,ui\\00_message\\skill\\normal_skill_name_01.gmd,\\ui\\gui_cmn.arc,gui_cmn.arc,0\n\
        0,SKI_0,素早い剣撃。,Swift sword slash.,ui\\00_message\\skill\\normal_skill_info_01.gmd,\\skill\\normal_skill_data_01.arc,normal_skill_data_01.arc,0\n\
        0,SKC_0,攻撃ボタン,Press attack.,ui\\00_message\\skill\\normal_skill_command_01.gmd,\\skill\\normal_skill_data_01.arc,normal_skill_data_01.arc,0\n\
        0,K0,一つ目,First,ui\\00_message\\common\\sample.gmd,\\ui\\gui_cmn.arc,gui_cmn.arc,0\n\
        2,K2,三つ目,Third,ui\\00_message\\common\\sample.gmd,\\ui\\gui_cmn.arc,gui_cmn.arc,2\n\
        0,T0,こんにちは！,Hello!,ui\\00_message\\talk.gmd,\\npc\\n0001.arc,n0001.arc,0\n\
        0,Q0,竜を倒せ。,Defeat the dragon.,ui\\00_message\\quest_info\\q00000001_00.gmd,\\quest\\q00000001.arc,q00000001.arc,0\n";
    let translation = Translation::read(csv.as_bytes()).expect("reads");
    let read: ddon_export::document::ClientReader = Box::new(move |path| files.get(path).cloned());
    Enricher::new(read, Some(translation)).with_placement(Placement::Inline)
}

#[test]
fn achievement_and_skill_descriptions_carry_translations() {
    let enricher = translation_fixture_enricher();
    let ach_bytes = Achievement::V2(Tbl2Body {
        head: (),
        records: vec![CAchievementData {
            id: 1,
            target_num: 1,
            message_index: 0,
            category: 0,
            trophy: 0,
        }],
    })
    .write(Layout::Pc)
    .expect("writes");
    let ach_doc: Value = serde_json::from_slice(
        &exported(
            "rAchievement",
            &ach_bytes,
            TextForm::Json,
            &named(&enricher),
        )
        .expect("exports"),
    )
    .expect("JSON");
    let ach = &ach_doc["data"]["tbl2"]["achievement"]["V2"]["records"][0];
    assert_eq!(
        ach["message_index_description_japanese"],
        json!("クエスト1をクリア")
    );
    assert_eq!(
        ach["message_index_description_english"],
        json!("Clear quest 1.")
    );

    let nsd_bytes = AcquirementNormalSkillData::V5(Tbl2Body {
        head: (),
        records: vec![RAcquirementCNormalSkillData {
            need_jp: 100,
            need_lv: 1,
            skill_no: 0,
            icon_id: 0,
            index: 0,
            msg_index: 0,
            category: 0,
            pre_skill_index: 0,
            slot_no: 0,
        }],
    })
    .write(Layout::Pc)
    .expect("writes");
    let nsd_views = Views {
        effect: None,
        enricher: Some(&enricher),
        file: Some("skill/normal_skill_data_01/ui/00_param/skill_ability/normal_skill_data_01.nsd"),
    };
    let nsd_doc: Value = serde_json::from_slice(
        &exported(
            "rAcquirement-rNormalSkillData",
            &nsd_bytes,
            TextForm::Json,
            &nsd_views,
        )
        .expect("exports"),
    )
    .expect("JSON");
    let skill = &nsd_doc["data"]["tbl2"]["acquirement_normal_skill_data"]["V5"]["records"][0];
    assert_eq!(skill["msg_index_text_japanese"], json!("斬撃"));
    assert_eq!(
        skill["msg_index_description_japanese"],
        json!("素早い剣撃。")
    );
    assert_eq!(
        skill["msg_index_description_english"],
        json!("Swift sword slash.")
    );
    assert_eq!(skill["msg_index_command_japanese"], json!("攻撃ボタン"));
}

#[test]
fn msg_set_and_quest_text_carry_japanese_and_english_inline() {
    let enricher = translation_fixture_enricher();
    let mss_bytes = MsgSet::V3(Groups {
        groups: vec![Slot(Some(MsgGroup {
            group_serial: 1,
            npc_id: 99,
            group_name_serial: 0,
            group_type: 99,
            name_disp_off: ddon_client::tbl2::types::Bool(false),
            messages: vec![Slot(Some(MsgData {
                msg_serial: 1,
                gmd_index: 0,
                msg_type: 0,
                jump_group_serial: 0,
                disp_type: 0,
                disp_time: 0,
                set_motion: 0,
                voice_req_no: -1,
                talk_face_type: 0,
            }))],
        }))],
    })
    .write(Layout::Pc)
    .expect("writes");
    let mss_doc: Value = serde_json::from_slice(
        &exported(
            "rMsgSet",
            &mss_bytes,
            TextForm::Json,
            &Views {
                effect: None,
                enricher: Some(&enricher),
                file: Some("npc/n0001/ui/00_message/talk.mss"),
            },
        )
        .expect("exports"),
    )
    .expect("JSON");
    let msg_data = &mss_doc["data"]["class"]["msg_set"]["V3"]["groups"][0]["messages"][0];
    assert_eq!(msg_data["gmd_index_text"], json!("Hello!"));
    assert_eq!(msg_data["gmd_index_text_japanese"], json!("こんにちは！"));
    assert_eq!(msg_data["gmd_index_text_english"], json!("Hello!"));

    let qtd_bytes = QuestText::V2(Texts {
        texts: vec![TextData {
            kind: 99,
            msg_gmd_idx: 0,
        }],
    })
    .write(Layout::Pc)
    .expect("writes");
    let qtd_doc: Value = serde_json::from_slice(
        &exported(
            "rQuestTextData",
            &qtd_bytes,
            TextForm::Json,
            &Views {
                effect: None,
                enricher: Some(&enricher),
                file: Some("quest/q00000001/ui/00_param/quest_text/q00000001_00.qtd"),
            },
        )
        .expect("exports"),
    )
    .expect("JSON");
    let text_data = &qtd_doc["data"]["class"]["quest_text"]["V2"]["texts"][0];
    assert_eq!(text_data["msg_gmd_idx_text"], json!("Defeat the dragon."));
    assert_eq!(text_data["msg_gmd_idx_text_japanese"], json!("竜を倒せ。"));
    assert_eq!(
        text_data["msg_gmd_idx_text_english"],
        json!("Defeat the dragon.")
    );
}

#[test]
fn gui_message_attaches_parallel_translation_lists_only_when_matched() {
    let enricher = translation_fixture_enricher();
    let gmd_bytes = GuiMessage::V10302(Package {
        language_id: 99,
        update_time: 0,
        package_name: Text::from("sample"),
        indices: vec![],
        hash_table: None,
        messages: vec![
            Text::from("First"),
            Text::from("Second"),
            Text::from("Third"),
        ],
    })
    .write(Layout::Pc)
    .expect("writes");
    let gmd_doc: Value = serde_json::from_slice(
        &exported(
            "rGUIMessage",
            &gmd_bytes,
            TextForm::Json,
            &Views {
                effect: None,
                enricher: Some(&enricher),
                file: Some("ui/gui_cmn/ui/00_message/common/sample.gmd"),
            },
        )
        .expect("exports"),
    )
    .expect("JSON");
    let pkg = &gmd_doc["data"]["class"]["gui_message"]["V10302"];
    assert_eq!(gmd_doc.get("enriched"), Some(&json!(true)));
    assert_eq!(pkg["messages_japanese"], json!(["一つ目", null, "三つ目"]));
    assert_eq!(pkg["messages_english"], json!(["First", null, "Third"]));

    let no_match_bytes = exported(
        "rGUIMessage",
        &gmd_bytes,
        TextForm::Json,
        &Views {
            effect: None,
            enricher: Some(&enricher),
            file: Some("ui/gui_cmn/ui/00_message/common/missing.gmd"),
        },
    )
    .expect("exports");
    let no_match_doc: Value = serde_json::from_slice(&no_match_bytes).expect("JSON");
    assert!(no_match_doc.get("enriched").is_none());
    let no_match_pkg = &no_match_doc["data"]["class"]["gui_message"]["V10302"];
    assert!(no_match_pkg.get("messages_japanese").is_none());
    assert!(no_match_pkg.get("messages_english").is_none());
    let imported = document::import(&no_match_bytes, TextForm::Json, None, |_| {
        Err(std::io::Error::other("no pixels"))
    })
    .expect("clean round-trip");
    assert_eq!(imported.bytes, gmd_bytes);
}
