//! 3D item/equipment model assembly (`color_no` and `model_parts` application) and interactive
//! NPC `.lmt` motion cycling state for humanoid and enemy-backed NPCs.

use super::domains::equipment;
use super::{Files, Kind, Object};
use crate::content::Records;
use crate::handlers::motion3d::MotionPlayer;
use crate::model3d::Mesh;
use crate::pick;
use crate::stage_scene::{self, StagePlan};
use crate::state::{PreviewKind, State, Viewing};
use crate::tree::Tree;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, ResourceKey};
use ddon_client::dti::type_id_of_class;
use ddon_client::model::{Joint, ModelFile};
use ddon_client::motion_list::MotionList;
use ddon_client::pose::{Mirror, RootMode};
use ddon_client::shader::Effect;
use ddon_export::npc::{self, NpcMotionEntry};
use ddon_render::WireOverlay;
use ddon_render::glam::Mat4;
use eframe::egui::{self, Ui};
use std::sync::Arc;

pub use super::preview_mesh::{build_equip_mesh, build_npc_mesh};

/// Resolves and opens an NPC 3D preview into `state` for `npc_id` and `look`.
///
/// # Errors
///
/// Returns an explanation if inspecting or building the NPC preview fails.
pub fn open_npc_preview(
    state: &mut State,
    records: &Records,
    tree: &Tree,
    npc_id: u32,
    look: u32,
) -> Result<(), String> {
    let (looks, chosen, files) = super::npc_files(records, tree, &npc_id.to_string(), Some(look))?;
    let mesh = build_npc_mesh(records, npc_id, chosen)?;
    let labels: Vec<String> = looks
        .iter()
        .map(|n| format!("n{npc_id:04}_{n:02}"))
        .collect();
    let plan = stage_scene::preview_plan(
        npc_id,
        format!("n{npc_id:04}_{chosen:02}"),
        labels,
        Vec::new(),
        format!("look n{npc_id:04}_{chosen:02}"),
    );
    state.open_preview_stage(PreviewKind::Npc, plan, files, mesh);
    Ok(())
}

/// Resolves selectable looks for NPC `npc_id`, returning `(looks, is_enemy_backed)`.
#[must_use]
pub fn resolve_npc_looks(records: &Records, npc_id: u32) -> (Vec<u32>, bool) {
    let ned_looks = npc::looks(&records.index, npc_id);
    if !ned_looks.is_empty() {
        return (ned_looks, false);
    }
    let avail = npc::available_looks(
        &records.index,
        records.source.as_ref(),
        &records.cipher,
        Layout::Pc,
        npc_id,
    )
    .unwrap_or_default();
    (avail, true)
}

/// Resolves `rItemList::equipment(item_id)` -> `rWeaponResTable` (`mp_model_res` /
/// `mp_model_res2`) + item `color_no` and `model_parts`, returning the preview [`StagePlan`],
/// resolved [`Files`], and built [`Mesh`].
///
/// # Errors
///
/// Returns an explanation when `item_id` is not equipment, has no linked `rModel`, or fails
/// to build.
pub fn build_item_mesh(
    records: &Records,
    tree: &Tree,
    effect: Option<&Effect>,
    item_id: u32,
) -> Result<(StagePlan, Files, Mesh), String> {
    let (equip, models) = equipment::model_entries_with_montages(records, tree, item_id);
    let equip = equip.ok_or_else(|| format!("item {item_id} has no 3D equipment model"))?;
    let first = models.first().ok_or_else(|| {
        format!(
            "item {item_id}: no rModel found for model tag {}",
            equip.model_tag
        )
    })?;
    let object = Object::new(
        Kind::Item,
        item_id.to_string(),
        String::new(),
        String::new(),
    );
    let files = super::files(records, tree, &object)?;
    let labels: Vec<String> = models.iter().map(|m| m.label.clone()).collect();
    let plan = stage_scene::preview_plan(
        item_id,
        format!("item_{item_id}"),
        labels,
        Vec::new(),
        format!("item {item_id}"),
    );
    let mesh = build_equip_mesh(records, tree, effect, item_id, first.entry_idx)?;
    Ok((plan, files, mesh))
}

