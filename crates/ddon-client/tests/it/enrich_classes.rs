//! Enrichment rules for Season 2 classes, `rAIFSM` node parameters, and multi-word `t::Words` bitsets.
#![expect(
    clippy::expect_used,
    reason = "the helpers fail the test through expect"
)]

use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::core::Resource;
use ddon_client::enrich::{
    Enricher, NPC_NAMES, NameKind, Named, STAGE_LIST, STAGE_NAMES, Unnamed, quest_names,
};
use ddon_client::gui_message::{GuiMessage, Package};
use ddon_client::npc_ledger_list::{Item, Ledger, NpcLedgerList};
use ddon_client::stage_list::{Info, StageList, Stages};
use ddon_client::tbl2::types::List;
use rstest::rstest;
use serde::ser::{SerializeMap, SerializeStruct};
use serde::{Serialize, Serializer};
use serde_json::{Value, json};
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

struct WordsRecord {
    shape: &'static str,
    field: &'static str,
    words: Vec<u32>,
}

impl Serialize for WordsRecord {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut record = serializer.serialize_struct(self.shape, 1)?;
        record.serialize_field(self.field, &self.words)?;
        record.end()
    }
}

struct OrderedMap<'a>(&'a [(&'a str, Value)]);

impl Serialize for OrderedMap<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (key, value) in self.0 {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

fn named_enum(kind: NameKind, enumeration: &str, name: &str) -> Named {
    Named {
        kind,
        name: Text::from(name),
        gmd: None,
        message: None,
        enumeration: Some(enumeration.to_owned()),
        class: None,
        document: None,
        key: None,
        description: None,
        description_japanese: None,
        description_english: None,
        japanese: None,
        english: None,
        derived: None,
    }
}

fn named_lookup(kind: NameKind, name: &str, gmd: String, message: u32) -> Named {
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
        description_japanese: None,
        description_english: None,
        japanese: None,
        english: None,
        derived: None,
    }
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

#[expect(
    clippy::unnecessary_wraps,
    reason = "rstest table pairs Ok cases with Err(NameKind) cases"
)]
fn enum_ok(enumeration: &str, name: &str) -> Result<Named, NameKind> {
    Ok(named_enum(NameKind::Enum, enumeration, name))
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "rstest table pairs Ok cases with Err(NameKind) cases"
)]
fn flags_ok(enumeration: &str, name: &str) -> Result<Named, NameKind> {
    Ok(named_enum(NameKind::Flags, enumeration, name))
}

