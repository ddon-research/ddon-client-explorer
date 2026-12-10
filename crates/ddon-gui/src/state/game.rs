//! The Objects pane's state: the client's game objects once read, the kind and search shown,
//! the object chosen and its files, and a chosen stage, NPC look, or enemy montage drawn in the
//! 3D tab. Each read runs as a job, as the window's others do.

use super::{Message, State};
use crate::content::Records;
use crate::model3d::Mesh;
use crate::objects::{
    self, Catalogue, Files, Kind, build_enemy_mesh_with_erosion, build_entry_mesh, build_npc_mesh,
};
use crate::orbit::Orbit;
use crate::pick::Choices;
use crate::stage_scene::{self, InstancedStage, Showing, StagePlan};
use crate::ux::CancelToken;
use ddon_client::Layout;
use ddon_client::index::StageTree;
use ddon_export::{enemy, npc, stage::Layer};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Minimum interval between intermediate `stage_scene::combine` runs while shown layers are
/// still building.
pub(super) const STAGE_COMBINE_INTERVAL: Duration = Duration::from_millis(250);

/// What the 3D tab shows: the file selected, or the object chosen in the Objects pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Viewing {
    /// The file selected.
    #[default]
    File,
    /// The stage, NPC, or enemy chosen.
    Stage,
}

/// Which kind of 3D preview currently backs [`Game::stage`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreviewKind {
    /// A stage preview ([`stage_scene`]).
    #[default]
    Stage,
    /// An NPC look preview ([`ddon_export::npc`]).
    Npc,
    /// An enemy spawn montage preview ([`ddon_export::enemy`]).
    Enemy,
    /// An equipment `.mod` preview ([`crate::model3d`]).
    Equipment,
}

/// Interactive look state for a selected NPC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcPreview {
    /// Numeric NPC id.
    pub id: u32,
    /// Available `n<id>_<look>.ned` look numbers.
    pub looks: Vec<u32>,
    /// Index into `looks` currently displayed.
    pub selected: usize,
}

/// Whether the stage camera follows automatic initial framing or stays under user control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum CameraControl {
    /// No user camera action yet; late scroll-collision bounds may re-frame the stage.
    #[default]
    Auto,
    /// The user moved or framed the camera; automatic ground arrival must not overwrite it.
    User,
}

/// Whether the stage's combined mesh matches the built files or needs a rebuild.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum CombineState {
    /// Combined mesh matches the built files and showing flags.
    #[default]
    Clean,
    /// Built files arrived while shown layers are building; debounce intermediate combines.
    Debounced,
    /// Explicit showing change, ground arrival, or initial plan; combine as soon as idle.
    Immediate,
}

/// A stage (or NPC/enemy preview) chosen, drawn in the 3D tab.
pub struct StageView {
    /// Stable identifier for this stage selection.
    pub stage_id: u64,
    /// What it draws, each file's scene as it is built.
    pub plan: StagePlan,
    /// The layers and the layout shown.
    pub showing: Showing,
    /// Choices for the combo box (stage layouts, NPC looks, or enemy spawn montages).
    pub layouts: Choices,
    /// The mesh of the places shown, once combined, or why there is none.
    pub mesh: Option<Result<Arc<Mesh>, String>>,
    /// Instanced stage representation used by the GPU viewport (`None` for previews).
    pub instanced: Option<Arc<InstancedStage>>,
    /// Underlying stage dependency tree retained for on-demand layout loading.
    pub(super) stage_tree: Option<StageTree>,
    /// Whether deferred layouts are currently being resolved on a worker.
    pub layouts_loading: bool,
    /// The camera the 3D tab looks at it through.
    pub orbit: Option<Orbit>,
    /// The place picked in the view, by its place in the plan's places.
    pub picked: Option<usize>,
    /// The layers whose files are asked for.
    pub(super) asked: BTreeSet<Layer>,
    /// Whether a file was built, or the showing changed, since the mesh was combined.
    pub(super) combine: CombineState,
    /// Whether a job combines or builds the mesh.
    pub(super) combining: bool,
    /// When the last `combine_stage` job was dispatched.
    pub(super) last_combine: Option<Instant>,
    /// Whether the camera framed the stage's ground, its scroll collision built.
    pub(super) grounded: bool,
    /// Whether the user has manually moved or framed the camera.
    pub(super) camera_control: CameraControl,
}

