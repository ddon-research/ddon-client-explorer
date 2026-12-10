//! Structured Area, Land, FieldArea, Spot, Warp, and MSL data loader for `Kind::Area`.

use crate::content::Records;
use crate::objects::{Catalogue, Object, entries_by_ext, read_entry, read_res, stage_maps};
use crate::tree::Tree;
use ddon_client::field_area::FieldAreaList;
use ddon_client::framed::{AreaInfo, AreaInfoStage, LandInfo};
use ddon_client::map::spot::MapSpotStageList;
use ddon_client::tbl2::{StageToSpot, WarpLocation};
use std::collections::{BTreeMap, BTreeSet};

/// Structured details for a chosen `Kind::Area` object (Area, Land, FieldArea, Spot, Warp, MSL).
#[derive(Debug, Clone, PartialEq)]
pub struct AreaWarpDetail {
    /// Human-readable object category label.
    pub kind_label: &'static str,
    /// Object identifier in [`Catalogue`].
    pub id: String,
    /// Resolved display label.
    pub label: String,
    /// Optional area id.
    pub area_id: Option<u32>,
    /// Optional spot id.
    pub spot_id: Option<u32>,
    /// Optional primary stage number.
    pub stage_no: Option<u32>,
    /// Optional field map id (`mNN`).
    pub map_id: Option<String>,
    /// Optional 2D map X coordinate.
    pub map_pos_x: Option<f32>,
    /// Optional 2D map Y coordinate.
    pub map_pos_y: Option<f32>,
    /// Stages belonging to `map_id` for 2D map planning.
    pub map_stages: Vec<u32>,
    /// Linked `(stage_no, map_id)` entries.
    pub linked_stages: Vec<(u32, Option<String>)>,
    /// Linked `(area_id, label)` entries.
    pub linked_areas: Vec<(u32, String)>,
    /// Extra formatted metadata lines.
    pub extra_lines: Vec<String>,
}

struct AreaCtx<'a> {
    records: &'a Records,
    tree: &'a Tree,
    catalogue: Option<&'a Catalogue>,
    stage_map: BTreeMap<u32, String>,
}

impl AreaCtx<'_> {
    fn stages_for_map(&self, map_id: &str) -> Vec<u32> {
        self.catalogue
            .and_then(|c| c.map_stages.get(map_id).cloned())
            .unwrap_or_else(|| {
                self.stage_map
                    .iter()
                    .filter_map(|(&st, m)| (m == map_id).then_some(st))
                    .collect()
            })
    }

    fn area_stages(&self) -> BTreeMap<u32, BTreeSet<u32>> {
        let mut map: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        let ars = read_res::<AreaInfoStage>(self.records, ddon_client::enrich::AREA_STAGES)
            .or_else(|| {
                entries_by_ext(self.tree, "ars")
                    .first()
                    .and_then(|(_, e)| read_entry(self.records, e))
            });
        if let Some(AreaInfoStage::V2(body)) = ars {
            for row in &body.area_info_stage.0 {
                map.entry(row.area_id).or_default().insert(row.stage_no);
            }
        }
        map
    }
}

/// Loads [`AreaWarpDetail`] for a chosen `Kind::Area` object.
///
/// # Errors
///
/// Returns an error if the area or warp id is invalid or missing from the client tables.
pub fn load_area_warp(
    records: &Records,
    tree: &Tree,
    catalogue: Option<&Catalogue>,
    object: &Object,
) -> Result<AreaWarpDetail, String> {
    let ctx = AreaCtx {
        records,
        tree,
        catalogue,
        stage_map: stage_maps(records).into_iter().collect(),
    };
    if let Some(rest) = object.id.strip_prefix("warp:")
        && let Some((stem, warp_str)) = rest.split_once(':')
    {
        return load_warp(&ctx, object, stem, warp_str);
    }
    if let Some(id_str) = object.id.strip_prefix("area:") {
        return load_area(&ctx, object, id_str);
    }
    if let Some(id_str) = object.id.strip_prefix("land:") {
        return load_land(&ctx, object, id_str);
    }
    if let Some(id_str) = object.id.strip_prefix("field:") {
        return load_field(&ctx, object, id_str);
    }
    if let Some(id_str) = object.id.strip_prefix("spot:") {
        return load_spot(&ctx, object, id_str);
    }
    if let Some(stem) = object.id.strip_prefix("msl:") {
        return load_msl(&ctx, object, stem);
    }
    Err(format!("{}: unknown area/warp id", object.id))
}

