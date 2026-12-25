//! Additional Season 2 class enum and bitflag enrichment rules.

use super::NameKind;
use super::rules::{Bits, Lookup, Rule};

const fn kind(
    kind: NameKind,
    class: &'static str,
    record: &'static str,
    field: &'static str,
) -> Rule {
    Rule {
        class,
        record,
        field,
        lookup: Lookup::Kind(kind),
    }
}

/// Strips a trailing season suffix (`S1`, `S2`, `S3`, …) from a record struct name so
/// season-specific `rTbl2` record structs inherit their base record's enrichment rules.
pub(super) fn strip_season_suffix(record: &str) -> Option<&str> {
    let digit_start = record.bytes().rposition(|b| !b.is_ascii_digit())? + 1;
    if digit_start == record.len() {
        return None;
    }
    record[..digit_start]
        .strip_suffix('S')
        .filter(|base| !base.is_empty())
}

/// Whether `value` is a sentinel or empty-slot value for `rule` that should be skipped rather
/// than reported as unnamed.
pub(super) fn is_empty_slot(rule: &Rule, value: i128) -> bool {
    if value == 0 {
        return matches!(rule.lookup, Lookup::Resource)
            || matches!(
                (rule.class, rule.record, rule.field),
                ("rItemList", "ItemParam", "is_use_job")
                    | ("rAIPawnSkillParamTbl", "CAIPawnSkillParamNode", "skill_ocd")
                    | ("rLayout", "OmWarp", "stage_no" | "quest_no" | "spot_id")
                    | ("rWeatherInfoTbl", _, "enable_stage_no" | "disable_stage_no")
                    | (
                        "rAttackParam" | "rObjCollision",
                        "CAttackParam",
                        "bad_ocd_uid_1"
                            | "bad_ocd_uid_2"
                            | "bad_ocd_uid_3"
                            | "bad_ocd_uid_4"
                            | "bad_ocd_uid_5"
                    )
                    | ("rPawnAIAction", "CPawnAIAction", "enable_job_flag")
                    | ("rPriorityThink", _, "target_party_flag")
            );
    }
    if value < 0 {
        return matches!(
            (rule.class, rule.record, rule.field),
            ("rPawnAIAction", "CPawnAIAction", "just_range_job")
                | (
                    "rPriorityThink",
                    "CPrioThkCmdAddPartyAction",
                    "do_act_no_job"
                )
                | (
                    "rErosionSuperInfoRes",
                    "CErosionSuperInfoRes",
                    "corepoint_type"
                )
        );
    }
    value == 255
        && matches!(
            (rule.class, rule.record, rule.field),
            ("rPawnAIAction", "CPawnAIAction", "just_range_job")
                | (
                    "rPriorityThink",
                    "CPrioThkCmdAddPartyAction",
                    "do_act_no_job"
                )
        )
}

const fn enumerated(
    class: &'static str,
    record: &'static str,
    field: &'static str,
    name: &'static str,
) -> Rule {
    Rule {
        class,
        record,
        field,
        lookup: Lookup::Enum(name),
    }
}

const fn flags(
    class: &'static str,
    record: &'static str,
    field: &'static str,
    name: &'static str,
    bits: Bits,
) -> Rule {
    Rule {
        class,
        record,
        field,
        lookup: Lookup::Flags(name, bits),
    }
}