impl StageView {
    /// Marks the stage camera as user-controlled so late scroll-collision framing does not
    /// overwrite [`Self::orbit`].
    pub fn take_camera_control(&mut self) {
        self.camera_control = CameraControl::User;
    }

    /// Whether the user has manually moved or framed [`Self::orbit`].
    pub fn is_user_controlled(&self) -> bool {
        self.camera_control == CameraControl::User
    }
}

/// The Objects pane's state.
#[derive(Default)]
pub struct Game {
    /// The client's game objects, once read.
    pub catalogue: Option<Arc<Catalogue>>,
    /// The kind listed.
    pub kind: Option<Kind>,
    /// The search over the kind's objects.
    pub query: String,
    /// The objects listed, by their place in the catalogue, and the kind and search they are
    /// for.
    listed: Option<(Kind, String, Arc<Vec<usize>>)>,
    /// The object chosen, by its place in the catalogue.
    pub chosen: Option<usize>,
    /// Keyboard highlight in the list, by its place in the catalogue.
    pub cursor: Option<usize>,
    pub(super) choice: u64,
    /// Its files, once found, or why they are not.
    pub files: Option<Result<Files, String>>,
    /// The stage (or NPC/enemy 3D preview) chosen.
    pub stage: Option<StageView>,
    /// Why the stage/preview chosen is not drawn, where it is not.
    pub stage_refused: Option<String>,
    /// Which kind of 3D preview [`Self::stage`] holds.
    pub preview_kind: PreviewKind,
    /// Active NPC look choices when [`Kind::Npc`] is chosen.
    pub npc: Option<NpcPreview>,
    /// Selected spawn montage index when [`Kind::Enemy`] is chosen.
    pub enemy_montage: usize,
    /// Selected erosion state (`Idle` or `Active`) when [`Kind::Enemy`] is chosen.
    pub enemy_erosion: enemy::ErosionState,
    /// Include stage geometry when exporting a chosen [`Kind::Event`].
    pub event_stage: bool,
    /// Decode audio cues to WAV files when exporting a chosen [`Kind::Event`].
    pub event_audio: bool,
    /// Linked `.mod` entries `(label, tree_entry)` when [`Kind::Equipment`] is chosen.
    pub equipment_models: Vec<(String, usize)>,
    /// Index into `equipment_models` currently previewed.
    pub equipment_selected: usize,
    /// What the 3D tab shows.
    pub viewing: Viewing,
    /// The map chosen.
    pub map: Option<super::map::MapView>,
    /// Why the map chosen is not drawn, where it is not.
    pub map_refused: Option<String>,
    /// What the 2D tab shows.
    pub flat: super::map::Flat,
    /// Decoded item icon thumbnails cached by `icon_no` (`None` when absent or unreadable).
    pub item_icons: BTreeMap<u16, Option<Arc<crate::picture::Rgba>>>,
    /// Icon numbers currently queued/decoding in the background.
    pub(super) item_icons_pending: BTreeSet<u16>,
}

impl Game {
    /// The kind listed: the one picked, else the first.
    pub fn kind(&self) -> Kind {
        self.kind.unwrap_or(Kind::Stage)
    }