fn load_warp(
    ctx: &AreaCtx<'_>,
    object: &Object,
    stem: &str,
    warp_str: &str,
) -> Result<AreaWarpDetail, String> {
    let warp_id: u32 = warp_str
        .parse()
        .map_err(|_| format!("{warp_str}: invalid warp id"))?;
    let (_, entry) = entries_by_ext(ctx.tree, "wal")
        .into_iter()
        .find(|(_, e)| e.path.rsplit('\\').next().unwrap_or(&e.path) == stem)
        .ok_or_else(|| format!("{stem}.wal not found"))?;
    let Some(WarpLocation::V352(body)) = read_entry(ctx.records, entry) else {
        return Err(format!("{} failed to read", entry.slashed()));
    };
    let row = body
        .records
        .into_iter()
        .find(|r| r.id == warp_id)
        .ok_or_else(|| format!("warp {warp_id} not in {stem}.wal"))?;
    let stage_no = u32::try_from(row.stage_no).ok();
    let map_id = stage_no.and_then(|st| ctx.stage_map.get(&st).cloned());
    let map_stages = map_id.as_deref().map_or_default(|m| ctx.stages_for_map(m));
    let linked_stages = stage_no.map_or_else(Vec::new, |st| vec![(st, map_id.clone())]);
    let label = if object.name.is_empty() {
        format!("Warp {warp_id}")
    } else {
        object.name.clone()
    };
    Ok(AreaWarpDetail {
        kind_label: "Warp Location",
        id: object.id.clone(),
        label,
        area_id: (row.area_id != 0).then_some(row.area_id),
        spot_id: (row.spot_id != 0).then_some(row.spot_id),
        stage_no,
        map_id,
        map_pos_x: Some(f32::from(row.map_pos_x)),
        map_pos_y: Some(f32::from(row.map_pos_y)),
        map_stages,
        linked_stages,
        linked_areas: Vec::new(),
        extra_lines: vec![
            format!("Source: {stem}.wal | Warp ID {}", row.id),
            format!(
                "Sort {}, Pos {}, Icon {}",
                row.sort_no, row.pos_no, row.icon_type
            ),
        ],
    })
}

#[expect(
    clippy::cast_precision_loss,
    reason = "2D area map coordinates fit cleanly within f32 mantissa"
)]
fn load_area(ctx: &AreaCtx<'_>, object: &Object, id_str: &str) -> Result<AreaWarpDetail, String> {
    let area_id: u32 = id_str
        .parse()
        .map_err(|_| format!("{id_str}: invalid area id"))?;
    let ari = read_res::<AreaInfo>(ctx.records, ddon_client::names::AREA_LIST).or_else(|| {
        entries_by_ext(ctx.tree, "ari")
            .first()
            .and_then(|(_, e)| read_entry(ctx.records, e))
    });
    let row = match ari {
        Some(AreaInfo::V2(body)) => body.area_info.0.into_iter().find(|r| r.area_id == area_id),
        _ => None,
    };
    let stages = ctx.area_stages().remove(&area_id).unwrap_or_default();
    let linked_stages: Vec<(u32, Option<String>)> = stages
        .iter()
        .map(|&st| (st, ctx.stage_map.get(&st).cloned()))
        .collect();
    let first_stage = linked_stages.first().map(|(s, _)| *s);
    let map_id = linked_stages.iter().find_map(|(_, m)| m.clone());
    let map_stages = map_id.as_deref().map_or_default(|m| ctx.stages_for_map(m));
    let (pos_x, pos_y) = row.as_ref().map_or((None, None), |r| {
        (Some(r.pos_x as f32), Some(r.pos_y as f32))
    });
    Ok(AreaWarpDetail {
        kind_label: "Area",
        id: object.id.clone(),
        label: if object.name.is_empty() {
            format!("Area {area_id}")
        } else {
            object.name.clone()
        },
        area_id: Some(area_id),
        spot_id: None,
        stage_no: first_stage,
        map_id,
        map_pos_x: pos_x,
        map_pos_y: pos_y,
        map_stages,
        linked_stages,
        linked_areas: Vec::new(),
        extra_lines: vec![format!("Area ID: {area_id}")],
    })
}

