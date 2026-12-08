//! The client's game objects by their names in the game: its stages and their maps, quests,
//! items, NPCs and their talk, enemies, events, scenes and screens, each kind listed with the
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
//! - **Scenes and screens** have no name table, and are found in the tree by their paths.

pub mod archived;
mod files;

pub(crate) use files::summed;
pub use files::{File, Files, entry_of, files, stage, tree_files};

use crate::content::Records;
use crate::field_map;
use crate::tree::Tree;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::event_list::{EVENT_LIST, EventList};
use ddon_client::index::stage_infos;
use ddon_client::names::{self, COLUMNS, Names, Row, Space};
use ddon_client::stage_info::StageInfo;
use ddon_client::tbl2::EventParam;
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
    /// A non-player character, by its id in the NPC ledger.
    Npc,
    /// A non-player character's talk, by its archive's name.
    Dialog,
    /// An enemy, by its id.
    Enemy,
    /// An event, by its stage and number.
    Event,
    /// A scene.
    Scene,
    /// A screen.
    Gui,
}

impl Kind {
    /// Every kind, in the order the list shows them.
    pub const ALL: [Self; 10] = [
        Self::Stage,
        Self::Map,
        Self::Quest,
        Self::Item,
        Self::Npc,
        Self::Dialog,
        Self::Enemy,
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
            Self::Npc => "NPCs",
            Self::Dialog => "Dialogs",
            Self::Enemy => "Enemies",
            Self::Event => "Events",
            Self::Scene => "Scenes",
            Self::Gui => "Screens",
        }
    }

    /// Why the objects of this kind are not named, or their files not found, where that is
    /// so.
    pub const fn reason(self) -> Option<&'static str> {
        match self {
            Self::Stage | Self::Map | Self::Quest | Self::Dialog | Self::Enemy => None,
            Self::Item => Some("an item's files are not resolved yet: no export follows an item"),
            Self::Npc => Some(
                "an NPC's files are not resolved yet: its looks are resolved by `npc export` \
                 alone",
            ),
            Self::Event => Some(
                "no message names an event: an event's message file \
                 (ui\\00_message\\event\\stNNNN\\evMMM, in its archive) holds its lines, not \
                 its name, and no other message file has a key for one; each is listed as \
                 stNNNNevMMM",
            ),
            Self::Scene => Some("the client holds no name table for scenes"),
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
            Self::Map | Self::Dialog | Self::Event | Self::Scene | Self::Gui => None,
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
}

/// The game objects of the client `records` reads, its tree's records giving the quests,
/// talk, scenes and screens.
pub fn catalogue(records: &Records, tree: &Tree) -> Catalogue {
    let read = |path: &str| records.file(path);
    let names = names::names(&read, &unpacked_paths(tree, "quest/"));
    let mut catalogue = Catalogue::default();
    for kind in Kind::ALL {
        match kind {
            Kind::Event => match events(records) {
                Ok(events) => catalogue.objects.extend(events),
                Err(why) => catalogue.unread.push((kind, why)),
            },
            Kind::Scene | Kind::Gui => {
                let class = if kind == Kind::Scene {
                    "rScene"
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
    catalogue
}

/// The paths of the tree's records in archives under `folder`, as an unpacked client folder
/// lays them out, in lower case: the archive's path without `.arc`, then the record's.
fn unpacked_paths(tree: &Tree, folder: &str) -> Vec<String> {
    tree.entries
        .iter()
        .filter_map(|entry| {
            let archive = tree.archives.get(entry.archive?)?;
            let stem = archive.strip_prefix(folder)?.strip_suffix(".arc")?;
            Some(format!("{folder}{stem}/{}", entry.slashed()).to_lowercase())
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
fn stage_maps(records: &Records) -> Vec<(u32, String)> {
    let mut maps: Vec<(u32, String)> = stage_infos(&records.index)
        .into_iter()
        .filter_map(|holder| {
            let bytes = records.read(holder).ok()?;
            let StageInfo::V81(info) = StageInfo::read(&bytes, Layout::Pc).ok()? else {
                return None;
            };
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

/// The NPCs' talk: each record whose path is `ui\00_message\npc\base\nNNNN`, named by NPC
/// `NNNN`.
fn talk(tree: &Tree, names: &Names) -> Vec<Object> {
    let npcs = named_by_number(names, Space::Npcs);
    tree.entries
        .iter()
        .filter(|entry| entry.class == "rGUIMessage")
        .filter_map(|entry| {
            let id = entry.path.strip_prefix(TALK_FOLDER)?;
            let number: u32 = id.strip_prefix('n')?.parse().ok()?;
            (id.len() == 5).then(|| {
                let name = npcs.get(&number).cloned().unwrap_or_default();
                Object::new(Kind::Dialog, id.to_owned(), name, String::new())
            })
        })
        .collect::<BTreeSet<Object>>()
        .into_iter()
        .collect()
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

/// The events of the client's event register.
fn events(records: &Records) -> Result<Vec<Object>, String> {
    let bytes = records
        .file(EVENT_LIST)
        .ok_or_else(|| format!("{EVENT_LIST} is absent or does not read"))?;
    let param = EventParam::read(&bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let list = EventList::new(&param).map_err(|error| error.to_string())?;
    Ok(list
        .events
        .iter()
        .map(|event| {
            Object::new(
                Kind::Event,
                event.name.to_string(),
                String::new(),
                String::from_utf8_lossy(event.fname.as_bytes()).into_owned(),
            )
        })
        .collect())
}
