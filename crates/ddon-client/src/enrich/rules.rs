//! The fields [`Enricher`](super::Enricher) names: each a document's class, the struct's type
//! name and the field's key, with what its value is looked up as.

use super::{
    ABILITY_INFO, ABILITY_NAMES, ACHIEVEMENT_CATEGORIES, ACHIEVEMENT_NAMES,
    CLAN_FURNITURE_LAYOUT_NAME, ENEMY_NAMES, FIELD_AREA_NAMES, FURNITURE_GROUP_NAMES,
    FURNITURE_LAYOUT_NAMES, INSTITUTION_NAMES, ITEM_NAMES, NPC_CLASS_NAMES, NPC_NAMES, NameKind,
    SPOT_CATEGORY, STAGE_NAMES, TUTORIAL_GUIDE, TUTORIAL_GUIDE_CATEGORY,
};
use rustc_hash::FxHashMap;
use std::sync::OnceLock;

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
    /// A bitset whose bits are named by the enum of this qualified name.
    Flags(&'static str, Bits),
    /// A `cResPath` id, the resource it names.
    Resource,
}

/// How an enum's enumerator values map to bits in a bitset.
#[derive(Clone, Copy)]
pub(super) enum Bits {
    /// Each enumerator's value is a bitmask.
    Mask,
    /// Each enumerator's value is a bit index (`1 << value`).
    Position,
}

/// The message file a field's value is a message of.
#[derive(Clone, Copy)]
pub(super) enum MessageFile {
    /// This file, the value its message's index.
    At(&'static str),
    /// The first file in the slice whose message at `value` is present and non-empty.
    First(&'static [&'static str]),
    /// This file, `value - 1` its message's index.
    OneBasedAt(&'static str),
    /// This file, the value naming the message keyed `<prefix><value>`.
    Keyed(&'static str, &'static str),
    /// The file the document's own path gives, the value its message's index; none for a
    /// document read from no path in the client folder, or from a path not named so.
    Beside(fn(&str) -> Option<String>),
}

/// A field whose meaning depends on a sibling field of the same enclosing record.
pub(super) struct CrossRule {
    pub(super) class: &'static str,
    pub(super) record: &'static str,
    pub(super) field: &'static str,
    pub(super) when: Option<(&'static str, i128)>,
    pub(super) kind: CrossLookup,
}

/// How a cross-field rule looks up its value.
#[derive(Clone, Copy)]
pub(super) enum CrossLookup {
    /// A job id (`NameKind::Job`).
    Job,
    /// A skill number paired with the sibling `job_field` in the enclosing record.
    Skill { job_field: &'static str },
}

/// Every cross-field rule that applies to `class`.
pub(super) fn cross_rules_for(class: &str) -> &'static [&'static CrossRule] {
    static BY_CLASS: OnceLock<FxHashMap<&'static str, Vec<&'static CrossRule>>> = OnceLock::new();
    let map = BY_CLASS.get_or_init(|| {
        let mut map: FxHashMap<&'static str, Vec<&'static CrossRule>> = FxHashMap::default();
        for rule in CROSS_RULES {
            map.entry(rule.class).or_default().push(rule);
        }
        map
    });
    map.get(class).map_or(&[], Vec::as_slice)
}

/// Cross-field rules where an enclosing record carries both the condition/job and the target id.
///
/// `rItemList::rParam` encodes `SKILL_LEARN` (`kind_type == 130`) as `(param1 = job_id, param2 = skill_no)`.
pub(super) const CROSS_RULES: &[CrossRule] = &[
    CrossRule {
        class: "rItemList",
        record: "Param",
        field: "param1",
        when: Some(("kind_type", 130)),
        kind: CrossLookup::Job,
    },
    CrossRule {
        class: "rItemList",
        record: "Param",
        field: "param2",
        when: Some(("kind_type", 130)),
        kind: CrossLookup::Skill {
            job_field: "param1",
        },
    },
];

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

const fn item(class: &'static str, record: &'static str, field: &'static str) -> Rule {
    rule(NameKind::Item, class, record, field)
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

const fn resource(class: &'static str, record: &'static str, field: &'static str) -> Rule {
    Rule {
        class,
        record,
        field,
        lookup: Lookup::Resource,
    }
}

/// Every enrichment rule across all rule tables.
pub(super) fn all_rules() -> impl Iterator<Item = &'static Rule> {
    RULES
        .iter()
        .chain(super::enum_rules::ENUM_RULES.iter())
        .chain(super::fsm_rules::FSM_RULES.iter())
        .chain(super::class_rules::CLASS_RULES.iter())
}

/// Pre-indexed rules for a single document class, keyed by `(record, field)`.
pub(super) struct ClassRules {
    by_holder: FxHashMap<(&'static str, &'static str), &'static Rule>,
}

impl ClassRules {
    pub(super) fn get(&self, record: &str, field: &str) -> Option<&'static Rule> {
        self.by_holder.get(&(record, field)).copied().or_else(|| {
            let base = super::class_rules::strip_season_suffix(record)?;
            self.by_holder.get(&(base, field)).copied()
        })
    }
}

/// Every rule that applies to `class`, indexed by `(record, field)`.
pub(super) fn rules_for(class: &str) -> Option<&'static ClassRules> {
    static BY_CLASS: OnceLock<FxHashMap<&'static str, ClassRules>> = OnceLock::new();
    let map = BY_CLASS.get_or_init(|| {
        let mut map: FxHashMap<&'static str, ClassRules> = FxHashMap::default();
        for rule in all_rules() {
            map.entry(rule.class)
                .or_insert_with(|| ClassRules {
                    by_holder: FxHashMap::default(),
                })
                .by_holder
                .entry((rule.record, rule.field))
                .or_insert(rule);
        }
        map
    });
    map.get(class)
}

