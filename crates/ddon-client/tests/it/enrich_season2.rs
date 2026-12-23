//! Enrichment unit tests for Season 2 combat, region, erosion, evaluation, pawn AI,
//! zone concavity, sentinel skipping, and DTI name derivation rules.
#![expect(
    clippy::expect_used,
    reason = "the helpers fail the test through expect"
)]

use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::core::Resource;
use ddon_client::enrich::{DerivedValue, Enricher, JOB_NAMES, NameKind, Named};
use ddon_client::gui_message::{GuiMessage, Package};
use rstest::rstest;
use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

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

fn job_gmd() -> Vec<u8> {
    GuiMessage::V10302(Package {
        language_id: 1,
        update_time: 0,
        package_name: Text::from("job_name"),
        indices: vec![],
        hash_table: None,
        messages: [
            "None",
            "Fighter",
            "Hunter",
            "Priest",
            "Shield Sage",
            "Seeker",
        ]
        .into_iter()
        .map(Text::from)
        .collect(),
    })
    .write(Layout::Pc)
    .expect("writes gmd")
}

#[rstest]
#[case::obj_collision_element(
    "rObjCollision",
    "CAttackParam",
    "element_type2",
    1,
    NameKind::Enum,
    "nDDOGame::ELEMENT_TYPE",
    "ELEMENT_TYPE_INIT / ELEMENT_TYPE_NONE"
)]
#[case::obj_collision_bad_ocd(
    "rObjCollision",
    "CAttackParam",
    "bad_ocd_uid_1",
    4097,
    NameKind::Enum,
    "nObjCondition::OCD_BAD_TYPE",
    "OCD_BAD_TYPE_INIT / OCD_BAD_POISON"
)]
#[case::attack_param_bad_ocd(
    "rAttackParam",
    "CAttackParam",
    "bad_ocd_uid_5",
    4098,
    NameKind::Enum,
    "nObjCondition::OCD_BAD_TYPE",
    "OCD_BAD_SLOW"
)]
#[case::parent_region_cat(
    "rParentRegionStatusParam",
    "CParentRegionStatusParam",
    "region_category",
    0,
    NameKind::Enum,
    "nRegionStatus::P_REGION_CATEGORY",
    "P_REGION_CATEGORY_NORMAL"
)]
#[case::parent_region_prio(
    "rParentRegionStatusParam",
    "CParentRegionStatusParam",
    "regenerate_proprirty",
    25,
    NameKind::Enum,
    "nRegionStatus::REGION_REGENERATE_PRIORITY",
    "REGION_REGENERATE_PRIORITY_LOW"
)]
#[case::child_region_status(
    "rChildRegionStatusParamList",
    "CChildRegionStatusParamList",
    "status_type",
    2,
    NameKind::Enum,
    "nRegionStatus::REGION_C_STATUS_TYPE",
    "REGION_C_STATUS_SCRIPT"
)]
#[case::child_region_core(
    "rChildRegionStatusParamList",
    "CChildRegionStatusParam",
    "core_point_type",
    1,
    NameKind::Enum,
    "nRegionStatus::CORE_POINT_TYPE",
    "CORE_POINT_TYPE_CORE_POINT"
)]
#[case::erosion_region_cat(
    "rErosionRegion",
    "CErosionRegionRes",
    "region_category",
    2,
    NameKind::Enum,
    "nRegionStatus::P_REGION_CATEGORY",
    "P_REGION_CATEGORY_EROSION_2"
)]
#[case::erosion_super_cat(
    "rErosionSuperInfoRes",
    "CErosionSuperInfoRes",
    "region_category",
    4,
    NameKind::Enum,
    "nRegionStatus::P_REGION_CATEGORY",
    "P_REGION_CATEGORY_EROSION_4 / P_REGION_CATEGORY_EROSION_END / P_REGION_CATEGORY_EROSION_NUM"
)]
#[case::erosion_super_core(
    "rErosionSuperInfoRes",
    "CErosionSuperInfoRes",
    "corepoint_type",
    6,
    NameKind::Enum,
    "nRegionStatus::CORE_POINT_TYPE",
    "CORE_POINT_TYPE_EROSION_TENTACLE_INIT / CORE_POINT_TYPE_EROSION_TENTACLE_1"
)]
#[case::work_rate_status(
    "rEmWorkRateTable",
    "CEmWorkRateTable",
    "work_rate_status",
    2,
    NameKind::Enum,
    "nStatusEnemy::WORKRATE_STATUS_TYPE",
    "WORKRATE_STATUS_SCRIPT"
)]
#[case::evaluation_cat(
    "rEvaluationTable",
    "CEvaluationTable",
    "evalution_category",
    4,
    NameKind::Enum,
    "cEvaluationName::cEvaluationPoint::CATEGORY",
    "CAT_DISTANCE"
)]
#[case::pawn_ai_job_flag(
    "rPawnAIAction",
    "CPawnAIAction",
    "enable_job_flag",
    6,
    NameKind::Flags,
    "nHuman::JOB_ENUM",
    "JOB_ID_TOP / JOB_ID_01 / JOB_ID_02"
)]
#[case::pawn_ai_element_change(
    "rPawnAIAction",
    "CPawnActInterActElementChange",
    "element_type",
    2,
    NameKind::Enum,
    "nDDOGame::ELEMENT_TYPE",
    "ELEMENT_TYPE_START_ELEMENT / ELEMENT_TYPE_FIRE"
)]
#[case::pawn_ai_enchant(
    "rPawnAIAction",
    "CPawnActInterActEnchant",
    "element_type",
    3,
    NameKind::Enum,
    "nDDOGame::ELEMENT_TYPE",
    "ELEMENT_TYPE_ICE"
)]
#[case::prio_think_party_flag(
    "rPriorityThink",
    "CPrioThkCmdAddParty",
    "target_party_flag",
    6,
    NameKind::Flags,
    "PrioThkTargetPartyFlag",
    "TARGET_PARTY_MASTER / TARGET_PARTY_OTHER_PARTY"
)]
#[case::prio_think_action_flag(
    "rPriorityThink",
    "CPrioThkCmdAddPartyAction",
    "target_party_flag",
    1,
    NameKind::Flags,
    "PrioThkTargetPartyFlag",
    "TARGET_PARTY_MINE"
)]
#[case::prio_think_ocd_flag(
    "rPriorityThink",
    "CPrioThkCmdAddPartyOcd",
    "target_party_flag",
    8,
    NameKind::Flags,
    "PrioThkTargetPartyFlag",
    "TARGET_PARTY_PARTY_NPC"
)]
#[case::zone_concave(
    "rZone",
    "Area",
    "concave_status",
    1,
    NameKind::Enum,
    "nZone::ShapeInfoArea::CONCAVE_STATUS",
    "CONCAVE_VERTEX_ROLL_INVERSE"
)]
#[case::map_concave(
    "rGUIMapSetting",
    "Area",
    "concave_status",
    2,
    NameKind::Enum,
    "nZone::ShapeInfoArea::CONCAVE_STATUS",
    "CONCAVE_CROSS_0312"
)]
#[case::layout_group_concave(
    "rLayoutGroupParamList",
    "Area",
    "concave_status",
    3,
    NameKind::Enum,
    "nZone::ShapeInfoArea::CONCAVE_STATUS",
    "CONCAVE_CROSS_0123"
)]
#[case::stage_custom_concave(
    "rStageCustomPartsEx",
    "Area",
    "concave_status",
    0,
    NameKind::Enum,
    "nZone::ShapeInfoArea::CONCAVE_STATUS",
    "CONCAVE_DEFAULT"
)]
fn season2_enum_and_flag_rules_name_valid_values(
    #[case] class: &'static str,
    #[case] record: &'static str,
    #[case] field: &'static str,
    #[case] value: i64,
    #[case] kind: NameKind,
    #[case] enumeration: &str,
    #[case] expected: &str,
) {
    let enricher = Enricher::new(|_: &str| None, None);
    let data = Record {
        shape: record,
        field,
        value,
    };
    let result = enricher.enrich(class, &data, "data");
    let path = format!("data.{field}");
    assert_eq!(
        result.named.get(&path),
        Some(&named_enum(kind, enumeration, expected)),
        "{class} {record}.{field} = {value}"
    );
    assert_eq!(result.unnamed, []);
}

