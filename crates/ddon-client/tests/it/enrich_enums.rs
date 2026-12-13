//! Enrichment of enum, bitflag and XFS object fields through `Enricher`.

use ddon_client::Text;
use ddon_client::enrich::{Enricher, NameKind, Named, Unnamed};
use rstest::rstest;
use serde::ser::{SerializeMap, SerializeStruct};
use serde::{Serialize, Serializer};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// A record of struct `shape` holding `value` in `field`.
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

/// The enumerators of a flag set's bits.
fn flags(enumeration: &str, name: &str) -> Named {
    Named {
        kind: NameKind::Flags,
        ..enumerator(enumeration, name)
    }
}

fn enumerator(enumeration: &str, name: &str) -> Named {
    Named {
        kind: NameKind::Enum,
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

#[rstest]
#[case::a_message_group_s_type(
    "rMsgSet",
    "MsgGroup",
    "group_type",
    0,
    Ok(enumerator("MsgGroupType", "MSG_GROUP_TYPE_NONE / MSG_GROUP_TYPE_NORMAL"))
)]
#[case::a_message_group_s_type_not_listed(
    "rMsgSet",
    "MsgGroup",
    "group_type",
    2,
    Err(NameKind::Enum)
)]
#[case::a_gathering_point_s_type(
    "rLayout",
    "OmGather",
    "gathering_type",
    13,
    Ok(enumerator("SetInfoOmGatherType", "OM_GATHER_KEY_LV2"))
)]
#[case::a_treasure_box_s_type(
    "rLayout",
    "OmTreasureBox",
    "gathering_type",
    34,
    Ok(enumerator("SetInfoOmGatherType", "OM_GATHER_TREA_GOLD"))
)]
#[case::a_gathering_type_past_the_enum(
    "rLayout",
    "OmGather",
    "gathering_type",
    37,
    Err(NameKind::Enum)
)]
#[case::scheduler_track_type(
    "rScheduler",
    "Track",
    "track_type",
    6,
    Ok(enumerator("rScheduler::TRACK::TYPE", "TYPE_INT"))
)]
#[case::scheduler_prop_type(
    "rScheduler",
    "Track",
    "prop_type",
    12,
    Ok(enumerator("MtProperty::TYPE", "TYPE_F32"))
)]
#[case::scheduler_key_mode(
    "rScheduler",
    "Key",
    "mode",
    5,
    Ok(enumerator("rScheduler::KEY::MODE", "MODE_HERMITE"))
)]
#[case::gui_message_language(
    "rGUIMessage",
    "Package",
    "language_id",
    1,
    Ok(enumerator("nGUI::LANGUAGE", "LANGUAGE_ENGLISH"))
)]
#[case::item_category(
    "rItemList",
    "ItemParam",
    "category",
    3,
    Ok(enumerator("rItemList::ITEM_CATEGORY", "CATEGORY_ARMS"))
)]
#[case::weapon_category(
    "rItemList",
    "WeaponParam",
    "wep_category",
    7,
    Ok(enumerator("nWeapon::WEAPON_CATEGORY", "BOW"))
)]
#[case::weapon_sex(
    "rItemList",
    "WeaponParam",
    "sex",
    2,
    Ok(enumerator("rItemList::SEX_TYPE", "SEX_TYPE_MAN"))
)]
#[case::protector_sex(
    "rItemList",
    "ProtectorParam",
    "sex",
    3,
    Ok(enumerator("rItemList::SEX_TYPE", "SEX_TYPE_WOMAN"))
)]
#[case::weapon_physical_type(
    "rItemList",
    "WeaponParam",
    "physical_type",
    2,
    Ok(enumerator("rItemList::rItemParam::PHYSICAL_TYPE", "PHYSICAL_TYPE_ARROW"))
)]
#[case::weapon_element_type(
    "rItemList",
    "WeaponParam",
    "element_type",
    1,
    Ok(enumerator("rItemList::rItemParam::ELEMENT_TYPE", "ELEMENT_TYPE_FIRE"))
)]
#[case::item_param_kind(
    "rItemList",
    "Param",
    "kind_type",
    1,
    Ok(enumerator("rItemList::rParam::PARAM_KIND", "HP_RECOVER"))
)]
#[case::item_vs_enemy_kind(
    "rItemList",
    "VsEnemyParam",
    "kind_type",
    5,
    Ok(enumerator("rItemList::rVsEnemyParam::EM_PHYLOGENY_KIND", "EM_PHYLOGENY_KIND_05"))
)]
#[case::item_equip_s8_kind(
    "rItemList",
    "EquipParamS8",
    "kind_type",
    28,
    Ok(enumerator(
        "rItemList::KIND_TYPE",
        "KIND_TYPE_S8_END / KIND_TYPE_U8_START / KIND_TYPE_SPIRIT"
    ))
)]
#[case::layout_link_kind(
    "rLayout",
    "LinkParam",
    "kind",
    4,
    Ok(enumerator("nLayout::U_KIND", "U_OM_SCR"))
)]
#[case::layout_bowl_of_life_kind(
    "rLayout",
    "OmBowlOfLife",
    "kind",
    3,
    Ok(enumerator("nLayout::U_KIND", "U_OM"))
)]
#[case::layout_old_door_kind_0(
    "rLayout",
    "OmOldDoor",
    "kind_0",
    5,
    Ok(enumerator("nLayout::U_KIND", "U_NPC"))
)]
#[case::enemy_status_change_bit_command(
    "rEnemyStatusChange",
    "CEnemyStatusChange",
    "bit_contrl_command",
    1,
    Ok(enumerator("cEnemyStatusChange::BIT_COMMAND_TYPE", "COMMAND_OR"))
)]
#[case::bit_table_command_type(
    "rBitTable",
    "CBitTable",
    "command_type",
    2,
    Ok(enumerator("cEnemyStatusChange::BIT_COMMAND_TYPE", "COMMAND_CUT"))
)]
#[case::shot_req_info2_flag(
    "rShotReqInfo2",
    "CShotReqInfo2",
    "data_elems_0_shot_flag",
    6,
    Ok(flags(
        "cShotReqInfo2::SHOT_REQ_TYPE",
        "SHOT_REQ_TYPE_DEFAULT / SHOT_REQ_TYPE_FURY"
    ))
)]
#[case::shot_req_info2_flag_zero(
    "rShotReqInfo2",
    "CShotReqInfo2",
    "data_elems_1_shot_flag",
    0,
    Err(NameKind::Flags)
)]
#[case::shot_req_info2_element(
    "rShotReqInfo2",
    "CShotReqInfo2",
    "data_elems_2_enchant_element_type",
    2,
    Ok(enumerator(
        "nDDOGame::ELEMENT_TYPE",
        "ELEMENT_TYPE_START_ELEMENT / ELEMENT_TYPE_FIRE"
    ))
)]
#[case::key_custom_kbm_flags(
    "rKeyCustomParam",
    "CKeyCustomParam",
    "kbm_flags",
    17,
    Ok(flags(
        "cKeyCustomParam::KBM_FLAG_BIT",
        "KBM_FLAG_BIT_VALID_KEY / KBM_FLAG_BIT_CTRL"
    ))
)]
#[case::key_custom_pad_flags(
    "rKeyCustomParam",
    "CKeyCustomParam",
    "pad_flags",
    9,
    Ok(flags(
        "cKeyCustomParam::PAD_FLAG_BIT",
        "PAD_FLAG_BIT_VALID_PAD / PAD_FLAG_BIT_LB"
    ))
)]
#[case::rage_mind_status(
    "rRageTable",
    "CRage",
    "mind_status",
    1,
    Ok(enumerator("cRage::MIND_STATUS", "MIND_ANGER"))
)]
#[case::shop_goods_category(
    "rShopGoods",
    "CShopGoods",
    "category",
    2,
    Ok(enumerator("cShopGoods::CATEGORY_TYPE", "CATEGORY_ARMOR"))
)]
#[case::shop_goods_sale_type(
    "rShopGoods",
    "CShopGoods",
    "sale_type",
    1,
    Ok(enumerator("cShopGoods::SALE_TYPE", "SALE_LIMITED"))
)]
#[case::shop_goods_replenish_type(
    "rShopGoods",
    "CShopGoods",
    "replenish_type",
    1,
    Ok(enumerator("cShopGoods::REPLENISH_TYPE", "REPLENISH_REAL_DATE"))
)]
#[case::texture_type(
    "rTexture",
    "Header",
    "type",
    6,
    Ok(enumerator("nDraw::TEXTURE_TYPE", "TT_CUBE"))
)]
#[case::texture_format(
    "rTexture",
    "Header",
    "format",
    48,
    Ok(enumerator("nDraw::FORMAT_TYPE", "FORMAT_BC7_UNORM"))
)]
#[case::item_use_job(
    "rItemList",
    "ItemParam",
    "is_use_job",
    (1 << 1) | (1 << 5),
    Ok(flags("nHuman::JOB_ENUM", "JOB_ID_TOP / JOB_ID_01 / JOB_ID_05"))
)]
#[case::item_flag(
    "rItemList",
    "ItemParam",
    "flag",
    5,
    Ok(flags(
        "rItemList::rItemParam::FLAG_TYPE",
        "FLAG_TYPE_SELL / FLAG_TYPE_UNUSE_LOBBY"
    ))
)]
#[case::ai_pawn_skill_ocd(
    "rAIPawnSkillParamTbl",
    "CAIPawnSkillParamNode",
    "skill_ocd",
    4097,
    Ok(enumerator("nObjCondition::OCD_BAD_TYPE", "OCD_BAD_TYPE_INIT / OCD_BAD_POISON"))
)]
#[case::grass_type(
    "rGrass",
    "Field",
    "grass_type",
    1,
    Ok(enumerator("rGrass::GRASSTYPE", "GT_CHAIN"))
)]
#[case::sound_opt_category(
    "rSoundOptData",
    "CSoundOptData",
    "category",
    2,
    Ok(enumerator("rSoundRequest::SOUND_REQUEST_CATEGORY", "SOUND_REQUEST_VOICE"))
)]
#[case::sound_stream_read_type(
    "rSoundStreamRequest",
    "StreamElement",
    "read_type",
    1,
    Ok(enumerator(
        "rSoundStreamRequest::SOUND_STREAM_READ_TYPE",
        "SOUND_STREAM_READ_DISK"
    ))
)]
#[case::sound_stream_category(
    "rSoundStreamRequest",
    "StreamElement",
    "category",
    1,
    Ok(enumerator(
        "rSoundStreamRequest::SOUND_STREAM_REQUEST_CATEGORY",
        "SOUND_STREAM_REQUEST_BGM"
    ))
)]
#[case::sound_stream_command(
    "rSoundStreamRequest",
    "StreamElement",
    "command",
    1,
    Ok(enumerator(
        "rSoundStreamRequest::SOUND_STREAM_REQUEST_COMMAND",
        "SOUND_COMMAND_STREAM_PLAY"
    ))
)]
#[case::stage_info_sce_load_flag(
    "rStageInfo",
    "Info",
    "sce_load_flag",
    5,
    Ok(flags("rStageInfo::LOAD_FLAG", "LOAD_FLAG_SCE_DOOR / LOAD_FLAG_TREE"))
)]
#[case::ai_pawn_act_switch_type_flag(
    "rAIPawnActNoSwitch",
    "CAIPawnActNoSwitch",
    "type_flag",
    10,
    Ok(flags(
        "PW_ACT_SW_TYPE",
        "PW_ACT_SW_TYPE_MOVE_RUN / PW_ACT_SW_TYPE_PAY_WEAPON"
    ))
)]
fn each_reader_enum_is_named(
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

/// An XFS-shaped map whose entries serialize in caller-supplied order so tests cover `$class`
/// both before and after properties.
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

#[rstest]
#[case::scenario_params_after_class(
    "rScenario",
    &[
        ("$class", json!("cScenarioParam")),
        ("$id", json!(1)),
        ("mTaskType", json!(2)),
        ("mBootType", json!(5)),
        ("mPriority", json!(4)),
        ("$raw", json!({"type": 6, "count": 1, "bytes": [2, 0, 0, 0]})),
    ],
    &[
        ("data.mBootType", NameKind::Enum, "SCENARIO_BOOT_ENUM", "SCENARIO_BOOT_BTN"),
        ("data.mPriority", NameKind::Enum, "SCENARIO_PRIO_ENUM", "SCENARIO_PRIO_04_DEF"),
        ("data.mTaskType", NameKind::Enum, "SCENARIO_TASK_ENUM", "SCENARIO_TASK_FSM"),
    ],
    &[]
)]
#[case::scenario_params_before_class(
    "rScenario",
    &[
        ("mTaskType", json!(1)),
        ("mBootType", json!(6)),
        ("$class", json!("cScenarioParam")),
    ],
    &[
        ("data.mBootType", NameKind::Enum, "SCENARIO_BOOT_ENUM", "SCENARIO_BOOT_BTN_ONCE"),
        ("data.mTaskType", NameKind::Enum, "SCENARIO_TASK_ENUM", "SCENARIO_TASK_DOOR"),
    ],
    &[]
)]
#[case::nested_xfs_objects_keep_own_class(
    "rScenario",
    &[
        ("mpParam", json!({
            "$class": "cScenarioParam",
            "mTaskType": 3,
            "mUnknown": {"$class": "cOther", "mTaskType": 0},
        })),
        ("$class", json!("cScenario")),
    ],
    &[
        ("data.mpParam.mTaskType", NameKind::Enum, "SCENARIO_TASK_ENUM", "SCENARIO_TASK_CUSTOM"),
    ],
    &[]
)]
#[case::unmapped_scenario_value_is_unnamed(
    "rScenario",
    &[
        ("$class", json!("cScenarioParam")),
        ("mTaskType", json!(99)),
    ],
    &[],
    &[("data.mTaskType", 99)]
)]
#[case::scenario_out_of_closure_check_and_status(
    "rScenario",
    &[
        ("$class", json!("cScenarioParam")),
        ("mCheckType", json!(1)),
        ("mStatus", json!(129)),
    ],
    &[
        ("data.mCheckType", NameKind::Enum, "SCENARIO_CHECK_ENUM", "SCENARIO_CHECK_AND"),
        ("data.mStatus", NameKind::Flags, "SCENARIO_STATUS_FLAG", "SCENARIO_STATUS_HIT / SCENARIO_STATUS_INIT"),
    ],
    &[]
)]
#[case::tex_detail_edit_detail_type(
    "rTexDetailEdit",
    &[
        ("$class", json!("rTexDetailEdit::DetailParam")),
        ("mType", json!(2)),
    ],
    &[
        ("data.mType", NameKind::Enum, "rTexDetailEdit::DETAIL_TYPE", "DETAIL_TYPE_MEDIUM"),
    ],
    &[]
)]
fn xfs_objects_are_enriched_by_class_and_property(
    #[case] class: &str,
    #[case] entries: &[(&str, Value)],
    #[case] expected: &[(&str, NameKind, &str, &str)],
    #[case] unnamed: &[(&str, i128)],
) {
    let enricher = Enricher::new(|_: &str| None, None);
    let enrichment = enricher.enrich(class, &OrderedMap(entries), "data");
    let expected: BTreeMap<String, Named> = expected
        .iter()
        .map(|&(path, kind, enumeration, name)| {
            let named = Named {
                kind,
                ..enumerator(enumeration, name)
            };
            (path.to_owned(), named)
        })
        .collect();
    let unnamed: Vec<Unnamed> = unnamed
        .iter()
        .map(|&(path, value)| Unnamed {
            kind: NameKind::Enum,
            path: path.to_owned(),
            value,
        })
        .collect();
    assert_eq!(enrichment.named, expected);
    assert_eq!(enrichment.unnamed, unnamed);
}