/// Enum and bitflag rules for Season 2 resource classes.
pub(super) const CLASS_RULES: &[Rule] = &[
    enumerated(
        "rAbilityList",
        "AbilityParam",
        "param_type",
        "AbilityParamType",
    ),
    enumerated(
        "rAbilityList",
        "AbilityParam",
        "correct_type",
        "AbilityParamCorrectType",
    ),
    enumerated(
        "rAIPawnAutoMotionTbl",
        "CAIPawnAutoMotionNode",
        "mot_type",
        "AIPawnAutoMotionType",
    ),
    enumerated(
        "rAIPawnAutoMotionTbl",
        "CAIPawnAutoMotionNode",
        "group_no",
        "AIPawnAutoMotionGroupType",
    ),
    enumerated(
        "rAIPawnAutoMotionTbl",
        "CAIPawnAutoMotionNode",
        "group_select_type",
        "AIPawnAutoMotionGroupSelectType",
    ),
    flags(
        "rAIPawnAutoMotionTbl",
        "CAIPawnAutoMotionNode",
        "enable_situation",
        "AIPawnAutoMotionSituationType",
        Bits::Position,
    ),
    enumerated(
        "rAIPawnAutoWordTbl",
        "CAIPawnAutoWordNode",
        "auto_word_situation_id",
        "AIPawnAutoWordSituationType",
    ),
    enumerated(
        "rAIPawnAutoWordTbl",
        "CAIPawnAutoWordNode",
        "link_auto_motion_type",
        "AIPawnAutoMotionType",
    ),
    flags(
        "rAIPawnEmParam",
        "CAIPawnEmNode",
        "weak_attr_flag",
        "AIPawnActionGroupType",
        Bits::Position,
    ),
    flags(
        "rAIPawnEmParam",
        "CAIPawnEmNode",
        "disable_attr_flag",
        "AIPawnActionGroupType",
        Bits::Position,
    ),
    enumerated(
        "rAIPawnEmParam",
        "CAIPawnEmNode",
        "em_sp_status",
        "AIPawnEnemySpStatusType",
    ),
    enumerated(
        "rAIPawnOrder",
        "CAIPawnOrderParam",
        "order_type",
        "PawnOrderType",
    ),
    enumerated(
        "rAIPawnOrder",
        "CAIPawnOrderParam",
        "order_group",
        "PawnOrderGroupType",
    ),
    enumerated(
        "rAIPawnOrder",
        "CAIPawnOrderParam",
        "order_category",
        "PawnOrderCategoryType",
    ),
    flags(
        "rAIPawnOrder",
        "CAIPawnOrderParam",
        "order_attr_flag",
        "PawnOrderAttrFlagType",
        Bits::Mask,
    ),
    enumerated(
        "rAIPawnOrder",
        "CAIPawnOrderParam",
        "order_sp_id",
        "AIPawnOrderSpType",
    ),
    flags(
        "rAIPawnOrder",
        "CAIPawnOrderParam",
        "order_attr_act_group",
        "AIPawnActionGroupType",
        Bits::Position,
    ),
    enumerated(
        "rAIPawnOrder",
        "CAIPawnOrderParam",
        "action_cancel_flag",
        "PawnAIActCancelType",
    ),
    flags(
        "rAISensor",
        "CAISensorNodeRes",
        "status_flag",
        "AISensorStatusFlagType",
        Bits::Mask,
    ),
    enumerated(
        "rAreaMasterRankData",
        "CAreaMasterRankData",
        "bonus_type",
        "AreaMasterRankBonusType",
    ),
    flags(
        "rMagicChantParam",
        "CMagicChantParam",
        "end_type",
        "MagicChantEndType",
        Bits::Mask,
    ),
    enumerated(
        "rMagicChantParam",
        "CMagicChantParam",
        "shot_option",
        "MagicChantShotOption",
    ),
    enumerated(
        "rMagicChantParam",
        "CMagicChantParam",
        "chant_command_level",
        "MagicChantCommandLevelType",
    ),
    enumerated("rNavigationMesh", "Mesh", "kind", "NavigationMeshType"),
    enumerated(
        "rPartnerPawnTalk",
        "TalkData",
        "kind",
        "PartnerPawnTalkType",
    ),
    enumerated(
        "rWeaponOffset",
        "CWeaponOffset",
        "const_type",
        "WeaponOffsetConstType",
    ),
    enumerated(
        "rAIPawnSkillParamTbl",
        "CAIPawnSkillParamNode",
        "input_info",
        "AIPawnSkillParamInputInfoType",
    ),
    flags(
        "rAIPawnSkillParamTbl",
        "CAIPawnSkillParamNode",
        "ai_pawn_skill_param_flag",
        "AIPawnSkillParamFlagType",
        Bits::Position,
    ),
    enumerated("rNpcLedgerList", "Item", "sex", "NpcSexType"),
    enumerated("rNpcLedgerList", "Item", "voice_type", "NpcVoiceType"),
    enumerated("rNpcLedgerList", "Item", "unit_type", "NpcUnitType"),
    enumerated(
        "rNpcLedgerList",
        "InstitutionOpenData",
        "kind",
        "NpcFunctionType",
    ),
    enumerated("rOmParam", "OmParam", "om_set_type", "OmLotSetType"),
    enumerated("rOmParam", "OmParam", "blink_type", "OmBlinkType"),
    enumerated(
        "rEventParam",
        "CEventParamCOmList",
        "lot_type",
        "EventParamOmLotSetType",
    ),
    enumerated("rLocationData", "Data", "kind", "LocationDataType"),
    enumerated("rLayout", "Coord", "unit_id", "SetInfoCoordOmIdType"),
    enumerated("rQuestList", "cQuestSet", "mKind", "nLayout::U_KIND"),
    enumerated("rQuestList", "cQuestSet", "mOmID", "SetInfoCoordOmIdType"),
    enumerated("rFieldMapData", "FieldMapPoint", "kind", "FieldMapDataType"),
    flags(
        "rStageMap",
        "CStageMap",
        "stage_flag",
        "StageFlag",
        Bits::Mask,
    ),
    flags("rStageInfo", "Info", "flag", "StageFlag", Bits::Mask),
    enumerated("rStageList", "Info", "stage_type", "StageInfoType"),
    enumerated("rRoomWearParam", "CRoomWearParam", "type_", "RoomWearType"),
    enumerated(
        "rPawnQuestTalk",
        "RPawnQuestTalkCTalkData",
        "parsonality",
        "AIPawnPersonalityType",
    ),
    enumerated(
        "rShrinkBlowValue",
        "CShrinkBlowValue",
        "lv",
        "ObjCollisionBlowShrinkLevel",
    ),
    enumerated("rWeaponResTable", "CWeaponResTable", "sex", "WeaponSexType"),
    // `uDDOModel::makeOcdAttackInfo` converts `mElementType2` to `nDDOGame::ELEMENT_TYPE`; `nOcdMsg.h` defines `bad_ocd_uid_*` (`0` = empty slot).
    enumerated(
        "rObjCollision",
        "CAttackParam",
        "element_type2",
        "nDDOGame::ELEMENT_TYPE",
    ),
    enumerated(
        "rObjCollision",
        "CAttackParam",
        "bad_ocd_uid_1",
        "nObjCondition::OCD_BAD_TYPE",
    ),
    enumerated(
        "rObjCollision",
        "CAttackParam",
        "bad_ocd_uid_2",
        "nObjCondition::OCD_BAD_TYPE",
    ),
    enumerated(
        "rObjCollision",
        "CAttackParam",
        "bad_ocd_uid_3",
        "nObjCondition::OCD_BAD_TYPE",
    ),
    enumerated(
        "rObjCollision",
        "CAttackParam",
        "bad_ocd_uid_4",
        "nObjCondition::OCD_BAD_TYPE",
    ),
    enumerated(
        "rObjCollision",
        "CAttackParam",
        "bad_ocd_uid_5",
        "nObjCondition::OCD_BAD_TYPE",
    ),
    enumerated(
        "rAttackParam",
        "CAttackParam",
        "bad_ocd_uid_1",
        "nObjCondition::OCD_BAD_TYPE",
    ),
    enumerated(
        "rAttackParam",
        "CAttackParam",
        "bad_ocd_uid_2",
        "nObjCondition::OCD_BAD_TYPE",
    ),
    enumerated(
        "rAttackParam",
        "CAttackParam",
        "bad_ocd_uid_3",
        "nObjCondition::OCD_BAD_TYPE",
    ),
    enumerated(
        "rAttackParam",
        "CAttackParam",
        "bad_ocd_uid_4",
        "nObjCondition::OCD_BAD_TYPE",
    ),
    enumerated(
        "rAttackParam",
        "CAttackParam",
        "bad_ocd_uid_5",
        "nObjCondition::OCD_BAD_TYPE",
    ),
    // `cParentRegionStatus::setParamFromRes` casts `mRegionCategory` and `mRegenerateProprirty`.
    enumerated(
        "rParentRegionStatusParam",
        "CParentRegionStatusParam",
        "region_category",
        "nRegionStatus::P_REGION_CATEGORY",
    ),
    enumerated(
        "rParentRegionStatusParam",
        "CParentRegionStatusParam",
        "regenerate_proprirty",
        "nRegionStatus::REGION_REGENERATE_PRIORITY",
    ),
    // `cpRegionStatusCtrl::getStatusType` reads `mStatusType`; `cChildRegionStatus::setParamFromRes` casts `mCorePointType`.
    enumerated(
        "rChildRegionStatusParamList",
        "CChildRegionStatusParamList",
        "status_type",
        "nRegionStatus::REGION_C_STATUS_TYPE",
    ),
    enumerated(
        "rChildRegionStatusParamList",
        "CChildRegionStatusParam",
        "core_point_type",
        "nRegionStatus::CORE_POINT_TYPE",
    ),
    // `cErosionRegion::getRegionCategory` and `cpErosionEnemy::callbackBreakErosionRegion` cast `mRegionCategory`.
    enumerated(
        "rErosionRegion",
        "CErosionRegionRes",
        "region_category",
        "nRegionStatus::P_REGION_CATEGORY",
    ),
    enumerated(
        "rErosionSuperInfoRes",
        "CErosionSuperInfoRes",
        "region_category",
        "nRegionStatus::P_REGION_CATEGORY",
    ),
    // `cErosionSuperInfoRes::mCorepointType` holds `nRegionStatus::CORE_POINT_TYPE`.
    enumerated(
        "rErosionSuperInfoRes",
        "CErosionSuperInfoRes",
        "corepoint_type",
        "nRegionStatus::CORE_POINT_TYPE",
    ),
    // `cEmWorkRateCtrl::changeWorkRate` casts `mWorkRateStatus` to `nStatusEnemy::WORKRATE_STATUS_TYPE`.
    enumerated(
        "rEmWorkRateTable",
        "CEmWorkRateTable",
        "work_rate_status",
        "nStatusEnemy::WORKRATE_STATUS_TYPE",
    ),
    // `cEvaluation::getCategoryData` matches `mEvalutionCategory` against `cEvaluationName::cEvaluationPoint::CATEGORY`.
    enumerated(
        "rEvaluationTable",
        "CEvaluationTable",
        "evalution_category",
        "cEvaluationName::cEvaluationPoint::CATEGORY",
    ),
    // `rPawnAI.h` and `cPawnActInterface.h`: job bitmask, job sentinel (`255`/`< 0`), and element types.
    flags(
        "rPawnAIAction",
        "CPawnAIAction",
        "enable_job_flag",
        "nHuman::JOB_ENUM",
        Bits::Position,
    ),
    kind(
        NameKind::Job,
        "rPawnAIAction",
        "CPawnAIAction",
        "just_range_job",
    ),
    enumerated(
        "rPawnAIAction",
        "CPawnActInterActElementChange",
        "element_type",
        "nDDOGame::ELEMENT_TYPE",
    ),
    enumerated(
        "rPawnAIAction",
        "CPawnActInterActEnchant",
        "element_type",
        "nDDOGame::ELEMENT_TYPE",
    ),
    // `cPrioThkCmdAddParty` (`rPriorityThink.h`): `mTargetPartyFlag` masks and `mDoActNoJob` (`255`/`< 0` = any/none).
    flags(
        "rPriorityThink",
        "CPrioThkCmdAddParty",
        "target_party_flag",
        "PrioThkTargetPartyFlag",
        Bits::Mask,
    ),
    flags(
        "rPriorityThink",
        "CPrioThkCmdAddPartyAction",
        "target_party_flag",
        "PrioThkTargetPartyFlag",
        Bits::Mask,
    ),
    flags(
        "rPriorityThink",
        "CPrioThkCmdAddPartyHp",
        "target_party_flag",
        "PrioThkTargetPartyFlag",
        Bits::Mask,
    ),
    flags(
        "rPriorityThink",
        "CPrioThkCmdAddPartyHpForShift",
        "target_party_flag",
        "PrioThkTargetPartyFlag",
        Bits::Mask,
    ),
    flags(
        "rPriorityThink",
        "CPrioThkCmdAddPartyOcd",
        "target_party_flag",
        "PrioThkTargetPartyFlag",
        Bits::Mask,
    ),
    flags(
        "rPriorityThink",
        "CPrioThkCmdAddPartyStamina",
        "target_party_flag",
        "PrioThkTargetPartyFlag",
        Bits::Mask,
    ),
    flags(
        "rPriorityThink",
        "CPrioThkCmdAddPartyStatus",
        "target_party_flag",
        "PrioThkTargetPartyFlag",
        Bits::Mask,
    ),
    kind(
        NameKind::Job,
        "rPriorityThink",
        "CPrioThkCmdAddPartyAction",
        "do_act_no_job",
    ),
    // `nZone::ShapeInfoArea` (`nZone.h`): `mConcaveStatus`.
    enumerated(
        "rZone",
        "Area",
        "concave_status",
        "nZone::ShapeInfoArea::CONCAVE_STATUS",
    ),
    enumerated(
        "rGUIMapSetting",
        "Area",
        "concave_status",
        "nZone::ShapeInfoArea::CONCAVE_STATUS",
    ),
    enumerated(
        "rLayoutGroupParamList",
        "Area",
        "concave_status",
        "nZone::ShapeInfoArea::CONCAVE_STATUS",
    ),
    enumerated(
        "rStageCustomPartsEx",
        "Area",
        "concave_status",
        "nZone::ShapeInfoArea::CONCAVE_STATUS",
    ),
    kind(NameKind::Area, "rAreaInfo", "AreaInfoEntryS1", "area_id"),
];
