//! The client's game objects by their names in the game: its stages and their maps, quests,
//! items, NPCs and their talk, enemies, events, scenarios and screens, each kind listed with the
//! reason where its objects are not named or their files are not found; and the files of an
//! object, each with the tree's record that holds it.
//!
//! - **Stages, quests, items, NPCs and enemies** are the rows of the client's name tables
//!   ([`ddon_client::names`]), named by the message each row's id names.
//! - **Maps** are each stage's map and each land's ([`crate::field_map`]), named by the stage
//!   or the land.
//! - **Dialogs** are the NPCs' talk: the archive the game loads for NPC `NNNN`'s talk, `nNNNN`,
//!   holds its messages `ui\00_message\npc\base\nNNNN` (`cNpc`'s talk, which formats both with
//!   the NPC's id), named by the NPC.
//! - **Events** are the records of the event register (`base/event/event_list.evp`), listed as
//!   `stNNNNevMMM` by their stage and number.
//! - **Scenarios and screens** have no name table, and are found in the tree by their paths.

pub mod archived;
pub(crate) mod domains;
mod files;
pub mod item_npc_3d;
mod lookup;
mod preview_mesh;

pub(crate) use domains::audio::first_playable as first_audio_entry;
pub(crate) use domains::equipment::model_entries as equipment_models;
pub(crate) use domains::{append_stage_extras, warp_location_count};
pub(crate) use domains::{
    entries_by_ext, find_by_suffix, read_entry, read_gmd_keyed, read_gmd_messages, read_item_names,
};
pub use files::{
    File, Files, ObjectLink, entry_of, files, npc_files, stage, stage_files_from_tree, stage_with,
    tree_files,
};
pub(crate) use files::{read_res, summed};
pub(crate) use lookup::{ClientLookup, clean_snippet};
pub(crate) use preview_mesh::{build_enemy_mesh_with_erosion, build_entry_mesh, build_npc_mesh};

use crate::content::Records;
use crate::field_map;
use crate::tree::Tree;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::event_list::{EVENT_LIST, EventName};
use ddon_client::framed::CycleQuestInfo;
use ddon_client::gui_message::GuiMessage;
use ddon_client::index::stage_infos;
use ddon_client::names::{self, COLUMNS, Names, Row, Space};
use ddon_client::stage_info::StageInfo;
use ddon_client::tbl2::{EventParam, QuestSequenceList};
use std::collections::{BTreeMap, BTreeSet};

/// A kind of game object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// A stage, by its number in the stage list.
    Stage,
    /// A map, by its name.
    Map,
    /// A quest, by its id.
    Quest,
    /// An item, by its id in the item list.
    Item,
    /// An equipment piece (weapon or armor), with its model resources.
    Equipment,
    /// A non-player character, by its id in the NPC ledger.
    Npc,
    /// A non-player character's talk, by its archive's name.
    Dialog,
    /// An enemy, by its id.
    Enemy,
    /// A job, normal/custom skill, or ability.
    JobSkill,
    /// An area, land, field area, spot, or warp location.
    Area,
    /// A shop goods table or crafting parameter table.
    ShopCraft,
    /// An effect / VFX archive or group.
    Effect,
    /// An audio stream, voice archive, weapon sound bank, or sound effect group.
    Audio,
    /// An achievement, emote, or tutorial guide.
    Achievement,
    /// An event, by its stage and number.
    Event,
    /// A scenario.
    Scene,
    /// A screen.
    Gui,
}

impl Kind {
    /// Every kind, in the order the list shows them.
    pub const ALL: [Self; 17] = [
        Self::Stage,
        Self::Map,
        Self::Quest,
        Self::Item,
        Self::Equipment,
        Self::Npc,
        Self::Dialog,
        Self::Enemy,
        Self::JobSkill,
        Self::Area,
        Self::ShopCraft,
        Self::Effect,
        Self::Audio,
        Self::Achievement,
        Self::Event,
        Self::Scene,
        Self::Gui,
    ];

