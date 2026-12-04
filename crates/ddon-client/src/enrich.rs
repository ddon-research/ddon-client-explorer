//! Names for a document's raw values: what a stage number, a quest, item, NPC, enemy, job, area,
//! spot or land id stands for, from the client's own tables and message files, with the
//! translation's Japanese and English beside them when one is given.
//!
//! A field is named only where its value is a key of the kind its reader reads it as: each rule
//! names the class, the struct and the field. The values are found by walking the model's
//! values ([`walk`]), and each is placed by the path a document's reader names a value it
//! refuses (`data.tbl2.event_param.V18.records[0].stage`). A value no table has an entry for,
//! or whose entry is an empty message, is left unnamed and counted, never guessed.
//!
//! Each kind's name is a message of a message file, found by index or by key ([`NameKind`]
//! lists each kind's tables and files).
//!
//! The files come through the caller's reader, each read once and shared by every document
//! the [`Enricher`] names.

mod translation;
mod walk;

pub use translation::{Translated, Translation, TranslationError};

use crate::Layout;
use crate::Text;
use crate::core::Resource;
use crate::core::model;
use crate::field_area::FieldAreaList;
use crate::framed::AreaInfoStage;
use crate::gui_message::GuiMessage;
use crate::item_list::ItemList;
use crate::npc_ledger_list::NpcLedgerList;
use crate::stage_list::StageList;
use crate::tbl2::EnemyGroup;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// What a raw value stands for, and where its name is.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum NameKind {
    /// A stage number (`mStageNo`): `rStageList`'s `mMessageId` for it, a message of
    /// [`STAGE_NAMES`].
    Stage,
    /// A quest id (`mQuestId`): message 0 of the quest's own message file ([`quest_names`]).
    Quest,
    /// An item id (`mItemId`): `rItemList`'s `mNameId` for it, a message of [`ITEM_NAMES`],
    /// with the same message of [`ITEM_INFO`] as its description.
    Item,
    /// An NPC id (`mNpcId`): `rNpcLedgerList`'s `mNameId` for it, a message of [`NPC_NAMES`].
    Npc,
    /// An enemy id (`mEmId`): the `mMsgIndex` of the `rEnemyGroup` group whose `mEmList`
    /// holds it, a message of [`ENEMY_NAMES`].
    Enemy,
    /// An enemy group id (`mEnemyGroupId`): its `rEnemyGroup` group's `mMsgIndex`, a message of
    /// [`ENEMY_NAMES`].
    EnemyGroup,
    /// A named enemy's id (`mEnemyNamedId`): the message of [`NAMED_PARAMS`] keyed
    /// `namedparam_<id>`.
    NamedEnemy,
    /// A job (`mJob`): message `<job>` of [`JOB_NAMES`], keyed `JOB_NAME_<job>`.
    Job,
    /// An area id (`mAreaId`): the message of [`AREA_NAMES`] keyed `AREA_NAME_<id>`.
    Area,
    /// A stage number that stands for its area: `rAreaInfoStage`'s `mAreaId` for it, named as
    /// [`Area`](Self::Area) is.
    StageArea,
    /// A field area id (`mFieldAreaId`): `rFieldAreaList`'s `mGmdIdx` for it, a message of
    /// [`FIELD_AREA_NAMES`].
    FieldArea,
    /// A spot id (`mSpotId`): the message of [`SPOT_NAMES`] keyed `SPOT_NAME_<id>`.
    Spot,
    /// A land id (`mLandId`): message `<id> - 1` of [`LAND_NAMES`], keyed `LAND_NAME_<id>`.
    Land,
}

impl NameKind {
    /// The kind's name in a report.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Stage => "stage",
            Self::Quest => "quest",
            Self::Item => "item",
            Self::Npc => "npc",
            Self::Enemy => "enemy",
            Self::EnemyGroup => "enemy_group",
            Self::NamedEnemy => "named_enemy",
            Self::Job => "job",
            Self::Area => "area",
            Self::StageArea => "stage_area",
            Self::FieldArea => "field_area",
            Self::Spot => "spot",
            Self::Land => "land",
        }
    }
}

/// A raw value's name: the message that names it, where it is, and its translation.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    /// What the value is.
    pub kind: NameKind,
    /// The message's text in the client.
    pub name: Text,
    /// The message file, its path in the client folder.
    pub gmd: String,
    /// The message's index in it.
    pub message: u32,
    /// The message's key, where the name is found by its key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<Text>,
    /// The description beside the name: an item's message of [`ITEM_INFO`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Text>,
    /// The translation's Japanese text of the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub japanese: Option<String>,
    /// The translation's English text of the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub english: Option<String>,
}

