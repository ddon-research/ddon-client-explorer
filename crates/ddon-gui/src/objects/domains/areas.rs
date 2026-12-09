//! Areas, lands, field areas, spots, and warp locations with Stage and Map cross-links.

use super::{
    entries_by_ext, find_by_suffix, push_archive_prefix, read_entry, read_gmd_messages,
    suffix_entry,
};
use crate::content::Records;
use crate::objects::files::{File, Files, ObjectLink, file, link, read_res, summed};
use crate::objects::{Kind, Object, named_by_number};
use crate::tree::Tree;
use ddon_client::core::Resource;
use ddon_client::enrich::{AREA_STAGES, FIELD_AREA_LIST, FIELD_AREA_NAMES};
use ddon_client::field_area::FieldAreaList;
use ddon_client::framed::{AreaInfo, AreaInfoStage, LandInfo};
use ddon_client::gui_message::GuiMessage;
use ddon_client::map::spot::MapSpotStageList;
use ddon_client::names::{AREA_LIST, LAND_LIST, Names, Space};
use ddon_client::tbl2::{StageToSpot, WarpLocation};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

pub(super) fn append(records: &Records, tree: &Tree, names: &Names, objects: &mut Vec<Object>) {
    let area_names = named_by_number(names, Space::Areas);
    let land_names = named_by_number(names, Space::Lands);
    let spot_names = named_by_number(names, Space::Spots);
    let area_stages = area_stage_map(records, tree);

    append_areas(records, tree, &area_names, &area_stages, objects);
    append_lands(records, tree, &land_names, &area_names, objects);
    append_field_areas(records, tree, &land_names, &area_names, objects);
    append_spots(records, tree, &spot_names, objects);
    append_warps(records, tree, &area_names, &spot_names, objects);
    append_msl(records, tree, objects);
}

fn area_stage_map(records: &Records, tree: &Tree) -> BTreeMap<u32, BTreeSet<u32>> {
    let mut map: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    let ars = read_res::<AreaInfoStage>(records, AREA_STAGES).or_else(|| {
        entries_by_ext(tree, "ars")
            .first()
            .and_then(|(_, e)| read_entry(records, e))
    });
    if let Some(AreaInfoStage::V2(body)) = ars {
        for row in &body.area_info_stage.0 {
            map.entry(row.area_id).or_default().insert(row.stage_no);
        }
    }
    map
}

fn append_areas(
    records: &Records,
    tree: &Tree,
    area_names: &BTreeMap<u32, String>,
    area_stages: &BTreeMap<u32, BTreeSet<u32>>,
    objects: &mut Vec<Object>,
) {
    let ari = read_res::<AreaInfo>(records, AREA_LIST).or_else(|| {
        entries_by_ext(tree, "ari")
            .first()
            .and_then(|(_, e)| read_entry(records, e))
    });
    if let Some(AreaInfo::V2(body)) = ari {
        for row in &body.area_info.0 {
            let name = area_names.get(&row.area_id).cloned().unwrap_or_default();
            let stages = area_stages.get(&row.area_id).map_or(0, BTreeSet::len);
            let detail = format!(
                "Area {} | ({}, {}) | {stages} stages",
                row.area_id, row.pos_x, row.pos_y
            );
            objects.push(Object::new(
                Kind::Area,
                format!("area:{}", row.area_id),
                name,
                detail,
            ));
        }
    }
}

fn append_lands(
    records: &Records,
    tree: &Tree,
    land_names: &BTreeMap<u32, String>,
    area_names: &BTreeMap<u32, String>,
    objects: &mut Vec<Object>,
) {
    let lai = read_res::<LandInfo>(records, LAND_LIST).or_else(|| {
        entries_by_ext(tree, "lai")
            .first()
            .and_then(|(_, e)| read_entry(records, e))
    });
    if let Some(LandInfo::V2(body)) = lai {
        for row in &body.land_info.0 {
            let name = land_names.get(&row.land_id).cloned().unwrap_or_default();
            let area_list: Vec<String> = row
                .area_array
                .0
                .iter()
                .filter_map(|a| {
                    area_names
                        .get(&a.area_id)
                        .filter(|s| !s.is_empty())
                        .cloned()
                })
                .take(3)
                .collect();
            let mut detail = format!("Land {} | {} areas", row.land_id, row.area_array.0.len());
            if !area_list.is_empty() {
                let _ = write!(detail, " | {}", area_list.join(", "));
            }
            objects.push(Object::new(
                Kind::Area,
                format!("land:{}", row.land_id),
                name,
                detail,
            ));
        }
    }
}

