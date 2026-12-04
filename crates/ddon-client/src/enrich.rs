//! Names for a document's raw values: what a stage number or a quest id stands for, from the
//! client's own tables and message files, with the translation's Japanese and English beside
//! them when one is given.
//!
//! A field is named only where its value is a key of the kind its reader reads it as: each rule
//! names the class, the struct and the field. The values are found by walking the model's
//! values ([`walk`]), and each is placed by the path a document's reader names a value it
//! refuses (`data.tbl2.event_param.V18.records[0].stage`). A value no table has an entry for is
//! left unnamed and counted, never guessed.
//!
//! - **Stages:** `rStageList` (`base/scr/stage_list.slt`) gives a stage number's `mMessageId`,
//!   the index of its name in `stage_list.gmd`.
//! - **Quests:** quest `N`'s own message file, `quest/qN/ui/00_message/quest_info/qN_00.gmd`
//!   (`N` in eight digits), holds its name as message 0.
//!
//! The files come through the caller's reader, each read once and shared by every document
//! the [`Enricher`] names.

mod translation;
mod walk;

pub use translation::{Translated, Translation, TranslationError};

use crate::Layout;
use crate::Text;
use crate::core::Resource;
use crate::gui_message::GuiMessage;
use crate::stage_list::StageList;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// What a raw value stands for.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum NameKind {
    /// A stage number (`mStageNo`).
    Stage,
    /// A quest id (`mQuestId`).
    Quest,
}

impl NameKind {
    /// The kind's name in a report.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Stage => "stage",
            Self::Quest => "quest",
        }
    }
}

/// A raw value's name: the message that names it, where it is, and its translation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Named {
    /// What the value is.
    pub kind: NameKind,
    /// The message's text in the client.
    pub name: Text,
    /// The message file, its path in the client folder.
    pub gmd: String,
    /// The message's index in it.
    pub message: u32,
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

const fn stage(class: &'static str, record: &'static str, field: &'static str) -> Rule {
    Rule {
        class,
        record,
        field,
        kind: NameKind::Stage,
    }
}

const fn quest(class: &'static str, record: &'static str, field: &'static str) -> Rule {
    Rule {
        class,
        record,
        field,
        kind: NameKind::Quest,
    }
}

/// The fields named, each by its reader's member (`mStageNo`, `mQuestId`, …) under the
/// field's key. A `cSetInfoOmWarp`'s `mStageNo` and `mQuestNo` are `cBitSet`s of destinations,
/// not numbers, and are not named.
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
];

/// The stage list's file.
pub const STAGE_LIST: &str = "base/scr/stage_list.slt";
/// The stage names' message file.
pub const STAGE_NAMES: &str = "ui/gui_cmn/ui/00_message/common/stage_list.gmd";

/// Quest `id`'s message file, which names the quest in message 0.
pub fn quest_names(id: u32) -> String {
    format!("quest/q{id:08}/ui/00_message/quest_info/q{id:08}_00.gmd")
}

/// A message file's messages, or none when the file is absent or does not read.
type Messages = Option<Arc<Vec<Text>>>;

/// Names raw values from the client's files, which `read` gives by their path in the client
/// folder (`None` for a file it does not have); each file is read once, by the first document
/// that needs it.
pub struct Enricher<R> {
    read: R,
    translation: Option<Translation>,
    stages: OnceLock<Option<HashMap<u32, u32>>>,
    gmds: Mutex<HashMap<String, Arc<OnceLock<Messages>>>>,
}

impl<R: Fn(&str) -> Option<Vec<u8>> + Sync> Enricher<R> {
    /// An enricher reading the client's files through `read`, with the translation's text
    /// beside the client's when there is one.
    pub fn new(read: R, translation: Option<Translation>) -> Self {
        Self {
            read,
            translation,
            stages: OnceLock::new(),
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

    /// What `value` of `kind` stands for, when a table has it.
    fn name(&self, kind: NameKind, value: i128) -> Option<Named> {
        let value = u32::try_from(value).ok()?;
        let (gmd, message) = match kind {
            NameKind::Stage => (STAGE_NAMES.to_owned(), *self.stages()?.get(&value)?),
            NameKind::Quest => (quest_names(value), 0),
        };
        let messages = self.messages(&gmd)?;
        let name = messages.get(usize::try_from(message).ok()?)?.clone();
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
            japanese,
            english,
        })
    }

    /// Each stage number's message index, the first record's where two share a number.
    fn stages(&self) -> Option<&HashMap<u32, u32>> {
        self.stages
            .get_or_init(|| {
                let bytes = (self.read)(STAGE_LIST)?;
                let StageList::V34(stages) = StageList::read(&bytes, Layout::Pc).ok()? else {
                    return None;
                };
                let mut by_number = HashMap::new();
                for info in &stages.stages.0 {
                    by_number.entry(info.stage_no).or_insert(info.message_id);
                }
                Some(by_number)
            })
            .as_ref()
    }

    /// The messages of the message file at `path`.
    fn messages(&self, path: &str) -> Messages {
        let cell = {
            let mut gmds = self.gmds.lock().unwrap_or_else(PoisonError::into_inner);
            Arc::clone(gmds.entry(path.to_owned()).or_default())
        };
        cell.get_or_init(|| {
            let bytes = (self.read)(path)?;
            match GuiMessage::read(&bytes, Layout::Pc).ok()? {
                GuiMessage::V10302(package) => Some(Arc::new(package.messages)),
                GuiMessage::Unknown { .. } => None,
            }
        })
        .clone()
    }
}
