//! Names for a document's raw values: what a stage number, a quest, item, NPC, enemy, job, area,
//! spot or land id stands for, from the client's own tables and message files, with the
//! translation's Japanese and English beside them when one is given.
//!
//! A field is named only where its value is a key of the kind its reader reads it as: each rule
//! names the class, the struct and the field. The values are found by walking the model's
//! values (`walk`), and each is placed by the path a document's reader names a value it
//! refuses (`data.tbl2.event_param.V18.records[0].stage`). A value no table has an entry for,
//! or whose entry is an empty message, is left unnamed and counted, never guessed.
//!
//! Each kind's name is a message of a message file, found by index or by key ([`NameKind`]
//! lists each kind's tables and files); an enum value's is its enumerator; a `cResPath`'s is the
//! resource it names, with its class and its document, through the caller's [`Resources`].
//!
//! The files come through the caller's reader, each read once and shared by every document
//! the [`Enricher`] names.

mod elf_enums;
mod enum_lookup;
mod enum_rules;
#[cfg(feature = "document")]
mod inline;
#[rustfmt::skip]
mod enums;
mod rules;
mod translation;
mod walk;

pub use translation::{Translated, Translation, TranslationError};

use crate::Layout;
use crate::Text;
use crate::core::Resource;
use crate::core::model;
use crate::dti::{ResPathId, class_of};
use crate::field_area::FieldAreaList;
use crate::framed::AreaInfoStage;
use crate::gui_message::GuiMessage;
use crate::item_list::ItemList;
use crate::npc_ledger_list::NpcLedgerList;
use crate::stage_list::StageList;
use crate::tbl2::EnemyGroup;
use enum_lookup::{enumerator, flags};
use rules::{Lookup, MessageFile, rules_for};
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
    /// A message's index or key in a message file of the document's class (`mMsgIndex`,
    /// `mGmdIdx`, …): a fixed file such as [`ABILITY_NAMES`], or the one the document's own path
    /// names (`normal_skill_data_<job>.nsd`'s `normal_skill_name_<job>.gmd`).
    Message,
    /// A value of an enum the field is declared as: the enumerator of that value.
    Enum,
    //// A set of flags an enum names: each set flag's enumerator.
    Flags,
    /// A resource a `cResPath` names (`mrModel`, `mEfcColorZone`, …): its class, by the id's
    /// high word, and its path and document, by the archive entry whose resource key the id is.
    Resource,
    /// A skill's command text, beside its name: the same message of the skill's command
    /// message file (`normal_skill_command_<job>.gmd`, `custom_skill_command_<job>.gmd`).
    Command,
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
            Self::Message => "message",
            Self::Enum => "enum",
            Self::Flags => "flags",
            Self::Resource => "resource",
            Self::Command => "command",
        }
    }
}

/// A raw value's name: the message that names it, where it is, and its translation; the
/// enumerator of its enum; or the resource it names, its class and its document.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    /// What the value is.
    pub kind: NameKind,
    /// The message's text in the client, the enumerator, or the resource's path as the archives
    /// name it.
    pub name: Text,
    /// The message file, its path in the client folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gmd: Option<String>,
    /// The message's index in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<u32>,
    /// The enum whose enumerator names the value, by its qualified name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enumeration: Option<String>,
    /// The resource's class, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// The resource's document ([`ResourceFile::document`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document: Option<String>,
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

/// Where the resource a `cResPath` id names is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceFile {
    /// The resource's path as the archives name it: folders separated by backslashes, without
    /// the extension.
    pub path: String,
    /// Its document's path as an export of the client folder writes it: the file the archive's
    /// entry is extracted to, in the folder named as the archive without its extension, then
    /// the document's extension; `/` separators.
    pub document: String,
}

/// Finds the resource a `cResPath` id names, `None` for an id no archive entry has.
pub type Resources = Box<dyn Fn(ResPathId) -> Option<ResourceFile> + Send + Sync>;

/// A value of a named kind no table has an entry for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unnamed {
    pub kind: NameKind,
    /// The value's place in the document.
    pub path: String,
    pub value: i128,
}