    /// The objects of the kind listed that the search keeps, by their place in the
    /// catalogue.
    pub fn listed(&mut self) -> Arc<Vec<usize>> {
        let kind = self.kind();
        let Some(catalogue) = &self.catalogue else {
            return Arc::default();
        };
        if let Some((for_kind, for_query, listed)) = &self.listed
            && *for_kind == kind
            && *for_query == self.query
        {
            return Arc::clone(listed);
        }
        let query = self.query.to_lowercase();
        let listed: Vec<usize> = catalogue
            .objects
            .iter()
            .enumerate()
            .filter(|(_, object)| object.kind == kind && object.matches(&query))
            .map(|(at, _)| at)
            .collect();
        let listed = Arc::new(listed);
        self.listed = Some((kind, self.query.clone(), Arc::clone(&listed)));
        listed
    }

    /// The stage (or NPC/enemy preview) drawn whole in the 3D tab, `None` when the tab shows
    /// the file selected instead.
    pub fn stage_shown(&self) -> Option<&StageView> {
        (self.viewing == Viewing::Stage)
            .then_some(self.stage.as_ref())
            .flatten()
    }
}

impl State {
    /// Whether a background custom-screen raster job is currently queued or running.
    pub fn is_rastering_screen(&self) -> bool {
        !self.client_cancel.is_cancelled() && self.screen_rastering.load(Ordering::Acquire) > 0
    }

    /// Runs a cancellable custom-screen raster job off the UI thread, tracking active status and
    /// requesting a repaint on completion when not cancelled.
    pub(crate) fn spawn_screen_raster(
        &self,
        cancel: CancelToken,
        job: impl FnOnce() + Send + 'static,
    ) {
        let client_cancel = self.client_cancel.clone();
        let repaint = Arc::clone(&self.repaint);
        let counter = Arc::clone(&self.screen_rastering);
        counter.fetch_add(1, Ordering::AcqRel);
        (self.spawn)(Box::new(move || {
            struct CounterGuard(Arc<AtomicUsize>);
            impl Drop for CounterGuard {
                fn drop(&mut self) {
                    self.0.fetch_sub(1, Ordering::AcqRel);
                }
            }
            let _guard = CounterGuard(counter);
            if client_cancel.is_cancelled() || cancel.is_cancelled() {
                return;
            }
            job();
            if !client_cancel.is_cancelled() && !cancel.is_cancelled() {
                repaint();
            }
        }));
    }

    /// Reads the client's game objects on a worker.
    pub(super) fn read_catalogue(&mut self) {
        let (Some(records), tree) = (self.records.clone(), Arc::clone(&self.tree)) else {
            return;
        };
        self.game = Game::default();
        let generation = self.generation;
        self.run(move |sender| {
            let catalogue = objects::catalogue(&records, &tree);
            let _ = sender.send(Message::Catalogue(generation, Box::new(catalogue)));
        });
    }

    /// Selects the object `at` of [`Game::catalogue`] and starts finding its files and planning
    /// its view.
    pub fn choose(&mut self, at: usize) {
        let (Some(records), Some(catalogue)) = (self.records.clone(), self.game.catalogue.clone())
        else {
            return;
        };
        let Some(object) = catalogue.objects.get(at).cloned() else {
            return;
        };
        self.game.choice += 1;
        self.game.chosen = Some(at);
        self.game.cursor = Some(at);
        self.game.files = None;
        self.game.stage = None;
        self.game.stage_refused = None;
        self.game.map = None;
        self.game.map_refused = None;
        self.game.npc = None;
        self.game.enemy_montage = 0;
        self.game.enemy_erosion = enemy::ErosionState::Idle;
        self.game.equipment_models.clear();
        self.game.equipment_selected = 0;
        self.game.preview_kind = match object.kind {
            Kind::Npc => PreviewKind::Npc,
            Kind::Enemy => PreviewKind::Enemy,
            Kind::Equipment => PreviewKind::Equipment,
            _ => PreviewKind::Stage,
        };
        let choice = self.game.choice;
        let tree = Arc::clone(&self.tree);
        if object.kind == Kind::Map {
            let stages = catalogue
                .map_stages
                .get(&object.id)
                .cloned()
                .unwrap_or_default();
            self.plan_map(object.id, stages);
            return;
        }
        if object.kind == Kind::Npc {
            self.choose_npc(records, tree, choice, &object);
            return;
        }
        if object.kind == Kind::Enemy {
            self.choose_enemy(records, tree, choice, &object);
            return;
        }
        if object.kind == Kind::Equipment {
            self.choose_equipment(records, tree, choice, &object);
            return;
        }
        if object.kind == Kind::Audio {
            self.choose_audio(records, tree, choice, &object);
            return;
        }
        if object.kind != Kind::Stage {
            self.game.viewing = Viewing::File;
            self.run(move |sender| {
                let found = objects::files(&records, &tree, &object);
                let _ = sender.send(Message::ObjectFiles(choice, found));
            });
            return;
        }
        self.game.viewing = Viewing::Stage;
        self.choose_stage(&object, choice);
    }