fn append_field_areas(
    records: &Records,
    tree: &Tree,
    land_names: &BTreeMap<u32, String>,
    area_names: &BTreeMap<u32, String>,
    objects: &mut Vec<Object>,
) {
    let fal = read_res::<FieldAreaList>(records, FIELD_AREA_LIST).or_else(|| {
        entries_by_ext(tree, "fal")
            .first()
            .and_then(|(_, e)| read_entry(records, e))
    });
    let Some(FieldAreaList::V2(body)) = fal else {
        return;
    };
    let fal_msgs = records
        .file(FIELD_AREA_NAMES)
        .and_then(|b| crate::objects::read_gmd(&b))
        .or_else(|| {
            find_by_suffix(tree, "/field_area_name.gmd", Some(GuiMessage::CLASS))
                .and_then(|idx| tree.entries.get(idx))
                .and_then(|e| read_gmd_messages(records, e))
        })
        .unwrap_or_default();
    for row in &body.areas.0 {
        let name = usize::try_from(row.gmd_idx)
            .ok()
            .and_then(|i| fal_msgs.get(i))
            .cloned()
            .unwrap_or_default();
        let land = land_names
            .get(&u32::from(row.land_id))
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| format!("Land {}", row.land_id));
        let area = area_names
            .get(&u32::from(row.area_id))
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| format!("Area {}", row.area_id));
        let detail = format!(
            "FieldArea {} | {land} / {area} | {} stages",
            row.field_area_id,
            row.stage_no_list.0.len()
        );
        objects.push(Object::new(
            Kind::Area,
            format!("field:{}", row.field_area_id),
            name,
            detail,
        ));
    }
}

fn append_spots(
    records: &Records,
    tree: &Tree,
    spot_names: &BTreeMap<u32, String>,
    objects: &mut Vec<Object>,
) {
    let spot_stages = spot_stage_map(records, tree);
    for (&spot_id, name) in spot_names {
        let count = spot_stages.get(&spot_id).map_or(0, BTreeSet::len);
        let detail = if count > 0 {
            format!("Spot {spot_id} | {count} stages")
        } else {
            format!("Spot {spot_id}")
        };
        objects.push(Object::new(
            Kind::Area,
            format!("spot:{spot_id}"),
            name.clone(),
            detail,
        ));
    }
}

fn spot_stage_map(records: &Records, tree: &Tree) -> BTreeMap<u32, BTreeSet<u32>> {
    let mut map: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for (_, entry) in entries_by_ext(tree, "sts") {
        if let Some(StageToSpot::V0(body)) = read_entry(records, entry) {
            for r in body.records {
                map.entry(r.spot_id).or_default().insert(r.stage_no);
            }
        }
    }
    for (_, entry) in entries_by_ext(tree, "wal") {
        if let Some(WarpLocation::V352(body)) = read_entry(records, entry) {
            for r in body.records {
                if let Ok(st) = u32::try_from(r.stage_no)
                    && r.spot_id != 0
                {
                    map.entry(r.spot_id).or_default().insert(st);
                }
            }
        }
    }
    map
}

fn append_warps(
    records: &Records,
    tree: &Tree,
    area_names: &BTreeMap<u32, String>,
    spot_names: &BTreeMap<u32, String>,
    objects: &mut Vec<Object>,
) {
    for (_, entry) in entries_by_ext(tree, "wal") {
        let stem = entry.path.rsplit('\\').next().unwrap_or(&entry.path);
        let Some(WarpLocation::V352(body)) = read_entry(records, entry) else {
            continue;
        };
        for row in &body.records {
            let name = spot_names
                .get(&row.spot_id)
                .filter(|s| !s.is_empty())
                .cloned()
                .unwrap_or_else(|| format!("Warp {}", row.id));
            let area = area_names
                .get(&row.area_id)
                .filter(|s| !s.is_empty())
                .cloned()
                .unwrap_or_else(|| format!("Area {}", row.area_id));
            let detail = format!(
                "Warp {} ({stem}) | st{:04} | {area} | ({}, {})",
                row.id, row.stage_no, row.map_pos_x, row.map_pos_y
            );
            objects.push(Object::new(
                Kind::Area,
                format!("warp:{stem}:{}", row.id),
                name,
                detail,
            ));
        }
    }
}