#[rstest]
#[case::ability_param_type(
    "rAbilityList",
    "AbilityParam",
    "param_type",
    2,
    enum_ok("AbilityParamType", "PARAM_TYPE_HP")
)]
#[case::ability_correct_type(
    "rAbilityList",
    "AbilityParam",
    "correct_type",
    1,
    enum_ok("AbilityParamCorrectType", "CORRECT_TYPE_RATE")
)]
#[case::pawn_auto_mot_type(
    "rAIPawnAutoMotionTbl",
    "CAIPawnAutoMotionNode",
    "mot_type",
    1,
    enum_ok("AIPawnAutoMotionType", "AIPAWN_AUTOMOT_TYPE_GREET")
)]
#[case::pawn_auto_group_no(
    "rAIPawnAutoMotionTbl",
    "CAIPawnAutoMotionNode",
    "group_no",
    3,
    enum_ok("AIPawnAutoMotionGroupType", "AIPAWN_AUTOMOT_GROUP_BOW")
)]
#[case::pawn_auto_group_select(
    "rAIPawnAutoMotionTbl",
    "CAIPawnAutoMotionNode",
    "group_select_type",
    2,
    enum_ok("AIPawnAutoMotionGroupSelectType", "AIPAWN_AUTOMOT_GROUP_SEL_MAN")
)]
#[case::pawn_auto_word_sit(
    "rAIPawnAutoWordTbl",
    "CAIPawnAutoWordNode",
    "auto_word_situation_id",
    1,
    enum_ok("AIPawnAutoWordSituationType", "AIPAWN_AUTOWORD_SITUATION_GREET_00")
)]
#[case::pawn_auto_word_mot(
    "rAIPawnAutoWordTbl",
    "CAIPawnAutoWordNode",
    "link_auto_motion_type",
    2,
    enum_ok("AIPawnAutoMotionType", "AIPAWN_AUTOMOT_TYPE_JOY")
)]
#[case::pawn_em_sp_status(
    "rAIPawnEmParam",
    "CAIPawnEmNode",
    "em_sp_status",
    1,
    enum_ok("AIPawnEnemySpStatusType", "SP_STATE_YUSA_CHANGE_OCD")
)]
#[case::pawn_order_type(
    "rAIPawnOrder",
    "CAIPawnOrderParam",
    "order_type",
    1,
    enum_ok("PawnOrderType", "PAWN_ORDER_TYPE_NORMAL")
)]
#[case::pawn_order_group(
    "rAIPawnOrder",
    "CAIPawnOrderParam",
    "order_group",
    2,
    enum_ok("PawnOrderGroupType", "PAWN_ORDER_GROUP_02")
)]
#[case::pawn_order_category(
    "rAIPawnOrder",
    "CAIPawnOrderParam",
    "order_category",
    3,
    enum_ok("PawnOrderCategoryType", "PAWN_ORDER_CATEGORY_03")
)]
#[case::pawn_order_attr_flag(
    "rAIPawnOrder",
    "CAIPawnOrderParam",
    "order_attr_flag",
    6,
    flags_ok(
        "PawnOrderAttrFlagType",
        "PAWN_ORDER_ATTR_FLG_ONCE / PAWN_ORDER_ATTR_FLG_IS_NO_BATTLE"
    )
)]
#[case::pawn_order_sp_id(
    "rAIPawnOrder",
    "CAIPawnOrderParam",
    "order_sp_id",
    2,
    enum_ok("AIPawnOrderSpType", "AIPAWN_ORDER_SP_ID_QUICK_CHARGE")
)]
#[case::pawn_order_cancel(
    "rAIPawnOrder",
    "CAIPawnOrderParam",
    "action_cancel_flag",
    2,
    enum_ok("PawnAIActCancelType", "PAWNAI_ACT_CANCEL_CLIFF")
)]
#[case::ai_sensor_status(
    "rAISensor",
    "CAISensorNodeRes",
    "status_flag",
    5,
    flags_ok(
        "AISensorStatusFlagType",
        "SENSOR_STATUSFLAG_CHECK_SBC_RAY / SENSOR_STATUSFLAG_CHECK_SND_LV"
    )
)]
#[case::area_master_bonus(
    "rAreaMasterRankData",
    "CAreaMasterRankData",
    "bonus_type",
    5,
    enum_ok("AreaMasterRankBonusType", "UNLOCK_JOB_MASTER")
)]
#[case::magic_chant_end_type(
    "rMagicChantParam",
    "CMagicChantParam",
    "end_type",
    3,
    flags_ok("MagicChantEndType", "END_TYPE_MOTION_END / END_TYPE_SHL_DEAD")
)]
#[case::magic_chant_shot_option(
    "rMagicChantParam",
    "CMagicChantParam",
    "shot_option",
    1,
    enum_ok("MagicChantShotOption", "CHANT_SHOT_OPTION_GO_TARGET")
)]
#[case::magic_chant_cmd_level(
    "rMagicChantParam",
    "CMagicChantParam",
    "chant_command_level",
    2,
    enum_ok("MagicChantCommandLevelType", "CHANT_COMMAND_HARD")
)]
#[case::nav_mesh_kind(
    "rNavigationMesh",
    "Mesh",
    "kind",
    1,
    enum_ok("NavigationMeshType", "TYPE_POINT_2")
)]
#[case::partner_pawn_talk_kind(
    "rPartnerPawnTalk",
    "TalkData",
    "kind",
    1,
    enum_ok("PartnerPawnTalkType", "TYPE_TALK")
)]
#[case::weapon_offset_const(
    "rWeaponOffset",
    "CWeaponOffset",
    "const_type",
    1,
    enum_ok("WeaponOffsetConstType", "CONST_SKIN")
)]
#[case::pawn_skill_input_info(
    "rAIPawnSkillParamTbl",
    "CAIPawnSkillParamNode",
    "input_info",
    3,
    enum_ok("AIPawnSkillParamInputInfoType", "AIPAWN_SKILLPARAM_INPUTINFO_CUSTOM")
)]
#[case::npc_sex(
    "rNpcLedgerList",
    "Item",
    "sex",
    2,
    enum_ok("NpcSexType", "SEX_FEMALE")
)]
#[case::npc_voice(
    "rNpcLedgerList",
    "Item",
    "voice_type",
    1,
    enum_ok("NpcVoiceType", "VOICE_TYPE_M_01_0")
)]
#[case::npc_unit(
    "rNpcLedgerList",
    "Item",
    "unit_type",
    1,
    enum_ok("NpcUnitType", "UNIT_TYPE_HUMAN")
)]
#[case::om_set_type(
    "rOmParam",
    "OmParam",
    "om_set_type",
    1,
    enum_ok("OmLotSetType", "OM_LOT_SET_TYPE_OM")
)]
#[case::om_blink_type(
    "rOmParam",
    "OmParam",
    "blink_type",
    1,
    enum_ok("OmBlinkType", "OM_BLINK_NORMAL")
)]
#[case::event_om_lot_type(
    "rEventParam",
    "CEventParamCOmList",
    "lot_type",
    1,
    enum_ok("EventParamOmLotSetType", "OM_LOT_SET_TYPE_OM")
)]
#[case::location_data_kind(
    "rLocationData",
    "Data",
    "kind",
    1,
    enum_ok("LocationDataType", "TYPE_TRIGGER")
)]
#[case::layout_coord_unit_id(
    "rLayout",
    "Coord",
    "unit_id",
    511140,
    enum_ok("SetInfoCoordOmIdType", "OM_ID_PAWN_DOOR")
)]
#[case::field_map_kind(
    "rFieldMapData",
    "FieldMapPoint",
    "kind",
    4,
    enum_ok("FieldMapDataType", "TYPE_SCE_DOOR")
)]
#[case::stage_map_flag(
    "rStageMap",
    "CStageMap",
    "stage_flag",
    3,
    flags_ok("StageFlag", "STAGE_FLAG_DUMMY / STAGE_FLAG_JOINT")
)]
#[case::stage_info_flag(
    "rStageInfo",
    "Info",
    "flag",
    256,
    flags_ok("StageFlag", "STAGE_FLAG_CRAFT")
)]
#[case::stage_list_type(
    "rStageList",
    "Info",
    "stage_type",
    4,
    enum_ok("StageInfoType", "STAGE_TYPE_DUNGEON")
)]
#[case::room_wear_type(
    "rRoomWearParam",
    "CRoomWearParam",
    "type_",
    2,
    enum_ok("RoomWearType", "TYPE_PAWN_BATH")
)]
#[case::pawn_quest_talk_personality(
    "rPawnQuestTalk",
    "RPawnQuestTalkCTalkData",
    "parsonality",
    1,
    enum_ok("AIPawnPersonalityType", "AIPAWN_PERSONALITY_NORMAL")
)]
#[case::shrink_blow_lv(
    "rShrinkBlowValue",
    "CShrinkBlowValue",
    "lv",
    3,
    enum_ok("ObjCollisionBlowShrinkLevel", "BLOW_SHRINK_LV_HIGH")
)]
#[case::weapon_res_sex(
    "rWeaponResTable",
    "CWeaponResTable",
    "sex",
    1,
    enum_ok("WeaponSexType", "SEX_TYPE_MEN")
)]
#[case::unknown_enum_is_unnamed(
    "rAbilityList",
    "AbilityParam",
    "param_type",
    999,
    Err(NameKind::Enum)
)]
fn new_class_enums_and_flags_enrich(
    #[case] class: &str,
    #[case] shape: &'static str,
    #[case] field: &'static str,
    #[case] value: i64,
    #[case] expected: Result<Named, NameKind>,
) {
    let enricher = Enricher::new(|_: &str| None, None);
    let records = vec![Record {
        shape,
        field,
        value,
    }];
    let enrichment = enricher.enrich(class, &records, "data");
    let place = format!("data[0].{field}");
    match expected {
        Ok(named) => {
            assert_eq!(enrichment.named.get(&place), Some(&named));
            assert_eq!(enrichment.unnamed, Vec::new());
        }
        Err(kind) => {
            assert_eq!(enrichment.named, BTreeMap::new());
            assert_eq!(
                enrichment.unnamed,
                vec![Unnamed {
                    kind,
                    path: place,
                    value: i128::from(value)
                }]
            );
        }
    }
}