fn load_land(ctx: &AreaCtx<'_>, object: &Object, id_str: &str) -> Result<AreaWarpDetail, String> {
    let land_id: u32 = id_str
        .parse()
        .map_err(|_| format!("{id_str}: invalid land id"))?;
    let ast = ctx.area_stages();
    let mut linked_areas = Vec::new();
    let mut linked_stages = Vec::new();
    let mut seen_st = BTreeSet::new();
    if let Some(LandInfo::V2(body)) =
        read_res::<LandInfo>(ctx.records, ddon_client::names::LAND_LIST).or_else(|| {
            entries_by_ext(ctx.tree, "lai")
                .first()
                .and_then(|(_, e)| read_entry(ctx.records, e))
        })
        && let Some(row) = body.land_info.0.into_iter().find(|r| r.land_id == land_id)
    {
        for a in row.area_array.0 {
            linked_areas.push((a.area_id, format!("Area {}", a.area_id)));
            for &st in ast.get(&a.area_id).into_iter().flatten() {
                if seen_st.insert(st) {
                    linked_stages.push((st, ctx.stage_map.get(&st).cloned()));
                }
            }
        }
    }
    Ok(AreaWarpDetail {
        kind_label: "Land",
        id: object.id.clone(),
        label: if object.name.is_empty() {
            format!("Land {land_id}")
        } else {
            object.name.clone()
        },
        area_id: None,
        spot_id: None,
        stage_no: linked_stages.first().map(|(s, _)| *s),
        map_id: linked_stages.iter().find_map(|(_, m)| m.clone()),
        map_pos_x: None,
        map_pos_y: None,
        map_stages: Vec::new(),
        linked_stages,
        linked_areas,
        extra_lines: vec![format!("Land ID: {land_id}")],
    })
}

fn load_field(ctx: &AreaCtx<'_>, object: &Object, id_str: &str) -> Result<AreaWarpDetail, String> {
    let field_id: u32 = id_str
        .parse()
        .map_err(|_| format!("{id_str}: invalid field area id"))?;
    let fal = read_res::<FieldAreaList>(ctx.records, ddon_client::enrich::FIELD_AREA_LIST).or_else(
        || {
            entries_by_ext(ctx.tree, "fal")
                .first()
                .and_then(|(_, e)| read_entry(ctx.records, e))
        },
    );
    let mut linked_stages = Vec::new();
    let mut linked_areas = Vec::new();
    let mut area_id = None;
    if let Some(FieldAreaList::V2(body)) = fal
        && let Some(row) = body
            .areas
            .0
            .into_iter()
            .find(|r| r.field_area_id == field_id)
    {
        area_id = Some(u32::from(row.area_id));
        linked_areas.push((u32::from(row.area_id), format!("Area {}", row.area_id)));
        for st in row
            .stage_no_list
            .0
            .into_iter()
            .chain(row.belong_stage_no_list.0)
        {
            if let Ok(st_u) = u32::try_from(st) {
                linked_stages.push((st_u, ctx.stage_map.get(&st_u).cloned()));
            }
        }
    }
    Ok(AreaWarpDetail {
        kind_label: "Field Area",
        id: object.id.clone(),
        label: if object.name.is_empty() {
            format!("FieldArea {field_id}")
        } else {
            object.name.clone()
        },
        area_id,
        spot_id: None,
        stage_no: linked_stages.first().map(|(s, _)| *s),
        map_id: linked_stages.iter().find_map(|(_, m)| m.clone()),
        map_pos_x: None,
        map_pos_y: None,
        map_stages: Vec::new(),
        linked_stages,
        linked_areas,
        extra_lines: vec![format!("FieldArea ID: {field_id}")],
    })
}