    fn choose_npc(
        &mut self,
        records: Records,
        tree: Arc<crate::tree::Tree>,
        choice: u64,
        object: &objects::Object,
    ) {
        let Ok(npc_id) = object.id.parse::<u32>() else {
            self.game.viewing = Viewing::File;
            self.game.stage_refused = Some(format!("{}: not an NPC's numeric id", object.id));
            return;
        };
        let looks = npc::looks(&records.index, npc_id);
        let first_look = looks.first().copied();
        if looks.is_empty() {
            self.game.viewing = Viewing::File;
        } else {
            self.game.npc = Some(NpcPreview {
                id: npc_id,
                looks,
                selected: 0,
            });
            self.game.viewing = Viewing::Stage;
        }
        let id = object.id.clone();
        self.run(move |sender| {
            let files_res = objects::npc_files(&records, &tree, &id, first_look);
            match files_res {
                Ok((looks, look, files)) => {
                    let _ = sender.send(Message::ObjectFiles(choice, Ok(files)));
                    let labels: Vec<String> = looks
                        .iter()
                        .map(|n| format!("n{npc_id:04}_{n:02}.ned"))
                        .collect();
                    let plan = stage_scene::preview_plan(
                        npc_id,
                        format!("n{npc_id:04}_{look:02}"),
                        labels,
                        Vec::new(),
                        format!("look n{npc_id:04}_{look:02}"),
                    );
                    let _ = sender.send(Message::StagePlanned(choice, Ok(Box::new(plan))));
                    let mesh = build_npc_mesh(&records, npc_id, look).map(Arc::new);
                    let _ = sender.send(Message::StageMesh(choice, mesh));
                }
                Err(why) => {
                    let _ = sender.send(Message::ObjectFiles(choice, Err(why.clone())));
                    let _ = sender.send(Message::StagePlanned(choice, Err(why)));
                }
            }
        });
    }

    fn choose_enemy(
        &mut self,
        records: Records,
        tree: Arc<crate::tree::Tree>,
        choice: u64,
        object: &objects::Object,
    ) {
        let Some(enemy_id) = object
            .id
            .strip_prefix("0x")
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        else {
            self.game.viewing = Viewing::File;
            self.game.stage_refused = Some(format!("{}: not an enemy's id", object.id));
            return;
        };
        self.game.viewing = Viewing::Stage;
        let object = object.clone();
        self.run(move |sender| {
            let files_res = objects::files(&records, &tree, &object);
            let _ = sender.send(Message::ObjectFiles(choice, files_res));
            let inspect = enemy::inspect(
                &records.index,
                records.source.as_ref(),
                &records.cipher,
                Layout::Pc,
                enemy_id,
            );
            match inspect {
                Ok(summary) => {
                    let labels: Vec<String> = (0..summary.spawn_count)
                        .map(|m| format!("Montage {m}"))
                        .collect();
                    let plan = stage_scene::preview_plan(
                        enemy_id,
                        format!("em{enemy_id:06x}"),
                        labels,
                        vec![format!(
                            "spawn montages: {} (table present: {})",
                            summary.spawn_count, summary.has_montage
                        )],
                        format!(
                            "{} motion lists, {} motions",
                            summary.motion_lists, summary.motions
                        ),
                    );
                    let _ = sender.send(Message::StagePlanned(choice, Ok(Box::new(plan))));
                    let mesh = build_enemy_mesh_with_erosion(
                        &records,
                        enemy_id,
                        0,
                        enemy::ErosionState::Idle,
                    )
                    .map(Arc::new);
                    let _ = sender.send(Message::StageMesh(choice, mesh));
                }
                Err(why) => {
                    let _ = sender.send(Message::StagePlanned(choice, Err(why.0)));
                }
            }
        });
    }