/// `normal_skill_data_<job>.nsd`'s skill names: `normal_skill_name_<job>.gmd`.
fn normal_skill_names(file: &str) -> Option<String> {
    crate::deps::text::normal_skill_gmd(file)
}

/// `costom_skill_data_<job>.csd`'s skill names: `custom_skill_name_<job>.gmd`.
fn custom_skill_names(file: &str) -> Option<String> {
    crate::deps::text::custom_skill_gmd(file)
}

/// A message set's messages: the `.gmd` beside the `.mss`, of the same name.
fn msg_set_messages(file: &str) -> Option<String> {
    crate::deps::text::msg_set_gmd(file)
}

/// A quest's text data's messages: `<quest>/ui/00_param/quest_text/<name>.qtd`'s are
/// `<quest>/ui/00_message/quest_info/<name>.gmd`.
fn quest_text_messages(file: &str) -> Option<String> {
    crate::deps::text::quest_text_gmd(file)
}

/// A tutorial dialog's pages: `<guide>/ui/00_param/tutorial_guide/tutorial_guide_<n>.tdm`'s are
/// `<guide>/ui/00_message/tutorial_guide/steps/tutorial_guide_step<n>.gmd`.
fn tutorial_steps(file: &str) -> Option<String> {
    crate::deps::text::tutorial_steps_gmd(file)
}

/// An area master's spots' texts: `<ui>/00_param/master/am_spot_<area>.ams`'s are
/// `<ui>/00_message/master/area<area>_spot_info.gmd`, the area without leading zeros.
fn spot_infos(file: &str) -> Option<String> {
    crate::deps::text::area_spot_gmd(file)
}