fn append_msl(records: &Records, tree: &Tree, objects: &mut Vec<Object>) {
    for (_, entry) in entries_by_ext(tree, "msl") {
        let stem = entry.path.rsplit('\\').next().unwrap_or(&entry.path);
        if let Some(MapSpotStageList::V0(body)) = read_entry(records, entry) {
            objects.push(Object::new(
                Kind::Area,
                format!("msl:{stem}"),
                format!("Map Spot Stages ({stem})"),
                format!("{} stages", body.data.0.len()),
            ));
        }
    }
}

pub(super) fn files(records: &Records, tree: &Tree, id: &str) -> Result<Files, String> {
    let stage_map: BTreeMap<u32, String> =
        crate::objects::stage_maps(records).into_iter().collect();
    if let Some(rest) = id.strip_prefix("area:") {
        return area_files(records, tree, &stage_map, rest);
    }
    if let Some(rest) = id.strip_prefix("land:") {
        return land_files(records, tree, &stage_map, rest);
    }
    if let Some(rest) = id.strip_prefix("field:") {
        return field_area_files(records, tree, &stage_map, rest);
    }
    if let Some(rest) = id.strip_prefix("spot:") {
        return spot_files(records, tree, &stage_map, rest);
    }
    if let Some(rest) = id.strip_prefix("warp:")
        && let Some((stem, warp_id)) = rest.split_once(':')
    {
        return warp_files(records, tree, &stage_map, stem, warp_id);
    }
    if let Some(stem) = id.strip_prefix("msl:") {
        return msl_files(records, tree, &stage_map, stem);
    }
    Err(format!("{id}: unknown area/spot/warp id"))
}

fn add_stage_and_map_links(
    stage_no: u32,
    stage_map: &BTreeMap<u32, String>,
    links: &mut Vec<ObjectLink>,
    seen_stages: &mut BTreeSet<u32>,
    seen_maps: &mut BTreeSet<String>,
) {
    if seen_stages.insert(stage_no) {
        links.push(link(
            Kind::Stage,
            stage_no.to_string(),
            format!("Stage st{stage_no:04}"),
        ));
    }
    if let Some(map) = stage_map.get(&stage_no)
        && seen_maps.insert(map.clone())
    {
        links.push(link(Kind::Map, map.clone(), format!("Map: {map}")));
    }
}

fn push_ext_files(tree: &Tree, exts: &[&str], files: &mut Vec<File>) {
    for ext in exts {
        for (idx, entry) in entries_by_ext(tree, ext) {
            files.push(file(entry.slashed(), Some(idx)));
        }
    }
}

fn area_files(
    records: &Records,
    tree: &Tree,
    stage_map: &BTreeMap<u32, String>,
    id_str: &str,
) -> Result<Files, String> {
    let area_id: u32 = id_str
        .parse()
        .map_err(|_| format!("{id_str}: invalid area id"))?;
    let mut files = Vec::new();
    push_ext_files(tree, &["ari", "ars"], &mut files);
    if let Some((lbl, idx)) = suffix_entry(tree, "/area_list.gmd", Some(GuiMessage::CLASS)) {
        files.push(file(lbl, Some(idx)));
    }
    let mut details = Vec::new();
    if let Some(AreaInfo::V2(ari)) = read_res(records, AREA_LIST).or_else(|| {
        entries_by_ext(tree, "ari")
            .first()
            .and_then(|(_, e)| read_entry(records, e))
    }) && let Some(row) = ari.area_info.0.iter().find(|r| r.area_id == area_id)
    {
        details.push(format!(
            "Area {area_id}: map pos ({}, {})",
            row.pos_x, row.pos_y
        ));
    }
    let mut links = Vec::new();
    let (mut seen_st, mut seen_maps) = (BTreeSet::new(), BTreeSet::new());
    if let Some(stages) = area_stage_map(records, tree).get(&area_id) {
        details.push(format!("Stages in area: {}", stages.len()));
        for &st in stages {
            add_stage_and_map_links(st, stage_map, &mut links, &mut seen_st, &mut seen_maps);
        }
    }
    let mut out = summed(files);
    out.details = details;
    out.links = links;
    Ok(out)
}

