//! The client's game objects by their names in the game: its stages, items, NPCs, enemies,
//! events, scenes and screens, each kind listed with the reason where its objects are not
//! named or their files are not found; and the files of an object, each with the tree's record
//! that holds it.
//!
//! - **Stages, items, NPCs and enemies** are the rows of the client's name tables
//!   ([`ddon_client::names`]), named by the message each row's id names.
//! - **Events** are the records of the event register (`base/event/event_list.evp`), named
//!   `stNNNNevMMM` by their stage and number: no message names an event.
//! - **Scenes and screens** have no name table, and are found in the tree by their paths.
//!
//! A stage's files are its whole dependency tree (`ddon_client::index::stage_tree`); an
//! enemy's, the resources its archive list's tag names in the tag's archive; an event's, its
//! archive's records.

use crate::content::Records;
use crate::tree::Tree;
use ddon_client::Layout;
use ddon_client::archive_list::ArchiveListArray;
use ddon_client::core::Resource;
use ddon_client::deps::ResourceKey;
use ddon_client::dti::ResPathId;
use ddon_client::enemy;
use ddon_client::event_list::{EVENT_LIST, EventList, EventName};
use ddon_client::index::{StageTree, stage_tree};
use ddon_client::names::{self, COLUMNS, Row, Space};
use ddon_client::resolve::{Node, Origin};
use ddon_client::shader::Effect;
use ddon_client::tbl2::EventParam;
use std::collections::BTreeSet;

/// A kind of game object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// A stage, by its number in the stage list.
    Stage,
    /// An item, by its id in the item list.
    Item,
    /// A non-player character, by its id in the NPC ledger.
    Npc,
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
    pub const ALL: [Self; 7] = [
        Self::Stage,
        Self::Item,
        Self::Npc,
        Self::Enemy,
        Self::Event,
        Self::Scene,
        Self::Gui,
    ];

    /// The kind's name, plural, as the list heads it.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Stage => "Stages",
            Self::Item => "Items",
            Self::Npc => "NPCs",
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
            Self::Stage | Self::Enemy => None,
            Self::Item => Some("an item's files are not resolved yet: no export follows an item"),
            Self::Npc => Some(
                "an NPC's files are not resolved yet: its looks are resolved by `npc export` \
                 alone",
            ),
            Self::Event => Some("no message names an event: each is listed as stNNNNevMMM"),
            Self::Scene => Some("the client holds no name table for scenes"),
            Self::Gui => Some("the client holds no name table for screens"),
        }
    }

    /// The space of the name tables that names this kind's objects.
    const fn space(self) -> Option<Space> {
        match self {
            Self::Stage => Some(Space::Stages),
            Self::Item => Some(Space::Items),
            Self::Npc => Some(Space::Npcs),
            Self::Enemy => Some(Space::Enemies),
            Self::Event | Self::Scene | Self::Gui => None,
        }
    }
}

/// A game object: its kind, its id as its table writes it, its name, and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Object {
    /// Its kind.
    pub kind: Kind,
    /// Its id, as its table writes it: a stage's number, an enemy's `0x` and six hexadecimal
    /// digits, an event's `stNNNNevMMM`.
    pub id: String,
    /// Its name in the game's messages; empty where no message names it.
    pub name: String,
    /// What else the list shows beside it: a stage's area.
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
            (true, _) => self.id.clone(),
            (false, true) => format!("{} ({})", self.name, self.id),
            (false, false) => format!("{} ({}, {})", self.name, self.id, self.detail),
        }
    }

    /// Whether `query`, in lower case, is part of its id, name or detail.
    pub fn matches(&self, query: &str) -> bool {
        self.search.contains(query)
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
}

/// The game objects of the client `records` reads, its tree's records giving the scenes and
/// screens.
pub fn catalogue(records: &Records, tree: &Tree) -> Catalogue {
    let read = |path: &str| records.file(path);
    let names = names::names(&read, &[]);
    let detail = COLUMNS.iter().position(|column| *column == "area_en");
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
                        .map(|row| named(kind, row, detail)),
                );
            }
        }
    }
    catalogue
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

/// The object of `kind` a name table's `row` names, with the cell at `detail` beside it.
fn named(kind: Kind, row: &Row, detail: Option<usize>) -> Object {
    let cell = |at: Option<usize>| {
        at.and_then(|at| row.cells.get(at))
            .cloned()
            .unwrap_or_default()
    };
    let name = cell(COLUMNS.iter().position(|column| *column == "en"));
    let detail = if kind == Kind::Stage {
        cell(detail)
    } else {
        String::new()
    };
    Object::new(kind, row.id().to_owned(), name, detail)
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

/// One file of an object: what it is to the object, and the tree's record that holds it,
/// `None` where it is missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// What it is: the edge the object reaches it by, and its key.
    pub label: String,
    /// The record's place in [`Tree::entries`]; `None` for a file missing, or one the tree
    /// does not show.
    pub entry: Option<usize>,
}

/// An object's files, and a line that sums them up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Files {
    /// The files, each once.
    pub files: Vec<File>,
    /// How many are found, and how many missing.
    pub summary: String,
}

