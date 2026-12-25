//! Live transform editing for placed stage objects (`rLayout`, `.lot`) and immediate
//! updates to [`StagePlan`](super::StagePlan) and [`InstancedStage`](super::InstancedStage).

use super::{FRAME, InstancedStage, StagePlan};
use crate::edit::EditKey;
use crate::state::State;
use ddon_client::catalog::AnyResource;
use ddon_client::core::Resource;
use ddon_client::dti::type_id_of_class;
use ddon_client::stage_layout::StageLayout;
use ddon_client::stage_layout::set_info::Coord;
use ddon_client::tbl2::types::{Array, F32};
use ddon_render::glam::{EulerRot, Mat4, Quat, Vec3};
use std::sync::Arc;

/// Editable world-space transform of a placed stage object in centimetres and degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedTransform {
    /// Position `(X, Y, Z)` in centimetres (matching `cSetInfoCoord::mPosition`).
    pub position_cm: [f32; 3],
    /// Euler rotation `(X, Y, Z)` in degrees (`Ry · Rx · Rz` order).
    pub rotation_deg: [f32; 3],
    /// Non-uniform scale `(X, Y, Z)`.
    pub scale: [f32; 3],
}

/// Decomposes a framed stage `matrix` (metres) into centimetres, degrees, and scale.
#[must_use]
pub fn decompose_stage_matrix(matrix: Mat4) -> PlacedTransform {
    let (scale, turn, translation) = matrix.to_scale_rotation_translation();
    let (ry, rx, rz) = turn.to_euler(EulerRot::YXZ);
    let pos_cm = translation / FRAME;
    PlacedTransform {
        position_cm: pos_cm.to_array(),
        rotation_deg: [rx.to_degrees(), ry.to_degrees(), rz.to_degrees()],
        scale: scale.to_array(),
    }
}

/// Composes a framed stage matrix (metres) from `tr` (centimetres, degrees, scale).
#[must_use]
pub fn compose_stage_matrix(tr: &PlacedTransform) -> Mat4 {
    let rx = tr.rotation_deg[0].to_radians();
    let ry = tr.rotation_deg[1].to_radians();
    let rz = tr.rotation_deg[2].to_radians();
    let turn = Quat::from_rotation_y(ry) * Quat::from_rotation_x(rx) * Quat::from_rotation_z(rz);
    let translation = Vec3::from_array(tr.position_cm) * FRAME;
    let scale = Vec3::from_array(tr.scale);
    Mat4::from_scale_rotation_translation(scale, turn, translation)
}

/// Updates `coord` in-place from `tr`, preserving `mName`, `mUnitID`, and `mAreaHitNo`.
pub fn write_transform_to_coord(coord: &mut Coord, tr: &PlacedTransform) {
    coord.position = Array(tr.position_cm.map(F32));
    coord.angle = Array(tr.rotation_deg.map(|deg| F32(deg.to_radians())));
    coord.scale = Array(tr.scale.map(F32));
}

/// Applies `tr` to `placed_idx` in `plan` and `instanced` immediately.
///
/// Returns `true` when `placed_idx` exists in `plan`.
pub fn update_placed_transform_live(
    plan: &mut StagePlan,
    instanced: Option<&mut Arc<InstancedStage>>,
    placed_idx: usize,
    tr: &PlacedTransform,
) -> bool {
    let Some(placed) = plan.placed.get_mut(placed_idx) else {
        return false;
    };
    let new_matrix = compose_stage_matrix(tr);
    placed.matrix = new_matrix;
    if let Some(inst_arc) = instanced {
        let inst = Arc::make_mut(inst_arc);
        inst.update_placed_matrix(placed_idx, new_matrix);
    }
    true
}

/// Applies `tr` to the picked placed object in `state.game.stage`, updating live 3D instances
/// and optionally staging the modified `rLayout` (`.lot`) into `state.edits`.
///
/// # Errors
///
/// Returns an error if no stage is open, the placed object has no layout/record, or the `.lot`
/// entry cannot be read or compiled.
pub fn apply_placed_transform(
    state: &mut State,
    placed_idx: usize,
    tr: &PlacedTransform,
    stage_edit: bool,
) -> Result<Option<EditKey>, String> {
    let (layout_path, record_id, stage_own) = {
        let Some(stage) = state.game.stage.as_mut() else {
            return Err("no stage is open".to_owned());
        };
        update_placed_transform_live(&mut stage.plan, stage.instanced.as_mut(), placed_idx, tr);
        let placed = stage
            .plan
            .placed
            .get(placed_idx)
            .ok_or_else(|| format!("placed index {placed_idx} out of range"))?;
        (placed.layout.clone(), placed.record, stage.plan.own.clone())
    };
    if !stage_edit {
        return Ok(None);
    }
    let layout_file =
        layout_path.ok_or_else(|| "picked placement has no rLayout file".to_owned())?;
    let record_id = record_id
        .and_then(|id| i32::try_from(id).ok())
        .ok_or_else(|| "picked placement has no valid rLayout record id".to_owned())?;
    let edit_key = resolve_layout_edit_key(state, &layout_file, &stage_own)?;
    let bytes = read_layout_bytes(state, &edit_key)?;
    let layout = state.client_build().layout();
    let edited = match StageLayout::read(&bytes, layout).map_err(|e| e.to_string())? {
        StageLayout::V117(mut set_infos) => {
            let record = set_infos
                .records
                .iter_mut()
                .find(|r| r.id == record_id)
                .ok_or_else(|| format!("record {record_id} not found in {layout_file}"))?;
            let coord = coord_mut(&mut record.info).ok_or_else(|| {
                format!("record {record_id} in {layout_file} has no cSetInfoCoord")
            })?;
            write_transform_to_coord(coord, tr);
            StageLayout::V117(set_infos)
        }
        StageLayout::V82(mut set_infos) => {
            let record = set_infos
                .records
                .iter_mut()
                .find(|r| r.id == record_id)
                .ok_or_else(|| format!("record {record_id} not found in {layout_file}"))?;
            let coord = coord_mut_v82(&mut record.info).ok_or_else(|| {
                format!("record {record_id} in {layout_file} has no cSetInfoCoord")
            })?;
            write_transform_to_coord(coord, tr);
            StageLayout::V82(set_infos)
        }
        StageLayout::Unknown { .. } => return Err("unsupported rLayout version".to_owned()),
    };
    state.stage_resource_edit(
        edit_key.clone(),
        "rLayout",
        AnyResource::StageLayout(edited),
    )?;
    Ok(Some(edit_key))
}