fn land_files(
    records: &Records,
    tree: &Tree,
    stage_map: &BTreeMap<u32, String>,
    id_str: &str,
) -> Result<Files, String> {
    let land_id: u32 = id_str
        .parse()
        .map_err(|_| format!("{id_str}: invalid land id"))?;
    let mut files = Vec::new();
    push_ext_files(tree, &["lai", "ari", "ars"], &mut files);
    if let Some((lbl, idx)) = suffix_entry(tree, "/land_name.gmd", Some(GuiMessage::CLASS)) {
        files.push(file(lbl, Some(idx)));
    }
    let mut details = Vec::new();
    let mut links = Vec::new();
    let area_stages = area_stage_map(records, tree);
    let (mut seen_st, mut seen_maps) = (BTreeSet::new(), BTreeSet::new());
    if let Some(LandInfo::V2(lai)) = read_res(records, LAND_LIST).or_else(|| {
        entries_by_ext(tree, "lai")
            .first()
            .and_then(|(_, e)| read_entry(records, e))
    }) && let Some(row) = lai.land_info.0.iter().find(|r| r.land_id == land_id)
    {
        details.push(format!("Land {land_id}: {} areas", row.area_array.0.len()));
        for a in &row.area_array.0 {
            links.push(link(
                Kind::Area,
                format!("area:{}", a.area_id),
                format!("Area {}", a.area_id),
            ));
            if let Some(stages) = area_stages.get(&a.area_id) {
                for &st in stages {
                    add_stage_and_map_links(
                        st,
                        stage_map,
                        &mut links,
                        &mut seen_st,
                        &mut seen_maps,
                    );
                }
            }
        }
    }
    let mut out = summed(files);
    out.details = details;
    out.links = links;
    Ok(out)
}

fn field_area_files(
    records: &Records,
    tree: &Tree,
    stage_map: &BTreeMap<u32, String>,
    id_str: &str,
) -> Result<Files, String> {
    let field_id: u32 = id_str
        .parse()
        .map_err(|_| format!("{id_str}: invalid field area id"))?;
    let mut files = Vec::new();
    push_ext_files(tree, &["fal"], &mut files);
    if let Some((lbl, idx)) = suffix_entry(tree, "/field_area_name.gmd", Some(GuiMessage::CLASS)) {
        files.push(file(lbl, Some(idx)));
    }
    push_archive_prefix(
        tree,
        &format!("FieldArea/FieldArea{field_id:03}"),
        &mut files,
    );
    let mut details = Vec::new();
    let mut links = Vec::new();
    if let Some(FieldAreaList::V2(fal)) = read_res(records, FIELD_AREA_LIST).or_else(|| {
        entries_by_ext(tree, "fal")
            .first()
            .and_then(|(_, e)| read_entry(records, e))
    }) && let Some(row) = fal.areas.0.iter().find(|r| r.field_area_id == field_id)
    {
        details.push(format!(
            "FieldArea {field_id}: Land {}, Area {}, {} stage_no, {} belong_stage_no",
            row.land_id,
            row.area_id,
            row.stage_no_list.0.len(),
            row.belong_stage_no_list.0.len()
        ));
        links.push(link(
            Kind::Area,
            format!("land:{}", row.land_id),
            format!("Land {}", row.land_id),
        ));
        links.push(link(
            Kind::Area,
            format!("area:{}", row.area_id),
            format!("Area {}", row.area_id),
        ));
        let (mut seen_st, mut seen_maps) = (BTreeSet::new(), BTreeSet::new());
        for &st in row
            .stage_no_list
            .0
            .iter()
            .chain(&row.belong_stage_no_list.0)
        {
            if let Ok(st_u) = u32::try_from(st) {
                add_stage_and_map_links(st_u, stage_map, &mut links, &mut seen_st, &mut seen_maps);
            }
        }
    }
    let mut out = summed(files);
    out.details = details;
    out.links = links;
    Ok(out)
}