#[rstest]
#[case::obj_collision_bad_ocd_zero("rObjCollision", "CAttackParam", "bad_ocd_uid_1", 0)]
#[case::attack_param_bad_ocd_zero("rAttackParam", "CAttackParam", "bad_ocd_uid_3", 0)]
#[case::pawn_ai_job_flag_zero("rPawnAIAction", "CPawnAIAction", "enable_job_flag", 0)]
#[case::pawn_ai_just_range_255("rPawnAIAction", "CPawnAIAction", "just_range_job", 255)]
#[case::pawn_ai_just_range_neg("rPawnAIAction", "CPawnAIAction", "just_range_job", -1)]
#[case::prio_think_party_flag_zero("rPriorityThink", "CPrioThkCmdAddParty", "target_party_flag", 0)]
#[case::prio_think_job_255("rPriorityThink", "CPrioThkCmdAddPartyAction", "do_act_no_job", 255)]
#[case::prio_think_job_neg("rPriorityThink", "CPrioThkCmdAddPartyAction", "do_act_no_job", -1)]
#[case::erosion_super_core_neg("rErosionSuperInfoRes", "CErosionSuperInfoRes", "corepoint_type", -1)]
fn season2_sentinel_values_are_skipped(
    #[case] class: &'static str,
    #[case] record: &'static str,
    #[case] field: &'static str,
    #[case] value: i64,
) {
    let enricher = Enricher::new(|path: &str| (path == JOB_NAMES).then(job_gmd), None);
    let data = Record {
        shape: record,
        field,
        value,
    };
    let result = enricher.enrich(class, &data, "data");
    assert!(
        result.named.is_empty(),
        "{class} {record}.{field} = {value}"
    );
    assert!(
        result.unnamed.is_empty(),
        "{class} {record}.{field} = {value}"
    );
}

