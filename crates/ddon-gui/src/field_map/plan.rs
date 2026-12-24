//! A map planned: its setting, each floor's tiles and the spots it marks, each file found in the
//! archive its name's tag names, or the reason it is not.

use super::{
    IdTexture, Screen, TILE_SIDE, TileAt, floor_count, map_point, screen_of, setting_res_id,
    spots_archive, tile_name,
};
use crate::content::Records;
use crate::objects::archived::{ArchiveLists, Found, Tagged};
use crate::objects::{File, Files, summed};
use crate::picture::{Rgba, texture_rgba};
use crate::tree::Tree;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::enrich::{Enricher, NameKind};
use ddon_client::map::spot::{MapSpotData, MapSpotStageList, Spot};
use ddon_client::map::{FieldMapData, FieldMapPoint, GuiMapSetting, MapSetting};
use ddon_export::map_stitch::{MarkerKind, resolve_spot_floor};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};

/// Monotonic identifier source for planned maps so GPU tile caches never collide across plans.
static NEXT_PLAN_ID: AtomicU64 = AtomicU64::new(1);

/// The highest variant a tile's name can hold in its two digits.
const LAST_VARIANT: u32 = 99;

/// Path of the client's stage-list table for map spot data (`rMapSpotStageList`).
const MAP_SPOT_STAGE_LIST: &str = "ui/gui_cmn/scr/msd/mapSpotStageList.msl";

/// The tile's texture's `RES_ID_` name.
const TILE_TEXTURE: &str = "RES_ID_MAP00_TEX";
/// The tile's points' `RES_ID_` name.
const TILE_POINTS: &str = "RES_ID_MAP00_FMD";
/// A stage's spots' `RES_ID_` name.
const STAGE_SPOTS: &str = "RES_ID_SPOT_NAME_MSD";

/// A tile of a floor: its place, its archive's name, and its texture's record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tile {
    /// Its row, column, floor and variant.
    pub at: TileAt,
    /// Its archive's name.
    pub name: String,
    /// Its texture, or why it is not found.
    pub texture: Result<Found, String>,
}

impl Tile {
    /// Its corners on the map, in pixels: the top left, then the bottom right.
    pub fn corners(&self) -> [[f32; 2]; 2] {
        let side = texel(TILE_SIDE);
        let (x, y) = (texel(self.at.column) * side, texel(self.at.row) * side);
        [[x, y], [x + side, y + side]]
    }
}

/// `value` as a coordinate.
#[expect(
    clippy::cast_precision_loss,
    reason = "a map's tiles and pixels are far below f32's exact integers"
)]
const fn texel(value: u32) -> f32 {
    value as f32
}

/// One floor of a map, of one variant, and its tiles found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Floor {
    /// The floor's number.
    pub floor: u32,
    /// The variant.
    pub variant: u32,
    /// Total tile slots in the map's grid for one floor (`texture_num_x * texture_num_y`).
    pub expected_tiles: u32,
    /// Its tiles, each row's from the left, the top row first; those whose archive is found.
    pub tiles: Vec<Tile>,
}

impl Floor {
    /// The floor picker's line for it.
    pub fn label(&self) -> String {
        match self.variant {
            0 => format!("floor {}", self.floor),
            variant => format!("floor {}, variant {variant}", self.floor),
        }
    }

    /// Informational note when the client only ships a subset of the floor's tile grid.
    pub fn note(&self) -> Option<String> {
        let found = u32::try_from(self.tiles.len()).unwrap_or(u32::MAX);
        if found < self.expected_tiles {
            Some(match self.variant {
                0 => format!(
                    "Floor {}: {found}/{} client tiles present",
                    self.floor, self.expected_tiles
                ),
                variant => format!(
                    "Floor {}, variant {variant}: {found}/{} client tiles present",
                    self.floor, self.expected_tiles
                ),
            })
        } else {
            None
        }
    }
}

/// A spot or point a map marks: its name, kind, where on the map, the floor it is on, its
/// record and its file.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    /// Its name in the spot names, or its kind and number where none names it.
    pub name: String,
    /// Whether this mark came from a stage spot or a field map point.
    pub kind: MarkerKind,
    /// Its pixel on the map.
    pub at: [f32; 2],
    /// The floor it is marked on; `None` for every floor.
    pub floor: Option<u32>,
    /// Its record's values, one line.
    pub record: String,
    /// The file it is a record of.
    pub file: File,
}