/// The files of `object`.
///
/// # Errors
///
/// Its kind's files are not resolved yet, or its table does not read; each with its reason.
pub fn files(records: &Records, tree: &Tree, object: &Object) -> Result<Files, String> {
    match object.kind {
        Kind::Stage => {
            let effect = crate::model3d::effect(records).ok();
            let stage = stage(records, effect.as_ref(), &object.id)?;
            Ok(tree_files(tree, &stage.tree))
        }
        Kind::Enemy => enemy_files(records, tree, &object.id),
        Kind::Event => {
            let archive = EventName::parse(&object.id)
                .ok_or_else(|| format!("{}: not an event's name", object.id))?
                .archive();
            Ok(archive_files(tree, &archive))
        }
        Kind::Scene | Kind::Gui => {
            let found = tree
                .entries
                .iter()
                .position(|entry| entry.slashed() == object.id);
            Ok(summed(vec![File {
                label: object.id.clone(),
                entry: found,
            }]))
        }
        Kind::Item | Kind::Npc => Err(object.kind.reason().unwrap_or_default().to_owned()),
    }
}

/// The dependency tree of the stage numbered `id`, the textures' slots named where `effect`
/// reads.
///
/// # Errors
///
/// The id is not a number, or the stage's tree does not resolve.
pub fn stage(records: &Records, effect: Option<&Effect>, id: &str) -> Result<StageTree, String> {
    let number: u32 = id
        .parse()
        .map_err(|_| format!("{id}: not a stage's number"))?;
    let resolver = records.resolver();
    let archives = resolver
        .archives
        .ok_or_else(|| "the client has no archives".to_owned())?;
    stage_tree(archives, resolver.native, effect, number)
}

/// Every node of `root` but the root itself, each file once.
pub fn tree_files(tree: &Tree, root: &Node) -> Files {
    let mut files = Vec::new();
    let mut seen = BTreeSet::new();
    let mut visit = vec![root];
    while let Some(node) = visit.pop() {
        visit.extend(node.children.iter().rev());
        let Some(edge) = &node.edge else {
            continue;
        };
        if !seen.insert(node.key.to_string()) {
            continue;
        }
        files.push(File {
            label: format!("{edge} {}", node.key),
            entry: entry_of(tree, &node.origin),
        });
    }
    summed(files)
}

/// The tree's record an origin names.
pub fn entry_of(tree: &Tree, origin: &Origin) -> Option<usize> {
    match origin {
        Origin::OwnArchive {
            archive, record, ..
        }
        | Origin::Indexed {
            archive, record, ..
        } => tree.record(archive, *record),
        Origin::Loose { file } => tree.loose(file),
        _ => None,
    }
}

/// The files of `files`, with the line that counts those found and those missing.
fn summed(files: Vec<File>) -> Files {
    let found = files.iter().filter(|file| file.entry.is_some()).count();
    let summary = format!("{found} files found, {} missing", files.len() - found);
    Files { files, summary }
}

/// Every record of the archive `archive` the tree shows.
fn archive_files(tree: &Tree, archive: &str) -> Files {
    let place = tree.archives.iter().position(|name| name == archive);
    summed(
        tree.entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| place.is_some() && entry.archive == place)
            .map(|(at, entry)| File {
                label: entry.slashed(),
                entry: Some(at),
            })
            .collect(),
    )
}

/// The resources of enemy `id` (`0x` and six hexadecimal digits): those its archive list's tag
/// names in the tag's archive.
fn enemy_files(records: &Records, tree: &Tree, id: &str) -> Result<Files, String> {
    let number = id
        .strip_prefix("0x")
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .ok_or_else(|| format!("{id}: not an enemy's id"))?;
    let name = enemy::archive_name(number);
    let tag_id = enemy::tag(number);
    let list_path = enemy::list_path(tag_id);
    let key = ResourceKey::of_class(ArchiveListArray::CLASS, &list_path)
        .ok_or_else(|| format!("{} has no DTI id", ArchiveListArray::CLASS))?;
    let resolver = records.resolver();
    let lookup = resolver.lookup(&key);
    let list_file = File {
        label: format!("archive list {key}"),
        entry: lookup
            .origin
            .as_ref()
            .and_then(|origin| entry_of(tree, origin)),
    };
    let bytes = lookup
        .bytes
        .map_err(|why| format!("{name}: its archive list {list_path}: {why}"))?;
    let read = ArchiveListArray::read(&bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let list = read
        .list()
        .ok_or_else(|| format!("{list_path}: a version with no layout here"))?;
    let tag = list
        .tag(tag_id)
        .ok_or_else(|| format!("{name}: {list_path} holds no tag 0x{tag_id:08x}"))?;
    let arc_path = list
        .arc_path(tag)
        .map(|path| String::from_utf8_lossy(path.as_bytes()).into_owned())
        .ok_or_else(|| format!("{name}: tag 0x{tag_id:08x} names no archive"))?;
    let mut files = vec![list_file];
    for resource in enemy::resources(list, tag) {
        let holders = records
            .index
            .holders_of_key(ResPathId(resource.node.res_id));
        let held = holders
            .iter()
            .find(|holder| same_archive(records.index.archive_of(holder), &arc_path));
        files.push(File {
            label: match held {
                Some(holder) => format!("{} {}", resource.name(), holder.info.path_text()),
                None => format!("{} 0x{:016x}", resource.name(), resource.node.res_id),
            },
            entry: held
                .and_then(|holder| tree.record(records.index.archive_of(holder), holder.record)),
        });
    }
    Ok(summed(files))
}

/// Whether the archive `archive` (its path under `rom`, with `.arc`) is the one an archive
/// list names as `arc_path` (`\` or `/` between folders, without `.arc`).
fn same_archive(archive: &str, arc_path: &str) -> bool {
    let archive = archive.strip_suffix(".arc").unwrap_or(archive);
    archive
        .replace('\\', "/")
        .eq_ignore_ascii_case(&arc_path.replace('\\', "/"))
}
