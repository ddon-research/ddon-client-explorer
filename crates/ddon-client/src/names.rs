//! The names of the client's ids, a row per id of each [`Space`]: the id, the message that
//! names it (its key, its file, its English text) and the values beside it, as [`COLUMNS`]
//! orders them.
//!
//! Each space's ids are a table's records in the table's order, or a message file's keys in
//! their numbers' order, and each id's name is the message the [`Enricher`] finds for it:
//!
//! - `stages`: [`STAGE_LIST`]'s stages, with the stage's `mType` as `type` and the area
//!   [`AREA_STAGES`] gives it as `area` and `area_en`;
//! - `areas`: [`AREA_LIST`]'s areas; `lands`: [`LAND_LIST`]'s lands;
//! - `spots`: [`SPOT_NAMES`]' keys `SPOT_NAME_<id>`; `jobs`: [`JOB_NAMES`]' keys `JOB_NAME_<id>`;
//! - `items`: [`ITEM_LIST`]'s items, with the item's `mCategory` as `category`;
//! - `enemy-groups`: [`ENEMY_GROUPS`]' groups, with the number of the group's enemies as
//!   `members`; `enemies`: the enemies the groups list, by id, with the groups that list
//!   each as `groups`; an enemy's id is written `0x` and six hexadecimal digits;
//! - `npcs`: [`NPC_LEDGER`]'s NPCs, with the message of [`NPC_CLASS_NAMES`] its
//!   `mClassNameId` names as `class_en` and its job's name as `job_en`;
//! - `quests`: the quests whose own message file ([`quest_names`]) the client holds, by id,
//!   written as eight digits.
//!
//! A message is the client's: `en` is its text, and the Japanese columns (`jp`, `jp_from`,
//! `area_jp`, `class_jp`) stay empty, since the client's message files hold the English text
//! alone. A tab, a carriage return or a line feed in a text is written `\t`, `\r` or `\n`.

use crate::core::{ReadContext, Resource};
use crate::enrich::{
    AREA_STAGES, ENEMY_GROUPS, Enricher, ITEM_LIST, JOB_NAMES, Message, NPC_CLASS_NAMES,
    NPC_LEDGER, NameKind, SPOT_NAMES, STAGE_LIST, quest_names,
};
use crate::framed::{AreaInfo, AreaInfoStage, LandInfo};
use crate::item_list::ItemList;
use crate::npc_ledger_list::NpcLedgerList;
use crate::stage_list::StageList;
use crate::tbl2::EnemyGroup;
use crate::{BuildNumber, ClientBuild, Platform, Text};
use std::collections::{BTreeMap, BTreeSet};

/// The area list's file.
pub const AREA_LIST: &str = "game_common/scr/area_list.ari";
/// The land list's file.
pub const LAND_LIST: &str = "game_common/scr/land_list.lai";

/// The columns of a row, in their order.
pub const COLUMNS: [&str; 17] = [
    "space", "id", "key", "file", "en", "jp", "jp_from", "type", "category", "members", "groups",
    "area", "area_en", "area_jp", "class_en", "class_jp", "job_en",
];

/// A column's place in a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Column {
    Space = 0,
    Id = 1,
    Key = 2,
    File = 3,
    En = 4,
    Type = 7,
    Category = 8,
    Members = 9,
    Groups = 10,
    Area = 11,
    AreaEn = 12,
    ClassEn = 14,
    JobEn = 16,
}

/// A kind of id the rows name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Space {
    /// Stage numbers.
    Stages,
    /// Area ids.
    Areas,
    /// Spot ids.
    Spots,
    /// Land ids.
    Lands,
    /// Jobs.
    Jobs,
    /// Item ids.
    Items,
    /// Enemy group ids.
    EnemyGroups,
    /// Enemy ids.
    Enemies,
    /// NPC ids.
    Npcs,
    /// Quest ids.
    Quests,
}