/// Renders the `Show item in 3D` toggle and model-part variant selector for a chosen
/// [`Kind::Item`] in the Objects pane.
pub fn item_controls(state: &mut State, ui: &mut Ui) {
    if let Some(why) = &state.game.stage_refused {
        ui.label(format!("Not drawn: {why}"));
        return;
    }
    let Some(stage) = &state.game.stage else {
        return;
    };
    let view_model = state.game.viewing == Viewing::File && ui.button("Show item in 3D").clicked();
    let model = if state.game.equipment_models.len() > 1 {
        let shown = state
            .game
            .equipment_models
            .get(state.game.equipment_selected)
            .map_or_else(String::new, |(lbl, _)| lbl.clone());
        pick::combo(ui, "Model", &shown, &stage.layouts)
    } else {
        None
    };
    if view_model {
        state.view_stage();
    }
    if let Some(at) = model {
        state.select_equipment_model(at);
    }
}

/// Interactive `.lmt` motion list and clip player state for an NPC 3D preview.
#[derive(Debug, Clone)]
pub struct NpcMotionState {
    /// Numeric NPC identifier.
    pub npc_id: u32,
    /// Candidate `.lmt` motion list entries from [`npc::motions_for_npc`].
    pub entries: Vec<NpcMotionEntry>,
    /// Index into [`Self::entries`] of the loaded `.lmt` file.
    pub selected_entry: Option<usize>,
    /// Active motion player for the selected `.lmt`.
    pub player: Option<MotionPlayer>,
    /// Whether the evaluated motion pose overrides the NPC's default look pose.
    pub pose_enabled: bool,
    /// Bound skeleton joints from the NPC's primary `rModel`.
    pub joints: Vec<Joint>,
    /// Display label of the bound skeleton.
    pub skeleton_label: String,
    /// Last motion discovery or load error, if any.
    pub error: Option<String>,
}

impl NpcMotionState {
    /// Discovers candidate `.lmt` entries for `npc_id`, loads the primary `rModel` skeleton
    /// joints, and opens the first `.lmt` (initially paused in the default look pose).
    pub fn discover(records: &Records, tree: &Tree, npc_id: u32, files: Option<&Files>) -> Self {
        Self::discover_matching(records, tree, npc_id, files, None)
    }

    fn discover_matching(
        records: &Records,
        tree: &Tree,
        npc_id: u32,
        files: Option<&Files>,
        expected_joints: Option<usize>,
    ) -> Self {
        let (entries, mut error) = match npc::motions_for_npc(
            &records.index,
            records.source.as_ref(),
            &records.cipher,
            Layout::Pc,
            npc_id,
        ) {
            Ok(entries) => (entries, None),
            Err(why) => (Vec::new(), Some(why.to_string())),
        };
        let (skeleton_label, joints) =
            load_npc_joints_matching(records, tree, npc_id, files, expected_joints);
        let mut state = Self {
            npc_id,
            entries,
            selected_entry: None,
            player: None,
            pose_enabled: false,
            joints,
            skeleton_label,
            error: error.take(),
        };
        if !state.entries.is_empty() {
            state.select_entry(records, 0);
        }
        state
    }

    /// Loads candidate `.lmt` at `entry_idx` into [`Self::player`] and binds [`Self::joints`].
    pub fn select_entry(&mut self, records: &Records, entry_idx: usize) {
        let Some(entry) = self.entries.get(entry_idx).cloned() else {
            return;
        };
        match read_motion_list_bytes(records, &entry) {
            Ok(bytes) => match MotionPlayer::from_bytes(&entry.label, &bytes) {
                Ok(mut player) => {
                    if !self.joints.is_empty() {
                        player.bind_joints(None, self.skeleton_label.clone(), self.joints.clone());
                    }
                    self.player = Some(player);
                    self.selected_entry = Some(entry_idx);
                    self.error = None;
                }
                Err(why) => self.error = Some(format!("{}: {why}", entry.label)),
            },
            Err(why) => self.error = Some(format!("{}: {why}", entry.label)),
        }
    }