/// A value of a named kind no table has an entry for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unnamed {
    pub kind: NameKind,
    /// The value's place in the document.
    pub path: String,
    pub value: i128,
}

/// A document's names: each named value by its place, and the values left unnamed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Enrichment {
    pub named: BTreeMap<String, Named>,
    pub unnamed: Vec<Unnamed>,
}

/// One field whose value is a key of `kind`: the document's class, the struct's type name and
/// the field's key.
struct Rule {
    class: &'static str,
    record: &'static str,
    field: &'static str,
    kind: NameKind,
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
        kind,
    }
}

const fn stage(class: &'static str, record: &'static str, field: &'static str) -> Rule {
    rule(NameKind::Stage, class, record, field)
}

const fn quest(class: &'static str, record: &'static str, field: &'static str) -> Rule {
    rule(NameKind::Quest, class, record, field)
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
///   message files key their names by, and most of their records name no job.
const RULES: &[Rule] = &[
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
];

/// The stage list's file.
pub const STAGE_LIST: &str = "base/scr/stage_list.slt";
/// The stage names' message file.
pub const STAGE_NAMES: &str = "ui/gui_cmn/ui/00_message/common/stage_list.gmd";
/// The item list's file.
pub const ITEM_LIST: &str = "base/etc/itemlist.ipa";
/// The item names' message file.
pub const ITEM_NAMES: &str = "ui/gui_cmn/ui/00_message/common/item_name.gmd";
/// The item descriptions' message file, a message per item name.
pub const ITEM_INFO: &str = "ui/item_info/ui/00_message/common/item_info.gmd";
/// The NPC ledger's file.
pub const NPC_LEDGER: &str = "npc/npc_common/etc/npc/npc.nll";
/// The NPC names' message file.
pub const NPC_NAMES: &str = "npc/npc_common/ui/00_message/npc/npc_name.gmd";
/// The enemy groups' file.
pub const ENEMY_GROUPS: &str = "game_common/param/enemy_group.emg";
/// The enemy names' message file.
pub const ENEMY_NAMES: &str = "ui/gui_cmn/ui/00_message/enemy/enemy_name.gmd";
/// The named enemies' message file.
pub const NAMED_PARAMS: &str = "ui/gui_cmn/ui/00_message/named/named_param.gmd";
/// The job names' message file.
pub const JOB_NAMES: &str = "ui/gui_cmn/ui/00_message/common/job_name.gmd";
/// The area names' message file.
pub const AREA_NAMES: &str = "ui/gui_cmn/ui/00_message/common/area_list.gmd";
/// The stages' areas' file.
pub const AREA_STAGES: &str = "game_common/scr/area_stage_list.ars";
/// The field area list's file.
pub const FIELD_AREA_LIST: &str = "game_common/etc/FieldArea/field_area_list.fal";
/// The field area names' message file.
pub const FIELD_AREA_NAMES: &str = "game_common/ui/00_message/common/field_area_name.gmd";
/// The spot names' message file.
pub const SPOT_NAMES: &str = "ui/gui_cmn/ui/00_message/common/spot_name.gmd";
/// The land names' message file.
pub const LAND_NAMES: &str = "ui/gui_cmn/ui/00_message/common/land_name.gmd";

/// Quest `id`'s message file, which names the quest in message 0.
pub fn quest_names(id: u32) -> String {
    format!("quest/q{id:08}/ui/00_message/quest_info/q{id:08}_00.gmd")
}

/// A table that gives a value of one kind the number its name is found by, read from one file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Table {
    /// `rStageList`: stage number to `mMessageId`.
    Stages,
    /// `rItemList`: item id to `mNameId`.
    Items,
    /// `rNpcLedgerList`: NPC id to `mNameId`.
    Npcs,
    /// `rEnemyGroup`: each `mEmList` enemy id to its group's `mMsgIndex`.
    Enemies,
    /// `rEnemyGroup`: group id to `mMsgIndex`.
    EnemyGroups,
    /// `rAreaInfoStage`: stage number to `mAreaId`.
    AreaStages,
    /// `rFieldAreaList`: field area id to `mGmdIdx`.
    FieldAreas,
}