/// The fields named, each by its reader's member (`mStageNo`, `mQuestId`, …) under the
/// field's key.
///
/// A `cSetInfoOmWarp`'s `stage_no`, `quest_no` and `spot_id` are lists of its destinations, a
/// stage, quest and spot per slot, each slot named beside it; 0 marks an empty slot.
///
/// Members whose values are not the key their names suggest are not named:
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
    // `rQuestList`'s quest stage object (class `0x210bb508`): the stage its quest groups are
    // set in.
    stage("rQuestList", "0x210bb508", "mStageNo"),
    // `rScenario`'s area jump argument (class `0x40bcb086`): the stage jumped to, beside the
    // position number `mPosNo` in it.
    stage("rScenario", "0x40bcb086", "mStageNo"),
    // An AI FSM's layout order: the stage whose layout it sets.
    stage("rAIFSM", "cFSMOrderParamSetLayout", "mStageNo"),
    // An AI FSM's enemy set: each enemy's id, the `em<id in hex>` its `mFSMName` names.
    rule(
        NameKind::Enemy,
        "rAIFSM",
        "cFSMOrderParamSetEnemy::cSetEmInfo",
        "mEnemyId",
    ),
    stage("rLayout", "OmWarp", "stage_no"),
    quest("rLayout", "OmWarp", "quest_no"),
    rule(NameKind::Spot, "rLayout", "OmWarp", "spot_id"),
    quest("rAIFSM", "cFSMOrderParamIsMyQuestFlag", "mQuestId"),
    quest("rAIFSM", "cFSMOrderParamQuestInfo", "mQuestId"),
    quest("rAIFSM", "cFSMOrderParamFlagQuest", "mQuestNo"),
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
    quest("rQuestSequenceList", "CQuestSequence", "qst_id"),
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
    // `cEquipData::setHumanEnemyEquip` passes each slot of `cHumanEnemyEquip` to `setEquipNoItemParam`.
    item("rHumanEnemyEquip", "CHumanEnemyEquip", "main_weapon_id"),
    item("rHumanEnemyEquip", "CHumanEnemyEquip", "sub_weapon_id"),
    item("rHumanEnemyEquip", "CHumanEnemyEquip", "wear_top_id"),
    item("rHumanEnemyEquip", "CHumanEnemyEquip", "wear_bottom_id"),
    item("rHumanEnemyEquip", "CHumanEnemyEquip", "head_id"),
    item("rHumanEnemyEquip", "CHumanEnemyEquip", "armor_id"),
    item("rHumanEnemyEquip", "CHumanEnemyEquip", "hand_id"),
    item("rHumanEnemyEquip", "CHumanEnemyEquip", "leg_id"),
    item("rHumanEnemyEquip", "CHumanEnemyEquip", "accessory_id"),
    item("rHumanEnemyEquip", "CHumanEnemyEquip", "jewelry"),
    rule(
        NameKind::Npc,
        "rCycleQuestInfo",
        "RCycleQuestInfoCCycleQuestInfo",
        "gather_npc_id",
    ),
    rule(NameKind::Npc, "rLayout", "Npc", "npc_id"),
    rule(NameKind::Npc, "rQuestList", "cSetInfoNpc", "mNpcId"),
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
    rule(NameKind::Enemy, "rSoundBossBgm", "BossBgm", "enemy_id"),
    // `cLayoutPreset::mID`: the enemy a layout's preset keyword (`em010100`) sets.
    rule(NameKind::Enemy, "rLayoutPreset", "CLayoutPreset", "id"),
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
    rule(NameKind::NamedEnemy, "rNamedParam", "CNamedParam", "id"),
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
        "rAchievement",
        "CAchievementData",
        "category",
        MessageFile::Keyed(ACHIEVEMENT_CATEGORIES, "ACHIEVEMENT_CATEGORY_"),
    ),
    message(
        "rNpcLedgerList",
        "Institution",
        "institution_id",
        MessageFile::Keyed(INSTITUTION_NAMES, "FUNC_SELECT_NAME_"),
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
        MessageFile::First(&[FURNITURE_LAYOUT_NAMES, CLAN_FURNITURE_LAYOUT_NAME]),
    ),
    message(
        "rTutorialList",
        "RTutorialListCTutorialNode",
        "title_gmd_idx",
        MessageFile::At(TUTORIAL_GUIDE),
    ),
    message(
        "rTutorialList",
        "RTutorialListCTutorialNode",
        "category",
        MessageFile::At(TUTORIAL_GUIDE_CATEGORY),
    ),
    message(
        "rAreaMasterSpotData",
        "CAreaMasterSpotData",
        "category_no",
        MessageFile::OneBasedAt(SPOT_CATEGORY),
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
    resource("rLayout", "LinkParam", "fsm_cam"),
    resource("rLayout", "OmLever", "fsm_cam_ev"),
    resource("rIKCtrl", "IKCtrlHead", "cns_ik_res_path_r_arm"),
    resource("rIKCtrl", "IKCtrlHead", "cns_ik_res_path_l_arm"),
    resource("rIKCtrl", "IKCtrlHead", "cns_ik_res_path_r_leg"),
    resource("rIKCtrl", "IKCtrlHead", "cns_ik_res_path_l_leg"),
    resource("rIKCtrl", "IKCtrlHead", "fullbody_ik_res_path"),
    resource("rReplaceWardGmdList", "CReplaceWardGmdList", "gmd_res_path"),
    resource("rWeaponResTable", "CWeaponResTable", "mp_model_res"),
    resource("rWeaponResTable", "CWeaponResTable", "mp_model_res2"),
    resource(
        "rWeaponResTable",
        "CWeaponResTable",
        "mp_deform_weight_map_res",
    ),
    resource("rWeaponResTable", "CWeaponResTable", "mp_eff_res"),
    resource("rWeaponResTable", "CWeaponResTable", "mp_snd_res"),
    resource("rWeaponResTable", "CWeaponResTable", "mp_montage_res"),
    resource("rWeaponResTable", "CWeaponResTable", "mp_montage_res2"),
    resource("rWepCateResTbl", "CWepCateResTbl", "mp_eff_res"),
    resource("rWepCateResTbl", "CWepCateResTbl", "mp_snd_res"),
    resource("rWeatherInfoTbl", "CWSCEpv", "resource"),
    resource("rWeatherInfoTbl", "CWSCSound", "resource"),
    resource("rWeatherInfoTbl", "CWSCSoundRnd", "resource_id"),
    resource(
        "rCharacterEditModelPalette",
        "CCharacterEditModelPalette",
        "path",
    ),
    resource(
        "rCharacterEditPresetPalette",
        "CCharacterEditPresetPalette",
        "path",
    ),
    resource(
        "rCharacterEditTexturePalette",
        "CCharacterEditTexturePalette",
        "path",
    ),
    stage("rWeatherInfoTbl", "CWSCEpv", "enable_stage_no"),
    stage("rWeatherInfoTbl", "CWSCEpv", "disable_stage_no"),
    stage("rWeatherInfoTbl", "CWSCSound", "enable_stage_no"),
    stage("rWeatherInfoTbl", "CWSCSound", "disable_stage_no"),
    stage("rWeatherInfoTbl", "CWSCSoundRnd", "enable_stage_no"),
    stage("rWeatherInfoTbl", "CWSCSoundRnd", "disable_stage_no"),
    stage("rWeatherInfoTbl", "CWSCSoundVolume", "enable_stage_no"),
    stage("rWeatherInfoTbl", "CWSCSoundVolume", "disable_stage_no"),
    stage("rWeatherInfoTbl", "CWSCTimer", "enable_stage_no"),
    stage("rWeatherInfoTbl", "CWSCTimer", "disable_stage_no"),
    stage("rWeatherInfoTbl", "CWeatherScriptCmd", "enable_stage_no"),
    stage("rWeatherInfoTbl", "CWeatherScriptCmd", "disable_stage_no"),
];
