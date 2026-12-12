//! Enrichment through its public entries: a quest id named by its quest's message file, a stage
//! number by the stage list, each other kind by its table and message file, each value placed
//! by its path, a value no file names left unnamed, a member whose values are not keys left
//! alone, and a translation's CSV read by message file and index.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::Resource;
use ddon_client::enrich::{
    ACHIEVEMENT_CATEGORIES, ACHIEVEMENT_INFO, ACHIEVEMENT_NAMES, AREA_NAMES, AREA_STAGES,
    ENEMY_GROUPS, ENEMY_NAMES, Enricher, Enrichment, FIELD_AREA_LIST, FIELD_AREA_NAMES,
    INSTITUTION_NAMES, ITEM_INFO, ITEM_LIST, ITEM_NAMES, JOB_NAMES, LAND_NAMES, NAMED_PARAMS,
    NPC_LEDGER, NPC_NAMES, NameKind, Named, SPOT_CATEGORY, SPOT_NAMES, STAGE_LIST, STAGE_NAMES,
    TUTORIAL_GUIDE_CATEGORY, Translated, Translation, TranslationError, Unnamed, quest_names,
};
use ddon_client::field_area::FieldAreaList;
use ddon_client::framed::AreaInfoStage;
use ddon_client::gui_message::{GuiMessage, Index, Package};
use ddon_client::item_list::ItemList;
use ddon_client::npc_ledger_list::NpcLedgerList;
use ddon_client::stage_list::{Info, StageList, Stages};
use ddon_client::tbl2::EnemyGroup;
use ddon_client::tbl2::types::List;
use ddon_client::{Layout, Text};
use rstest::rstest;
use serde::de::DeserializeOwned;
use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};
use serde_json::json;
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
        gmd: Some(gmd),
        message: Some(message),
        enumeration: None,
        class: None,
        document: None,
        key: None,
        description: None,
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

/// One record of the struct `shape`, holding `value` in its field `field`: the shape a rule
/// names.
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