impl Space {
    /// Every space, in the rows' order.
    pub const ALL: [Self; 10] = [
        Self::Stages,
        Self::Areas,
        Self::Spots,
        Self::Lands,
        Self::Jobs,
        Self::Items,
        Self::EnemyGroups,
        Self::Enemies,
        Self::Npcs,
        Self::Quests,
    ];

    /// The space's name in the `space` column.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Stages => "stages",
            Self::Areas => "areas",
            Self::Spots => "spots",
            Self::Lands => "lands",
            Self::Jobs => "jobs",
            Self::Items => "items",
            Self::EnemyGroups => "enemy-groups",
            Self::Enemies => "enemies",
            Self::Npcs => "npcs",
            Self::Quests => "quests",
        }
    }

    /// The space named `name`.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|space| space.name() == name)
    }
}

/// One id's row: a cell per column of [`COLUMNS`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The cells, in [`COLUMNS`]' order.
    pub cells: [String; COLUMNS.len()],
}

impl Row {
    /// A row of `space`'s id `id`, its other cells empty.
    fn new(space: Space, id: String) -> Self {
        let mut row = Self {
            cells: Default::default(),
        };
        row.set(Column::Space, space.name().to_owned());
        row.set(Column::Id, id);
        row
    }

    fn set(&mut self, column: Column, value: String) {
        if let Some(cell) = self.cells.get_mut(column as usize) {
            *cell = value;
        }
    }

    /// The row with `message`'s key, file and text, where there is a message.
    fn named(mut self, message: Option<Message>) -> Self {
        if let Some(message) = message {
            self.set(
                Column::Key,
                message.key.as_ref().map(cell).unwrap_or_default(),
            );
            self.set(Column::File, message.gmd);
            self.set(Column::En, cell(&message.text));
        }
        self
    }

    /// The row's space, as the `space` column names it.
    pub fn space(&self) -> &str {
        &self.cells[0]
    }

    /// The row's id, as the `id` column writes it.
    pub fn id(&self) -> &str {
        &self.cells[1]
    }
}

/// A text as a cell holds it: lossy UTF-8, its tabs and line breaks escaped.
fn cell(text: &Text) -> String {
    String::from_utf8_lossy(text.as_bytes())
        .replace('\t', "\\t")
        .replace('\r', "\\r")
        .replace('\n', "\\n")
}

/// Why a space has no rows: the table its ids come from is absent or does not read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{space}: {path} is absent or does not read", space = space.name())]
pub struct Unread {
    /// The space with no rows.
    pub space: Space,
    /// The table's file.
    pub path: &'static str,
}

/// The names of the client's ids: the rows of the spaces that read, in [`Space::ALL`]'s order,
/// and the spaces that did not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names {
    /// The rows.
    pub rows: Vec<Row>,
    /// The spaces whose table did not read.
    pub unread: Vec<Unread>,
}

/// The names of the ids of the client whose files `read` gives by their path in the client
/// folder, `paths` being every file's path in lower case (the quests are found among them).
/// Assumes season 2 PC build `02030004`; use [`names_in`] when the client's build is known.
pub fn names<R: Fn(&str) -> Option<Vec<u8>> + Sync>(read: &R, paths: &[String]) -> Names {
    let build = ClientBuild {
        platform: Platform::Pc,
        number: BuildNumber::new(2_030_004),
    };
    names_in(read, paths, ReadContext::new(build))
}