#[test]
fn non_xfs_map_inside_struct_retains_struct_holder() {
    #[derive(Serialize)]
    struct Container {
        track: Track,
    }
    #[derive(Serialize)]
    struct Track {
        track_type: BTreeMap<&'static str, u8>,
    }

    let enricher = Enricher::new(|_: &str| None, None);
    let value = Container {
        track: Track {
            track_type: BTreeMap::from([("v", 6)]),
        },
    };
    let enrichment = enricher.enrich("rScheduler", &value, "data");
    let expected = BTreeMap::from([(
        "data.track.track_type.v".to_owned(),
        enumerator("rScheduler::TRACK::TYPE", "TYPE_INT"),
    )]);
    assert_eq!(enrichment.named, expected);
    assert_eq!(enrichment.unnamed, []);
}

#[rstest]
#[case::item_use_job_zero("rItemList", "ItemParam", "is_use_job", 0)]
#[case::pawn_skill_ocd_zero("rAIPawnSkillParamTbl", "CAIPawnSkillParamNode", "skill_ocd", 0)]
fn zero_sentinel_enum_fields_are_skipped(
    #[case] class: &str,
    #[case] shape: &'static str,
    #[case] field: &'static str,
    #[case] value: i64,
) {
    let enricher = Enricher::new(|_: &str| None, None);
    let records = vec![Record {
        shape,
        field,
        value,
    }];
    let enrichment = enricher.enrich(class, &records, "data");
    assert!(enrichment.named.is_empty());
    assert_eq!(enrichment.unnamed, []);
}