fn load_spot(ctx: &AreaCtx<'_>, object: &Object, id_str: &str) -> Result<AreaWarpDetail, String> {
    let spot_id: u32 = id_str
        .parse()
        .map_err(|_| format!("{id_str}: invalid spot id"))?;
    let mut stages = BTreeSet::new();
    for (_, entry) in entries_by_ext(ctx.tree, "sts") {
        if let Some(StageToSpot::V0(body)) = read_entry(ctx.records, entry) {
            for r in body.records {
                if r.spot_id == spot_id {
                    stages.insert(r.stage_no);
                }
            }
        }
    }
    let mut warp_pos = None;
    for (_, entry) in entries_by_ext(ctx.tree, "wal") {
        if let Some(WarpLocation::V352(body)) = read_entry(ctx.records, entry) {
            for r in body.records {
                if r.spot_id == spot_id
                    && let Ok(st) = u32::try_from(r.stage_no)
                {
                    stages.insert(st);
                    warp_pos.get_or_insert((st, f32::from(r.map_pos_x), f32::from(r.map_pos_y)));
                }
            }
        }
    }
    let linked_stages: Vec<(u32, Option<String>)> = stages
        .iter()
        .map(|&st| (st, ctx.stage_map.get(&st).cloned()))
        .collect();
    let (stage_no, map_pos_x, map_pos_y) = match warp_pos {
        Some((st, x, y)) => (Some(st), Some(x), Some(y)),
        None => (linked_stages.first().map(|(s, _)| *s), None, None),
    };
    let map_id = stage_no
        .and_then(|st| ctx.stage_map.get(&st).cloned())
        .or_else(|| linked_stages.iter().find_map(|(_, m)| m.clone()));
    let map_stages = map_id.as_deref().map_or_default(|m| ctx.stages_for_map(m));
    Ok(AreaWarpDetail {
        kind_label: "Spot",
        id: object.id.clone(),
        label: if object.name.is_empty() {
            format!("Spot {spot_id}")
        } else {
            object.name.clone()
        },
        area_id: None,
        spot_id: Some(spot_id),
        stage_no,
        map_id,
        map_pos_x,
        map_pos_y,
        map_stages,
        linked_stages,
        linked_areas: Vec::new(),
        extra_lines: vec![format!("Spot ID: {spot_id}")],
    })
}

fn load_msl(ctx: &AreaCtx<'_>, object: &Object, stem: &str) -> Result<AreaWarpDetail, String> {
    let (_, entry) = entries_by_ext(ctx.tree, "msl")
        .into_iter()
        .find(|(_, e)| e.path.rsplit('\\').next().unwrap_or(&e.path) == stem)
        .ok_or_else(|| format!("{stem}.msl not found"))?;
    let Some(MapSpotStageList::V0(body)) = read_entry(ctx.records, entry) else {
        return Err(format!("{} failed to read", entry.slashed()));
    };
    let linked_stages: Vec<(u32, Option<String>)> = body
        .data
        .0
        .into_iter()
        .filter_map(|r| u32::try_from(r.stage_no).ok())
        .map(|st| (st, ctx.stage_map.get(&st).cloned()))
        .collect();
    Ok(AreaWarpDetail {
        kind_label: "Map Spot Stage List",
        id: object.id.clone(),
        label: object.name.clone(),
        area_id: None,
        spot_id: None,
        stage_no: linked_stages.first().map(|(s, _)| *s),
        map_id: linked_stages.iter().find_map(|(_, m)| m.clone()),
        map_pos_x: None,
        map_pos_y: None,
        map_stages: Vec::new(),
        linked_stages,
        linked_areas: Vec::new(),
        extra_lines: vec![format!("File: {stem}.msl")],
    })
}