/// A document's names: each named value by its place, the values its file gives, and the
/// values left unnamed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Enrichment {
    pub named: BTreeMap<String, Named>,
    pub file: Vec<FileNamed>,
    pub unnamed: Vec<Unnamed>,
}

/// A value a document's file gives that is none of its values: a layout's stage number, which
/// its path names (`stage/st0353/…`), and that stage's area.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileNamed {
    /// The value's key: `stage` or `area`.
    pub key: &'static str,
    pub value: i64,
    /// Its name, where a table has one.
    pub name: Option<Named>,
}

/// The skill name fields whose message's index also numbers the skill's description and command
/// text, in the message files beside the skill file ([`crate::deps::text::skill_texts`]).
const SKILL_NAMES: [(&str, &str, &str); 2] = [
    (
        "rAcquirement-rNormalSkillData",
        "RAcquirementCNormalSkillData",
        "msg_index",
    ),
    (
        "rAcquirement-rCustomSkillData",
        "RAcquirementCCustomSkillData",
        "msg_name_index",
    ),
];

/// The classes whose files are of one stage, the first `st<number>` folder or file of their
/// path (`stage/st0353/lot/…/st0353_00m00n_p23.lot`).
const STAGE_FILES: [&str; 2] = ["rLayout", "rLayoutGroupParamList"];

/// The stage number of the first part of `file`'s path that begins `st` and a digit.
fn stage_of_path(file: &str) -> Option<u32> {
    file.split(['/', '\\']).find_map(|part| {
        let digits = part.strip_prefix("st")?;
        let end = digits
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(digits.len());
        digits.get(..end)?.parse().ok()
    })
}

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
/// The NPC classes' names' message file.
pub const NPC_CLASS_NAMES: &str = "npc/npc_common/ui/00_message/npc/npc_class_name.gmd";
/// The achievements' names' message file.
pub const ACHIEVEMENT_NAMES: &str = "ui/gui_cmn/ui/00_message/achievement/achievement_name.gmd";
/// The achievements' descriptions' message file, a message per achievement name.
pub const ACHIEVEMENT_INFO: &str =
    "ui/uGUIAchievement/ui/00_message/achievement/achievement_info.gmd";
/// The abilities' names' message file.
pub const ABILITY_NAMES: &str = "ui/gui_cmn/ui/00_message/skill/ability_name.gmd";
/// The abilities' descriptions' message file.
pub const ABILITY_INFO: &str = "ui/uGUIJobMaster/ui/00_message/skill/ability_info.gmd";
/// The furniture groups' names' message file.
pub const FURNITURE_GROUP_NAMES: &str = "MyRoom/ui/00_message/common/furniture_group_name.gmd";
/// The furniture layouts' names' message file.
pub const FURNITURE_LAYOUT_NAMES: &str = "MyRoom/ui/00_message/common/furniture_layout_name.gmd";
/// The tutorials' titles' message file, each keyed `TUTORIAL_<number>`.
pub const TUTORIAL_GUIDE: &str = "tutorial_guide/ui/00_message/tutorial_guide/tutorial_guide.gmd";
/// The tutorials' categories' message file.
pub const TUTORIAL_GUIDE_CATEGORY: &str =
    "ui/uGUIMenuTutorial/ui/00_message/tutorial_guide/tutorial_guide_category.gmd";
/// The achievements' categories' message file, each keyed `ACHIEVEMENT_CATEGORY_<category>`.
pub const ACHIEVEMENT_CATEGORIES: &str =
    "ui/uGUIAchievement/ui/00_message/achievement/achievement_category.gmd";
/// The NPC institutions' names' message file, each keyed `FUNC_SELECT_NAME_<institution>`.
pub const INSTITUTION_NAMES: &str = "game_common/ui/00_message/npc/func_select_name.gmd";
/// The area master spot categories' message file, indexed one-based (`category_no - 1`).
pub const SPOT_CATEGORY: &str = "ui/uGUIAreaMaster/ui/00_message/master/spot_category.gmd";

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