impl Table {
    /// The table's file.
    const fn path(self) -> &'static str {
        match self {
            Self::Stages => STAGE_LIST,
            Self::Items => ITEM_LIST,
            Self::Npcs => NPC_LEDGER,
            Self::Enemies | Self::EnemyGroups => ENEMY_GROUPS,
            Self::AreaStages => AREA_STAGES,
            Self::FieldAreas => FIELD_AREA_LIST,
        }
    }

    /// The table's pairs in the file's order, or none when the file does not read.
    fn pairs(self, bytes: &[u8]) -> Option<Vec<(u32, u32)>> {
        Some(match self {
            Self::Stages => {
                let StageList::V34(stages) = StageList::read(bytes, Layout::Pc).ok()? else {
                    return None;
                };
                stages
                    .stages
                    .0
                    .iter()
                    .map(|info| (info.stage_no, info.message_id))
                    .collect()
            }
            Self::Items => {
                let ItemList::V58(items) = ItemList::read(bytes, Layout::Pc).ok()? else {
                    return None;
                };
                items
                    .items
                    .iter()
                    .map(|item| (item.item_id, item.name_id))
                    .collect()
            }
            Self::Npcs => {
                let NpcLedgerList::V6(ledger) = NpcLedgerList::read(bytes, Layout::Pc).ok()? else {
                    return None;
                };
                ledger
                    .items
                    .0
                    .iter()
                    .map(|npc| (npc.npc_id, npc.name_id))
                    .collect()
            }
            Self::Enemies => {
                let EnemyGroup::V1(groups) = EnemyGroup::read(bytes, Layout::Pc).ok()? else {
                    return None;
                };
                groups
                    .records
                    .iter()
                    .flat_map(|group| {
                        group
                            .em_list
                            .0
                            .iter()
                            .map(|enemy| (enemy.em_id, group.msg_index))
                    })
                    .collect()
            }
            Self::EnemyGroups => {
                let EnemyGroup::V1(groups) = EnemyGroup::read(bytes, Layout::Pc).ok()? else {
                    return None;
                };
                groups
                    .records
                    .iter()
                    .map(|group| (group.enemy_group_id, group.msg_index))
                    .collect()
            }
            Self::AreaStages => {
                let AreaInfoStage::V2(stages) = AreaInfoStage::read(bytes, Layout::Pc).ok()? else {
                    return None;
                };
                stages
                    .area_info_stage
                    .0
                    .iter()
                    .map(|stage| (stage.stage_no, stage.area_id))
                    .collect()
            }
            Self::FieldAreas => {
                let FieldAreaList::V2(areas) = FieldAreaList::read(bytes, Layout::Pc).ok()? else {
                    return None;
                };
                areas
                    .areas
                    .0
                    .iter()
                    .map(|area| (area.field_area_id, area.gmd_idx))
                    .collect()
            }
        })
    }
}

/// How a name's message is found in its file.
enum At {
    /// By its index.
    Index(u32),
    /// By its key.
    Key(Text),
}

/// The message keyed `key`.
const fn key(key: String) -> At {
    At::Key(Text::Utf8(key))
}

/// A message file's messages and its keys' indices.
struct Gmd {
    messages: Vec<Text>,
    keys: HashMap<Text, u32>,
}

/// A read once per key, shared by the threads that ask for it: `None` when its file is absent
/// or does not read.
type Cell<V> = Arc<OnceLock<Option<Arc<V>>>>;

/// The cell of `key` in `cells`, made on first use.
fn cell<K: Eq + Hash, V>(cells: &Mutex<HashMap<K, Cell<V>>>, key: K) -> Cell<V> {
    let mut cells = cells.lock().unwrap_or_else(PoisonError::into_inner);
    Arc::clone(cells.entry(key).or_default())
}

/// Names raw values from the client's files, which `read` gives by their path in the client
/// folder (`None` for a file it does not have); each file is read once, by the first document
/// that needs it.
pub struct Enricher<R> {
    read: R,
    translation: Option<Translation>,
    tables: Mutex<HashMap<Table, Cell<HashMap<u32, u32>>>>,
    gmds: Mutex<HashMap<String, Cell<Gmd>>>,
}

impl<R: Fn(&str) -> Option<Vec<u8>> + Sync> Enricher<R> {
    /// An enricher reading the client's files through `read`, with the translation's text
    /// beside the client's when there is one.
    pub fn new(read: R, translation: Option<Translation>) -> Self {
        Self {
            read,
            translation,
            tables: Mutex::new(HashMap::new()),
            gmds: Mutex::new(HashMap::new()),
        }
    }

    /// The names of the values of `data`, a document's values of class `class`, each placed
    /// under `root` (`data`).
    pub fn enrich<T: Serialize + ?Sized>(&self, class: &str, data: &T, root: &str) -> Enrichment {
        let rules: Vec<&Rule> = RULES.iter().filter(|rule| rule.class == class).collect();
        let mut enrichment = Enrichment::default();
        if rules.is_empty() {
            return enrichment;
        }
        for leaf in walk::leaves(data, root) {
            let Some(holder) = leaf.holder else { continue };
            let Some(rule) = rules
                .iter()
                .find(|rule| (rule.record, rule.field) == (holder.record, holder.field))
            else {
                continue;
            };
            match self.name(rule.kind, leaf.value) {
                Some(named) => {
                    enrichment.named.insert(leaf.path, named);
                }
                None => enrichment.unnamed.push(Unnamed {
                    kind: rule.kind,
                    path: leaf.path,
                    value: leaf.value,
                }),
            }
        }
        enrichment
    }

