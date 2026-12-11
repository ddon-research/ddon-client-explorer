//! Structured Area, Land, FieldArea, Spot, Warp, and MSL data loader for `Kind::Area`.

use crate::content::Records;
use crate::field_map::{
    LANDS, canonical_map_name, map_point, screen_of, setting_res_id, spots_archive,
};
use crate::objects::archived::ArchiveLists;
use crate::objects::{Catalogue, Object, entries_by_ext, read_entry, read_res, stage_maps};
use crate::tree::Tree;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::ResourceKey;
use ddon_client::field_area::FieldAreaList;
use ddon_client::framed::{AreaInfoStage, LandInfo};
use ddon_client::map::spot::{MapSpotData, MapSpotStageList};
use ddon_client::map::{FieldMapData, GuiMapSetting, MapSetting};
use ddon_client::tbl2::{CWarpLocation, StageToSpot, WarpLocation};
use ddon_client::xfs::{StartPos, TypedClass, TypedValues};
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

    fn map_exists(&self, map_id: &str) -> bool {
        let canonical = canonical_map_name(map_id);
        self.stage_map
            .values()
            .any(|m| m.eq_ignore_ascii_case(canonical))
            || ArchiveLists::new(self.records).holds(canonical)
    }

    fn land_map_for_area(&self, area_id: u32) -> Option<String> {
        let lai = read_res::<LandInfo>(self.records, ddon_client::names::LAND_LIST).or_else(|| {
            entries_by_ext(self.tree, "lai")
                .first()
                .and_then(|(_, e)| read_entry(self.records, e))
        });
        let land_id = if let Some(LandInfo::V2(body)) = lai {
            body.land_info
                .0
                .iter()
                .find(|land| land.area_array.0.iter().any(|a| a.area_id == area_id))
                .map_or(1, |land| land.land_id)
        } else {
            1
        };
        let field_map = LANDS
            .iter()
            .find(|(id, _, _)| *id == land_id)
            .map_or("field000_m00", |(_, field, _)| *field);
        self.map_exists(field_map).then(|| field_map.to_owned())
    }

    fn load_map_setting(&self, map_id: &str) -> Option<MapSetting> {
        let canonical = canonical_map_name(map_id);
        let mut lists = ArchiveLists::new(self.records);
        let tagged = lists.archive(canonical).ok()?;
        let found = tagged
            .resource(self.records, self.tree, &setting_res_id(canonical))
            .ok()?;
        let bytes = self.records.read(&found.holder).ok()?;
        match GuiMapSetting::read(&bytes, Layout::Pc).ok()? {
            GuiMapSetting::V6(setting) => Some(setting),
            GuiMapSetting::Unknown { .. } => None,
        }
    }

    fn find_fmd_world_pos(&self, spot_id: u32, map_id: &str) -> Option<[f32; 3]> {
        if spot_id == 0 {
            return None;
        }
        let canonical = canonical_map_name(map_id);
        let mut prefixes: Vec<String> = vec![format!("{}_", canonical.to_ascii_lowercase())];
        if let Some((_, field, land)) = LANDS.iter().find(|(_, f, l)| {
            f.eq_ignore_ascii_case(canonical) || l.eq_ignore_ascii_case(canonical)
        }) {
            for sibling in [field, land] {
                let prefix = format!("{}_", sibling.to_ascii_lowercase());
                if !prefixes.contains(&prefix) {
                    prefixes.push(prefix);
                }
            }
        }
        for (_, entry) in entries_by_ext(self.tree, "fmd") {
            let name = entry.name().to_ascii_lowercase();
            if !prefixes.iter().any(|p| name.starts_with(p)) {
                continue;
            }
            if let Some(FieldMapData::V18(body)) = read_entry(self.records, entry) {
                for point in &body.data.0 {
                    if u32::try_from(point.mess_id).ok() == Some(spot_id) {
                        return Some(point.world_pos.0.map(|v| v.0));
                    }
                }
            }
        }
        None
    }

    fn find_msd_world_pos(&self, spot_id: u32, stages: &[u32]) -> Option<[f32; 3]> {
        if spot_id == 0 {
            return None;
        }
        let mut lists = ArchiveLists::new(self.records);
        for &st in stages {
            let arc = spots_archive(st);
            let Ok(tagged) = lists.archive(&arc) else {
                continue;
            };
            let Ok(found) = tagged.resource(self.records, self.tree, "RES_ID_SPOT_NAME_MSD") else {
                continue;
            };
            let Ok(bytes) = self.records.read(&found.holder) else {
                continue;
            };
            if let Ok(MapSpotData::V0(spots)) = MapSpotData::read(&bytes, Layout::Pc)
                && let Some(spot) = spots.data.0.iter().find(|s| s.mess_id == spot_id)
            {
                return Some(spot.pos.0.map(|v| v.0));
            }
        }
        None
    }

    fn find_start_pos(&self, stage_no: u32, pos_no: u32) -> Option<[f32; 3]> {
        let idx = usize::try_from(pos_no).ok()?;
        let own = format!("stage/st{stage_no:04}/st{stage_no:04}.arc");
        let etc = format!("scr\\st{stage_no:04}\\etc\\st{stage_no:04}");
        let key = ResourceKey::of_class(StartPos::CLASS, &etc)?;
        let bytes = self
            .records
            .resolver_for(Some(&own))
            .lookup(&key)
            .bytes
            .ok()?;
        let StartPos::V15(graph) = StartPos::read(&bytes, Layout::Pc).ok()? else {
            return None;
        };
        let TypedClass::Instance { properties, .. } = &graph.root else {
            return None;
        };
        let info_list = properties
            .iter()
            .filter_map(|p| match p {
                TypedValues::Classes(v) => Some(v),
                _ => None,
            })
            .flatten()
            .filter_map(|l| match l {
                TypedClass::Instance { properties, .. } => Some(properties),
                _ => None,
            })
            .flatten()
            .find_map(|sub| match sub {
                TypedValues::Classes(v) if !v.is_empty() => Some(v),
                _ => None,
            })?;
        let TypedClass::Instance { properties, .. } = info_list.get(idx)? else {
            return None;
        };
        let pos = properties.iter().find_map(|prop| match prop {
            TypedValues::Floats(vecs) => vecs.first(),
            _ => None,
        })?;
        Some([pos.first()?.0, pos.get(1)?.0, pos.get(2)?.0])
    }

    fn project_world_or_center(
        &self,
        map_id: &str,
        world_pos: Option<[f32; 3]>,
    ) -> (Option<f32>, Option<f32>) {
        let Some(setting) = self.load_map_setting(map_id) else {
            return (None, None);
        };
        if let Some(pos) = world_pos {
            let [x, y] = map_point(&setting, screen_of(map_id), pos);
            return (Some(x), Some(y));
        }
        (Some(setting.center.0[0].0), Some(setting.center.0[1].0))
    }

    fn resolve_warp_world_pos(
        &self,
        row: &CWarpLocation,
        map_id: &str,
        map_stages: &[u32],
        stage_no: Option<u32>,
    ) -> Option<[f32; 3]> {
        let stage_matches_map = stage_no
            .and_then(|st| self.stage_map.get(&st))
            .is_some_and(|m| m.eq_ignore_ascii_case(map_id));
        self.find_fmd_world_pos(row.spot_id, map_id)
            .or_else(|| {
                stage_matches_map
                    .then(|| self.find_msd_world_pos(row.spot_id, map_stages))
                    .flatten()
            })
            .or_else(|| {
                if stage_matches_map {
                    stage_no.and_then(|st| self.find_start_pos(st, row.pos_no))
                } else {
                    None
                }
            })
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
    let stage_own_map = stage_no.and_then(|st| ctx.stage_map.get(&st).cloned());
    let map_id = if stem.eq_ignore_ascii_case("warpLocationList") {
        ctx.land_map_for_area(row.area_id).or(stage_own_map)
    } else {
        stage_own_map
    };
    let map_stages = map_id.as_deref().map_or_default(|m| ctx.stages_for_map(m));
    let (map_pos_x, map_pos_y) = map_id.as_deref().map_or((None, None), |mid| {
        let world_pos = ctx.resolve_warp_world_pos(&row, mid, &map_stages, stage_no);
        ctx.project_world_or_center(mid, world_pos)
    });
    let linked_stages =
        stage_no.map_or_else(Vec::new, |st| vec![(st, ctx.stage_map.get(&st).cloned())]);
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
        map_pos_x,
        map_pos_y,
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

fn load_area(ctx: &AreaCtx<'_>, object: &Object, id_str: &str) -> Result<AreaWarpDetail, String> {
    let area_id: u32 = id_str
        .parse()
        .map_err(|_| format!("{id_str}: invalid area id"))?;
    let stages = ctx.area_stages().remove(&area_id).unwrap_or_default();
    let linked_stages: Vec<(u32, Option<String>)> = stages
        .iter()
        .map(|&st| (st, ctx.stage_map.get(&st).cloned()))
        .collect();
    let first_stage = linked_stages.first().map(|(s, _)| *s);
    let map_id = ctx
        .land_map_for_area(area_id)
        .or_else(|| linked_stages.iter().find_map(|(_, m)| m.clone()));
    let map_stages = map_id.as_deref().map_or_default(|m| ctx.stages_for_map(m));
    let (pos_x, pos_y) = map_id.as_deref().map_or((None, None), |mid| {
        let mut area_warps: Vec<CWarpLocation> = entries_by_ext(ctx.tree, "wal")
            .into_iter()
            .filter_map(|(_, e)| match read_entry(ctx.records, e) {
                Some(WarpLocation::V352(body)) => Some(body.records),
                _ => None,
            })
            .flatten()
            .filter(|r| r.area_id == area_id && r.spot_id != 0)
            .collect();
        area_warps.sort_by_key(|r| (r.sort_no, r.id));
        let world_pos = area_warps.iter().find_map(|r| {
            let st = u32::try_from(r.stage_no).ok();
            ctx.resolve_warp_world_pos(r, mid, &map_stages, st)
        });
        ctx.project_world_or_center(mid, world_pos)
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
    let mut warp_match: Option<(bool, CWarpLocation)> = None;
    for (_, entry) in entries_by_ext(ctx.tree, "wal") {
        let stem = entry.path.rsplit('\\').next().unwrap_or(&entry.path);
        let is_world = stem.eq_ignore_ascii_case("warpLocationList");
        if let Some(WarpLocation::V352(body)) = read_entry(ctx.records, entry) {
            for r in body.records {
                if r.spot_id == spot_id
                    && let Ok(st) = u32::try_from(r.stage_no)
                {
                    stages.insert(st);
                    if warp_match.is_none()
                        || (is_world && !warp_match.as_ref().is_some_and(|(w, _)| *w))
                    {
                        warp_match = Some((is_world, r));
                    }
                }
            }
        }
    }
    let linked_stages: Vec<(u32, Option<String>)> = stages
        .iter()
        .map(|&st| (st, ctx.stage_map.get(&st).cloned()))
        .collect();
    let stage_no = warp_match
        .as_ref()
        .and_then(|(_, r)| u32::try_from(r.stage_no).ok())
        .or_else(|| linked_stages.first().map(|(s, _)| *s));
    let map_id = warp_match
        .as_ref()
        .filter(|(is_world, _)| *is_world)
        .and_then(|(_, r)| ctx.land_map_for_area(r.area_id))
        .or_else(|| stage_no.and_then(|st| ctx.stage_map.get(&st).cloned()))
        .or_else(|| linked_stages.iter().find_map(|(_, m)| m.clone()));
    let map_stages = map_id.as_deref().map_or_default(|m| ctx.stages_for_map(m));
    let (map_pos_x, map_pos_y) = map_id.as_deref().map_or((None, None), |mid| {
        let world_pos = ctx
            .find_fmd_world_pos(spot_id, mid)
            .or_else(|| ctx.find_msd_world_pos(spot_id, &map_stages))
            .or_else(|| {
                let (_, row) = warp_match.as_ref()?;
                let st = u32::try_from(row.stage_no).ok()?;
                let st_map = ctx.stage_map.get(&st)?;
                st_map
                    .eq_ignore_ascii_case(mid)
                    .then(|| ctx.find_start_pos(st, row.pos_no))
                    .flatten()
            });
        ctx.project_world_or_center(mid, world_pos)
    });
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
