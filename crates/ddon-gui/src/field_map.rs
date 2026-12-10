//! The game's maps as the map screen (`uGUIMap`) draws them: a map setting (rGUIMapSetting),
//! its image in tiles of [`TILE_SIDE`] pixels a floor, and the spots it marks.
//!
//! - **The map's name.** A stage's map is its stage info's `mAnotherMapName`, or where that is
//!   empty the file name of its `mprModel` (`scr\lb\lb000\sdl\lb000_m00` is `lb000_m00`); a
//!   land's maps are `field000_m00`, `field003_m00` and `field004_m00` (the field map of lands
//!   1, 2 and 3) and the same names with `s` before them (the land's other map), named by the
//!   land's `LAND_NAME_<land>` (`uGUIMap`'s map name, `sub_A13D90`).
//! - **The files.** Each is an archive found by its name's tag in the archive lists
//!   ([`crate::objects::archived`]): the map's own archive holds the setting as
//!   `RES_ID_<NAME>_GMP`, its name in capitals; each tile's archive is the map's name then
//!   `_%02d%02d` of the tile's row and column, then `_%02d%02d` of the floor and the variant,
//!   then `_ID` where the setting's `mUseIdTex` is set, and holds the tile's texture as
//!   `RES_ID_MAP00_TEX` and its points as `RES_ID_MAP00_FMD` (rFieldMapData); a stage's spots
//!   are the archive `st%04d_msd`'s `RES_ID_SPOT_NAME_MSD` (rMapSpotData).
//! - **The floors.** A map has a floor for each number below the largest `mFloorId` of its
//!   setting's floors and one, and `mTextureNumY` rows of `mTextureNumX` tiles a floor.
//! - **The spots.** A spot or a point is named by the spot names' `SPOT_NAME_<mMessId>`, and
//!   placed at its world position times the map's scale, plus the setting's `mCenter`: on a
//!   stage's map the X and Z axes, on a land's map the same of its world position in the land.

mod plan;

pub use plan::{Floor, MapPlan, Mark, Tile, plan, tile_image};

use crate::objects::{Kind, Object};
use ddon_client::map::MapSetting;
use ddon_client::stage_info::Info;
use std::collections::BTreeMap;

/// A tile's side, in pixels.
pub const TILE_SIDE: u32 = 512;

/// The map screens' kinds of map, each with its scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Screen {
    /// A stage's own map.
    Stage,
    /// A land's field map (`fieldNNN_mNN`).
    Field,
    /// A land's other map (`sfieldNNN_mNN`).
    Land,
}

impl Screen {
    /// The map's pixels per unit of the world: `uGUIMap`'s scale for the kind of map (the
    /// doubles its constructor sets, `0x4006c16c16c16c17`, `0x3fecbe6d9601cbe7` and
    /// `0x3fccbe6d9601cbe7`), times 0.01.
    pub fn scale(self) -> f64 {
        let bits: u64 = match self {
            Self::Stage => 0x4006_c16c_16c1_6c17,
            Self::Field => 0x3fec_be6d_9601_cbe7,
            Self::Land => 0x3fcc_be6d_9601_cbe7,
        };
        f64::from_bits(bits) * 0.01
    }
}

/// A land's maps: the land's number, its field map and its other map.
pub const LANDS: [(u32, &str, &str); 3] = [
    (1, "field000_m00", "sfield000_m00"),
    (2, "field003_m00", "sfield003_m00"),
    (3, "field004_m00", "sfield004_m00"),
];

/// The kind of the map named `name`: a land's where [`LANDS`] names it, else a stage's.
pub fn screen_of(name: &str) -> Screen {
    if LANDS.iter().any(|(_, field, _)| *field == name) {
        Screen::Field
    } else if LANDS.iter().any(|(_, _, land)| *land == name) {
        Screen::Land
    } else {
        Screen::Stage
    }
}

/// Whether a tile's texture is the setting's `_ID` one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdTexture {
    /// The plain tile.
    Plain,
    /// The tile named with `_ID` after it.
    Id,
}

/// A tile's place: its row and column, and its floor and variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TileAt {
    /// The row, from the top.
    pub row: u32,
    /// The column, from the left.
    pub column: u32,
    /// The floor.
    pub floor: u32,
    /// The variant of the floor.
    pub variant: u32,
}