    /// Switches the chosen NPC to look index `at` and rebuilds its file tree and 3D preview.
    pub fn select_npc_look(&mut self, at: usize) {
        let (Some(records), Some(npc_state)) = (self.records.clone(), self.game.npc.as_mut())
        else {
            return;
        };
        let Some(&look) = npc_state.looks.get(at) else {
            return;
        };
        let npc_id = npc_state.id;
        npc_state.selected = at;
        self.game.choice += 1;
        let choice = self.game.choice;
        self.game.files = None;
        self.game.stage_refused = None;
        self.game.viewing = Viewing::Stage;
        if let Some(stage) = &mut self.game.stage {
            stage.mesh = None;
            stage.orbit = None;
            stage.camera_control = CameraControl::Auto;
            stage.combining = true;
            stage.plan.own = format!("n{npc_id:04}_{look:02}");
            stage.plan.completeness = format!("look n{npc_id:04}_{look:02}");
        }
        let tree = Arc::clone(&self.tree);
        self.run(move |sender| {
            let files = objects::npc_files(&records, &tree, &npc_id.to_string(), Some(look))
                .map(|(_, _, f)| f);
            let _ = sender.send(Message::ObjectFiles(choice, files));
            let mesh = build_npc_mesh(&records, npc_id, look).map(Arc::new);
            let _ = sender.send(Message::StageMesh(choice, mesh));
        });
    }

    /// Switches the chosen enemy to spawn montage `at` and rebuilds its 3D preview.
    pub fn select_enemy_montage(&mut self, at: usize) {
        let Some(records) = self.records.clone() else {
            return;
        };
        let Some(stage) = &mut self.game.stage else {
            return;
        };
        let enemy_id = stage.plan.number;
        let Ok(montage) = u32::try_from(at) else {
            return;
        };
        self.game.enemy_montage = at;
        let erosion = self.game.enemy_erosion;
        self.game.choice += 1;
        let choice = self.game.choice;
        self.game.stage_refused = None;
        self.game.viewing = Viewing::Stage;
        stage.mesh = None;
        stage.orbit = None;
        stage.camera_control = CameraControl::Auto;
        stage.combining = true;
        self.run(move |sender| {
            let mesh =
                build_enemy_mesh_with_erosion(&records, enemy_id, montage, erosion).map(Arc::new);
            let _ = sender.send(Message::StageMesh(choice, mesh));
        });
    }

    /// Switches the chosen enemy to `erosion` state and rebuilds its 3D preview.
    pub fn select_enemy_erosion(&mut self, erosion: enemy::ErosionState) {
        if self.game.enemy_erosion == erosion {
            return;
        }
        self.game.enemy_erosion = erosion;
        let Some(records) = self.records.clone() else {
            return;
        };
        let Some(stage) = &mut self.game.stage else {
            return;
        };
        let enemy_id = stage.plan.number;
        let montage = u32::try_from(self.game.enemy_montage).unwrap_or(0);
        self.game.choice += 1;
        let choice = self.game.choice;
        self.game.stage_refused = None;
        self.game.viewing = Viewing::Stage;
        stage.mesh = None;
        stage.orbit = None;
        stage.camera_control = CameraControl::Auto;
        stage.combining = true;
        self.run(move |sender| {
            let mesh =
                build_enemy_mesh_with_erosion(&records, enemy_id, montage, erosion).map(Arc::new);
            let _ = sender.send(Message::StageMesh(choice, mesh));
        });
    }