    /// The kind's name, plural, as the list heads it.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Stage => "Stages",
            Self::Map => "Maps",
            Self::Quest => "Quests",
            Self::Item => "Items",
            Self::Equipment => "Equipment",
            Self::Npc => "NPCs",
            Self::Dialog => "Dialogs",
            Self::Enemy => "Enemies",
            Self::JobSkill => "Jobs & Skills",
            Self::Area => "Areas & Warps",
            Self::ShopCraft => "Shops & Craft",
            Self::Effect => "Effects",
            Self::Audio => "Audio",
            Self::Achievement => "Awards & Guides",
            Self::Event => "Events",
            Self::Scene => "Scenarios",
            Self::Gui => "Screens",
        }
    }

    /// Zero-based position in [`Self::ALL`].
    const fn index(self) -> usize {
        match self {
            Self::Stage => 0,
            Self::Map => 1,
            Self::Quest => 2,
            Self::Item => 3,
            Self::Equipment => 4,
            Self::Npc => 5,
            Self::Dialog => 6,
            Self::Enemy => 7,
            Self::JobSkill => 8,
            Self::Area => 9,
            Self::ShopCraft => 10,
            Self::Effect => 11,
            Self::Audio => 12,
            Self::Achievement => 13,
            Self::Event => 14,
            Self::Scene => 15,
            Self::Gui => 16,
        }
    }

    /// Why the objects of this kind are not named, or their files not found, where that is
    /// so.
    pub const fn reason(self) -> Option<&'static str> {
        match self {
            Self::Stage
            | Self::Map
            | Self::Quest
            | Self::Item
            | Self::Equipment
            | Self::Npc
            | Self::Dialog
            | Self::Enemy
            | Self::JobSkill
            | Self::Area
            | Self::ShopCraft
            | Self::Achievement => None,
            Self::Effect => Some(
                "the client holds no name table for effects; each is listed by its domain and \
                 archive",
            ),
            Self::Audio => Some(
                "the client holds no name table for audio; each is listed by its stream group or \
                 archive",
            ),
            Self::Event => Some(
                "no message names an event: an event's message file \
                 (ui\\00_message\\event\\stNNNN\\evMMM, in its archive) holds its lines, not \
                 its name, and no other message file has a key for one; each is listed as \
                 stNNNNevMMM",
            ),
            Self::Scene => Some("the client holds no name table for scenarios"),
            Self::Gui => Some(
                "no message names a screen: a screen's file holds no message key, its title is \
                 set by its code; each is listed by its path",
            ),
        }
    }

    /// The space of the name tables that names this kind's objects.
    const fn space(self) -> Option<Space> {
        match self {
            Self::Stage => Some(Space::Stages),
            Self::Quest => Some(Space::Quests),
            Self::Item => Some(Space::Items),
            Self::Npc => Some(Space::Npcs),
            Self::Enemy => Some(Space::Enemies),
            Self::Map
            | Self::Equipment
            | Self::Dialog
            | Self::JobSkill
            | Self::Area
            | Self::ShopCraft
            | Self::Effect
            | Self::Audio
            | Self::Achievement
            | Self::Event
            | Self::Scene
            | Self::Gui => None,
        }
    }
}

/// A game object: its kind, its id as its table writes it, its name, and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Object {
    /// Its kind.
    pub kind: Kind,
    /// Its id, as its table writes it: a stage's number, a map's name, a quest's eight digits,
    /// an enemy's `0x` and six hexadecimal digits, an event's `stNNNNevMMM`, a talk's
    /// archive name.
    pub id: String,
    /// Its name in the game's messages; empty where no message names it.
    pub name: String,
    /// What else the list shows beside it: a stage's area, a map's stages or land.
    pub detail: String,
    /// Its id, name and detail in lower case, as a search matches them.
    search: String,
}

impl Object {
    /// The object `id` of `kind`, named `name`, with `detail` beside it.
    pub fn new(kind: Kind, id: String, name: String, detail: String) -> Self {
        let search = format!("{id} {name} {detail}").to_lowercase();
        Self {
            kind,
            id,
            name,
            detail,
            search,
        }
    }

    /// The line the list shows: the name, then the id.
    pub fn label(&self) -> String {
        match (self.name.is_empty(), self.detail.is_empty()) {
            (true, true) => self.id.clone(),
            (true, false) => format!("{} ({})", self.id, self.detail),
            (false, true) => format!("{} ({})", self.name, self.id),
            (false, false) => format!("{} ({}, {})", self.name, self.id, self.detail),
        }
    }

    /// Whether `query`, in lower case, is part of its id, name or detail.
    pub fn matches(&self, query: &str) -> bool {
        self.search.contains(query)
    }
}

impl PartialOrd for Object {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Object {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.kind, &self.id).cmp(&(other.kind, &other.id))
    }
}

