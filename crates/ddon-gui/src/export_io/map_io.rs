//! Stitched floor map PNG export pipeline (`ddon_export::map_stitch`) for `Objects -> Maps`.

use super::{ExportPayload, open_records};
use crate::field_map::MapPlan;
use crate::state::{MapView, State};
use ddon_client::Layout;
use ddon_export::map_stitch::{
    Marker, MarkerKind, StitchOptions, TileInput, decode_tile_texture, stitch_floor_png,
};
use std::collections::BTreeMap;

/// Exports the active floor of the chosen map (`state.game.map`) as a stitched PNG,
/// optionally drawing spot and field-point markers (`with_markers`).
///
/// # Errors
///
/// Returns an error if no map is loaded, the active floor is invalid, or stitching fails.
pub fn export_stitched_map_png(state: &State, with_markers: bool) -> Result<ExportPayload, String> {
    let map = state
        .game
        .map
        .as_ref()
        .ok_or_else(|| "no map is chosen in Objects -> Maps".to_owned())?;
    let records = open_records(state)?;
    let layout = state.client_build().layout();
    let png = stitch_map_view_png(map, records, layout, with_markers)?;
    let floor_no = map
        .plan
        .floors
        .get(map.floor)
        .map_or(0, |floor| floor.floor);
    let default_name = format!("{}_floor{floor_no:02}.png", map.plan.name);
    Ok(ExportPayload::SingleFile {
        title: "Export Stitched Map PNG".to_owned(),
        default_name,
        filter_name: "PNG Image (*.png)".to_owned(),
        extensions: vec!["png".to_owned()],
        bytes: png,
        sidecars: BTreeMap::new(),
    })
}

/// Stitches `map`'s active floor into PNG bytes, reusing cached tile images when decoded and
/// falling back to reading tile textures from `records`.
///
/// # Errors
///
/// Returns an error if the floor index is out of range or stitching fails.
pub fn stitch_map_view_png(
    map: &MapView,
    records: &crate::content::Records,
    layout: Layout,
    with_markers: bool,
) -> Result<Vec<u8>, String> {
    let plan = &map.plan;
    let floor = plan
        .floors
        .get(map.floor)
        .ok_or_else(|| format!("map `{}` has no floor #{}", plan.name, map.floor))?;
    let cached_row = map.images.get(map.floor);
    let mut decoded_tiles = Vec::new();
    for (idx, tile) in floor.tiles.iter().enumerate() {
        let from_records = tile
            .texture
            .as_ref()
            .ok()
            .and_then(|found| records.read(&found.holder).ok())
            .and_then(|bytes| decode_tile_texture(&bytes, layout).ok());
        let img = if let Some(img) = from_records {
            img
        } else if let Some(rgba) = cached_row
            .and_then(|row| row.get(idx))
            .and_then(|slot| slot.as_ref())
            .and_then(|res| res.as_ref().ok())
        {
            let Ok(png) =
                ddon_export::texture::encode_rgba_png(rgba.width, rgba.height, rgba.pixels.clone())
            else {
                continue;
            };
            let Ok(decoded) = ddon_export::texture::decode_png(&png) else {
                continue;
            };
            decoded
        } else {
            continue;
        };
        decoded_tiles.push((tile.at.row, tile.at.column, img));
    }
    let inputs: Vec<TileInput<'_>> = decoded_tiles
        .iter()
        .map(|(row, column, image)| TileInput {
            row: *row,
            column: *column,
            image,
        })
        .collect();
    let options = StitchOptions::new(
        plan.setting.texture_num_x.max(1),
        plan.setting.texture_num_y.max(1),
    );
    let markers = if with_markers {
        markers_for_floor(plan, map.floor)
    } else {
        Vec::new()
    };
    stitch_floor_png(&inputs, &options, &markers).map_err(|error| error.0)
}

/// Converts marks visible on `floor_idx` of `plan` into [`Marker`] overlays.
#[must_use]
pub fn markers_for_floor(plan: &MapPlan, floor_idx: usize) -> Vec<Marker> {
    plan.marks_on(floor_idx)
        .into_iter()
        .filter_map(|at| {
            let mark = plan.marks.get(at)?;
            let kind = if mark.record.contains("FieldMapPoint") {
                MarkerKind::FieldPoint
            } else {
                MarkerKind::Spot
            };
            Some(Marker {
                name: mark.name.clone(),
                position: mark.at,
                kind,
            })
        })
        .collect()
}