    /// Selects clip `clip_idx` in the active [`MotionPlayer`] and activates motion posing.
    pub fn select_clip(&mut self, clip_idx: usize) {
        if let Some(player) = &mut self.player
            && clip_idx < player.clips.len()
        {
            player.active_clip = clip_idx;
            player.frame = 0.0;
            self.pose_enabled = true;
        }
    }

    /// Advances playback by `dt` seconds when playing.
    pub fn advance(&mut self, dt: f32) {
        if let Some(player) = &mut self.player {
            player.advance(dt);
        }
    }

    /// Evaluates the current world-space joint transforms when [`Self::pose_enabled`] is true.
    pub fn current_pose(&mut self) -> Option<Arc<[Mat4]>> {
        if !self.pose_enabled {
            return None;
        }
        self.player
            .as_mut()?
            .evaluate_pose()
            .map(|(_, worlds)| worlds)
    }

    /// Draws the NPC `.lmt` selector, clip picker, and Play/Pause/Loop/Frame controls.
    /// Returns `true` when playback is active and needs another frame.
    pub fn ui(&mut self, records: Option<&Records>, ui: &mut Ui) -> bool {
        if self.entries.is_empty() {
            if let Some(err) = &self.error {
                ui.weak(format!("NPC motions unavailable: {err}"));
            }
            return false;
        }
        let mut pick_entry: Option<usize> = None;
        let mut pick_clip: Option<usize> = None;
        let mut reset_bind = false;
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.pose_enabled, "Motion pose");
            pick_entry = draw_lmt_picker(self.npc_id, &self.entries, self.selected_entry, ui);
            if let Some(player) = &mut self.player {
                let (clip, scrubbed) = draw_player_controls(self.npc_id, player, ui);
                pick_clip = clip;
                if player.playing || scrubbed {
                    self.pose_enabled = true;
                }
            }
            if self.pose_enabled && ui.small_button("Reset pose").clicked() {
                reset_bind = true;
            }
        });
        if reset_bind {
            self.pose_enabled = false;
            if let Some(player) = &mut self.player {
                player.playing = false;
            }
        }
        if let Some(idx) = pick_entry
            && let Some(records) = records
        {
            self.select_entry(records, idx);
            self.pose_enabled = true;
        }
        if let Some(idx) = pick_clip {
            self.select_clip(idx);
        }
        if let Some(err) = &self.error {
            ui.weak(format!("Motion note: {err}"));
        } else if let Some(err) = self.player.as_ref().and_then(|p| p.pose_error.as_ref()) {
            ui.weak(format!("Pose note: {err}"));
        }
        self.player.as_ref().is_some_and(|p| p.playing)
    }
}

fn draw_lmt_picker(
    npc_id: u32,
    entries: &[NpcMotionEntry],
    selected: Option<usize>,
    ui: &mut Ui,
) -> Option<usize> {
    let mut picked = None;
    let current = selected
        .and_then(|idx| entries.get(idx))
        .map_or("<none>", |e| e.label.as_str())
        .to_owned();
    egui::ComboBox::from_id_salt(("npc_lmt", npc_id))
        .selected_text(current)
        .show_ui(ui, |ui| {
            for (idx, entry) in entries.iter().enumerate() {
                let text = format!("{} ({})", entry.label, entry.archive);
                if ui.selectable_label(selected == Some(idx), text).clicked() {
                    picked = Some(idx);
                }
            }
        });
    picked
}