/// A map planned.
#[derive(Debug, Clone, PartialEq)]
pub struct MapPlan {
    /// Unique monotonic identifier for this plan instance.
    pub plan_id: u64,
    /// The map's name.
    pub name: String,
    /// The kind of map, which sets its scale.
    pub screen: Screen,
    /// Its setting.
    pub setting: MapSetting,
    /// Its floors whose tiles are found, each variant apart.
    pub floors: Vec<Floor>,
    /// Its spots and points.
    pub marks: Vec<Mark>,
    /// Every file it reads, those missing among them.
    pub files: Files,
    /// What was not found, and why.
    pub lines: Vec<String>,
    /// Informational notes about the planned map (such as partial floor tile sets).
    pub notes: Vec<String>,
}

impl MapPlan {
    /// The map's size in pixels: its columns and rows of tiles.
    pub fn size(&self) -> [f32; 2] {
        let side = texel(TILE_SIDE);
        [
            texel(self.setting.texture_num_x) * side,
            texel(self.setting.texture_num_y) * side,
        ]
    }

    /// The marks shown on the floor `floor` (a place in [`Self::floors`]), by their place.
    pub fn marks_on(&self, floor: usize) -> Vec<usize> {
        let number = self.floors.get(floor).map(|floor| floor.floor);
        self.marks
            .iter()
            .enumerate()
            .filter(|(_, mark)| mark.floor.is_none() || mark.floor == number)
            .map(|(at, _)| at)
            .collect()
    }

    /// The mark of the floor `floor` nearest the map's pixel `point`, within `reach` pixels.
    pub fn mark_at(&self, floor: usize, point: [f32; 2], reach: f32) -> Option<usize> {
        let distance = |at: usize| {
            self.marks.get(at).map_or(f32::INFINITY, |mark| {
                (mark.at[0] - point[0]).hypot(mark.at[1] - point[1])
            })
        };
        self.marks_on(floor)
            .into_iter()
            .filter(|at| distance(*at) <= reach)
            .min_by(|a, b| distance(*a).total_cmp(&distance(*b)))
    }
}

/// The map named `name`, its spots those of the stages `stages`.
///
/// # Errors
///
/// The map's archive or its setting is not found or does not read.
pub fn plan(records: &Records, tree: &Tree, name: &str, stages: &[u32]) -> Result<MapPlan, String> {
    let name = super::canonical_map_name(name);
    let mut lists = ArchiveLists::new(records);
    let own = lists.archive(name)?;
    let setting_found = own.resource(records, tree, &setting_res_id(name))?;
    let bytes = records.read(&setting_found.holder)?;
    let setting = match GuiMapSetting::read(&bytes, Layout::Pc).map_err(|e| e.to_string())? {
        GuiMapSetting::V6(setting) => setting,
        GuiMapSetting::V4(v4) => ddon_client::map::MapSetting {
            center: v4.center,
            floor_base_id: v4.floor_base_id,
            floor_base_size_id: v4.floor_base_size_id,
            texture_num_x: v4.texture_num_x,
            texture_num_y: v4.texture_num_y,
            rect: v4.rect,
            foundation_scale: ddon_client::tbl2::types::F32(1.0),
            offset_pos_x: ddon_client::tbl2::types::F32(0.0),
            offset_pos_y: ddon_client::tbl2::types::F32(0.0),
            use_id_tex: ddon_client::tbl2::types::Bool(false),
            data: v4.data,
        },
        GuiMapSetting::Unknown { version, .. } => {
            return Err(format!(
                "{name}: setting version {version} has no layout here"
            ));
        }
    };
    let read = |path: &str| records.file(path);
    let mut planning = Planning {
        records,
        tree,
        lists,
        enricher: Enricher::new(read, None),
        screen: screen_of(name),
        files: vec![file_of(&own, "setting", Ok(setting_found))],
        lines: Vec::new(),
        marks: Vec::new(),
    };
    let mut floors = Vec::new();
    let mut notes = Vec::new();
    let all = setting.texture_num_x.saturating_mul(setting.texture_num_y);
    for floor in 0..floor_count(&setting) {
        for variant in 0..=LAST_VARIANT {
            let tiles = planning.tiles(&setting, name, floor, variant);
            if tiles.is_empty() {
                if variant == 0 {
                    planning
                        .lines
                        .push(format!("floor {floor}: no tile is in the archive lists"));
                }
                continue;
            }
            let floor_entry = Floor {
                floor,
                variant,
                expected_tiles: all,
                tiles,
            };
            if let Some(note) = floor_entry.note() {
                notes.push(note);
            }
            floors.push(floor_entry);
        }
    }
    let allowed_spot_stages = spot_stages(records, tree);
    for stage in stages {
        if allowed_spot_stages
            .as_ref()
            .is_none_or(|allowed| allowed.contains(stage))
        {
            planning.spots(&setting, *stage);
        }
    }
    Ok(MapPlan {
        plan_id: NEXT_PLAN_ID.fetch_add(1, Ordering::Relaxed),
        name: name.to_owned(),
        screen: planning.screen,
        setting,
        floors,
        marks: planning.marks,
        files: summed(planning.files),
        lines: planning.lines,
        notes,
    })
}