    /// What `value` of `kind` stands for, when a table has it and its message is not empty (the
    /// ledger lists NPC 0, "no NPC", with an empty name).
    fn name(&self, kind: NameKind, value: i128) -> Option<Named> {
        let value = u32::try_from(value).ok()?;
        let (gmd, at) = self.locate(kind, value)?;
        let messages = self.gmd(&gmd)?;
        let (message, key) = match at {
            At::Index(message) => (message, None),
            At::Key(key) => (*messages.keys.get(&key)?, Some(key)),
        };
        let name = messages
            .messages
            .get(usize::try_from(message).ok()?)
            .filter(|name| !name.as_bytes().is_empty())?
            .clone();
        let description = match kind {
            NameKind::Item => self
                .gmd(ITEM_INFO)
                .and_then(|info| info.messages.get(usize::try_from(message).ok()?).cloned()),
            _ => None,
        };
        let (japanese, english) = self
            .translation
            .as_ref()
            .and_then(|translation| translation.text(&gmd, message))
            .map_or((None, None), |text| {
                (Some(text.japanese.clone()), Some(text.english.clone()))
            });
        Some(Named {
            kind,
            name,
            gmd,
            message,
            key,
            description,
            japanese,
            english,
        })
    }

    /// The message file that names `value` of `kind`, and where in it the name is.
    fn locate(&self, kind: NameKind, value: u32) -> Option<(String, At)> {
        let by_table = |table: Table| self.table(table)?.get(&value).copied();
        let area = |area: u32| (AREA_NAMES.to_owned(), key(format!("AREA_NAME_{area}")));
        Some(match kind {
            NameKind::Stage => (STAGE_NAMES.to_owned(), At::Index(by_table(Table::Stages)?)),
            NameKind::Quest => (quest_names(value), At::Index(0)),
            NameKind::Item => (ITEM_NAMES.to_owned(), At::Index(by_table(Table::Items)?)),
            NameKind::Npc => (NPC_NAMES.to_owned(), At::Index(by_table(Table::Npcs)?)),
            NameKind::Enemy => (ENEMY_NAMES.to_owned(), At::Index(by_table(Table::Enemies)?)),
            NameKind::EnemyGroup => (
                ENEMY_NAMES.to_owned(),
                At::Index(by_table(Table::EnemyGroups)?),
            ),
            NameKind::NamedEnemy => (NAMED_PARAMS.to_owned(), key(format!("namedparam_{value}"))),
            NameKind::Job => (JOB_NAMES.to_owned(), At::Index(value)),
            NameKind::Area => area(value),
            NameKind::StageArea => area(by_table(Table::AreaStages)?),
            NameKind::FieldArea => (
                FIELD_AREA_NAMES.to_owned(),
                At::Index(by_table(Table::FieldAreas)?),
            ),
            NameKind::Spot => (SPOT_NAMES.to_owned(), key(format!("SPOT_NAME_{value}"))),
            NameKind::Land => (LAND_NAMES.to_owned(), At::Index(value.checked_sub(1)?)),
        })
    }

    /// `table`'s numbers by value, the first pair's where two share a value.
    fn table(&self, table: Table) -> Option<Arc<HashMap<u32, u32>>> {
        cell(&self.tables, table)
            .get_or_init(|| {
                let pairs = table.pairs(&(self.read)(table.path())?)?;
                let mut by_value = HashMap::new();
                for (value, number) in pairs {
                    by_value.entry(value).or_insert(number);
                }
                Some(Arc::new(by_value))
            })
            .clone()
    }

    /// The messages and keys of the message file at `path`.
    fn gmd(&self, path: &str) -> Option<Arc<Gmd>> {
        cell(&self.gmds, path.to_owned())
            .get_or_init(|| {
                let bytes = (self.read)(path)?;
                let GuiMessage::V10302(package) = GuiMessage::read(&bytes, Layout::Pc).ok()? else {
                    return None;
                };
                let mut keys = HashMap::new();
                for index in package.indices {
                    keys.entry(index.name).or_insert(index.index);
                }
                Some(Arc::new(Gmd {
                    messages: package.messages,
                    keys,
                }))
            })
            .clone()
    }
}