fn spot_files(
    records: &Records,
    tree: &Tree,
    stage_map: &BTreeMap<u32, String>,
    id_str: &str,
) -> Result<Files, String> {
    let spot_id: u32 = id_str
        .parse()
        .map_err(|_| format!("{id_str}: invalid spot id"))?;
    let mut files = Vec::new();
    if let Some((lbl, idx)) = suffix_entry(tree, "/spot_name.gmd", Some(GuiMessage::CLASS)) {
        files.push(file(lbl, Some(idx)));
    }
    push_ext_files(tree, &["sts", "wal", "msl"], &mut files);
    let mut links = Vec::new();
    let (mut seen_st, mut seen_maps) = (BTreeSet::new(), BTreeSet::new());
    let spot_stages = spot_stage_map(records, tree);
    let mut details = vec![format!("Spot {spot_id}")];
    if let Some(stages) = spot_stages.get(&spot_id) {
        details.push(format!("Linked stages: {}", stages.len()));
        for &st in stages {
            add_stage_and_map_links(st, stage_map, &mut links, &mut seen_st, &mut seen_maps);
        }
    }
    let mut out = summed(files);
    out.details = details;
    out.links = links;
    Ok(out)
}

fn warp_files(
    records: &Records,
    tree: &Tree,
    stage_map: &BTreeMap<u32, String>,
    stem: &str,
    id_str: &str,
) -> Result<Files, String> {
    let warp_id: u32 = id_str
        .parse()
        .map_err(|_| format!("{id_str}: invalid warp id"))?;
    let (idx, entry) = entries_by_ext(tree, "wal")
        .into_iter()
        .find(|(_, e)| e.path.rsplit('\\').next().unwrap_or(&e.path) == stem)
        .ok_or_else(|| format!("{stem}.wal not found"))?;
    let WarpLocation::V352(body) =
        read_entry(records, entry).ok_or_else(|| format!("{} failed to read", entry.slashed()))?
    else {
        return Err(format!(
            "{}: unsupported WarpLocation version",
            entry.slashed()
        ));
    };
    let row = body
        .records
        .iter()
        .find(|r| r.id == warp_id)
        .ok_or_else(|| format!("warp {warp_id} not in {stem}.wal"))?;

    let mut files = vec![file(entry.slashed(), Some(idx))];
    for suffix in ["/spot_name.gmd", "/area_list.gmd"] {
        if let Some((lbl, gmd_idx)) = suffix_entry(tree, suffix, Some(GuiMessage::CLASS)) {
            files.push(file(lbl, Some(gmd_idx)));
        }
    }
    let mut links = Vec::new();
    let (mut seen_st, mut seen_maps) = (BTreeSet::new(), BTreeSet::new());
    if let Ok(st) = u32::try_from(row.stage_no) {
        add_stage_and_map_links(st, stage_map, &mut links, &mut seen_st, &mut seen_maps);
    }
    if row.area_id != 0 {
        links.push(link(
            Kind::Area,
            format!("area:{}", row.area_id),
            format!("Area {}", row.area_id),
        ));
    }
    if row.spot_id != 0 {
        links.push(link(
            Kind::Area,
            format!("spot:{}", row.spot_id),
            format!("Spot {}", row.spot_id),
        ));
    }
    let mut out = summed(files);
    out.details.push(format!(
        "Warp {} (sort {}): st{:04}, pos_no {}, map ({}, {}), icon {}",
        row.id, row.sort_no, row.stage_no, row.pos_no, row.map_pos_x, row.map_pos_y, row.icon_type
    ));
    out.links = links;
    Ok(out)
}

fn msl_files(
    records: &Records,
    tree: &Tree,
    stage_map: &BTreeMap<u32, String>,
    stem: &str,
) -> Result<Files, String> {
    let (idx, entry) = entries_by_ext(tree, "msl")
        .into_iter()
        .find(|(_, e)| e.path.rsplit('\\').next().unwrap_or(&e.path) == stem)
        .ok_or_else(|| format!("{stem}.msl not found"))?;
    let MapSpotStageList::V0(body) =
        read_entry(records, entry).ok_or_else(|| format!("{} failed to read", entry.slashed()))?
    else {
        return Err(format!("{}: unsupported MapSpotStageList", entry.slashed()));
    };
    let mut links = Vec::new();
    let (mut seen_st, mut seen_maps) = (BTreeSet::new(), BTreeSet::new());
    for row in &body.data.0 {
        if let Ok(st) = u32::try_from(row.stage_no) {
            add_stage_and_map_links(st, stage_map, &mut links, &mut seen_st, &mut seen_maps);
        }
    }
    let mut out = summed(vec![file(entry.slashed(), Some(idx))]);
    out.details.push(format!(
        "MapSpotStageList ({stem}): {} stages",
        body.data.0.len()
    ));
    out.links = links;
    Ok(out)
}