/// Reads `mapSpotStageList.msl` when present, returning the stage numbers that carry
/// `stNNNN_msd` spot files.
fn spot_stages(records: &Records, tree: &Tree) -> Option<BTreeSet<u32>> {
    let bytes = records.file(MAP_SPOT_STAGE_LIST).or_else(|| {
        tree.entries
            .iter()
            .find(|entry| {
                entry.class == MapSpotStageList::CLASS
                    && entry.name().eq_ignore_ascii_case("mapSpotStageList")
            })
            .and_then(|entry| records.read_held(&entry.held).ok())
    })?;
    let MapSpotStageList::V0(list) = MapSpotStageList::read(&bytes, Layout::Pc).ok()? else {
        return None;
    };
    Some(
        list.data
            .0
            .iter()
            .filter_map(|row| u32::try_from(row.stage_no).ok())
            .collect(),
    )
}

/// What planning a map gathers as it goes: the files read, what was not found, the marks.
struct Planning<'r, R> {
    records: &'r Records,
    tree: &'r Tree,
    lists: ArchiveLists<'r>,
    enricher: Enricher<R>,
    screen: Screen,
    files: Vec<File>,
    lines: Vec<String>,
    marks: Vec<Mark>,
}

impl<R: Fn(&str) -> Option<Vec<u8>> + Sync> Planning<'_, R> {
    /// The tiles of the floor `floor`'s variant `variant` whose archive is found, each with
    /// its points marked.
    fn tiles(&mut self, setting: &MapSetting, name: &str, floor: u32, variant: u32) -> Vec<Tile> {
        let texture = if setting.use_id_tex.0 {
            IdTexture::Id
        } else {
            IdTexture::Plain
        };
        let mut tiles = Vec::new();
        for row in 0..setting.texture_num_y {
            for column in 0..setting.texture_num_x {
                let at = TileAt {
                    row,
                    column,
                    floor,
                    variant,
                };
                let tile = tile_name(name, at, texture);
                let Ok(tagged) = self.lists.archive(&tile) else {
                    continue;
                };
                let found = tagged.resource(self.records, self.tree, TILE_TEXTURE);
                self.files.push(file_of(&tagged, "texture", found.clone()));
                if tagged.node(TILE_POINTS).is_some() {
                    self.points(setting, &tagged, floor);
                }
                tiles.push(Tile {
                    at,
                    name: tile,
                    texture: found,
                });
            }
        }
        tiles
    }

    /// The points of the tile `tagged` of floor `floor`, marked.
    fn points(&mut self, setting: &MapSetting, tagged: &Tagged, floor: u32) {
        let points = tagged.resource(self.records, self.tree, TILE_POINTS);
        self.files.push(file_of(tagged, "points", points.clone()));
        match points.and_then(|found| field_points(self.records, found)) {
            Ok(read) => {
                for (point, file) in read {
                    if self.screen == Screen::Land && !point.disp_wide_map.0 {
                        continue;
                    }
                    let mark =
                        point_mark(&self.enricher, setting, self.screen, floor, &point, file);
                    self.marks.push(mark);
                }
            }
            Err(why) => self
                .lines
                .push(format!("{}: its points: {why}", tagged.name)),
        }
    }

    /// The spots of stage `stage`, marked.
    fn spots(&mut self, setting: &MapSetting, stage: u32) {
        let archive = spots_archive(stage);
        let spots = self
            .lists
            .archive(&archive)
            .and_then(|tagged| {
                let found = tagged.resource(self.records, self.tree, STAGE_SPOTS);
                self.files.push(file_of(&tagged, "spots", found.clone()));
                found
            })
            .and_then(|found| stage_spots(self.records, found));
        match spots {
            Ok(spots) => {
                for (spot, file) in spots {
                    let mark = spot_mark(&self.enricher, setting, self.screen, &spot, file);
                    self.marks.push(mark);
                }
            }
            Err(why) => self.lines.push(format!("stage {stage}'s spots: {why}")),
        }
    }
}