#[rstest]
#[case::pawn_ai_job("rPawnAIAction", "CPawnAIAction", "just_range_job", 2, "Hunter")]
#[case::prio_think_job(
    "rPriorityThink",
    "CPrioThkCmdAddPartyAction",
    "do_act_no_job",
    5,
    "Seeker"
)]
fn season2_job_rules_resolve_job_names(
    #[case] class: &'static str,
    #[case] record: &'static str,
    #[case] field: &'static str,
    #[case] value: i64,
    #[case] expected: &str,
) {
    let enricher = Enricher::new(|path: &str| (path == JOB_NAMES).then(job_gmd), None);
    let data = Record {
        shape: record,
        field,
        value,
    };
    let result = enricher.enrich(class, &data, "data");
    let named = result
        .named
        .get(&format!("data.{field}"))
        .expect("named job");
    assert_eq!(named.kind, NameKind::Job);
    assert_eq!(named.name, Text::from(expected));
    assert_eq!(result.unnamed, []);
}

#[rstest]
#[case::bad_ocd_out_of_range("rAttackParam", "CAttackParam", "bad_ocd_uid_1", 9999, NameKind::Enum)]
#[case::region_cat_out_of_range(
    "rParentRegionStatusParam",
    "CParentRegionStatusParam",
    "region_category",
    99,
    NameKind::Enum
)]
#[case::eval_out_of_range(
    "rEvaluationTable",
    "CEvaluationTable",
    "evalution_category",
    999,
    NameKind::Enum
)]
#[case::party_flag_out_of_range(
    "rPriorityThink",
    "CPrioThkCmdAddParty",
    "target_party_flag",
    32,
    NameKind::Flags
)]
#[case::concave_out_of_range("rZone", "Area", "concave_status", 9, NameKind::Enum)]
fn season2_out_of_range_values_are_unnamed(
    #[case] class: &'static str,
    #[case] record: &'static str,
    #[case] field: &'static str,
    #[case] value: i64,
    #[case] expected_kind: NameKind,
) {
    let enricher = Enricher::new(|_: &str| None, None);
    let data = Record {
        shape: record,
        field,
        value,
    };
    let result = enricher.enrich(class, &data, "data");
    assert!(result.named.is_empty());
    assert_eq!(result.unnamed.len(), 1);
    assert_eq!(result.unnamed[0].kind, expected_kind);
    assert_eq!(result.unnamed[0].value, i128::from(value));
}