fn draw_player_controls(
    npc_id: u32,
    player: &mut MotionPlayer,
    ui: &mut Ui,
) -> (Option<usize>, bool) {
    if player.clips.is_empty() {
        return (None, false);
    }
    let mut pick_clip = None;
    let clip_label = player
        .current_clip()
        .map_or("<none>", |c| c.name.as_str())
        .to_owned();
    egui::ComboBox::from_id_salt(("npc_clip", npc_id))
        .selected_text(clip_label)
        .show_ui(ui, |ui| {
            for (idx, clip) in player.clips.iter().enumerate() {
                let text = format!("{} ({} f, {} trk)", clip.name, clip.frames, clip.tracks);
                if ui
                    .selectable_label(player.active_clip == idx, text)
                    .clicked()
                {
                    pick_clip = Some(idx);
                }
            }
        });
    let play_label = if player.playing { "Pause" } else { "Play" };
    if ui.button(play_label).clicked() {
        player.playing = !player.playing;
    }
    ui.checkbox(&mut player.looping, "Loop");
    #[expect(clippy::cast_precision_loss, reason = "frame counts fit in f32")]
    let max_frame = player
        .current_clip()
        .map_or(1.0, |c| c.frames.max(1) as f32);
    let scrubbed = ui
        .add(egui::Slider::new(&mut player.frame, 0.0..=max_frame).text("Frame"))
        .changed();
    ui.selectable_value(&mut player.root_mode, RootMode::Travel, "Travel");
    ui.selectable_value(&mut player.root_mode, RootMode::InPlace, "In-Place");
    let mut mirrored = player.mirror == Mirror::On;
    if ui.checkbox(&mut mirrored, "Mirror").changed() {
        player.mirror = if mirrored { Mirror::On } else { Mirror::Off };
    }
    (pick_clip, scrubbed)
}

#[derive(Clone)]
struct CachedNpcMotion {
    mesh_addr: usize,
    state: NpcMotionState,
}

/// Renders the NPC `.lmt` motion bar for [`PreviewKind::Npc`] previews in `view3d::stage()`
/// and returns the active joint pose (`None` for the default look pose).
pub(crate) fn stage_npc_motion_panel(
    state: &State,
    mesh: &Arc<Mesh>,
    ui: &mut Ui,
) -> Option<Arc<[Mat4]>> {
    if state.game.preview_kind != PreviewKind::Npc {
        return None;
    }
    let records = state.records.as_ref()?;
    let stage = state.game.stage.as_ref()?;
    let npc_id = stage.plan.number;
    let mesh_addr = Arc::as_ptr(mesh).addr();
    let cache_id = egui::Id::unique("ddon_gui_npc_motion_state");
    let mut cached = ui.ctx().data_mut(|data| {
        data.get_temp::<CachedNpcMotion>(cache_id)
            .filter(|c| c.state.npc_id == npc_id && c.mesh_addr == mesh_addr)
    });
    let entry = cached.get_or_insert_with(|| {
        let files = state.game.files.as_ref().and_then(|res| res.as_ref().ok());
        let expected_joints = mesh.scene.skins().first().map(|skin| skin.joints.len());
        CachedNpcMotion {
            mesh_addr,
            state: NpcMotionState::discover_matching(
                records,
                &state.tree,
                npc_id,
                files,
                expected_joints,
            ),
        }
    });
    let dt = ui.input(|i| i.stable_dt);
    entry.state.advance(dt);
    let playing = entry.state.ui(Some(records), ui);
    if playing {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
    }
    let pose = entry.state.current_pose();
    let updated = entry.clone();
    ui.ctx()
        .data_mut(|data| data.insert_temp(cache_id, updated));
    pose
}

/// Renders the `Zone bounds` toggle for stage previews and returns the cached wire overlay.
pub(crate) fn stage_zone_toggle(
    stage: &mut crate::state::StageView,
    records: Option<&Records>,
    ui: &mut Ui,
) -> Option<Arc<WireOverlay>> {
    ui.horizontal(|ui| {
        ui.checkbox(&mut stage.show_zone_bounds, "Zone bounds");
        if stage.show_zone_bounds
            && let Some(recs) = records
        {
            stage.ensure_zone_overlay(recs);
        }
    });
    stage
        .zone_overlay
        .clone()
        .filter(|_| stage.show_zone_bounds)
}