/// The archive name of the tile `at` of the map `map`.
pub fn tile_name(map: &str, at: TileAt, texture: IdTexture) -> String {
    let id = match texture {
        IdTexture::Plain => "",
        IdTexture::Id => "_ID",
    };
    format!(
        "{map}_{:02}{:02}_{:02}{:02}{id}",
        at.row, at.column, at.floor, at.variant
    )
}

/// The `RES_ID_` name of the map setting in the map `map`'s archive.
pub fn setting_res_id(map: &str) -> String {
    format!("RES_ID_{}_GMP", map.to_ascii_uppercase())
}

/// The archive name of stage `stage`'s spots.
pub fn spots_archive(stage: u32) -> String {
    format!("st{stage:04}_msd")
}

/// How many floors `setting` has: one more than its largest `mFloorId`, none without floors.
pub fn floor_count(setting: &MapSetting) -> u32 {
    setting
        .data
        .0
        .iter()
        .map(|data| data.floor_id.saturating_add(1))
        .max()
        .unwrap_or(0)
}

/// The pixel of the map `setting` lays out that the world position `world` falls on, in a map
/// of `screen`'s kind: the X and Z axes times its scale, plus the setting's `mCenter`.
pub fn map_point(setting: &MapSetting, screen: Screen, world: [f32; 3]) -> [f32; 2] {
    let scale = screen.scale();
    let [x, _, z] = world.map(f64::from);
    let [centre_x, centre_y] = setting.center.0.map(|value| f64::from(value.0));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a map's pixel is drawn in single precision"
    )]
    [(x * scale + centre_x) as f32, (z * scale + centre_y) as f32]
}

/// Resolves a stage's fallback `mprModel` stem to its real map archive name when the model
/// stem does not name a map archive of its own.
pub fn canonical_map_name(name: &str) -> &str {
    match name {
        "fd000_m00" => "field000_m00",
        "sfd000_m00" | "sfd000_m01" | "sfd000_m02" => "sfield000_m00",
        _ => name,
    }
}

/// The map a stage's `info` names: its `mAnotherMapName`, or else its `mprModel`'s file name
/// resolved through [`canonical_map_name`].
pub fn map_name(info: &Info) -> Option<String> {
    let another = String::from_utf8_lossy(info.another_map_name.as_bytes()).into_owned();
    if !another.is_empty() {
        return Some(another);
    }
    let model = info.model.0.as_ref()?;
    let path = String::from_utf8_lossy(model.path.as_bytes()).into_owned();
    let name = path.rsplit(['\\', '/']).next().unwrap_or(&path);
    (!name.is_empty()).then(|| canonical_map_name(name).to_owned())
}

/// The maps of the catalogue: each stage map by the stages that name it, under the first
/// stage's name, then each land's maps under the land's name. `stages` is each stage's number
/// and map, `stage_names` and `land_names` each stage's and land's name by its number.
pub fn objects(
    stages: &[(u32, String)],
    stage_names: &BTreeMap<u32, String>,
    land_names: &BTreeMap<u32, String>,
) -> Vec<Object> {
    let mut by_map: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    for (stage, map) in stages {
        let canonical = canonical_map_name(map);
        if screen_of(canonical) == Screen::Stage {
            by_map.entry(canonical).or_default().push(*stage);
        }
    }
    let mut objects: Vec<Object> = by_map
        .into_iter()
        .map(|(map, mut numbers)| {
            numbers.sort_unstable();
            let name = numbers
                .iter()
                .find_map(|number| stage_names.get(number).filter(|name| !name.is_empty()))
                .cloned()
                .unwrap_or_default();
            let listed: Vec<String> = numbers.iter().map(u32::to_string).collect();
            let detail = match listed.as_slice() {
                [one] => format!("stage {one}"),
                many => format!("stages {}", many.join(", ")),
            };
            Object::new(Kind::Map, map.to_owned(), name, detail)
        })
        .collect();
    for (land, field, other) in LANDS {
        let name = land_names.get(&land).cloned().unwrap_or_default();
        for map in [field, other] {
            objects.push(Object::new(
                Kind::Map,
                map.to_owned(),
                name.clone(),
                format!("land {land}"),
            ));
        }
    }
    objects
}

/// `count` of `noun`, the noun plural unless the count is one: "1 floor", "2 floors".
pub(crate) fn counted(count: usize, noun: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {noun}{plural}")
}