#[rstest]
#[case::word0_and_word1_bits(
    "rAIPawnOrder",
    "CAIPawnOrderParam",
    "order_attr_act_group",
    "AIPawnActionGroupType",
    vec![1 << 1, (1 << (38 - 32)) | (1 << (60 - 32))],
    &[
        (0, "AIPAWN_ACT_GROUP_ATK_PHYS"),
        (1, "AIPAWN_ACT_GROUP_SP_HEAL / AIPAWN_ACT_GROUP_SP_NO_ELEMENT"),
    ],
    &[]
)]
#[case::zero_word0_nonzero_word1(
    "rAIPawnEmParam",
    "CAIPawnEmNode",
    "weak_attr_flag",
    "AIPawnActionGroupType",
    vec![0, 1 << (35 - 32)],
    &[(1, "AIPAWN_ACT_GROUP_SP_ELM_CHANGE")],
    &[(0, 0)]
)]
#[case::auto_motion_situation_word0(
    "rAIPawnAutoMotionTbl",
    "CAIPawnAutoMotionNode",
    "enable_situation",
    "AIPawnAutoMotionSituationType",
    vec![(1 << 1) | (1 << 5)],
    &[(0, "AIPAWN_AUTOMOT_SITUATION_PARTY / AIPAWN_AUTOMOT_SITUATION_QUEST_FAILED")],
    &[]
)]
#[case::skill_param_flag_word0(
    "rAIPawnSkillParamTbl",
    "CAIPawnSkillParamNode",
    "ai_pawn_skill_param_flag",
    "AIPawnSkillParamFlagType",
    vec![1 << 5],
    &[(0, "AIPAWN_SKILLPARAM_FLAG_COMBO")],
    &[]
)]
#[case::unknown_high_bit_in_word1_fails_closed(
    "rAIPawnOrder",
    "CAIPawnOrderParam",
    "order_attr_act_group",
    "AIPawnActionGroupType",
    vec![0, 1 << (61 - 32)],
    &[],
    &[(0, 0), (1, 1 << (61 - 32))]
)]
fn multi_word_bitset_resolves_across_words(
    #[case] class: &str,
    #[case] shape: &'static str,
    #[case] field: &'static str,
    #[case] enumeration: &str,
    #[case] words: Vec<u32>,
    #[case] expected: &[(usize, &str)],
    #[case] unnamed: &[(usize, i128)],
) {
    let enricher = Enricher::new(|_: &str| None, None);
    let records = vec![WordsRecord {
        shape,
        field,
        words,
    }];
    let enrichment = enricher.enrich(class, &records, "data");
    let expected: BTreeMap<String, Named> = expected
        .iter()
        .map(|&(idx, name)| {
            (
                format!("data[0].{field}[{idx}]"),
                named_enum(NameKind::Flags, enumeration, name),
            )
        })
        .collect();
    let unnamed: Vec<Unnamed> = unnamed
        .iter()
        .map(|&(idx, value)| Unnamed {
            kind: NameKind::Flags,
            path: format!("data[0].{field}[{idx}]"),
            value,
        })
        .collect();
    assert_eq!(enrichment.named, expected);
    assert_eq!(enrichment.unnamed, unnamed);
}

