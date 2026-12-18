//! Pure 2D floor map stitching and marker overlay rendering for `rGUIMapSetting` (`.gmp`),
//! `rFieldMapData` (`.fmd`), `rMapSpotData` (`.msd`), and tile `rTexture` (`.tex`) images.

mod bitmap_font;
mod floor_hit;
mod render;

pub use floor_hit::{floor_id_from_pos, resolve_spot_floor, shape_contains_point};

use crate::texture::{Coverage, Pixels, encode_png, image_of};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::map::spot::Spot;
use ddon_client::map::{FieldMapPoint, MapSetting};
use ddon_client::texture::Texture;
use image::{RgbaImage, imageops::FilterType};

/// Standard side length in pixels of one game map tile (`uGUIMap`).
pub const TILE_SIDE: u32 = 512;

/// A land's maps: `(land_id, field_map_name, other_map_name)`.
pub const LANDS: [(u32, &str, &str); 3] = [
    (1, "field000_m00", "sfield000_m00"),
    (2, "field003_m00", "sfield003_m00"),
    (3, "field004_m00", "sfield004_m00"),
];

/// Map screen kind determining the world-to-pixel scale factor (`uGUIMap`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MapScreen {
    /// A stage's own map.
    Stage,
    /// A land's field map (`fieldNNN_mNN`).
    Field,
    /// A land's wide/other map (`sfieldNNN_mNN`).
    Land,
}

impl MapScreen {
    /// Map pixels per world unit (`uGUIMap` constructor scale factors times 0.01).
    pub fn scale(self) -> f64 {
        let bits: u64 = match self {
            Self::Stage => 0x4006_c16c_16c1_6c17,
            Self::Field => 0x3fec_be6d_9601_cbe7,
            Self::Land => 0x3fcc_be6d_9601_cbe7,
        };
        f64::from_bits(bits) * 0.01
    }

    /// Selects the screen kind for `map_name` (`LANDS` field/other maps, otherwise `Stage`).
    pub fn of_name(map_name: &str) -> Self {
        if LANDS
            .iter()
            .any(|(_, field, _)| field.eq_ignore_ascii_case(map_name))
        {
            Self::Field
        } else if LANDS
            .iter()
            .any(|(_, _, land)| land.eq_ignore_ascii_case(map_name))
        {
            Self::Land
        } else {
            Self::Stage
        }
    }
}

/// One decoded tile placed at `(row, column)` in a floor grid.
#[derive(Debug, Clone)]
pub struct TileInput<'a> {
    /// Zero-based row from the top (`0..options.rows`).
    pub row: u32,
    /// Zero-based column from the left (`0..options.columns`).
    pub column: u32,
    /// Decoded RGBA tile image.
    pub image: &'a RgbaImage,
}

/// Kind of map marker overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkerKind {
    /// A stage map spot (`rMapSpotData`).
    Spot,
    /// A tile field map point (`rFieldMapData`).
    FieldPoint,
}

/// A named marker placed in composite map pixel coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct Marker {
    /// Display label drawn beside the marker dot.
    pub name: String,
    /// Pixel coordinates `(x, y)` on the stitched floor image.
    pub position: [f32; 2],
    /// Whether this marker came from a stage spot or a field map point.
    pub kind: MarkerKind,
}

/// Grid dimensions and pixel styling for stitching one floor's tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StitchOptions {
    /// Tile columns (`mTextureNumX`).
    pub columns: u32,
    /// Tile rows (`mTextureNumY`).
    pub rows: u32,
    /// Target pixel side length of each grid cell (defaults to [`TILE_SIDE`]).
    pub tile_side: u32,
    /// RGBA fill color for empty/missing grid cells.
    pub background: [u8; 4],
}

impl StitchOptions {
    /// Default options for a `columns × rows` grid at [`TILE_SIDE`] pixels per tile.
    pub const fn new(columns: u32, rows: u32) -> Self {
        Self {
            columns,
            rows,
            tile_side: TILE_SIDE,
            background: [24, 24, 24, 255],
        }
    }
}

