//! The fields [`Enricher`](super::Enricher) names: each a document's class, the struct's type
//! name and the field's key, with what its value is looked up as.

use super::{
    ABILITY_INFO, ABILITY_NAMES, ACHIEVEMENT_NAMES, ENEMY_NAMES, FIELD_AREA_NAMES,
    FURNITURE_GROUP_NAMES, FURNITURE_LAYOUT_NAMES, ITEM_NAMES, NPC_CLASS_NAMES, NPC_NAMES,
    NameKind, STAGE_NAMES, TUTORIAL_GUIDE,
};

/// One field whose value is looked up: the document's class, the struct's type name and the
/// field's key.
pub(super) struct Rule {
    pub(super) class: &'static str,
    pub(super) record: &'static str,
    pub(super) field: &'static str,
    pub(super) lookup: Lookup,
}

/// What a field's value is looked up as.
#[derive(Clone, Copy)]
pub(super) enum Lookup {
    /// A key of a kind, found by that kind's tables and files.
    Kind(NameKind),
    /// The index or key of a message of a message file.
    Message(MessageFile),
    /// A value of the enum of this qualified name.
    Enum(&'static str),
    /// A `cResPath` id, the resource it names.
    Resource,
}

/// The message file a field's value is a message of.
#[derive(Clone, Copy)]
pub(super) enum MessageFile {
    /// This file, the value its message's index.
    At(&'static str),
    /// This file, the value naming the message keyed `<prefix><value>`.
    Keyed(&'static str, &'static str),
    /// The file the document's own path gives, the value its message's index; none for a
    /// document read from no path in the client folder, or from a path not named so.
    Beside(fn(&str) -> Option<String>),
}

const fn rule(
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

const fn stage(class: &'static str, record: &'static str, field: &'static str) -> Rule {
    rule(NameKind::Stage, class, record, field)
}

const fn quest(class: &'static str, record: &'static str, field: &'static str) -> Rule {
    rule(NameKind::Quest, class, record, field)
}

const fn message(
    class: &'static str,
    record: &'static str,
    field: &'static str,
    file: MessageFile,
) -> Rule {
    Rule {
        class,
        record,
        field,
        lookup: Lookup::Message(file),
    }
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

const fn resource(class: &'static str, record: &'static str, field: &'static str) -> Rule {
    Rule {
        class,
        record,
        field,
        lookup: Lookup::Resource,
    }
}

/// The last part of the path `file`.
fn file_name(file: &str) -> &str {
    file.rsplit_once('/').map_or(file, |(_, name)| name)
}

/// `normal_skill_data_<job>.nsd`'s skill names: `normal_skill_name_<job>.gmd`.
fn normal_skill_names(file: &str) -> Option<String> {
    let job = file_name(file)
        .strip_prefix("normal_skill_data_")?
        .strip_suffix(".nsd")?;
    Some(format!(
        "ui/gui_cmn/ui/00_message/skill/normal_skill_name_{job}.gmd"
    ))
}

/// `costom_skill_data_<job>.csd`'s skill names: `custom_skill_name_<job>.gmd`.
fn custom_skill_names(file: &str) -> Option<String> {
    let job = file_name(file)
        .strip_prefix("costom_skill_data_")?
        .strip_suffix(".csd")?;
    Some(format!(
        "ui/gui_cmn/ui/00_message/skill/custom_skill_name_{job}.gmd"
    ))
}

/// A message set's messages: the `.gmd` beside the `.mss`, of the same name.
fn msg_set_messages(file: &str) -> Option<String> {
    Some(format!("{}.gmd", file.strip_suffix(".mss")?))
}

/// A quest's text data's messages: `<quest>/ui/00_param/quest_text/<name>.qtd`'s are
/// `<quest>/ui/00_message/quest_info/<name>.gmd`.
fn quest_text_messages(file: &str) -> Option<String> {
    let (quest, name) = file.split_once("/ui/00_param/quest_text/")?;
    let name = name.strip_suffix(".qtd")?;
    Some(format!("{quest}/ui/00_message/quest_info/{name}.gmd"))
}

/// A tutorial dialog's pages: `<guide>/ui/00_param/tutorial_guide/tutorial_guide_<n>.tdm`'s are
/// `<guide>/ui/00_message/tutorial_guide/steps/tutorial_guide_step<n>.gmd`.
fn tutorial_steps(file: &str) -> Option<String> {
    let (guide, name) = file.split_once("/ui/00_param/tutorial_guide/")?;
    let number = name.strip_prefix("tutorial_guide_")?.strip_suffix(".tdm")?;
    Some(format!(
        "{guide}/ui/00_message/tutorial_guide/steps/tutorial_guide_step{number}.gmd"
    ))
}

/// An area master's spots' texts: `<ui>/00_param/master/am_spot_<area>.ams`'s are
/// `<ui>/00_message/master/area<area>_spot_info.gmd`, the area without leading zeros.
fn spot_infos(file: &str) -> Option<String> {
    let (ui, name) = file.split_once("/00_param/master/")?;
    let area: u32 = name
        .strip_prefix("am_spot_")?
        .strip_suffix(".ams")?
        .parse()
        .ok()?;
    Some(format!("{ui}/00_message/master/area{area}_spot_info.gmd"))
}

/// The fields named, each by its reader's member (`mStageNo`, `mQuestId`, …) under the
/// field's key.
///
/// Members whose values are not the key their names suggest are not named:
/// - a `cSetInfoOmWarp`'s `mStageNo`, `mQuestNo` and `mSpotId` are `cBitSet`s of destinations,
///   not numbers;
/// - `rStageMap`'s, `rStageCustomParts`'s and `rStageCustomPartsEx`'s `mAreaNo` count the
///   stage's own areas from 0, and `rSoundAreaInfo`'s is 0 or -1;
/// - `rSoundOptData`'s and `rNpcEditData`'s `mItem` hold small indices (0 to 13), below the
///   first item id;
/// - the skill members (`mNormalSkillId`, `rAcquirement::cNormalSkillData::mSkillNo`, the
///   `mCustomSkill`s) hold a job's skill indices and levels, not the numbers the skill
///   message files key their names by, and most of their records name no job; a skill's name is
///   its record's `mMsgIndex` or `mMsgNameIndex`, a message of its job's skill names.
///
/// Message members whose message file neither the reader nor the file's name gives are not
/// named: `cAIPawnAutoWordNode::mPersonalityMsgNos`, `rAcquirement::cSkillLevelData::mMsgExpIndex`,
/// `nKeyConfigTextTable::cKeyText`'s `mDetailMsgId` and `mGroupMsgId`, `cKeyCustomParam::mGmdId`,
/// `cTbl2ChatMacro::mHelpMsgId`, `rLocationData::Data::mMessageNo`, `rCycleQuestInfo`'s
/// `mContentNameIdx` and `mSituationNameIdx`, and `rTutorialDialogMessage::mCategoryGmdIdx`.
/// `cMsgData::mMsgSerial` numbers a message within its set, and
/// `cAreaMasterRankData::mMsgGroupSerial` a message group of the area master's own message set,
/// which no file of the area names.
///
/// An integer field is named by an enum only where its type is the enum, or where the code that
/// reads it converts the value to the enum: a field whose enum only its name or its class's
/// nested enums suggest is not named.
pub(super) const RULES: &[Rule] = &[
    stage("rAreaMasterSpotData", "CAreaMasterSpotData", "stage_no_map"),
    stage("rEventParam", "CEventParam", "stage"),
    stage("rLayoutGroupParamList", "GroupParam", "stage"),
    stage("rLayoutGroupParamList", "GroupParam", "load_stage_no"),
    stage("rNpcIsNoSetPS3", "CNpcIsNoSetPS3", "stage_no"),
    stage("rNpcIsUseJobParamEx", "CNpcIsUseJobParamEx", "stage_no"),
    stage("rNpcMeetingPlace", "CNpcMeetingPlace", "stage_no"),
    stage("rStageMap", "CStageMap", "stage_no"),
    stage("rStageToSpot", "CStageToSpot", "stage_no"),
    stage("rWarpLocation", "CWarpLocation", "stage_no"),
    stage("rAreaInfoStage", "RAreaInfoStageCAreaInfoStage", "stage_no"),
    stage(
        "rCycleQuestInfo",
        "RCycleQuestInfoCCycleQuestInfo",
        "gather_stage_no",
    ),
    stage("rDungeonMarker", "DungeonMarkerV1", "warp_stage_no"),
    stage(
        "rDungeonMarker",
        "RDungeonMarkerCWarpInfo",
        "target_stage_no",
    ),
    stage("rFieldAreaAdjoinList", "AdjoinInfo", "destination_stage_no"),
    stage("rFieldAreaAdjoinList", "AdjoinInfo", "next_stage_no"),
    stage("rFieldAreaList", "FieldAreaInfo", "stage_no_list"),
    stage("rFieldAreaList", "FieldAreaInfo", "belong_stage_no_list"),
    stage(
        "rFieldAreaMarkerInfo",
        "RFieldAreaMarkerInfoCMarkerInfo",
        "stage_no",
    ),
    stage("rFieldMapData", "FieldMapPoint", "stage_no"),
    stage("rMapSpotStageList", "SpotStage", "stage_no"),
    stage("rQuestMarkerInfo", "QuestMarkerInfoV1", "stage_no"),
    stage("rSoundAreaInfo", "SoundAreaInfoV15", "stage_no"),
    stage("rStageAdjoinList", "AdjoinList", "stage_no"),
    stage("rStageAdjoinList", "AdjoinInfo", "destination_stage_no"),
    stage("rStageAdjoinList", "AdjoinInfo", "next_stage_no"),
    stage("rStageAdjoinList", "AdjoinListV3", "stage_no"),
    stage("rStageAdjoinList", "AdjoinInfoV3", "destination_stage_no"),
    stage("rStageAdjoinList", "AdjoinInfoV3", "next_stage_no"),
    stage("rStageInfo", "Info", "stage_no"),
    stage("rStageList", "Info", "stage_no"),
    quest("rEventParam", "CEventParam", "quest_id"),
    quest("rJobMasterCtrl", "CJobMasterCtrl", "job_tutorial_quest_id"),
    quest(
        "rJobMasterCtrl",
        "CJobMasterCtrl",
        "job_master_tutorial_quest_id",
    ),
    quest("rNpcIsNoSetPS3", "CNpcIsNoSetPS3", "quest_id"),
    quest("rNpcIsUseJobParamEx", "CNpcIsUseJobParamEx", "quest_id"),
    quest("rQuestHistoryData", "CQuestHistoryData", "quest_id"),
    quest("rLayout", "OmWarp", "text_quest_no"),
    quest("rLayout", "OmCtrl", "quest_id"),
    quest("rLayout", "OmText", "text_quest_no"),
    quest("rLayout", "OmDoor", "text_quest_no"),
    quest("rLayout", "OmDoor", "quest_id"),
    quest("rLayout", "OmBowlOfLife", "quest_id"),
    quest("rLayout", "OmBlock", "quest_id"),
    quest("rLayout", "OmEx", "quest_id"),
    quest("rLayout", "OmOldDoor", "quest_id"),
    quest("rLayout", "OmOneWay", "quest_id"),
    quest("rStageAdjoinList", "JumpPosition", "quest_id"),
    quest("rStageAdjoinList", "AdjoinInfoV3", "quest_id"),
    quest("rLayoutGroupParamList", "GroupParam", "quest_no"),
    quest("rFieldMapData", "FieldMapPoint", "quest_id"),
    quest("rFieldAreaAdjoinList", "Position", "quest_id"),
    quest(
        "rJobTutorialQuestList",
        "RJobTutorialQuestListCQuestId",
        "quest_id",
    ),
    quest(
        "rSituationMsgCtrl",
        "RSituationMsgCtrlCSituationData",
        "start_quest_id",
    ),
    quest(
        "rSituationMsgCtrl",
        "RSituationMsgCtrlCSituationData",
        "end_quest_id",
    ),
    quest(
        "rTutorialList",
        "RTutorialListCTutorialNode",
        "open_quest_id",
    ),
    quest(
        "rTutorialQuestGroup",
        "RTutorialQuestGroupCGroup",
        "quest_ids",
    ),
    rule(
        NameKind::Item,
        "rAreaMasterSpotDetailData",
        "CSpotItemData",
        "item_id",
    ),
    rule(
        NameKind::Item,
        "rCraftQuality",
        "CCraftQualityData",
        "item_no",
    ),
    rule(NameKind::Item, "rEquipPreset", "CEquipPreset", "item_id"),
    rule(
        NameKind::Item,
        "rFurnitureItem",
        "CFurnitureItem",
        "item_id",
    ),
    rule(
        NameKind::Item,
        "rGatheringItem",
        "CGatheringItem",
        "item_no",
    ),
    rule(NameKind::Item, "rItemList", "ItemParam", "item_id"),
    rule(NameKind::Item, "rLayout", "OmCtrl", "key_item_no"),
    rule(NameKind::Item, "rRoomWearParam", "CRoomWearParam", "item"),
    rule(
        NameKind::Npc,
        "rCycleQuestInfo",
        "RCycleQuestInfoCCycleQuestInfo",
        "gather_npc_id",
    ),
    rule(NameKind::Npc, "rLayout", "Npc", "npc_id"),
    rule(NameKind::Npc, "rMsgSet", "MsgGroup", "npc_id"),
    rule(NameKind::Npc, "rNpcLedgerList", "Item", "npc_id"),
    rule(
        NameKind::Npc,
        "rNpcMeetingPlace",
        "CNpcMeetingPlace",
        "npc_id",
    ),
    rule(
        NameKind::Enemy,
        "rEmBaseInfoSv",
        "CEmBaseInfoSv",
        "enemy_id",
    ),
    rule(
        NameKind::Enemy,
        "rEnemyGroup",
        "CEnemyGroupCEmList",
        "em_id",
    ),
    rule(
        NameKind::Enemy,
        "rLargeCameraParam",
        "CLargeCameraParam",
        "em_id",
    ),
    rule(
        NameKind::EnemyGroup,
        "rAreaMasterSpotDetailData",
        "CSpotEnemyData",
        "enemy_group_id",
    ),
    rule(
        NameKind::EnemyGroup,
        "rEnemyGroup",
        "CEnemyGroup",
        "enemy_group_id",
    ),
    rule(
        NameKind::NamedEnemy,
        "rAreaMasterSpotDetailData",
        "CSpotEnemyData",
        "enemy_named_id",
    ),
    rule(
        NameKind::Job,
        "rAIPawnSkillParamTbl",
        "CAIPawnSkillParamNode",
        "job",
    ),
    rule(
        NameKind::Job,
        "rDmJobAdjParam",
        "CDmJobAdjParam",
        "job_type",
    ),
    rule(
        NameKind::Job,
        "rDmJobPawnAdjParam",
        "CDmJobPawnAdjParam",
        "job_type",
    ),
    rule(NameKind::Job, "rJobMasterCtrl", "CJobMasterCtrl", "job_id"),
    rule(NameKind::Job, "rNpcLedgerList", "Item", "job_id"),
    rule(
        NameKind::Job,
        "rPrologueHmStatus",
        "CPrologueHmStatus",
        "job",
    ),
    rule(NameKind::Area, "rAreaInfo", "RAreaInfoCAreaInfo", "area_id"),
    rule(
        NameKind::Area,
        "rAreaInfoJointArea",
        "RAreaInfoJointAreaCAreaInfoJointArea",
        "area_id",
    ),
    rule(
        NameKind::Area,
        "rAreaInfoStage",
        "RAreaInfoStageCAreaInfoStage",
        "area_id",
    ),
    rule(NameKind::Area, "rFieldAreaList", "FieldAreaInfo", "area_id"),
    rule(
        NameKind::Area,
        "rJobMasterCtrl",
        "CJobMasterCtrl",
        "area_id",
    ),
    rule(
        NameKind::Area,
        "rLandInfo",
        "RLandInfoCLandInfoCLandAreaInfo",
        "area_id",
    ),
    rule(NameKind::Area, "rStageCustom", "Area", "area_no"),
    rule(NameKind::Area, "rStartPosArea", "CStartPosArea", "area_id"),
    rule(NameKind::Area, "rWarpLocation", "CWarpLocation", "area_id"),
    rule(NameKind::StageArea, "rLayoutGroupParamList", "Id", "area"),
    rule(
        NameKind::FieldArea,
        "rFieldAreaAdjoinList",
        "AdjoinList",
        "field_area_id",
    ),
    rule(
        NameKind::FieldArea,
        "rFieldAreaList",
        "FieldAreaInfo",
        "field_area_id",
    ),
    rule(
        NameKind::FieldArea,
        "rFieldAreaMarkerInfo",
        "FieldAreaMarkerInfoV1",
        "field_area_id",
    ),
    rule(
        NameKind::Spot,
        "rAreaMasterSpotData",
        "CAreaMasterSpotData",
        "spot_id",
    ),
    rule(
        NameKind::Spot,
        "rAreaMasterSpotDetailData",
        "CAreaMasterSpotDetailData",
        "spot_id",
    ),
    rule(NameKind::Spot, "rStageToSpot", "CStageToSpot", "spot_id"),
    rule(NameKind::Spot, "rWarpLocation", "CWarpLocation", "spot_id"),
    rule(NameKind::Land, "rFieldAreaList", "FieldAreaInfo", "land_id"),
    rule(NameKind::Land, "rLandInfo", "RLandInfoCLandInfo", "land_id"),
    message(
        "rItemList",
        "ItemParam",
        "name_id",
        MessageFile::At(ITEM_NAMES),
    ),
    message(
        "rStageList",
        "Info",
        "message_id",
        MessageFile::At(STAGE_NAMES),
    ),
    message(
        "rFieldAreaList",
        "FieldAreaInfo",
        "gmd_idx",
        MessageFile::At(FIELD_AREA_NAMES),
    ),
    message(
        "rNpcLedgerList",
        "Item",
        "name_id",
        MessageFile::At(NPC_NAMES),
    ),
    message(
        "rNpcLedgerList",
        "Item",
        "class_name_id",
        MessageFile::At(NPC_CLASS_NAMES),
    ),
    message(
        "rEnemyGroup",
        "CEnemyGroup",
        "msg_index",
        MessageFile::At(ENEMY_NAMES),
    ),
    message(
        "rAchievement",
        "CAchievementData",
        "message_index",
        MessageFile::At(ACHIEVEMENT_NAMES),
    ),
    message(
        "rAcquirement-rAbilityData",
        "RAcquirementCAbilityData",
        "msg_name_index",
        MessageFile::At(ABILITY_NAMES),
    ),
    message(
        "rAcquirement-rAbilityData",
        "RAcquirementCAbilityData",
        "msg_exp_index",
        MessageFile::At(ABILITY_INFO),
    ),
    message(
        "rFurnitureGroup",
        "CFurnitureGroup",
        "gmd_idx",
        MessageFile::At(FURNITURE_GROUP_NAMES),
    ),
    message(
        "rFurnitureLayout",
        "CFurnitureLayout",
        "gmd_idx",
        MessageFile::At(FURNITURE_LAYOUT_NAMES),
    ),
    message(
        "rTutorialList",
        "RTutorialListCTutorialNode",
        "title_gmd_idx",
        MessageFile::At(TUTORIAL_GUIDE),
    ),
    message(
        "rTutorialDialogMessage",
        "TutorialDialogMessageV2",
        "title_gmd_idx",
        MessageFile::Keyed(TUTORIAL_GUIDE, "TUTORIAL_"),
    ),
    message(
        "rTutorialDialogMessage",
        "RTutorialDialogMessageCDialogPage",
        "text_gmd_idx",
        MessageFile::Beside(tutorial_steps),
    ),
    message(
        "rAcquirement-rNormalSkillData",
        "RAcquirementCNormalSkillData",
        "msg_index",
        MessageFile::Beside(normal_skill_names),
    ),
    message(
        "rAcquirement-rCustomSkillData",
        "RAcquirementCCustomSkillData",
        "msg_name_index",
        MessageFile::Beside(custom_skill_names),
    ),
    message(
        "rMsgSet",
        "MsgData",
        "gmd_index",
        MessageFile::Beside(msg_set_messages),
    ),
    message(
        "rQuestTextData",
        "TextData",
        "msg_gmd_idx",
        MessageFile::Beside(quest_text_messages),
    ),
    message(
        "rAreaMasterSpotData",
        "CAreaMasterSpotData",
        "message_id",
        MessageFile::Beside(spot_infos),
    ),
    enumerated(
        "rLayoutGroupParamList",
        "GroupParam",
        "kill_area_type",
        "cGroupParam::KILL_AREA_TYPE",
    ),
    enumerated(
        "rGUIFont",
        "DynamicTextures",
        "texture_format",
        "nDraw::FORMAT_TYPE",
    ),
    enumerated(
        "rStaminaDecTbl",
        "StaminaDecList",
        "value_type",
        "nStamina::VALUE_TYPE",
    ),
    enumerated(
        "rStaminaDecTbl",
        "StaminaDecList",
        "c_type",
        "nStamina::CONTINUATION_TYPE",
    ),
    enumerated(
        "rStaminaDecTbl",
        "StaminaDecList",
        "execute_type",
        "nStamina::UPDATE_TYPE",
    ),
    resource("rOmParam", "OmParam", "model"),
    resource("rOmParam", "OmParam", "obj_collision"),
    resource("rOmParam", "OmParam", "motion_list"),
    resource("rOmParam", "OmParam", "sound_motion_se"),
    resource("rOmParam", "OmParam", "effect_provider"),
    resource("rOmParam", "OmParam", "sound_request"),
    resource("rOmParam", "OmParam", "swing_model"),
    resource("rOmParam", "OmParam", "soft_body"),
    resource("rOmParam", "OmParam", "rigid_body"),
    resource("rOmParam", "OmParam", "br_rigid_body"),
    resource("rOmParam", "OmParam", "br_model"),
    resource("rOmParam", "OmParam", "br_soft_body"),
    resource("rOmParam", "OmParam", "caught"),
    resource("rOmParam", "OmParam", "zone"),
    resource("rOmParam", "OmParam", "om_zone"),
    resource("rOmParam", "OmParam", "joint_info"),
    resource("rOmParam", "OmParam", "collision"),
    resource("rStageCustomParts", "Info", "efc_color_zone"),
    resource("rStageCustomParts", "Info", "efc_ctrl_zone"),
    resource("rStageCustomParts", "Info", "indoor_zone_scr"),
    resource("rStageCustomParts", "Info", "indoor_zone_efc"),
    resource("rStageCustomParts", "Info", "light_and_fog_zone"),
    resource("rStageCustomParts", "Info", "sound_area_info"),
    resource("rStageCustomParts", "Info", "zone_unit_ctrl"),
    resource("rStageCustomParts", "Info", "zone_status"),
    resource("rStageCustomPartsEx", "Info", "efc_color_zone"),
    resource("rStageCustomPartsEx", "Info", "efc_ctrl_zone"),
    resource("rStageCustomPartsEx", "Info", "indoor_zone_scr"),
    resource("rStageCustomPartsEx", "Info", "indoor_zone_efc"),
    resource("rStageCustomPartsEx", "Info", "light_and_fog_zone"),
    resource("rStageCustomPartsEx", "Info", "sound_area_info"),
    resource("rStageCustomPartsEx", "Info", "zone_unit_ctrl"),
    resource("rStageCustomPartsEx", "Info", "zone_status"),
    resource("rEditStageParam", "Info", "sky_wep"),
    resource("rEditStageParam", "Info", "room_wep"),
    resource("rEditStageParam", "Info", "epv"),
    resource("rStageJoint", "JointInfo", "efc_color_zone"),
    resource("rStageJoint", "JointInfo", "efc_ctrl_zone"),
    resource("rStageJoint", "JointInfo", "indoor_zone_scr"),
    resource("rStageJoint", "JointInfo", "indoor_zone_efc"),
    resource("rStageJoint", "JointInfo", "light_and_fog_zone"),
    resource("rStageJoint", "JointInfo", "zone_unit_ctrl"),
    resource("rStageJoint", "JointInfo", "zone_status"),
    // `cChildRegionStatus::setParamFromRes` converts the value to the enum of its own
    // `mCorePointType`.
    enumerated(
        "rChildRegionStatusParam",
        "CChildRegionStatusParam",
        "core_point_type",
        "nRegionStatus::CORE_POINT_TYPE",
    ),
    // `uDDOModel::makeOcdAttackInfo` converts the value to the enum
    // `cOcdDamageInfo::getOcdDataEnchantTarget` takes.
    enumerated(
        "rAttackParam",
        "CAttackParam",
        "element_type2",
        "nDDOGame::ELEMENT_TYPE",
    ),
];