/// Like [`names`], reading resources under `ctx` (a [`ClientBuild`], [`ReadContext`], or
/// [`Layout`](crate::Layout)).
pub fn names_in<R: Fn(&str) -> Option<Vec<u8>> + Sync>(
    read: &R,
    paths: &[String],
    ctx: impl Into<ReadContext>,
) -> Names {
    let client = Client {
        read,
        ctx: ctx.into(),
        enricher: Enricher::new(read, None),
    };
    let mut names = Names::default();
    for space in Space::ALL {
        let rows = match space {
            Space::Stages => client.stages(),
            Space::Areas => client.areas(),
            Space::Spots => Ok(client.keyed(space, SPOT_NAMES, "SPOT_NAME_", NameKind::Spot)),
            Space::Lands => client.lands(),
            Space::Jobs => Ok(client.keyed(space, JOB_NAMES, "JOB_NAME_", NameKind::Job)),
            Space::Items => client.items(),
            Space::EnemyGroups => client.enemy_groups(),
            Space::Enemies => client.enemies(),
            Space::Npcs => client.npcs(),
            Space::Quests => Ok(client.quests(paths)),
        };
        match rows {
            Ok(rows) => names.rows.extend(rows),
            Err(path) => names.unread.push(Unread { space, path }),
        }
    }
    names
}

/// The client's files and the enricher that names their ids.
struct Client<'r, R> {
    read: &'r R,
    ctx: ReadContext,
    enricher: Enricher<&'r R>,
}

/// A space's rows, or the path of the table they come from where it does not read.
type Rows = Result<Vec<Row>, &'static str>;