/// Why a map stitch, decode, or marker render failed.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct MapStitchError(pub String);

/// Number of floors defined by `setting`: one above the largest `mFloorId`, or 0 when empty.
pub fn floor_count(setting: &MapSetting) -> u32 {
    setting
        .data
        .0
        .iter()
        .map(|data| data.floor_id.saturating_add(1))
        .max()
        .unwrap_or(0)
}

/// Archive name of the tile at `(row, column, floor, variant)` of `map`.
pub fn tile_name(
    map: &str,
    row: u32,
    column: u32,
    floor: u32,
    variant: u32,
    use_id_tex: bool,
) -> String {
    let suffix = if use_id_tex { "_ID" } else { "" };
    format!("{map}_{row:02}{column:02}_{floor:02}{variant:02}{suffix}")
}

/// `RES_ID_` tag name for `map`'s `rGUIMapSetting` resource.
pub fn setting_res_id(map: &str) -> String {
    format!("RES_ID_{}_GMP", map.to_ascii_uppercase())
}

/// Archive name holding stage `stage`'s `rMapSpotData`.
pub fn spots_archive(stage: u32) -> String {
    format!("st{stage:04}_msd")
}

/// Projects a 3D world position `(x, y, z)` onto composite map pixel coordinates `(x, y)`.
pub fn map_point(setting: &MapSetting, screen: MapScreen, world: [f32; 3]) -> [f32; 2] {
    let scale = screen.scale();
    let [x, _, z] = world.map(f64::from);
    let [centre_x, centre_y] = setting.center.0.map(|value| f64::from(value.0));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "map pixel coordinates fit in single precision"
    )]
    [(x * scale + centre_x) as f32, (z * scale + centre_y) as f32]
}

/// Scales a native [`TILE_SIDE`] (512 px) marker position to a composite grid with `tile_side`.
#[must_use]
pub fn scale_marker_position(position: [f32; 2], tile_side: u32) -> [f32; 2] {
    if tile_side == TILE_SIDE {
        return position;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "tile_side fits comfortably in f32 mantissa"
    )]
    let factor = tile_side as f32 / TILE_SIDE as f32;
    [position[0] * factor, position[1] * factor]
}

/// Converts a stage [`Spot`] and resolved `label` into a [`Marker`].
pub fn marker_from_spot(
    setting: &MapSetting,
    screen: MapScreen,
    spot: &Spot,
    label: String,
) -> Marker {
    let world = spot.pos.0.map(|value| value.0);
    Marker {
        name: label,
        position: map_point(setting, screen, world),
        kind: MarkerKind::Spot,
    }
}

/// Converts a [`FieldMapPoint`] and resolved `label` into a [`Marker`].
pub fn marker_from_field_point(
    setting: &MapSetting,
    screen: MapScreen,
    point: &FieldMapPoint,
    label: String,
) -> Marker {
    let world = point.world_pos.0.map(|value| value.0);
    Marker {
        name: label,
        position: map_point(setting, screen, world),
        kind: MarkerKind::FieldPoint,
    }
}

/// Decodes raw `rTexture` bytes (`RES_ID_MAP00_TEX`) of mip 0 into an RGBA image.
pub fn decode_tile_texture(bytes: &[u8], layout: Layout) -> Result<RgbaImage, MapStitchError> {
    let texture =
        Texture::read(bytes, layout).map_err(|error| MapStitchError(error.to_string()))?;
    let image = image_of(&texture).map_err(|error| MapStitchError(error.to_string()))?;
    let (_, mut layers) = Pixels::decode_mip(image, layout, 0, Coverage::Colour)
        .map_err(|error| MapStitchError(error.to_string()))?;
    if layers.is_empty() {
        return Err(MapStitchError(
            "tile texture mip 0 holds no image".to_owned(),
        ));
    }
    Ok(layers.swap_remove(0))
}