    fn choose_equipment(
        &mut self,
        records: Records,
        tree: Arc<crate::tree::Tree>,
        choice: u64,
        object: &objects::Object,
    ) {
        let models = objects::equipment_models(&records, &tree, &object.id);
        let first = models.first().cloned();
        if models.is_empty() {
            self.game.viewing = Viewing::File;
        } else {
            self.game.equipment_models.clone_from(&models);
            self.game.viewing = Viewing::Stage;
        }
        let object = object.clone();
        self.run(move |sender| {
            let files_res = objects::files(&records, &tree, &object);
            let _ = sender.send(Message::ObjectFiles(choice, files_res));
            if let Some((_, first_idx)) = first {
                let labels: Vec<String> = models.iter().map(|(l, _)| l.clone()).collect();
                let item_id = object.id.parse::<u32>().unwrap_or(0);
                let plan = stage_scene::preview_plan(
                    item_id,
                    format!("equip_{}", object.id),
                    labels,
                    Vec::new(),
                    format!("equipment {}", object.id),
                );
                let _ = sender.send(Message::StagePlanned(choice, Ok(Box::new(plan))));
                let mesh = build_entry_mesh(&records, &tree, first_idx).map(Arc::new);
                let _ = sender.send(Message::StageMesh(choice, mesh));
            }
        });
    }

    /// Switches the chosen equipment to linked model index `at` and rebuilds its 3D preview.
    pub fn select_equipment_model(&mut self, at: usize) {
        let (Some(records), Some((_, entry_idx))) = (
            self.records.clone(),
            self.game.equipment_models.get(at).cloned(),
        ) else {
            return;
        };
        let Some(stage) = &mut self.game.stage else {
            return;
        };
        self.game.equipment_selected = at;
        self.game.choice += 1;
        let choice = self.game.choice;
        self.game.stage_refused = None;
        self.game.viewing = Viewing::Stage;
        stage.mesh = None;
        stage.orbit = None;
        stage.camera_control = CameraControl::Auto;
        stage.combining = true;
        let tree = Arc::clone(&self.tree);
        self.run(move |sender| {
            let mesh = build_entry_mesh(&records, &tree, entry_idx).map(Arc::new);
            let _ = sender.send(Message::StageMesh(choice, mesh));
        });
    }

    fn choose_audio(
        &mut self,
        records: Records,
        tree: Arc<crate::tree::Tree>,
        choice: u64,
        object: &objects::Object,
    ) {
        self.game.viewing = Viewing::File;
        let first_sound = objects::first_audio_entry(&tree, &object.id);
        let object = object.clone();
        self.run(move |sender| {
            let found = objects::files(&records, &tree, &object);
            let _ = sender.send(Message::ObjectFiles(choice, found));
        });
        if let Some(entry_idx) = first_sound {
            self.select(entry_idx);
        }
    }

    /// Switches the Objects pane to the first object matching `(kind, id)` and selects it.
    pub fn jump_to(&mut self, kind: Kind, id: &str) {
        let Some(catalogue) = &self.game.catalogue else {
            return;
        };
        let Some(at) = catalogue
            .objects
            .iter()
            .position(|obj| obj.kind == kind && obj.id == id)
        else {
            return;
        };
        self.game.kind = Some(kind);
        self.game.query.clear();
        self.choose(at);
    }

    /// Shows the stage/preview chosen in the 3D tab again, in place of the file selected.
    pub fn view_stage(&mut self) {
        if self.game.stage.is_some() {
            self.game.viewing = Viewing::Stage;
        }
    }