impl<R: Fn(&str) -> Option<Vec<u8>> + Sync> Client<'_, R> {
    /// The file at `path`, read as `T`.
    fn parse<T: Resource>(&self, path: &str) -> Option<T> {
        T::read(&(self.read)(path)?, self.ctx).ok()
    }

    /// The row of `space`'s id `id` of `kind`, with the message that names it.
    fn row(&self, space: Space, id: u32, kind: NameKind) -> Row {
        Row::new(space, id.to_string()).named(self.enricher.message(kind, id))
    }

    fn stages(&self) -> Rows {
        let entries: Vec<(u32, u32)> = match self.parse::<StageList>(STAGE_LIST) {
            Some(StageList::V34(stages)) => stages
                .stages
                .0
                .iter()
                .map(|stage| (stage.stage_no, stage.stage_type))
                .collect(),
            Some(StageList::V26(stages)) => stages
                .stages
                .0
                .iter()
                .map(|stage| (stage.stage_no, stage.stage_type))
                .collect(),
            _ => return Err(STAGE_LIST),
        };
        let mut areas = BTreeMap::new();
        if let Some(AreaInfoStage::V2(stages)) = self.parse(AREA_STAGES) {
            for stage in &stages.area_info_stage.0 {
                areas.entry(stage.stage_no).or_insert(stage.area_id);
            }
        }
        Ok(entries
            .into_iter()
            .map(|(stage_no, stage_type)| {
                let mut row = self.row(Space::Stages, stage_no, NameKind::Stage);
                row.set(Column::Type, stage_type.to_string());
                if let Some(&area) = areas.get(&stage_no) {
                    row.set(Column::Area, area.to_string());
                    let name = self.enricher.message(NameKind::Area, area);
                    row.set(Column::AreaEn, text(name));
                }
                row
            })
            .collect())
    }

    fn areas(&self) -> Rows {
        let Some(parsed) = self.parse::<AreaInfo>(AREA_LIST) else {
            return Err(AREA_LIST);
        };
        let ids: Vec<u32> = match parsed {
            AreaInfo::V2(areas) => areas.area_info.0.iter().map(|area| area.area_id).collect(),
            AreaInfo::V2S1(areas) => areas.area_info.0.iter().map(|area| area.area_id).collect(),
            AreaInfo::Unknown { .. } => return Err(AREA_LIST),
        };
        Ok(ids
            .into_iter()
            .map(|id| self.row(Space::Areas, id, NameKind::Area))
            .collect())
    }

    fn lands(&self) -> Rows {
        let Some(LandInfo::V2(lands)) = self.parse(LAND_LIST) else {
            return Err(LAND_LIST);
        };
        let ids = lands.land_info.0.iter().map(|land| land.land_id);
        Ok(ids
            .map(|id| self.row(Space::Lands, id, NameKind::Land))
            .collect())
    }

    /// The rows of the numbers of `gmd`'s keys `<prefix><number>`, in order.
    fn keyed(&self, space: Space, gmd: &str, prefix: &str, kind: NameKind) -> Vec<Row> {
        let numbers: BTreeSet<u32> = self
            .enricher
            .keys(gmd)
            .iter()
            .filter_map(|(key, _)| {
                std::str::from_utf8(key.as_bytes())
                    .ok()?
                    .strip_prefix(prefix)
            })
            .filter_map(|number| number.parse().ok())
            .collect();
        numbers
            .into_iter()
            .map(|id| self.row(space, id, kind))
            .collect()
    }

    fn items(&self) -> Rows {
        match self.parse(ITEM_LIST) {
            Some(ItemList::V58(items)) => Ok(items
                .items
                .iter()
                .map(|item| {
                    let mut row = self.row(Space::Items, item.item_id, NameKind::Item);
                    row.set(Column::Category, item.category.to_string());
                    row
                })
                .collect()),
            Some(ItemList::V47(items)) => Ok(items
                .items
                .0
                .iter()
                .map(|item| self.row(Space::Items, item.item_id, NameKind::Item))
                .collect()),
            _ => Err(ITEM_LIST),
        }
    }

    fn enemy_groups(&self) -> Rows {
        let Some(EnemyGroup::V1(groups)) = self.parse(ENEMY_GROUPS) else {
            return Err(ENEMY_GROUPS);
        };
        Ok(groups
            .records
            .iter()
            .map(|group| {
                let id = group.enemy_group_id;
                let mut row = self.row(Space::EnemyGroups, id, NameKind::EnemyGroup);
                row.set(Column::Members, group.em_list.0.len().to_string());
                row
            })
            .collect())
    }

    fn enemies(&self) -> Rows {
        let Some(EnemyGroup::V1(groups)) = self.parse(ENEMY_GROUPS) else {
            return Err(ENEMY_GROUPS);
        };
        let mut enemies: BTreeMap<u32, Vec<String>> = BTreeMap::new();
        for group in &groups.records {
            for enemy in &group.em_list.0 {
                let listed = enemies.entry(enemy.em_id).or_default();
                let id = group.enemy_group_id.to_string();
                if !listed.contains(&id) {
                    listed.push(id);
                }
            }
        }
        Ok(enemies
            .into_iter()
            .map(|(id, groups)| {
                let message = self.enricher.message(NameKind::Enemy, id);
                let mut row = Row::new(Space::Enemies, format!("{id:#08x}")).named(message);
                row.set(Column::Groups, groups.join(","));
                row
            })
            .collect())
    }

    fn npcs(&self) -> Rows {
        let Some(NpcLedgerList::V6(ledger) | NpcLedgerList::V4(ledger)) = self.parse(NPC_LEDGER)
        else {
            return Err(NPC_LEDGER);
        };
        Ok(ledger
            .items
            .0
            .iter()
            .map(|npc| {
                let mut row = self.row(Space::Npcs, npc.npc_id, NameKind::Npc);
                let class = self.enricher.message_in(NPC_CLASS_NAMES, npc.class_name_id);
                row.set(Column::ClassEn, text(class));
                let job = self.enricher.message(NameKind::Job, u32::from(npc.job_id));
                row.set(Column::JobEn, text(job));
                row
            })
            .collect())
    }

    /// The quests whose message file is among `paths`, by id.
    fn quests(&self, paths: &[String]) -> Vec<Row> {
        let ids: BTreeSet<u32> = paths
            .iter()
            .filter_map(|path| {
                let folder = path.strip_prefix("quest/q")?;
                let id: u32 = folder.get(..8)?.parse().ok()?;
                (*path == quest_names(id)).then_some(id)
            })
            .collect();
        ids.into_iter()
            .map(|id| {
                let message = self.enricher.message(NameKind::Quest, id);
                Row::new(Space::Quests, format!("{id:08}")).named(message)
            })
            .collect()
    }
}

