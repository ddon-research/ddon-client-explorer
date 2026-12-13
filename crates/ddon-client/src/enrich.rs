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

mod class_rules;
mod elf_enums;
mod enum_lookup;
mod enum_rules;
mod fsm_rules;
mod game_enums;
#[cfg(feature = "document")]
mod inline;
#[rustfmt::skip]
mod enums;
mod lookup;
mod paths;
mod pawn_enums;
mod rules;
mod table;
mod translation;
mod walk;

pub use paths::*;
pub use translation::{Translated, Translation, TranslationError};

use crate::Layout;
use crate::Text;
use crate::core::Resource;
use crate::core::model;
use crate::dti::{ResPathId, class_of};
use crate::gui_message::GuiMessage;
use enum_lookup::{enumerator, flags};
use rules::{Lookup, MessageFile, cross_rules_for, rules_for};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use table::Table;

/// What a raw value stands for, and where its name is.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum NameKind {
    /// A stage number (`mStageNo`): `rStageList`'s `mMessageId` for it, a message of
    /// [`STAGE_NAMES`].
    Stage,
    /// A stage id (`StageId`): the `rStageList` entry whose [`STAGE_NAMES`] key is
    /// `STAGE_NAME_<id>`, named by its `mMessageId`.
    StageId,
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
    /// A UI parameter id: an index in [`PARAMETER`] (or [`PARAMETER_GUI_CMN`]).
    Parameter,
    /// A skill number (`mSkillNo`) paired with its enclosing record's job (`mJobId`), named by
    /// `normal_skill_name_<job>.gmd` or `custom_skill_name_<job>.gmd`.
    Skill,
    /// An event (`EVENT_NAME_<id>` or `EVENT_NAME_ <stem>`): a message of [`EVENT_NAME`].
    Event,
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
    /// A translation of a message list's entries (`rGUIMessage`), carrying Japanese and English
    /// text beside the messages.
    Translation,
}

impl NameKind {
    /// The kind's name in a report.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Stage => "stage",
            Self::StageId => "stage_id",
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
            Self::Parameter => "parameter",
            Self::Skill => "skill",
            Self::Event => "event",
            Self::Message => "message",
            Self::Enum => "enum",
            Self::Flags => "flags",
            Self::Resource => "resource",
            Self::Command => "command",
            Self::Translation => "translation",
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
    /// The translation's Japanese text of the description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_japanese: Option<String>,
    /// The translation's English text of the description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_english: Option<String>,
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
    msg_sets: Mutex<HashMap<String, Cell<lookup::MsgSetIndex>>>,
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
            msg_sets: Mutex::new(HashMap::new()),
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
        let has_cross = !cross_rules_for(class).is_empty();
        let mut enrichment = Enrichment::default();
        if STAGE_FILES.contains(&class)
            && let Some(stage) = file.and_then(stage_of_path)
        {
            self.name_stage_file(stage, &mut enrichment);
        }
        if rules.is_empty() && !has_cross {
            return enrichment;
        }
        let walked = walk::walk(data, root);
        for leaf in &walked.leaves {
            let Some(holder) = leaf.holder else { continue };
            let Some(rule) = rules
                .iter()
                .find(|rule| (rule.record, rule.field) == (holder.record, holder.field))
            else {
                continue;
            };
            // A `cResPath` of 0 names no resource; 0 in `is_use_job` means any job, and 0 in
            // `skill_ocd`, a warp's destination lists, or a weather script's stage arrays marks
            // an empty slot.
            if leaf.value == 0
                && (matches!(rule.lookup, Lookup::Resource)
                    || matches!(
                        (rule.class, rule.record, rule.field),
                        ("rItemList", "ItemParam", "is_use_job")
                            | ("rAIPawnSkillParamTbl", "CAIPawnSkillParamNode", "skill_ocd")
                            | ("rLayout", "OmWarp", "stage_no" | "quest_no" | "spot_id")
                            | ("rWeatherInfoTbl", _, "enable_stage_no" | "disable_stage_no")
                    ))
            {
                continue;
            }
            match self.name(
                rule.lookup,
                file,
                leaf.value,
                leaf.element_index.unwrap_or(0),
            ) {
                Some(mut named) => {
                    if SKILL_NAMES.contains(&(rule.class, rule.record, rule.field))
                        && let Some(texts) = file.and_then(crate::deps::text::skill_texts)
                        && let Some(index) = named.message
                    {
                        let (description, description_japanese, description_english) =
                            self.description_at(&texts.info, index, false);
                        named.description = description;
                        named.description_japanese = description_japanese;
                        named.description_english = description_english;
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
                            self.name(Lookup::Kind(NameKind::StageArea), file, leaf.value, 0)
                    {
                        enrichment.named.insert(format!("{}.area", leaf.path), area);
                    }
                    enrichment.named.insert(leaf.path.clone(), named);
                }
                None => enrichment.unnamed.push(Unnamed {
                    kind: rule.lookup.kind(),
                    path: leaf.path.clone(),
                    value: leaf.value,
                }),
            }
        }
        if has_cross {
            self.enrich_cross_fields(class, file, &walked, &mut enrichment);
        }
        if class == "rGUIMessage" {
            self.translate_message_lists(file, &walked.message_lists, &mut enrichment);
        }
        enrichment
    }