    /// Picks the place `at` of the stage's places.
    pub fn pick_place(&mut self, at: Option<usize>) {
        if let Some(stage) = &mut self.game.stage {
            stage.picked = at;
        }
    }

    /// Takes in a message of the Objects pane; whether it was one.
    pub(super) fn take_game(&mut self, message: Message) -> Option<Message> {
        match message {
            Message::Catalogue(generation, catalogue) => {
                if generation == self.generation {
                    self.game.catalogue = Some(Arc::new(*catalogue));
                }
            }
            Message::ObjectFiles(choice, files) => {
                if choice == self.game.choice {
                    self.game.files = Some(files);
                }
            }
            Message::StagePlanned(choice, plan) => {
                if choice == self.game.choice {
                    self.planned_with(plan, None);
                }
            }
            Message::StageTreePlanned(choice, result) => {
                if choice == self.game.choice {
                    self.planned_stage(result);
                }
            }
            Message::StageLayoutsLoaded(choice, result) => {
                if choice == self.game.choice {
                    self.layouts_loaded(result);
                }
            }
            Message::StageBuilt(choice, file, scene) => {
                if choice == self.game.choice
                    && let Some(stage) = &mut self.game.stage
                    && let Some(found) = stage.plan.files.get_mut(file)
                {
                    let is_ground = found.layer == Layer::ScrollCollision;
                    found.set_built(scene);
                    if is_ground {
                        stage.combine = CombineState::Immediate;
                    } else if stage.combine == CombineState::Clean {
                        stage.combine = CombineState::Debounced;
                    }
                }
            }
            Message::StageInstanced(choice, result) => {
                if choice == self.game.choice {
                    self.take_instanced_stage(result);
                }
            }
            Message::StageMesh(choice, mesh) => self.stage_mesh_loaded(choice, mesh),
            Message::ItemIcon(generation, icon_no, rgba) => {
                if generation == self.generation {
                    self.game.item_icons_pending.remove(&icon_no);
                    self.game.item_icons.insert(icon_no, rgba);
                }
            }
            other => return Some(other),
        }
        None
    }

    fn stage_mesh_loaded(&mut self, choice: u64, mesh: Result<Arc<super::Mesh>, String>) {
        if choice != self.game.choice {
            return;
        }
        let Some(stage) = &mut self.game.stage else {
            return;
        };
        stage.combining = false;
        let grounded = stage_scene::ground(&stage.plan).is_some();
        if let Ok(mesh) = &mesh {
            if stage.orbit.is_none()
                || (grounded && !stage.grounded && stage.camera_control == CameraControl::Auto)
            {
                stage.orbit = Some(Orbit::fitting(mesh.framing()));
            }
            if grounded {
                stage.grounded = true;
            }
        }
        stage.mesh = Some(mesh);
        self.material_variant = None;
    }

    /// Builds the files of each layer shown whose files are not asked for yet, and the scroll
    /// collision's for the ground the camera frames, a layer at a time, each file sent as it
    /// is built.
    pub(super) fn build_layers(&mut self) {
        let Some(records) = self.records.clone() else {
            return;
        };
        let Some(stage) = &mut self.game.stage else {
            return;
        };
        let jobs = stage_scene::pending_layer_files(&stage.plan, &stage.showing, &mut stage.asked);
        let own = stage.plan.own.clone();
        let choice = self.game.choice;
        let cancel = self.client_cancel.clone();
        let repaint = Arc::clone(&self.repaint);
        for files in jobs {
            let (records, own, cancel, repaint) = (
                records.clone(),
                own.clone(),
                cancel.clone(),
                Arc::clone(&repaint),
            );
            self.run(move |sender| {
                stage_scene::build_batch(
                    &files,
                    &records,
                    &own,
                    &|| cancel.is_cancelled(),
                    &|at, built| {
                        let _ = sender.send(Message::StageBuilt(choice, at, built));
                    },
                    &|| repaint(),
                );
            });
        }
    }
}