#[rstest]
#[case::material_tex("rMaterial", "TextureInfo", "dti", 0x241f_5deb, Some("rTexture"))]
#[case::material_info(
    "rMaterial",
    "MaterialInfo",
    "dti",
    0x655a_905b,
    Some("nDraw::DDMrlStdEstObj")
)]
#[case::gui_object("rGUI", "Object", "dti_id", 0x1b63_13a3, Some("cGUIObjTexture"))]
#[case::sound_bank(
    "rSoundBank",
    "Element",
    "dti_id",
    0x724d_f879,
    Some("rSoundSourceMSADPCM")
)]
#[case::sound_stream(
    "rSoundStreamRequest",
    "StreamFormat",
    "dti_id",
    0x724d_f879,
    Some("rSoundSourceMSADPCM")
)]
#[case::zone_cat(
    "rZone",
    "ZoneData",
    "category_dti_id",
    0x0bef_f9c0,
    Some("cZoneIndoorGrassOff")
)]
#[case::grass_tex("rGrass", "TextureName", "dti", 0x241f_5deb, Some("rTexture"))]
#[case::grass_wind("rGrassWind", "Wind", "dti", 0x0b5f_e029, Some("uGrassWindPoint"))]
#[case::lang_conv(
    "rLanguageResIDConverter",
    "ResList",
    "dti_id",
    0x00d1_56c3,
    Some("rJumpParamTbl")
)]
#[case::dti_zero("rMaterial", "MaterialInfo", "dti", 0, None)]
#[case::dti_unknown("rMaterial", "MaterialInfo", "dti", 0x0000_0001, None)]
fn season2_dti_fields_derive_dti_name(
    #[case] class: &'static str,
    #[case] record: &'static str,
    #[case] field: &'static str,
    #[case] value: i64,
    #[case] expected: Option<&str>,
) {
    let enricher = Enricher::new(|_: &str| None, None);
    let data = Record {
        shape: record,
        field,
        value,
    };
    let result = enricher.enrich(class, &data, "data");
    let key = format!("data.{field}#dti_name");
    match expected {
        Some(name) => {
            let named = result.named.get(&key).expect("derived dti_name");
            assert_eq!(named.kind, NameKind::Derived);
            assert_eq!(named.derived, Some(DerivedValue::Text(name.to_owned())));
        }
        None => assert!(!result.named.contains_key(&key)),
    }
    assert_eq!(result.unnamed, []);
}

#[test]
fn zone_json_map_enriches_only_anchored_category_dti_and_area_concave_status() {
    let enricher = Enricher::new(|_: &str| None, None);
    let value = serde_json::json!({
        "class": {
            "zone": {
                "V2016020100": {
                    "category_dti_id": 0x0bef_f9c0,
                    "contents_pool": {
                        "category_dti_id": 0x0bef_f9c0,
                        "Area": {
                            "concave_status": 2
                        }
                    },
                    "layout_elements": [
                        {
                            "shape": {
                                "kind": {
                                    "Area": {
                                        "concave_status": 1
                                    }
                                }
                            },
                            "extend": {
                                "category_dti_id": 0x0bef_f9c0,
                                "Area": {
                                    "concave_status": 3
                                }
                            }
                        }
                    ]
                }
            }
        }
    });
    let result = enricher.enrich("rZone", &value, "data");
    let dti = result
        .named
        .get("data.class.zone.V2016020100.category_dti_id#dti_name")
        .expect("zone dti_name");
    assert_eq!(dti.kind, NameKind::Derived);
    assert_eq!(
        dti.derived,
        Some(DerivedValue::Text("cZoneIndoorGrassOff".to_owned()))
    );
    assert_eq!(
        result
            .named
            .get("data.class.zone.V2016020100.layout_elements[0].shape.kind.Area.concave_status"),
        Some(&named_enum(
            NameKind::Enum,
            "nZone::ShapeInfoArea::CONCAVE_STATUS",
            "CONCAVE_VERTEX_ROLL_INVERSE"
        ))
    );
    assert_eq!(result.named.len(), 2);
    assert_eq!(result.unnamed, []);
}