/// Stitches `tiles` into a single composite RGBA image of size
/// `(options.columns * options.tile_side) × (options.rows * options.tile_side)`.
pub fn stitch_floor(
    tiles: &[TileInput<'_>],
    options: &StitchOptions,
) -> Result<RgbaImage, MapStitchError> {
    if options.columns == 0 || options.rows == 0 || options.tile_side == 0 {
        return Err(MapStitchError(format!(
            "map grid dimensions {}x{} (tile side {}) must all be at least 1",
            options.columns, options.rows, options.tile_side
        )));
    }
    let width = options
        .columns
        .checked_mul(options.tile_side)
        .ok_or_else(|| MapStitchError("stitched map width overflows u32".to_owned()))?;
    let height = options
        .rows
        .checked_mul(options.tile_side)
        .ok_or_else(|| MapStitchError("stitched map height overflows u32".to_owned()))?;
    let pixel_count = usize::try_from(u64::from(width) * u64::from(height))
        .ok()
        .and_then(|count| count.checked_mul(4))
        .ok_or_else(|| MapStitchError("stitched map buffer size overflows usize".to_owned()))?;

    let mut raw = Vec::with_capacity(pixel_count);
    for _ in 0..(pixel_count / 4) {
        raw.extend_from_slice(&options.background);
    }
    let mut canvas = RgbaImage::from_raw(width, height, raw)
        .ok_or_else(|| MapStitchError("failed to allocate stitched map image".to_owned()))?;

    for tile in tiles {
        if tile.column >= options.columns || tile.row >= options.rows {
            return Err(MapStitchError(format!(
                "tile ({}, {}) is outside {}x{} grid",
                tile.row, tile.column, options.rows, options.columns
            )));
        }
        blit_tile(&mut canvas, tile, options.tile_side);
    }
    Ok(canvas)
}

fn blit_tile(canvas: &mut RgbaImage, tile: &TileInput<'_>, tile_side: u32) {
    let dst_x = tile.column * tile_side;
    let dst_y = tile.row * tile_side;
    let resized;
    let src = if tile.image.width() == tile_side && tile.image.height() == tile_side {
        tile.image
    } else {
        resized = image::imageops::resize(tile.image, tile_side, tile_side, FilterType::Nearest);
        &resized
    };
    let canvas_width = usize::try_from(canvas.width()).unwrap_or(0);
    let src_side = usize::try_from(tile_side).unwrap_or(0);
    let row_bytes = src_side * 4;
    let src_raw = src.as_raw();
    let dst_raw = canvas.as_mut();
    for y in 0..src_side {
        let src_start = y * row_bytes;
        let dst_row = usize::try_from(dst_y).unwrap_or(0) + y;
        let dst_col = usize::try_from(dst_x).unwrap_or(0);
        let dst_start = (dst_row * canvas_width + dst_col) * 4;
        if let (Some(src_slice), Some(dst_slice)) = (
            src_raw.get(src_start..src_start + row_bytes),
            dst_raw.get_mut(dst_start..dst_start + row_bytes),
        ) {
            dst_slice.copy_from_slice(src_slice);
        }
    }
}

/// Draws `markers` onto an already-stitched composite `image` at native [`TILE_SIDE`] scale,
/// returning how many were rendered.
pub fn draw_markers(image: &mut RgbaImage, markers: &[Marker]) -> Result<usize, MapStitchError> {
    render::draw_markers(image, markers, TILE_SIDE)
}

/// Draws `markers` onto an already-stitched composite `image` whose tiles are `tile_side` pixels
/// wide, returning how many were rendered.
pub fn draw_markers_scaled(
    image: &mut RgbaImage,
    markers: &[Marker],
    tile_side: u32,
) -> Result<usize, MapStitchError> {
    render::draw_markers(image, markers, tile_side)
}

/// Stitches `tiles` into a composite RGBA image, draws optional `markers`, and encodes PNG bytes.
pub fn stitch_floor_png(
    tiles: &[TileInput<'_>],
    options: &StitchOptions,
    markers: &[Marker],
) -> Result<Vec<u8>, MapStitchError> {
    let mut image = stitch_floor(tiles, options)?;
    if !markers.is_empty() {
        render::draw_markers(&mut image, markers, options.tile_side)?;
    }
    encode_png(&image).map_err(|error| MapStitchError(error.to_string()))
}