    /// The file's `stage`, with its name, and the stage's `area` with its name where
    /// `rAreaInfoStage` gives it one; a stage or area without a name is counted unnamed.
    fn name_stage_file(&self, stage: u32, enrichment: &mut Enrichment) {
        let mut value = |key: &'static str, kind: NameKind, number: u32| {
            let name = self.name(Lookup::Kind(kind), None, i128::from(number), 0);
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
    fn name(
        &self,
        lookup: Lookup,
        file: Option<&str>,
        value: i128,
        word_index: u32,
    ) -> Option<Named> {
        let kind = lookup.kind();
        let (gmd, at) = match lookup {
            Lookup::Kind(kind) => self.locate(kind, u32::try_from(value).ok()?)?,
            Lookup::Message(messages) => {
                let index = u32::try_from(value).ok()?;
                match messages {
                    MessageFile::At(gmd) => (gmd.to_owned(), At::Index(index)),
                    MessageFile::First(files) => {
                        return files.iter().find_map(|&gmd| {
                            self.named_at(kind, gmd.to_owned(), At::Index(index))
                        });
                    }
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
            Lookup::Flags(enumeration, bits) => return flags(enumeration, bits, value, word_index),
            Lookup::Resource => return self.resource(value),
        };
        self.named_at(kind, gmd, at)
    }

    /// A description message at `index` of `gmd` with its translation when present.
    fn description_at(
        &self,
        gmd: &str,
        index: u32,
        allow_empty: bool,
    ) -> (Option<Text>, Option<String>, Option<String>) {
        let Some(description) = self.gmd(gmd).and_then(|info| {
            let text = info.messages.get(usize::try_from(index).ok()?)?;
            (allow_empty || !text.as_bytes().is_empty()).then(|| text.clone())
        }) else {
            return (None, None, None);
        };
        let (japanese, english) = self
            .translation
            .as_ref()
            .and_then(|translation| translation.text(gmd, index))
            .map_or((None, None), |text| {
                (Some(text.japanese.clone()), Some(text.english.clone()))
            });
        (Some(description), japanese, english)
    }

    /// The name of `kind` that message `at` of the message file `gmd` gives, with its
    /// description and translation; none for an absent or empty message.
    fn named_at(&self, kind: NameKind, gmd: String, at: At) -> Option<Named> {
        let messages = self.gmd(&gmd)?;
        let (message, key) = match at {
            At::Index(message) => (message, messages.names.get(&message).cloned()),
            At::Key(key) => (*messages.keys.get(&key)?, Some(key)),
        };
        let name = messages
            .messages
            .get(usize::try_from(message).ok()?)
            .filter(|name| !name.as_bytes().is_empty())?
            .clone();
        let (description, description_japanese, description_english) = if kind == NameKind::Item {
            self.description_at(ITEM_INFO, message, true)
        } else if gmd == ACHIEVEMENT_NAMES {
            self.description_at(ACHIEVEMENT_INFO, message, true)
        } else {
            (None, None, None)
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
            description_japanese,
            description_english,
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
            description_japanese: None,
            description_english: None,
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
            NameKind::StageId => (
                STAGE_NAMES.to_owned(),
                At::Index(by_table(Table::StageIds)?),
            ),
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
            NameKind::Parameter => (self.parameter_gmd().to_owned(), At::Index(value)),
            NameKind::Event => (EVENT_NAME.to_owned(), key(format!("EVENT_NAME_{value}"))),
            // A skill pair, message, enum value or resource is looked up by its rule, never by
            // its kind alone.
            NameKind::Skill
            | NameKind::Message
            | NameKind::Command
            | NameKind::Translation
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
                let bytes = (self.read)(table.path())?;
                let pairs = if table == Table::StageIds {
                    let names = self.gmd(STAGE_NAMES)?;
                    table::stage_id_pairs(&bytes, &names.names)?
                } else {
                    table.pairs(&bytes)?
                };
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