/// The client's game objects, each kind in [`Kind::ALL`]'s order, and why a kind's table did
/// not read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalogue {
    /// The objects.
    pub objects: Vec<Object>,
    /// Each kind whose table did not read, and why.
    pub unread: Vec<(Kind, String)>,
    /// The stages whose map each map is, by the map's name.
    pub map_stages: BTreeMap<String, Vec<u32>>,
    /// Cached item id to icon number mapping from `rItemList`.
    pub item_icons: BTreeMap<u32, u16>,
    /// Cached number of objects per [`Kind`], indexed by [`Kind::index`].
    counts: [usize; Kind::ALL.len()],
}

impl Catalogue {
    /// The cached count of objects of `kind`.
    pub const fn count(&self, kind: Kind) -> usize {
        self.counts[kind.index()]
    }
}

/// The game objects of the client `records` reads, its tree's records giving the quests,
/// talk, scenarios and screens.
pub fn catalogue(records: &Records, tree: &Tree) -> Catalogue {
    let read = |path: &str| records.file(path);
    let names = names::names(&read, &unpacked_paths(tree, "quest/"));
    let domains = domains::DomainContext::new(records, tree, &names);
    let mut catalogue = Catalogue::default();
    for kind in Kind::ALL {
        match kind {
            Kind::Equipment
            | Kind::JobSkill
            | Kind::Effect
            | Kind::Audio
            | Kind::ShopCraft
            | Kind::Area
            | Kind::Achievement => domains.append_kind(kind, &mut catalogue),
            Kind::Event => match events(records, &names) {
                Ok(events) => catalogue.objects.extend(events),
                Err(why) => catalogue.unread.push((kind, why)),
            },
            Kind::Scene | Kind::Gui => {
                let class = if kind == Kind::Scene {
                    "rScenario"
                } else {
                    "rGUI"
                };
                catalogue.objects.extend(
                    tree.entries
                        .iter()
                        .filter(|entry| entry.class == class)
                        .map(|entry| {
                            Object::new(kind, entry.slashed(), String::new(), String::new())
                        })
                        .collect::<BTreeSet<Object>>(),
                );
            }
            Kind::Map => {
                let stages = stage_maps(records);
                for (stage, map) in &stages {
                    catalogue
                        .map_stages
                        .entry(map.clone())
                        .or_default()
                        .push(*stage);
                }
                catalogue.objects.extend(field_map::objects(
                    &stages,
                    &named_by_number(&names, Space::Stages),
                    &named_by_number(&names, Space::Lands),
                ));
            }
            Kind::Quest => {
                catalogue
                    .objects
                    .extend(quests(records, tree, &names, &mut catalogue.unread));
            }
            Kind::Dialog => catalogue.objects.extend(talk(tree, &names)),
            _ => {
                let Some(space) = kind.space() else {
                    continue;
                };
                if let Some(unread) = names.unread.iter().find(|unread| unread.space == space) {
                    catalogue.unread.push((kind, unread.to_string()));
                }
                catalogue.objects.extend(
                    names
                        .rows
                        .iter()
                        .filter(|row| row.space() == space.name())
                        .map(|row| named(kind, row)),
                );
            }
        }
    }
    for object in &catalogue.objects {
        catalogue.counts[object.kind.index()] += 1;
    }
    if let Some(bytes) = records.file(ddon_client::enrich::ITEM_LIST)
        && let Ok(list) = ddon_client::item_list::ItemList::read(&bytes, Layout::Pc)
        && let Some(items) = list.to_items()
    {
        for item in items.iter() {
            catalogue.item_icons.insert(item.item_id, item.icon_no);
        }
    }
    catalogue
}

/// The paths of the tree's records in archives under `folder`, as an unpacked client folder
/// lays them out, in lower case: the archive's path without `.arc`, then the record's.
fn unpacked_paths(tree: &Tree, folder: &str) -> Vec<String> {
    tree.entries
        .iter()
        .filter_map(|entry| {
            let archive = tree.archives.get(entry.archive?)?;
            let normalized = archive.replace('\\', "/");
            let rest = archived::strip_prefix_ignore_ascii_case(&normalized, folder)?;
            let stem = archived::strip_suffix_ignore_ascii_case(rest, ".arc");
            (stem.len() < rest.len())
                .then(|| format!("{folder}{stem}/{}", entry.slashed()).to_lowercase())
        })
        .collect()
}

/// The English name of each row of `space` whose id is a number, by that number.
fn named_by_number(names: &Names, space: Space) -> BTreeMap<u32, String> {
    let en = COLUMNS.iter().position(|column| *column == "en");
    names
        .rows
        .iter()
        .filter(|row| row.space() == space.name())
        .filter_map(|row| {
            let name = en.and_then(|at| row.cells.get(at)).cloned()?;
            Some((row.id().parse().ok()?, name))
        })
        .collect()
}

