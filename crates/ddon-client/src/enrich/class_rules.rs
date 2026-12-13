//! Additional Season 2 class enum and bitflag enrichment rules.

use super::rules::{Bits, Lookup, Rule};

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
];