impl Lookup {
    /// The kind a value looked up so is named or left unnamed as.
    const fn kind(self) -> NameKind {
        match self {
            Self::Kind(kind) => kind,
            Self::Message(_) => NameKind::Message,
            Self::Enum(_) => NameKind::Enum,
            Self::Flags(_, _) => NameKind::Flags,
            Self::Resource => NameKind::Resource,
        }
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

/// A message file's messages, its keys' indices, and each index's first key.
struct Gmd {
    messages: Vec<Text>,
    keys: HashMap<Text, u32>,
    names: HashMap<u32, Text>,
}

/// A message that names a value: its file, its index and key in it, and its text, which may be
/// empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// The message file, its path in the client folder.
    pub gmd: String,
    /// The message's index in the file's messages.
    pub index: u32,
    /// The first key the file's index lists for the message, where it lists one.
    pub key: Option<Text>,
    /// The message's text in the client.
    pub text: Text,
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
    resources: Option<Resources>,
    tables: Mutex<HashMap<Table, Cell<HashMap<u32, u32>>>>,
    gmds: Mutex<HashMap<String, Cell<Gmd>>>,
    /// Where a document's names go.
    #[cfg(feature = "document")]
    placement: crate::document::Placement,
}

impl<R: Fn(&str) -> Option<Vec<u8>> + Sync> Enricher<R> {
    /// An enricher reading the client's files through `read`, with the translation's text
    /// beside the client's when there is one.
    pub fn new(read: R, translation: Option<Translation>) -> Self {
        Self {
            read,
            translation,
            resources: None,
            tables: Mutex::new(HashMap::new()),
            gmds: Mutex::new(HashMap::new()),
            #[cfg(feature = "document")]
            placement: crate::document::Placement::Keyed,
        }
    }

    /// The enricher placing a document's names as `placement` says.
    #[cfg(feature = "document")]
    #[must_use]
    pub const fn with_placement(mut self, placement: crate::document::Placement) -> Self {
        self.placement = placement;
        self
    }

    /// The enricher naming each `cResPath`'s resource through `resources`; without them, those
    /// values are left unnamed.
    #[must_use]
    pub fn with_resources(mut self, resources: Resources) -> Self {
        self.resources = Some(resources);
        self
    }

    /// The names of the values of `data`, a document's values of class `class`, each placed
    /// under `root` (`data`).
    pub fn enrich<T: Serialize + ?Sized>(&self, class: &str, data: &T, root: &str) -> Enrichment {
        self.enrich_file(class, None, data, root)
    }

    /// [`enrich`](Self::enrich)'s names for the document read from `file`, its path in the
    /// client folder with `/` separators: the messages of a class whose message file is named
    /// after its own are named only with it.
    pub fn enrich_file<T: Serialize + ?Sized>(
        &self,
        class: &str,
        file: Option<&str>,
        data: &T,
        root: &str,
    ) -> Enrichment {
        let rules = rules_for(class);
        let mut enrichment = Enrichment::default();
        if STAGE_FILES.contains(&class)
            && let Some(stage) = file.and_then(stage_of_path)
        {
            self.name_stage_file(stage, &mut enrichment);
        }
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
            // A `cResPath` of 0 names no resource; 0 in `is_use_job` means any job, and 0 in
            // `skill_ocd` or a warp's destination lists marks an empty slot.
            if leaf.value == 0
                && (matches!(rule.lookup, Lookup::Resource)
                    || matches!(
                        (rule.class, rule.record, rule.field),
                        ("rItemList", "ItemParam", "is_use_job")
                            | ("rAIPawnSkillParamTbl", "CAIPawnSkillParamNode", "skill_ocd")
                            | ("rLayout", "OmWarp", "stage_no" | "quest_no" | "spot_id")
                    ))
            {
                continue;
            }
            match self.name(rule.lookup, file, leaf.value) {
                Some(mut named) => {
                    if SKILL_NAMES.contains(&(rule.class, rule.record, rule.field))
                        && let Some(texts) = file.and_then(crate::deps::text::skill_texts)
                        && let Some(index) = named.message
                    {
                        named.description = self.gmd(&texts.info).and_then(|info| {
                            info.messages
                                .get(usize::try_from(index).ok()?)
                                .filter(|text| !text.as_bytes().is_empty())
                                .cloned()
                        });
                        if let Some(command) =
                            self.named_at(NameKind::Command, texts.command, At::Index(index))
                        {
                            enrichment
                                .named
                                .insert(format!("{}.command", leaf.path), command);
                        }
                    }
                    if matches!(rule.lookup, Lookup::Kind(NameKind::Stage))
                        && let Some(area) =
                            self.name(Lookup::Kind(NameKind::StageArea), file, leaf.value)
                    {
                        enrichment.named.insert(format!("{}.area", leaf.path), area);
                    }
                    enrichment.named.insert(leaf.path, named);
                }
                None => enrichment.unnamed.push(Unnamed {
                    kind: rule.lookup.kind(),
                    path: leaf.path,
                    value: leaf.value,
                }),
            }
        }
        enrichment
    }