/// The file of the resource `found` of `tagged`'s archive, labelled `what`.
fn file_of(tagged: &Tagged, what: &str, found: Result<Found, String>) -> File {
    File {
        label: format!("{what} {} ({})", tagged.name, tagged.arc_path),
        entry: found.ok().and_then(|found| found.entry),
    }
}

/// The points of the field map data `found`, each with its file.
fn field_points(records: &Records, found: Found) -> Result<Vec<(FieldMapPoint, File)>, String> {
    let bytes = records.read(&found.holder)?;
    let FieldMapData::V18(points) =
        FieldMapData::read(&bytes, Layout::Pc).map_err(|error| error.to_string())?
    else {
        return Err("a version with no layout here".to_owned());
    };
    let file = File {
        label: found.holder.info.path_text(),
        entry: found.entry,
    };
    Ok(points
        .data
        .0
        .into_iter()
        .map(|point| (point, file.clone()))
        .collect())
}

/// The spots of the map spot data `found`, each with its file.
fn stage_spots(records: &Records, found: Found) -> Result<Vec<(Spot, File)>, String> {
    let bytes = records.read(&found.holder)?;
    let MapSpotData::V0(spots) =
        MapSpotData::read(&bytes, Layout::Pc).map_err(|error| error.to_string())?
    else {
        return Err("a version with no layout here".to_owned());
    };
    let file = File {
        label: found.holder.info.path_text(),
        entry: found.entry,
    };
    Ok(spots
        .data
        .0
        .into_iter()
        .map(|spot| (spot, file.clone()))
        .collect())
}

/// The spot names' `SPOT_NAME_<id>`, or `fallback` where none names it.
fn spot_name<R: Fn(&str) -> Option<Vec<u8>> + Sync>(
    enricher: &Enricher<R>,
    id: Option<u32>,
    fallback: String,
) -> String {
    id.and_then(|id| enricher.message(NameKind::Spot, id))
        .map(|message| String::from_utf8_lossy(message.text.as_bytes()).into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or(fallback)
}

/// A field map's point marked on floor `floor`.
fn point_mark<R: Fn(&str) -> Option<Vec<u8>> + Sync>(
    enricher: &Enricher<R>,
    setting: &MapSetting,
    screen: Screen,
    floor: u32,
    point: &FieldMapPoint,
    file: File,
) -> Mark {
    let world = point.world_pos.0.map(|value| value.0);
    let [u, v] = point.point.0.map(|value| value.0);
    Mark {
        name: spot_name(
            enricher,
            u32::try_from(point.mess_id).ok(),
            format!("point {} (type {})", point.id, point.kind),
        ),
        kind: MarkerKind::FieldPoint,
        at: map_point(setting, screen, world),
        floor: Some(floor),
        record: format!(
            "mType {}, mMessId {}, mID {}, mStageNo {}, mPoint ({u}, {v}), mWorldPos ({}, {}, \
             {}), mDispWideMap {}, mQuestId {}",
            point.kind,
            point.mess_id,
            point.id,
            point.stage_no,
            world[0],
            world[1],
            world[2],
            point.disp_wide_map.0,
            point.quest_id
        ),
        file,
    }
}

/// A stage's spot: on its `mFloorNo` where `mFloorCheck` is set, else on every floor.
fn spot_mark<R: Fn(&str) -> Option<Vec<u8>> + Sync>(
    enricher: &Enricher<R>,
    setting: &MapSetting,
    screen: Screen,
    spot: &Spot,
    file: File,
) -> Mark {
    let world = spot.pos.0.map(|value| value.0);
    Mark {
        name: spot_name(
            enricher,
            Some(spot.mess_id),
            format!("spot {}", spot.mess_id),
        ),
        kind: MarkerKind::Spot,
        at: map_point(setting, screen, world),
        floor: resolve_spot_floor(setting, spot),
        record: format!(
            "mPos ({}, {}, {}), mMessId {}, mFloorNo {}, mGroupNo {}, mFloorCheck {}",
            world[0],
            world[1],
            world[2],
            spot.mess_id,
            spot.floor_no,
            spot.group_no,
            spot.floor_check.0
        ),
        file,
    }
}

/// The image of `tile`'s texture.
///
/// # Errors
///
/// The texture is not found, or does not read or decode.
pub fn tile_image(records: &Records, tile: &Tile) -> Result<Rgba, String> {
    let found = tile.texture.as_ref().map_err(Clone::clone)?;
    texture_rgba(&records.read(&found.holder)?)
}