fn coord_mut(info: &mut ddon_client::stage_layout::Info) -> Option<&mut Coord> {
    use ddon_client::stage_layout::Info as I;
    if let Some(om) = info.om_mut() {
        return Some(&mut om.coord);
    }
    match info {
        I::Enemy(enemy) => Some(&mut enemy.coord),
        I::Npc(npc) => Some(&mut npc.coord),
        I::GeneralPoint(pt) => Some(&mut pt.coord),
        _ => None,
    }
}

fn coord_mut_v82(info: &mut ddon_client::stage_layout::InfoV82) -> Option<&mut Coord> {
    use ddon_client::stage_layout::InfoV82 as I;
    if let Some(om) = info.om_mut() {
        return Some(&mut om.coord);
    }
    match info {
        I::Enemy(enemy) => Some(&mut enemy.coord),
        I::Npc(npc) => Some(&mut npc.coord),
        I::GeneralPoint(pt) => Some(&mut pt.coord),
        _ => None,
    }
}

fn resolve_layout_edit_key(
    state: &State,
    layout_file: &str,
    stage_own: &str,
) -> Result<EditKey, String> {
    let type_id = type_id_of_class("rLayout").ok_or("no class rLayout")?;
    let normalized = layout_file.replace('\\', "/");
    let stem = normalized.strip_suffix(".lot").unwrap_or(&normalized);
    if let Some(records) = state.records.as_ref()
        && let Some(holder) =
            records
                .index
                .resolve(&stem.replace('/', "\\"), type_id, Some(stage_own))
    {
        let archive = records.index.archive_of(holder).to_owned();
        let entry = format!("{}.lot", holder.info.path_text().replace('\\', "/"));
        return Ok(EditKey::new(archive, entry, type_id));
    }
    let entry = if std::path::Path::new(&normalized)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("lot"))
    {
        normalized
    } else {
        format!("{normalized}.lot")
    };
    Ok(EditKey::new(stage_own.to_owned(), entry, type_id))
}

fn read_layout_bytes(state: &State, key: &EditKey) -> Result<Vec<u8>, String> {
    if let Some(overlaid) = state
        .edits
        .stack
        .overlay_bytes(&key.archive, &key.entry, key.type_id)
    {
        return Ok(overlaid.to_vec());
    }
    let records = state
        .records
        .as_ref()
        .ok_or_else(|| "no client open".to_owned())?;
    let stem = key
        .entry
        .strip_suffix(".lot")
        .unwrap_or(&key.entry)
        .replace('/', "\\");
    let type_id = key.type_id;
    let holder = records
        .index
        .resolve(&stem, type_id, Some(&key.archive))
        .ok_or_else(|| format!("layout `{}` not found in `{}`", key.entry, key.archive))?;
    records.read(holder)
}

/// Renders an editable position/rotation/scale inspector for `placed_idx` when a `StageView`
/// placement is selected, updating 3D instances immediately and staging `rLayout` edits.
pub fn draw_picked_transform_ui(state: &mut State, placed_idx: usize, ui: &mut eframe::egui::Ui) {
    let Some(stage) = state.game.stage.as_ref() else {
        return;
    };
    let Some(placed) = stage.plan.placed.get(placed_idx) else {
        return;
    };
    if placed.layout.is_none() || placed.record.is_none() {
        return;
    }
    let mut tr = decompose_stage_matrix(placed.matrix);
    let mut changed = false;
    let mut stage_edit = false;
    eframe::egui::Grid::new("picked_transform_grid")
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            let mut row = |label: &str, vals: &mut [f32; 3], speed: f32| {
                ui.label(label);
                for v in vals.iter_mut() {
                    let resp = ui.add(eframe::egui::DragValue::new(v).speed(speed));
                    if resp.changed() {
                        changed = true;
                    }
                    if resp.drag_stopped() || resp.lost_focus() {
                        stage_edit = true;
                    }
                }
                ui.end_row();
            };
            row("Pos (cm)", &mut tr.position_cm, 1.0);
            row("Rot (deg)", &mut tr.rotation_deg, 0.5);
            row("Scale", &mut tr.scale, 0.01);
        });
    if changed && let Err(why) = apply_placed_transform(state, placed_idx, &tr, stage_edit) {
        state.edits.last_io_notice = Some(crate::edit::IoNotice {
            is_error: true,
            message: why,
        });
    }
}