    /// The file's `stage`, with its name, and the stage's `area` with its name where
    /// `rAreaInfoStage` gives it one; a stage or area without a name is counted unnamed.
    fn name_stage_file(&self, stage: u32, enrichment: &mut Enrichment) {
        let mut value = |key: &'static str, kind: NameKind, number: u32| {
            let name = self.name(Lookup::Kind(kind), None, i128::from(number));
            if name.is_none() {
                enrichment.unnamed.push(Unnamed {
                    kind,
                    path: key.to_owned(),
                    value: i128::from(number),
                });
            }
            enrichment.file.push(FileNamed {
                key,
                value: i64::from(number),
                name,
            });
        };
        value("stage", NameKind::Stage, stage);
        if let Some(area) = self
            .table(Table::AreaStages)
            .and_then(|areas| areas.get(&stage).copied())
        {
            value("area", NameKind::Area, area);
        }
    }

    /// What `value` looked up as `lookup` stands for, in the document read from `file`: the
    /// enumerator of its value, or its message when a table has it and the message is not empty
    /// (the ledger lists NPC 0, "no NPC", with an empty name).
    fn name(&self, lookup: Lookup, file: Option<&str>, value: i128) -> Option<Named> {
        let kind = lookup.kind();
        let (gmd, at) = match lookup {
            Lookup::Kind(kind) => self.locate(kind, u32::try_from(value).ok()?)?,
            Lookup::Message(messages) => {
                let index = u32::try_from(value).ok()?;
                match messages {
                    MessageFile::At(gmd) => (gmd.to_owned(), At::Index(index)),
                    MessageFile::OneBasedAt(gmd) => {
                        (gmd.to_owned(), At::Index(index.checked_sub(1)?))
                    }
                    MessageFile::Keyed(gmd, prefix) => {
                        (gmd.to_owned(), key(format!("{prefix}{index}")))
                    }
                    MessageFile::Beside(gmd) => (gmd(file?)?, At::Index(index)),
                }
            }
            Lookup::Enum(enumeration) => return enumerator(enumeration, value),
            Lookup::Flags(enumeration, bits) => return flags(enumeration, bits, value),
            Lookup::Resource => return self.resource(value),
        };
        self.named_at(kind, gmd, at)
    }

    /// The name of `kind` that message `at` of the message file `gmd` gives, with its
    /// description and translation; none for an absent or empty message.
    fn named_at(&self, kind: NameKind, gmd: String, at: At) -> Option<Named> {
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
        let description = if kind == NameKind::Item {
            self.gmd(ITEM_INFO)
                .and_then(|info| info.messages.get(usize::try_from(message).ok()?).cloned())
        } else if gmd == ACHIEVEMENT_NAMES {
            self.gmd(ACHIEVEMENT_INFO)
                .and_then(|info| info.messages.get(usize::try_from(message).ok()?).cloned())
        } else {
            None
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
            gmd: Some(gmd),
            message: Some(message),
            enumeration: None,
            class: None,
            document: None,
            key,
            description,
            japanese,
            english,
        })
    }

    /// The resource the `cResPath` id `value` names: its class by name, its path and its
    /// document; `None` for an id no archive entry has, or one of a class the table lacks.
    fn resource(&self, value: i128) -> Option<Named> {
        let id = ResPathId(u64::try_from(value).ok()?);
        let class = class_of(id.type_id())?;
        let file = (self.resources.as_ref()?)(id)?;
        Some(Named {
            kind: NameKind::Resource,
            name: Text::Utf8(file.path),
            gmd: None,
            message: None,
            enumeration: None,
            class: Some(class.name.to_owned()),
            document: Some(file.document),
            key: None,
            description: None,
            japanese: None,
            english: None,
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
            // A message, an enum value or a resource is looked up by its rule, never by its kind
            // alone.
            NameKind::Message
            | NameKind::Command
            | NameKind::Enum
            | NameKind::Flags
            | NameKind::Resource => {
                return None;
            }
        })
    }

    /// The message that names `value` of `kind`, found as [`enrich`](Self::enrich) finds it,
    /// its text empty or not; `None` where no table has the value, the file is absent or has no
    /// such message, or `kind` is one a rule alone looks up ([`NameKind::Message`],
    /// [`NameKind::Enum`], [`NameKind::Resource`]).
    pub fn message(&self, kind: NameKind, value: u32) -> Option<Message> {
        let (gmd, at) = self.locate(kind, value)?;
        self.message_at(gmd, at)
    }

    /// Message `index` of the message file at `gmd`, its text empty or not.
    pub fn message_in(&self, gmd: &str, index: u32) -> Option<Message> {
        self.message_at(gmd.to_owned(), At::Index(index))
    }

    /// The keys of the message file at `gmd`, each with its message's index, in the keys'
    /// order; empty where the file is absent.
    pub fn keys(&self, gmd: &str) -> Vec<(Text, u32)> {
        let Some(messages) = self.gmd(gmd) else {
            return Vec::new();
        };
        let mut keys: Vec<(Text, u32)> = messages
            .keys
            .iter()
            .map(|(key, index)| (key.clone(), *index))
            .collect();
        keys.sort();
        keys
    }

    /// The message of `gmd` at `at`.
    fn message_at(&self, gmd: String, at: At) -> Option<Message> {
        let messages = self.gmd(&gmd)?;
        let index = match at {
            At::Index(index) => index,
            At::Key(key) => *messages.keys.get(&key)?,
        };
        let text = messages.messages.get(usize::try_from(index).ok()?)?.clone();
        Some(Message {
            key: messages.names.get(&index).cloned(),
            gmd,
            index,
            text,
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
                let mut names = HashMap::new();
                for index in package.indices {
                    names
                        .entry(index.index)
                        .or_insert_with(|| index.name.clone());
                    keys.entry(index.name).or_insert(index.index);
                }
                Some(Arc::new(Gmd {
                    messages: package.messages,
                    keys,
                    names,
                }))
            })
            .clone()
    }
}

#[cfg(feature = "document")]
impl<R: Fn(&str) -> Option<Vec<u8>> + Sync> crate::document::Enrich for Enricher<R> {
    type Named = Named;
    type Unnamed = Unnamed;

    fn placement(&self) -> crate::document::Placement {
        self.placement
    }

    fn enrich<T: Serialize + ?Sized>(
        &self,
        class: &str,
        file: Option<&str>,
        data: &T,
        root: &str,
    ) -> crate::document::Enriched<Named, Unnamed> {
        let Enrichment {
            named,
            file,
            unnamed,
        } = self.enrich_file(class, file, data, root);
        let file = file
            .into_iter()
            .map(|value| crate::document::FileValue {
                key: value.key,
                value: value.value,
                name: value.name,
            })
            .collect();
        crate::document::Enriched {
            named,
            file,
            unnamed,
        }
    }
}