/// A message's text as a cell holds it, empty where there is no message.
fn text(message: Option<Message>) -> String {
    message
        .map(|message| cell(&message.text))
        .unwrap_or_default()
}

/// Why a TSV of rows did not read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TsvError {
    /// The first line is not the header.
    #[error("the header is not the columns {}", COLUMNS.join(", "))]
    Header,
    /// A line holds another number of cells than there are columns.
    #[error("line {line} has {cells} cells, not {}", COLUMNS.len())]
    Cells {
        /// The line's number, from 1.
        line: usize,
        /// The cells it holds.
        cells: usize,
    },
}

/// `rows` as a TSV: a header of [`COLUMNS`], then a line per row.
pub fn to_tsv(rows: &[Row]) -> String {
    let mut text = COLUMNS.join("\t");
    text.push('\n');
    for row in rows {
        text.push_str(&row.cells.join("\t"));
        text.push('\n');
    }
    text
}

/// The rows of a TSV [`to_tsv`] writes.
pub fn from_tsv(text: &str) -> Result<Vec<Row>, TsvError> {
    let mut lines = text.lines();
    if lines.next() != Some(COLUMNS.join("\t").as_str()) {
        return Err(TsvError::Header);
    }
    lines
        .enumerate()
        .map(|(at, line)| {
            let cells: Vec<String> = line.split('\t').map(str::to_owned).collect();
            let count = cells.len();
            let cells = cells.try_into().map_err(|_| TsvError::Cells {
                line: at + 2,
                cells: count,
            })?;
            Ok(Row { cells })
        })
        .collect()
}

/// A difference between two sets of rows: a row one has and the other lacks, or a cell of a
/// row both have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Difference {
    /// The expected row is absent.
    Absent {
        /// The row's space.
        space: String,
        /// The row's id.
        id: String,
    },
    /// The row was not expected.
    NotExpected {
        /// The row's space.
        space: String,
        /// The row's id.
        id: String,
    },
    /// The row's cell of `column` differs.
    Cell {
        /// The row's space.
        space: String,
        /// The row's id.
        id: String,
        /// The cell's column.
        column: &'static str,
        /// The cell expected.
        expected: String,
        /// The cell found.
        found: String,
    },
}

impl std::fmt::Display for Difference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Absent { space, id } => write!(f, "{space}\t{id}\tabsent"),
            Self::NotExpected { space, id } => write!(f, "{space}\t{id}\tnot expected"),
            Self::Cell {
                space,
                id,
                column,
                expected,
                found,
            } => write!(f, "{space}\t{id}\t{column}: {expected:?} became {found:?}"),
        }
    }
}

/// The differences between `expected` and `found`, their rows matched by space and id.
pub fn differences(expected: &[Row], found: &[Row]) -> Vec<Difference> {
    let by_id = |rows: &[Row]| -> BTreeMap<(String, String), [String; COLUMNS.len()]> {
        rows.iter()
            .map(|row| {
                (
                    (row.space().to_owned(), row.id().to_owned()),
                    row.cells.clone(),
                )
            })
            .collect()
    };
    let (expected, found) = (by_id(expected), by_id(found));
    let mut differences = Vec::new();
    for ((space, id), cells) in &expected {
        let Some(other) = found.get(&(space.clone(), id.clone())) else {
            differences.push(Difference::Absent {
                space: space.clone(),
                id: id.clone(),
            });
            continue;
        };
        for ((column, expected), found) in COLUMNS.iter().zip(cells).zip(other) {
            if expected != found {
                differences.push(Difference::Cell {
                    space: space.clone(),
                    id: id.clone(),
                    column,
                    expected: expected.clone(),
                    found: found.clone(),
                });
            }
        }
    }
    for (space, id) in found.keys() {
        if !expected.contains_key(&(space.clone(), id.clone())) {
            differences.push(Difference::NotExpected {
                space: space.clone(),
                id: id.clone(),
            });
        }
    }
    differences
}