fn read_motion_list_bytes(records: &Records, entry: &NpcMotionEntry) -> Result<Vec<u8>, String> {
    if let Some(tid) = type_id_of_class(MotionList::CLASS)
        && let Some(holder) = records
            .index
            .resolve(&entry.path, tid, Some(&entry.archive))
    {
        return records.read(holder);
    }
    let key = ResourceKey::of_class(MotionList::CLASS, &entry.path)
        .ok_or_else(|| "rMotionList has no DTI id".to_owned())?;
    records
        .resolver_for(Some(&entry.archive))
        .lookup(&key)
        .bytes
        .map_err(|e| e.to_string())
}

fn load_npc_joints_matching(
    records: &Records,
    tree: &Tree,
    npc_id: u32,
    files: Option<&Files>,
    expected_joints: Option<usize>,
) -> (String, Vec<Joint>) {
    if let Some(files) = files {
        let mut candidates: Vec<(u8, usize, &crate::tree::Entry)> = files
            .files
            .iter()
            .enumerate()
            .filter_map(|(idx, f)| {
                let entry = tree.entries.get(f.entry?)?;
                if entry.class != "rModel" {
                    return None;
                }
                let lower = entry.path.to_ascii_lowercase();
                let priority = if f.label.starts_with("model body ") || f.label == "model body" {
                    0
                } else if lower.contains("pl000000_") {
                    1
                } else if lower.contains("pl000000") {
                    2
                } else {
                    3
                };
                Some((priority, idx, entry))
            })
            .collect();
        candidates.sort_by_key(|(priority, idx, _)| (*priority, *idx));
        if let Some(found) = pick_matching_joints(
            records,
            candidates.into_iter().map(|(_, _, entry)| entry),
            expected_joints,
        ) {
            return found;
        }
    }
    if let Ok(res) = npc::inspect(
        &records.index,
        records.source.as_ref(),
        &records.cipher,
        Layout::Pc,
        npc_id,
        0,
    ) {
        let mut candidates: Vec<(u8, usize, &crate::tree::Entry)> = res
            .tree
            .walk()
            .into_iter()
            .enumerate()
            .filter_map(|(idx, placed)| {
                let entry_idx = super::entry_of(tree, &placed.node.origin)?;
                let entry = tree.entries.get(entry_idx)?;
                if entry.class != "rModel" {
                    return None;
                }
                let priority = match &placed.node.edge {
                    Some(Edge::EquipModel { slot }) if slot == "body" => 0,
                    _ if entry.path.to_ascii_lowercase().contains("pl000000_") => 1,
                    _ if entry.path.to_ascii_lowercase().contains("pl000000") => 2,
                    _ => 3,
                };
                Some((priority, idx, entry))
            })
            .collect();
        candidates.sort_by_key(|(priority, idx, _)| (*priority, *idx));
        if let Some(found) = pick_matching_joints(
            records,
            candidates.into_iter().map(|(_, _, entry)| entry),
            expected_joints,
        ) {
            return found;
        }
    }
    ("No skeleton".to_owned(), Vec::new())
}

fn pick_matching_joints<'a>(
    records: &Records,
    entries: impl Iterator<Item = &'a crate::tree::Entry>,
    expected_joints: Option<usize>,
) -> Option<(String, Vec<Joint>)> {
    let mut fallback: Option<(String, Vec<Joint>)> = None;
    for entry in entries {
        let Ok(bytes) = records.read_held(&entry.held) else {
            continue;
        };
        let Ok(ModelFile::V210(model)) = ModelFile::read(&bytes, Layout::Pc) else {
            continue;
        };
        if expected_joints.is_none_or(|expected| model.joints.len() == expected) {
            return Some((entry.name(), model.joints));
        }
        if fallback.is_none() {
            fallback = Some((entry.name(), model.joints));
        }
    }
    fallback
}