fn fsm_fixture() -> BTreeMap<String, Vec<u8>> {
    let stages = StageList::V34(Stages {
        stages: List(vec![Info {
            stage_no: 200,
            message_id: 1,
            ..Info::default()
        }]),
    })
    .write(Layout::Pc)
    .expect("writes");
    let npcs = NpcLedgerList::V6(Ledger {
        items: List(vec![Item {
            npc_id: 251,
            name_id: 0,
            sex: 0,
            class_name_id: 0,
            job_id: 0,
            finger: 0,
            voice_type: 0,
            unit_type: 0,
            unit_type_param: 0,
            institutions: List(vec![]),
        }]),
    })
    .write(Layout::Pc)
    .expect("writes");
    BTreeMap::from([
        (STAGE_LIST.to_owned(), stages),
        (STAGE_NAMES.to_owned(), messages(&["", "Hidell"])),
        (ddon_client::enrich::NPC_LEDGER.to_owned(), npcs),
        (NPC_NAMES.to_owned(), messages(&["Leo"])),
        (quest_names(42), messages(&["Dragon Hunt"])),
    ])
}

#[rstest]
#[case::call_message("msg", &["mMsgType", "mQstNo"], json!({"$class": "cFSMBase::cParamCallMessage", "mMsgType": 1, "mQstNo": 42}))]
#[case::call_message_fort("fort", &["mMsgType"], json!({"$class": "cFSMBase::cParamCallMessageFortDef_Common", "mMsgType": 0, "mQstNo": 42}))]
#[case::call_announce("ann", &["mType", "mQuestId"], json!({"$class": "cFSMOrderParamCallAnnounce", "mType": 1, "mQuestId": 42}))]
#[case::set_open_door("door", &["mQuestId"], json!({"$class": "cFSMOrderParamSetOpenDoor", "mQuestId": 42}))]
#[case::set_disp_unit("disp", &["mQstId"], json!({"$class": "0x44cb6e91", "mQstId": 42}))]
#[case::set_location_name("loc", &["mStageNo"], json!({"$class": "0x52393dfc", "mStageNo": 200}))]
#[case::set_action("act", &["mActionType"], json!({"$class": "cFSMUnit::cParamSetAction", "mActionType": 1}))]
#[case::set_change_think("think", &["mThink"], json!({"$class": "cFSMUnit::cParamSetChangeThink", "mThink": 2}))]
#[case::set_effect("efc", &["mAct"], json!({"$class": "cFSMUnit::cParamSetEffect", "mAct": 2}))]
#[case::set_neck("neck", &["mTargetType"], json!({"$class": "cFSMUnit::cParamSetNeck", "mTargetType": 2}))]
#[case::set_waypoint("wp", &["mType"], json!({"$class": "cFSMUnit::cParamSetWaypoint", "mType": 1}))]
fn fsm_xfs_node_rules_enrich(#[case] key: &str, #[case] fields: &[&str], #[case] node: Value) {
    let files = fsm_fixture();
    let enricher = Enricher::new(|path: &str| files.get(path).cloned(), None);
    let doc = OrderedMap(&[(key, node)]);
    let enriched = enricher.enrich("rAIFSM", &doc, "data");
    for field in fields {
        let path = format!("data.{key}.{field}");
        assert!(enriched.named.contains_key(&path), "missing {path}");
    }
}