/// A message file whose message `index` is keyed by each `(key, index)` of `keys`.
fn keyed_messages(texts: &[&str], keys: &[(&str, u32)]) -> Vec<u8> {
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

/// A resource's file, from its document's values.
fn written<T: Resource + DeserializeOwned>(values: &serde_json::Value) -> Vec<u8> {
    serde_json::from_value::<T>(values.clone())
        .expect("a model's values")
        .write(Layout::Pc)
        .expect("writes")
}

/// A client folder with one entry in each table: item 34 named by message 1, NPC 251 by
/// message 0 and NPC 0 by an empty message, enemy 65792 in group 1 named by message 1, named enemy 47, job 1, area 1 keyed at
/// message 1, stage 100 in area 1, field area 2 named by message 1, spot 450 and land 2.
fn tables() -> BTreeMap<String, Vec<u8>> {
    let item = json!({
        "item_id": 34, "name_id": 1, "category2": 0, "price": 0, "sort_no": 0,
        "name_sort_no": 0, "attack_status": 0, "is_use_job": 0, "flag": 0, "icon_no": 0,
        "is_use_lv": 0, "category": 0, "stack_max": 0, "rank": 0, "grade": 0, "icon_col_no": 0,
        "params": [], "vs_enemy": [], "weapon": null, "protector": null
    });
    let npc = |npc_id: u32, name_id: u32| {
        json!({
            "npc_id": npc_id, "sex": 0, "name_id": name_id, "class_name_id": 0, "job_id": 0,
            "finger": 0, "voice_type": 0, "unit_type": 0, "unit_type_param": 0,
            "institutions": []
        })
    };
    let group = json!({"enemy_group_id": 1, "msg_index": 1, "em_list": [{"em_id": 65792}]});
    let field_area = json!({
        "field_area_id": 2, "gmd_idx": 1, "land_id": 1, "area_id": 1, "stage_no_list": [],
        "belong_stage_no_list": []
    });
    BTreeMap::from([
        (
            ITEM_LIST.to_owned(),
            written::<ItemList>(&json!({"V58": {"items": [item]}})),
        ),
        (ITEM_NAMES.to_owned(), messages(&["", "Potion"])),
        (ITEM_INFO.to_owned(), messages(&["", "Heals"])),
        (
            NPC_LEDGER.to_owned(),
            written::<NpcLedgerList>(&json!({"V6": {"items": [npc(251, 0), npc(0, 1)]}})),
        ),
        (NPC_NAMES.to_owned(), messages(&["Leo", ""])),
        (
            ENEMY_GROUPS.to_owned(),
            written::<EnemyGroup>(&json!({"V1": {"head": null, "records": [group]}})),
        ),
        (ENEMY_NAMES.to_owned(), messages(&["", "Goblin"])),
        (
            NAMED_PARAMS.to_owned(),
            keyed_messages(&["Training "], &[("namedparam_47", 0)]),
        ),
        (JOB_NAMES.to_owned(), messages(&["None", "Fighter"])),
        (
            AREA_NAMES.to_owned(),
            keyed_messages(
                &["Breya Coast", "Hidell Plains"],
                &[("AREA_NAME_2", 0), ("AREA_NAME_1", 1)],
            ),
        ),
        (
            AREA_STAGES.to_owned(),
            written::<AreaInfoStage>(
                &json!({"V2": {"area_info_stage": [{"stage_no": 100, "area_id": 1}]}}),
            ),
        ),
        (
            FIELD_AREA_LIST.to_owned(),
            written::<FieldAreaList>(&json!({"V2": {"areas": [field_area]}})),
        ),
        (
            FIELD_AREA_NAMES.to_owned(),
            messages(&["Lestania", "Mergoda"]),
        ),
        (
            SPOT_NAMES.to_owned(),
            keyed_messages(&["The White Dragon Temple"], &[("SPOT_NAME_450", 0)]),
        ),
        (
            LAND_NAMES.to_owned(),
            messages(&["Lestania", "Bloodbane Isle"]),
        ),
    ])
}

fn extra_tables() -> BTreeMap<String, Vec<u8>> {
    let mut files = tables();
    files.extend([
        (SPOT_CATEGORY.to_owned(), messages(&["Town", "Dungeon"])),
        (
            ACHIEVEMENT_NAMES.to_owned(),
            messages(&["First Step", "Monster Hunter"]),
        ),
        (
            ACHIEVEMENT_INFO.to_owned(),
            messages(&["Walk once.", "Defeat 10 foes."]),
        ),
        (
            TUTORIAL_GUIDE_CATEGORY.to_owned(),
            messages(&["Basics", "Combat"]),
        ),
        (
            STAGE_LIST.to_owned(),
            StageList::V34(Stages {
                stages: List(vec![Info {
                    stage_no: 100,
                    message_id: 1,
                    ..Info::default()
                }]),
            })
            .write(Layout::Pc)
            .expect("writes"),
        ),
        (STAGE_NAMES.to_owned(), messages(&["", "Hidell Catacombs"])),
        (quest_names(42), messages(&["Dragon Hunt"])),
        (
            ACHIEVEMENT_CATEGORIES.to_owned(),
            keyed_messages(&["Travel", "Battle"], &[("ACHIEVEMENT_CATEGORY_3", 1)]),
        ),
        (
            INSTITUTION_NAMES.to_owned(),
            keyed_messages(
                &["Dragon Force Augmentation"],
                &[("FUNC_SELECT_NAME_18", 0)],
            ),
        ),
    ]);
    files
}

/// `named` with the key it is found by and the description beside it.
fn found(named: Named, key: Option<&str>, description: Option<&str>) -> Named {
    Named {
        key: key.map(Text::from),
        description: description.map(Text::from),
        ..named
    }
}

#[rstest]
#[case::an_item_with_its_description(
    "rItemList", "ItemParam", "item_id", 34,
    Ok(found(named(NameKind::Item, "Potion", ITEM_NAMES.to_owned(), 1), None, Some("Heals")))
)]
#[case::an_item_not_listed("rItemList", "ItemParam", "item_id", 33, Err(NameKind::Item))]
#[case::an_npc(
    "rNpcLedgerList", "Item", "npc_id", 251,
    Ok(named(NameKind::Npc, "Leo", NPC_NAMES.to_owned(), 0))
)]
#[case::an_npc_whose_name_is_empty("rLayout", "Npc", "npc_id", 0, Err(NameKind::Npc))]
#[case::an_npc_not_listed("rMsgSet", "MsgGroup", "npc_id", 2, Err(NameKind::Npc))]
#[case::an_enemy_by_its_group(
    "rEnemyGroup", "CEnemyGroupCEmList", "em_id", 65792,
    Ok(named(NameKind::Enemy, "Goblin", ENEMY_NAMES.to_owned(), 1))
)]
#[case::an_enemy_in_no_group(
    "rLargeCameraParam",
    "CLargeCameraParam",
    "em_id",
    65793,
    Err(NameKind::Enemy)
)]
#[case::an_enemy_group(
    "rEnemyGroup", "CEnemyGroup", "enemy_group_id", 1,
    Ok(named(NameKind::EnemyGroup, "Goblin", ENEMY_NAMES.to_owned(), 1))
)]
#[case::a_named_enemy_by_its_key(
    "rAreaMasterSpotDetailData", "CSpotEnemyData", "enemy_named_id", 47,
    Ok(found(
        named(NameKind::NamedEnemy, "Training ", NAMED_PARAMS.to_owned(), 0),
        Some("namedparam_47"),
        None
    ))
)]
#[case::a_named_enemy_without_a_key(
    "rAreaMasterSpotDetailData",
    "CSpotEnemyData",
    "enemy_named_id",
    48,
    Err(NameKind::NamedEnemy)
)]
#[case::a_job(
    "rJobMasterCtrl", "CJobMasterCtrl", "job_id", 1,
    Ok(named(NameKind::Job, "Fighter", JOB_NAMES.to_owned(), 1))
)]
#[case::a_job_past_the_messages(
    "rPrologueHmStatus",
    "CPrologueHmStatus",
    "job",
    2,
    Err(NameKind::Job)
)]
#[case::an_area_by_its_key(
    "rAreaInfo", "RAreaInfoCAreaInfo", "area_id", 1,
    Ok(found(
        named(NameKind::Area, "Hidell Plains", AREA_NAMES.to_owned(), 1),
        Some("AREA_NAME_1"),
        None
    ))
)]
#[case::an_area_without_a_key("rWarpLocation", "CWarpLocation", "area_id", 18, Err(NameKind::Area))]
#[case::a_stage_s_area(
    "rLayoutGroupParamList", "Id", "area", 100,
    Ok(found(
        named(NameKind::StageArea, "Hidell Plains", AREA_NAMES.to_owned(), 1),
        Some("AREA_NAME_1"),
        None
    ))
)]
#[case::a_stage_in_no_area("rLayoutGroupParamList", "Id", "area", 101, Err(NameKind::StageArea))]
#[case::a_field_area(
    "rFieldAreaMarkerInfo", "FieldAreaMarkerInfoV1", "field_area_id", 2,
    Ok(named(NameKind::FieldArea, "Mergoda", FIELD_AREA_NAMES.to_owned(), 1))
)]
#[case::a_spot_by_its_key(
    "rStageToSpot", "CStageToSpot", "spot_id", 450,
    Ok(found(
        named(NameKind::Spot, "The White Dragon Temple", SPOT_NAMES.to_owned(), 0),
        Some("SPOT_NAME_450"),
        None
    ))
)]
#[case::a_land_one_below_its_id(
    "rLandInfo", "RLandInfoCLandInfo", "land_id", 2,
    Ok(named(NameKind::Land, "Bloodbane Isle", LAND_NAMES.to_owned(), 1))
)]
#[case::land_zero("rFieldAreaList", "FieldAreaInfo", "land_id", 0, Err(NameKind::Land))]
#[case::named_param_id(
    "rNamedParam", "CNamedParam", "id", 47,
    Ok(found(
        named(NameKind::NamedEnemy, "Training ", NAMED_PARAMS.to_owned(), 0),
        Some("namedparam_47"),
        None
    ))
)]
#[case::area_master_spot_category_one_based(
    "rAreaMasterSpotData", "CAreaMasterSpotData", "category_no", 2,
    Ok(named(NameKind::Message, "Dungeon", SPOT_CATEGORY.to_owned(), 1))
)]
#[case::area_master_spot_category_zero_is_unnamed(
    "rAreaMasterSpotData",
    "CAreaMasterSpotData",
    "category_no",
    0,
    Err(NameKind::Message)
)]
#[case::achievement_with_description(
    "rAchievement", "CAchievementData", "message_index", 1,
    Ok(found(
        named(NameKind::Message, "Monster Hunter", ACHIEVEMENT_NAMES.to_owned(), 1),
        None,
        Some("Defeat 10 foes.")
    ))
)]
#[case::tutorial_list_category(
    "rTutorialList", "RTutorialListCTutorialNode", "category", 1,
    Ok(named(NameKind::Message, "Combat", TUTORIAL_GUIDE_CATEGORY.to_owned(), 1))
)]
#[case::quest_sequence_list_quest(
    "rQuestSequenceList",
    "CQuestSequence",
    "qst_id",
    42,
    Ok(named(NameKind::Quest, "Dragon Hunt", quest_names(42), 0))
)]
#[case::sound_boss_bgm_enemy(
    "rSoundBossBgm", "BossBgm", "enemy_id", 65792,
    Ok(named(NameKind::Enemy, "Goblin", ENEMY_NAMES.to_owned(), 1))
)]
#[case::a_layout_preset_s_enemy(
    "rLayoutPreset", "CLayoutPreset", "id", 65792,
    Ok(named(NameKind::Enemy, "Goblin", ENEMY_NAMES.to_owned(), 1))
)]
#[case::a_layout_preset_s_enemy_in_no_group(
    "rLayoutPreset",
    "CLayoutPreset",
    "id",
    65793,
    Err(NameKind::Enemy)
)]
#[case::a_quest_list_s_npc(
    "rQuestList", "cSetInfoNpc", "mNpcId", 251,
    Ok(named(NameKind::Npc, "Leo", NPC_NAMES.to_owned(), 0))
)]
#[case::a_quest_list_s_npc_not_listed("rQuestList", "cSetInfoNpc", "mNpcId", 2, Err(NameKind::Npc))]
#[case::an_fsm_s_quest_flag_quest(
    "rAIFSM",
    "cFSMOrderParamIsMyQuestFlag",
    "mQuestId",
    42,
    Ok(named(NameKind::Quest, "Dragon Hunt", quest_names(42), 0))
)]
#[case::an_fsm_s_quest_with_no_file(
    "rAIFSM",
    "cFSMOrderParamFlagQuest",
    "mQuestNo",
    43,
    Err(NameKind::Quest)
)]
#[case::an_achievement_s_category_by_its_key(
    "rAchievement", "CAchievementData", "category", 3,
    Ok(found(
        named(NameKind::Message, "Battle", ACHIEVEMENT_CATEGORIES.to_owned(), 1),
        Some("ACHIEVEMENT_CATEGORY_3"),
        None
    ))
)]
#[case::an_achievement_s_category_without_a_key(
    "rAchievement",
    "CAchievementData",
    "category",
    4,
    Err(NameKind::Message)
)]
#[case::an_institution_by_its_key(
    "rNpcLedgerList", "Institution", "institution_id", 18,
    Ok(found(
        named(NameKind::Message, "Dragon Force Augmentation", INSTITUTION_NAMES.to_owned(), 0),
        Some("FUNC_SELECT_NAME_18"),
        None
    ))
)]
#[case::a_warp_s_destination_quest(
    "rLayout",
    "OmWarp",
    "quest_no",
    42,
    Ok(named(NameKind::Quest, "Dragon Hunt", quest_names(42), 0))
)]
#[case::a_warp_s_destination_quest_with_no_file(
    "rLayout",
    "OmWarp",
    "quest_no",
    43,
    Err(NameKind::Quest)
)]
#[case::a_warp_s_destination_spot(
    "rLayout", "OmWarp", "spot_id", 450,
    Ok(found(
        named(NameKind::Spot, "The White Dragon Temple", SPOT_NAMES.to_owned(), 0),
        Some("SPOT_NAME_450"),
        None
    ))
)]
#[case::a_warp_s_destination_spot_without_a_key(
    "rLayout",
    "OmWarp",
    "spot_id",
    451,
    Err(NameKind::Spot)
)]
#[case::an_fsm_s_set_enemy(
    "rAIFSM", "cFSMOrderParamSetEnemy::cSetEmInfo", "mEnemyId", 65792,
    Ok(named(NameKind::Enemy, "Goblin", ENEMY_NAMES.to_owned(), 1))
)]
#[case::an_fsm_s_set_enemy_in_no_group(
    "rAIFSM",
    "cFSMOrderParamSetEnemy::cSetEmInfo",
    "mEnemyId",
    65793,
    Err(NameKind::Enemy)
)]
#[case::an_institution_without_a_key(
    "rNpcLedgerList",
    "Institution",
    "institution_id",
    99,
    Err(NameKind::Message)
)]
fn each_kind_is_named_by_its_table(
    #[case] class: &str,
    #[case] shape: &'static str,
    #[case] field: &'static str,
    #[case] value: i64,
    #[case] expected: Result<Named, NameKind>,
) {
    let files = extra_tables();
    let enricher = Enricher::new(|path: &str| files.get(path).cloned(), None);
    let records = vec![Record {
        shape,
        field,
        value,
    }];
    let enrichment = enricher.enrich(class, &records, "data");
    let place = format!("data[0].{field}");
    let (named, unnamed) = match expected {
        Ok(named) => (vec![(place, named)], vec![]),
        Err(kind) => (
            vec![],
            vec![Unnamed {
                kind,
                path: place,
                value: i128::from(value),
            }],
        ),
    };
    assert_eq!(enrichment.named.into_iter().collect::<Vec<_>>(), named);
    assert_eq!(enrichment.unnamed, unnamed);
}