/// Each stage's number and the map its stage info names.
pub(crate) fn stage_maps(records: &Records) -> Vec<(u32, String)> {
    let mut maps: Vec<(u32, String)> = stage_infos(&records.index)
        .into_iter()
        .filter_map(|holder| {
            let bytes = records.read(holder).ok()?;
            let info = StageInfo::read(&bytes, Layout::Pc).ok()?.to_info()?;
            Some((
                u32::try_from(info.stage_no).ok()?,
                field_map::map_name(&info)?,
            ))
        })
        .collect();
    maps.sort();
    maps.dedup();
    maps
}

/// The NPCs' talk, pawn talk (`pwtlk01..08`), clan pawn talk (`ppm/ppo001..008`),
/// `talk_item` and `func_select_name`.
fn talk(tree: &Tree, names: &Names) -> Vec<Object> {
    let npcs = named_by_number(names, Space::Npcs);
    tree.entries
        .iter()
        .filter(|entry| entry.class == "rGUIMessage")
        .filter_map(|entry| dialog_object(&entry.path, &entry.path.replace('\\', "/"), &npcs))
        .collect::<BTreeSet<Object>>()
        .into_iter()
        .collect()
}

fn dialog_object(path: &str, slashed: &str, npcs: &BTreeMap<u32, String>) -> Option<Object> {
    if let Some(id) = archived::strip_prefix_ignore_ascii_case(path, TALK_FOLDER)
        && let Ok(number) = id
            .get(1..)
            .filter(|_| {
                id.as_bytes()
                    .first()
                    .is_some_and(|&b| b.eq_ignore_ascii_case(&b'n'))
            })?
            .parse::<u32>()
        && id.len() == 5
    {
        let name = npcs.get(&number).cloned().unwrap_or_default();
        return Some(Object::new(
            Kind::Dialog,
            id.to_owned(),
            name,
            String::new(),
        ));
    }
    if let Some(stem) = archived::strip_prefix_ignore_ascii_case(slashed, "ui/00_message/pw/")
        && let Some(suffix) = archived::strip_prefix_ignore_ascii_case(stem, "pwtlk")
        && suffix.chars().all(|c| c.is_ascii_digit())
    {
        return Some(Object::new(
            Kind::Dialog,
            slashed.to_owned(),
            format!("Pawn Talk {suffix}"),
            "pwtlk".to_owned(),
        ));
    }
    if let Some(stem) =
        archived::strip_prefix_ignore_ascii_case(slashed, "ui/00_message/pawn/clan/")
        && (archived::strip_prefix_ignore_ascii_case(stem, "ppm").is_some()
            || archived::strip_prefix_ignore_ascii_case(stem, "ppo").is_some())
    {
        return Some(Object::new(
            Kind::Dialog,
            slashed.to_owned(),
            format!("Clan Pawn Talk {stem}"),
            "clan pawn".to_owned(),
        ));
    }
    if slashed.eq_ignore_ascii_case("ui/00_message/npc_talk/talk_item") {
        return Some(Object::new(
            Kind::Dialog,
            slashed.to_owned(),
            "Talk Item".to_owned(),
            "npc_talk".to_owned(),
        ));
    }
    if slashed.eq_ignore_ascii_case("ui/00_message/npc/func_select_name") {
        return Some(Object::new(
            Kind::Dialog,
            slashed.to_owned(),
            "NPC Function Select Names".to_owned(),
            "npc".to_owned(),
        ));
    }
    None
}

/// Quest sequence table and cycle quest table archive paths.
pub(crate) const QUEST_SEQUENCE: &str = "game_common/quest/QuestSequence.qsq";
pub(crate) const CYCLE_QUEST_INFO: &str =
    "game_common/ui/00_param/cycle_quest/cycle_quest_info.cqi";