#[test]
fn fsm_call_event_and_quest_list_xfs_rules_enrich() {
    let files = fsm_fixture();
    let enricher = Enricher::new(|path: &str| files.get(path).cloned(), None);
    let ev_doc = OrderedMap(&[(
        "ev",
        json!({"$class": "cFSMOrderParamCallEvent", "mStageNo": 200, "mNpcArray": [{"$class": "cFSMOrderParamCallEvent::cNpcId", "mNpcId": 251}]}),
    )]);
    let ev_enriched = enricher.enrich("rAIFSM", &ev_doc, "data");
    assert_eq!(
        ev_enriched.named.get("data.ev.mStageNo"),
        Some(&named_lookup(
            NameKind::Stage,
            "Hidell",
            STAGE_NAMES.to_owned(),
            1
        ))
    );
    assert_eq!(
        ev_enriched.named.get("data.ev.mNpcArray[0].mNpcId"),
        Some(&named_lookup(NameKind::Npc, "Leo", NPC_NAMES.to_owned(), 0))
    );

    let qst_doc = OrderedMap(&[
        ("$class", json!("cQuestSet")),
        ("mKind", json!(3)),
        ("mOmID", json!(511140)),
    ]);
    let qst_enriched = enricher.enrich("rQuestList", &qst_doc, "data");
    assert_eq!(
        qst_enriched.named.get("data.mKind"),
        Some(&named_enum(NameKind::Enum, "nLayout::U_KIND", "U_OM"))
    );
    assert_eq!(
        qst_enriched.named.get("data.mOmID"),
        Some(&named_enum(
            NameKind::Enum,
            "SetInfoCoordOmIdType",
            "OM_ID_PAWN_DOOR"
        ))
    );
}