#[rstest]
#[case::an_option_index("rSoundOptData", "CSoundOptData", "item")]
#[case::an_npc_edit_s_item("rNpcEditData", "NpcEdit", "item")]
#[case::a_stage_s_own_area("rStageMap", "CStageMapCParam", "area_no")]
#[case::a_skill_index("rNpcCustomSkill", "CNpcCustomSkill", "custom_skill1")]
fn a_member_whose_values_are_not_keys_is_left_alone(
    #[case] class: &str,
    #[case] shape: &'static str,
    #[case] field: &'static str,
) {
    let files = tables();
    let enricher = Enricher::new(|path: &str| files.get(path).cloned(), None);
    let records = vec![Record {
        shape,
        field,
        value: 34,
    }];
    assert_eq!(
        enricher.enrich(class, &records, "data"),
        Enrichment::default()
    );
}

#[test]
fn stage_no_derives_stage_area_from_area_info_stage_and_area_list() {
    let files = extra_tables();
    let enricher = Enricher::new(|path: &str| files.get(path).cloned(), None);
    let records = vec![
        Record {
            shape: "CAreaMasterSpotData",
            field: "stage_no_map",
            value: 100,
        },
        Record {
            shape: "CAreaMasterSpotData",
            field: "stage_no_map",
            value: 999,
        },
    ];
    let enrichment = enricher.enrich("rAreaMasterSpotData", &records, "data");
    assert_eq!(
        enrichment.named.get("data[0].stage_no_map"),
        Some(&named(
            NameKind::Stage,
            "Hidell Catacombs",
            STAGE_NAMES.to_owned(),
            1,
        ))
    );
    assert_eq!(
        enrichment.named.get("data[0].stage_no_map.area"),
        Some(&found(
            named(
                NameKind::StageArea,
                "Hidell Plains",
                AREA_NAMES.to_owned(),
                1
            ),
            Some("AREA_NAME_1"),
            None,
        ))
    );
    assert!(!enrichment.named.contains_key("data[1].stage_no_map.area"));
    assert_eq!(
        enrichment.unnamed,
        vec![Unnamed {
            kind: NameKind::Stage,
            path: "data[1].stage_no_map".to_owned(),
            value: 999,
        }]
    );
}

#[test]
fn a_layout_preset_s_enemy_carries_both_languages_of_its_translation() {
    let files = extra_tables();
    let csv = format!(
        "{HEADER}1,,ゴブリン,Goblin,ui\\00_message\\enemy\\enemy_name.gmd,\\ui\\gui_cmn.arc,gui_cmn.arc,1\n"
    );
    let translation = Translation::read(csv.as_bytes()).expect("reads");
    let enricher = Enricher::new(|path: &str| files.get(path).cloned(), Some(translation));
    let records = vec![Record {
        shape: "CLayoutPreset",
        field: "id",
        value: 65792,
    }];
    let enrichment = enricher.enrich("rLayoutPreset", &records, "data");
    let expected = Named {
        japanese: Some("ゴブリン".to_owned()),
        english: Some("Goblin".to_owned()),
        ..named(NameKind::Enemy, "Goblin", ENEMY_NAMES.to_owned(), 1)
    };
    assert_eq!(enrichment.named.get("data[0].id"), Some(&expected));
}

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