/// Quests from `Space::Quests` plus `QuestSequence`, linked Stage/NPC entries, and cycle
/// quests from `cycle_quest_info.cqi`.
fn quests(
    records: &Records,
    tree: &Tree,
    names: &Names,
    unread: &mut Vec<(Kind, String)>,
) -> Vec<Object> {
    if let Some(note) = names.unread.iter().find(|item| item.space == Space::Quests) {
        unread.push((Kind::Quest, note.to_string()));
    }
    let sequences = quest_sequences(records);
    let (quest_stages, quest_npcs) = quest_tree_links(tree);
    let en = COLUMNS.iter().position(|column| *column == "en");
    let mut list: Vec<Object> = names
        .rows
        .iter()
        .filter(|row| row.space() == Space::Quests.name())
        .map(|row| {
            let id = row.id();
            let name = en
                .and_then(|at| row.cells.get(at))
                .cloned()
                .unwrap_or_default();
            let mut parts = Vec::new();
            if let Ok(qst_id) = id.parse::<u32>()
                && let Some(seqs) = sequences.get(&qst_id)
            {
                let seq_text: Vec<String> = seqs.iter().map(|s| format!("seq {s}")).collect();
                parts.push(seq_text.join(", "));
            }
            if let Some(stages) = quest_stages.get(id) {
                let stage_text: Vec<String> = stages.iter().map(|s| format!("st{s:04}")).collect();
                parts.push(stage_text.join(", "));
            }
            if let Some(npcs) = quest_npcs.get(id) {
                let npc_text: Vec<String> = npcs.iter().map(|n| format!("n{n:04}")).collect();
                parts.push(npc_text.join(", "));
            }
            Object::new(Kind::Quest, id.to_owned(), name, parts.join("; "))
        })
        .collect();
    list.extend(cycle_quests(records, names));
    list
}

fn quest_sequences(records: &Records) -> BTreeMap<u32, Vec<u32>> {
    let mut map: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let Some(bytes) = records.file(QUEST_SEQUENCE) else {
        return map;
    };
    let Ok(QuestSequenceList::V256(body)) = QuestSequenceList::read(&bytes, Layout::Pc) else {
        return map;
    };
    for row in &body.records {
        map.entry(row.qst_id).or_default().push(row.seq_no);
    }
    map
}

fn quest_tree_links(
    tree: &Tree,
) -> (
    BTreeMap<String, BTreeSet<u32>>,
    BTreeMap<String, BTreeSet<u32>>,
) {
    let mut stages: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
    let mut npcs: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
    for entry in &tree.entries {
        let no_ext = entry.path.replace('\\', "/");
        let Some(rest) = archived::strip_prefix_ignore_ascii_case(&no_ext, "quest/") else {
            continue;
        };
        let Some((qid, tail)) = rest.split_once('/') else {
            continue;
        };
        if qid.len() != 8 || !qid.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if entry.class == "rQuestList"
            && let Some((_, st)) = tail.split_once("_st")
            && let Ok(stage) = st.parse::<u32>()
        {
            stages.entry(qid.to_owned()).or_default().insert(stage);
        }
        if let Some(npc_tail) = tail.strip_prefix("npc/n") {
            let digits: String = npc_tail.chars().take(4).collect();
            if digits.len() == 4
                && let Ok(npc_id) = digits.parse::<u32>()
            {
                npcs.entry(qid.to_owned()).or_default().insert(npc_id);
            }
        }
    }
    (stages, npcs)
}

pub(crate) fn read_gmd(bytes: &[u8]) -> Option<Vec<String>> {
    let GuiMessage::V10302(package) = GuiMessage::read(bytes, Layout::Pc).ok()? else {
        return None;
    };
    Some(
        package
            .messages
            .iter()
            .map(|m| String::from_utf8_lossy(m.as_bytes()).into_owned())
            .collect(),
    )
}

pub(super) fn summarize_gmd(bytes: &[u8], limit: usize) -> Option<(usize, Vec<String>)> {
    let messages = read_gmd(bytes)?;
    let count = messages.len();
    let sample = messages
        .into_iter()
        .map(|s| s.replace("\r\n", " ").replace('\n', " "))
        .filter(|s| !s.trim().is_empty())
        .take(limit)
        .collect();
    Some((count, sample))
}