#[test]
fn season_suffixed_records_inherit_base_rules_and_empty_slots() {
    let files = fsm_fixture();
    let enricher = Enricher::new(|path: &str| files.get(path).cloned(), None);

    let pawn_empty_job = Record {
        shape: "CPawnAIActionS1",
        field: "enable_job_flag",
        value: 0,
    };
    let enriched_empty = enricher.enrich("rPawnAIAction", &pawn_empty_job, "data");
    assert!(
        enriched_empty.unnamed.is_empty(),
        "empty-slot sentinel 0 should be skipped for CPawnAIActionS1: {:?}",
        enriched_empty.unnamed
    );

    let pawn_just_range = Record {
        shape: "CPawnAIActionS1",
        field: "just_range_job",
        value: -1,
    };
    let enriched_range = enricher.enrich("rPawnAIAction", &pawn_just_range, "data");
    assert!(
        enriched_range.unnamed.is_empty(),
        "empty-slot sentinel -1 should be skipped for CPawnAIActionS1: {:?}",
        enriched_range.unnamed
    );

    let pawn_just_range_255 = Record {
        shape: "CPawnAIActionS1",
        field: "just_range_job",
        value: 255,
    };
    let enriched_range_255 = enricher.enrich("rPawnAIAction", &pawn_just_range_255, "data");
    assert!(
        enriched_range_255.unnamed.is_empty(),
        "empty-slot sentinel 255 should be skipped for CPawnAIActionS1: {:?}",
        enriched_range_255.unnamed
    );

    let pawn_non_sentinel = Record {
        shape: "CPawnAIActionS1",
        field: "just_range_job",
        value: 999,
    };
    let enriched_non_sentinel = enricher.enrich("rPawnAIAction", &pawn_non_sentinel, "data");
    assert!(
        enriched_non_sentinel
            .unnamed
            .iter()
            .any(|u| u.path == "data.just_range_job"),
        "expected non-sentinel CPawnAIActionS1 just_range_job to hit inherited rule: {enriched_non_sentinel:?}",
    );

    let event_stage = Record {
        shape: "CEventParamS1",
        field: "stage",
        value: 200,
    };
    let enriched_event = enricher.enrich("rEventParam", &event_stage, "data");
    assert!(
        enriched_event.named.contains_key("data.stage"),
        "expected CEventParamS1 stage to inherit CEventParam rule: {enriched_event:?}",
    );

    let warp_stage = Record {
        shape: "CWarpLocationS1",
        field: "stage_no",
        value: 200,
    };
    let enriched_warp = enricher.enrich("rWarpLocation", &warp_stage, "data");
    assert!(
        enriched_warp.named.contains_key("data.stage_no"),
        "expected CWarpLocationS1 stage_no to inherit CWarpLocation rule: {enriched_warp:?}",
    );
}