fn cycle_quests(records: &Records, names: &Names) -> Vec<Object> {
    let Some(bytes) = records.file(CYCLE_QUEST_INFO) else {
        return Vec::new();
    };
    let Ok(CycleQuestInfo::V2(info)) = CycleQuestInfo::read(&bytes, Layout::Pc) else {
        return Vec::new();
    };
    let stages = named_by_number(names, Space::Stages);
    let npcs = named_by_number(names, Space::Npcs);
    info.cycle_quest_info
        .0
        .iter()
        .map(|row| {
            let id = format!("qci_{:02}_{:04}", row.cycle_no, row.cycle_sub_no);
            let gmd_path = format!(
                "quest/qci_{:02}_{:04}/ui/00_message/cycle_quest/cycle_quest_info{}-{}.gmd",
                row.cycle_no, row.cycle_sub_no, row.cycle_no, row.cycle_sub_no
            );
            let name = records
                .file(&gmd_path)
                .and_then(|bytes| read_gmd(&bytes))
                .and_then(|msgs| {
                    msgs.get(usize::try_from(row.content_name_idx).ok()?)
                        .cloned()
                })
                .unwrap_or_default();
            let mut detail = vec![format!("cycle {}-{}", row.cycle_no, row.cycle_sub_no)];
            if row.gather_stage_no != 0 {
                let stage = match stages.get(&row.gather_stage_no) {
                    Some(s) if !s.is_empty() => format!("st{:04} {s}", row.gather_stage_no),
                    _ => format!("st{:04}", row.gather_stage_no),
                };
                detail.push(stage);
            }
            if row.gather_npc_id != 0 {
                let npc = match npcs.get(&row.gather_npc_id) {
                    Some(n) if !n.is_empty() => format!("n{:04} {n}", row.gather_npc_id),
                    _ => format!("n{:04}", row.gather_npc_id),
                };
                detail.push(npc);
            }
            Object::new(Kind::Quest, id, name, detail.join("; "))
        })
        .collect()
}

/// Finds a tree entry matching object `id` (slashed or backslashed) and optional `class`.
pub(crate) fn find_entry_by_id(tree: &Tree, id: &str, class: Option<&str>) -> Option<usize> {
    let normalized = id.replace('\\', "/");
    tree.entries.iter().position(|entry| {
        (entry
            .path
            .replace('\\', "/")
            .eq_ignore_ascii_case(&normalized)
            || entry.slashed().eq_ignore_ascii_case(&normalized))
            && class.is_none_or(|c| entry.class == c)
    })
}

/// The folder of an NPC's talk messages.
pub const TALK_FOLDER: &str = "ui\\00_message\\npc\\base\\";

/// The object of `kind` a name table's `row` names, with a stage's area beside it.
fn named(kind: Kind, row: &Row) -> Object {
    let cell = |column: &str| {
        COLUMNS
            .iter()
            .position(|each| *each == column)
            .and_then(|at| row.cells.get(at))
            .cloned()
            .unwrap_or_default()
    };
    let detail = if kind == Kind::Stage {
        cell("area_en")
    } else {
        String::new()
    };
    Object::new(kind, row.id().to_owned(), cell("en"), detail)
}

/// The events of the client's event register, enriched with stage, quest_id, and evMMM.gmd
/// dialogue summary when present.
fn events(records: &Records, names: &Names) -> Result<Vec<Object>, String> {
    let bytes = records
        .file(EVENT_LIST)
        .ok_or_else(|| format!("{EVENT_LIST} is absent or does not read"))?;
    let param = EventParam::read(&bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let rows: Vec<(u16, u16, u32, &[u8])> = match &param {
        EventParam::V18(body) => body
            .records
            .iter()
            .map(|r| (r.stage, r.ev_no, r.quest_id, r.fname.as_bytes()))
            .collect(),
        EventParam::V9(body) => body
            .records
            .iter()
            .map(|r| (r.stage, r.ev_no, r.quest_id, r.fname.as_bytes()))
            .collect(),
        EventParam::Unknown { .. } => {
            return Err("rEventParam version has no layout here".to_owned());
        }
    };
    let stages = named_by_number(names, Space::Stages);
    let quests = named_by_number(names, Space::Quests);
    Ok(rows
        .into_iter()
        .map(|(stage, number, quest_id, fname_bytes)| {
            let name = EventName { stage, number };
            let stage_no = u32::from(stage);
            let mut details = Vec::new();
            let stage_label = match stages.get(&stage_no) {
                Some(label) if !label.is_empty() => format!("st{stage_no:04} {label}"),
                _ => format!("st{stage_no:04}"),
            };
            details.push(stage_label);
            if quest_id != 0 {
                let quest_label = match quests.get(&quest_id) {
                    Some(label) if !label.is_empty() => format!("q{quest_id:08} {label}"),
                    _ => format!("q{quest_id:08}"),
                };
                details.push(quest_label);
            }
            let fname = String::from_utf8_lossy(fname_bytes).into_owned();
            if !fname.is_empty() {
                details.push(fname);
            }
            Object::new(
                Kind::Event,
                name.to_string(),
                String::new(),
                details.join("; "),
            )
        })
        .collect())
}
