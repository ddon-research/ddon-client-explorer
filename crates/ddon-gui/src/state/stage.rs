//! Stage-specific background planning, on-demand layout loading, and `O(instances)` visibility
//! updates for [`Game`](super::Game) and [`StageView`](super::StageView).

use super::game::{PreviewKind, STAGE_COMBINE_INTERVAL};
use super::{Message, State};
use crate::content::Records;
use crate::model3d::{self, Mesh};
use crate::objects::{self, Files};
use crate::orbit::Orbit;
use crate::pick::Choices;
use crate::stage_scene::{
    self, InstancedStage, SectorFilter, Showing, StageLayoutsState, StagePlan, StagePlanMeta,
};
use ddon_client::index::{StageLayouts, StageTree, stage_layout_count};
use ddon_export::stage::{Layer, StageSector};
use ddon_render::plan::SceneLight;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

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
#[expect(
    clippy::struct_excessive_bools,
    reason = "stage view independently tracks loading, combining, framing, and zone bounds toggles"
)]
pub struct StageView {
    /// Stable identifier for this stage selection.
    pub stage_id: u64,
    /// What it draws, each file's scene as it is built.
    pub plan: StagePlan,
    /// The layers and the layout shown.
    pub showing: Showing,
    /// Choices for the combo box (stage layouts, NPC looks, or enemy spawn montages).
    pub layouts: Choices,
    /// Sibling sector archives discovered alongside the stage's own archive.
    pub sectors: Vec<StageSector>,
    /// Combo-box choices for sector loading (`Base stage only`, `All sectors`, `Sector NN`).
    pub sector_choices: Choices,
    /// Active sector filter controlling which sector files are built and drawn.
    pub sector_filter: SectorFilter,
    /// Stage lights extracted from light and effect schedulers (metres).
    pub lights: Vec<SceneLight>,
    /// Count of skipped auxiliary non-geometry entries (`OmResource`, non-model units, etc.).
    pub auxiliary_count: usize,
    /// Count of skipped deferred gameplay/actor entries (`npc`, `enemy`, `quest flag`).
    pub deferred_count: usize,
    /// Details for skipped auxiliary non-geometry entries.
    pub auxiliary_lines: Vec<String>,
    /// Details for skipped deferred gameplay/actor entries.
    pub deferred_lines: Vec<String>,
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
    /// File indices in `plan.files` whose build has been queued.
    pub(super) asked: BTreeSet<usize>,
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
    /// Whether the `rZone` wireframe overlay is drawn over the stage 3D view.
    pub show_zone_bounds: bool,
    /// Cached `rZone` wireframe overlay built from the stage's `.zon` files.
    pub zone_overlay: Option<Arc<ddon_render::WireOverlay>>,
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

    /// Selected index into [`Self::sector_choices`] matching [`Self::sector_filter`].
    #[must_use]
    pub fn sector_choice_index(&self) -> usize {
        match self.sector_filter {
            SectorFilter::BaseOnly => 0,
            SectorFilter::All => 1,
            SectorFilter::One(idx) => self
                .sectors
                .iter()
                .position(|s| s.index == idx)
                .map_or(0, |pos| pos + 2),
        }
    }

    /// Maps an index in [`Self::sector_choices`] back to a [`SectorFilter`].
    #[must_use]
    pub fn sector_filter_for_choice(&self, at: usize) -> Option<SectorFilter> {
        match at {
            0 => Some(SectorFilter::BaseOnly),
            1 => Some(SectorFilter::All),
            n => self.sectors.get(n - 2).map(|s| SectorFilter::One(s.index)),
        }
    }

    /// Human-readable summary when `0` geometry parts are missing and auxiliary/deferred entries exist.
    #[must_use]
    pub fn zero_missing_summary(&self) -> Option<String> {
        if !self.plan.lines.is_empty() || (self.auxiliary_count == 0 && self.deferred_count == 0) {
            return None;
        }
        Some(match (self.auxiliary_count, self.deferred_count) {
            (a, 0) => format!("0 parts missing ({a} auxiliary non-geometry entries)"),
            (0, d) => format!("0 parts missing ({d} deferred entries)"),
            (a, d) => format!("0 parts missing ({a} auxiliary non-geometry entries, {d} deferred)"),
        })
    }

    /// Lazily builds the `rZone` wireframe overlay from the stage's dependency tree.
    pub fn ensure_zone_overlay(&mut self, records: &Records) {
        if self.zone_overlay.is_some() {
            return;
        }
        let zones =
            stage_scene::load_stage_zones(records, &self.plan.own, self.stage_tree.as_ref());
        let overlay = stage_scene::build_zone_wire_overlay(&zones, ddon_render::WireDepth::Tested);
        self.zone_overlay = Some(Arc::new(overlay));
    }
}

/// Stages with more than this many layout files defer layout parsing until requested.
pub(super) const HEAVY_STAGE_LAYOUT_THRESHOLD: usize = 16;

/// Planned stage result bundled with Wave 14 metadata and its dependency tree.
pub struct StageTreeBundle {
    /// Planned stage files, places, and missing-part lines.
    pub plan: Box<StagePlan>,
    /// Discovered sectors, lights, and auxiliary/deferred skip details.
    pub meta: StagePlanMeta,
    /// Stage dependency tree retained for on-demand layout loading.
    pub stage_tree: Box<StageTree>,
}

/// Resolved stage layouts and updated file tree returned from an on-demand layout load job.
pub struct StageLayoutBundle {
    /// Updated stage plan including newly resolved layout placements.
    pub plan: Box<StagePlan>,
    /// Updated Wave 14 metadata including layout auxiliary/deferred counts.
    pub meta: StagePlanMeta,
    /// Expanded stage dependency tree including loaded layout archives.
    pub stage_tree: Box<StageTree>,
    /// Rebuilt stage file catalogue entries covering the loaded layout archives.
    pub files: Files,
}

impl State {
    pub(super) fn choose_stage(&mut self, object: &objects::Object, choice: u64) {
        let (Some(records), tree) = (self.records.clone(), Arc::clone(&self.tree)) else {
            return;
        };
        let id = object.id.clone();
        self.run(move |sender| {
            let effect = model3d::effect(&records).ok();
            match stage_scene::plan_detailed(
                &records,
                &tree,
                effect.as_ref(),
                &id,
                StageLayouts::Skip,
            ) {
                Ok((mut plan, mut meta, _, mut stage_tree)) => {
                    let count = stage_layout_count(&records.index, &stage_tree.own);
                    if count > 0
                        && count <= HEAVY_STAGE_LAYOUT_THRESHOLD
                        && let Ok((_, loaded_meta)) = stage_scene::load_layouts_detailed(
                            &records,
                            &tree,
                            effect.as_ref(),
                            &mut stage_tree,
                            &mut plan,
                        )
                    {
                        meta = loaded_meta;
                    }
                    let summary_files =
                        objects::stage_files_from_tree(&records, &tree, &stage_tree);
                    let _ = sender.send(Message::ObjectFiles(choice, Ok(summary_files)));
                    let _ = sender.send(Message::StageTreePlanned(
                        choice,
                        Ok(StageTreeBundle {
                            plan: Box::new(plan),
                            meta,
                            stage_tree: Box::new(stage_tree),
                        }),
                    ));
                }
                Err(why) => {
                    let _ = sender.send(Message::ObjectFiles(choice, Err(why.clone())));
                    let _ = sender.send(Message::StageTreePlanned(choice, Err(why)));
                }
            }
        });
    }

    /// Loads deferred stage layout placement archives (`lot`) on demand for the active stage.
    pub fn load_stage_layouts(&mut self) {
        let (Some(records), Some(stage)) = (self.records.clone(), self.game.stage.as_mut()) else {
            return;
        };
        if stage.layouts_loading
            || !matches!(stage.plan.layouts_state, StageLayoutsState::Deferred { .. })
        {
            return;
        }
        let Some(mut stage_tree) = stage.stage_tree.clone() else {
            return;
        };
        stage.layouts_loading = true;
        let mut plan = stage.plan.clone();
        let tree = Arc::clone(&self.tree);
        let choice = self.game.choice;
        self.run(move |sender| {
            let effect = model3d::effect(&records).ok();
            match stage_scene::load_layouts_detailed(
                &records,
                &tree,
                effect.as_ref(),
                &mut stage_tree,
                &mut plan,
            ) {
                Ok((_, meta)) => {
                    let files = objects::stage_files_from_tree(&records, &tree, &stage_tree);
                    let _ = sender.send(Message::StageLayoutsLoaded(
                        choice,
                        Ok(StageLayoutBundle {
                            plan: Box::new(plan),
                            meta,
                            stage_tree: Box::new(stage_tree),
                            files,
                        }),
                    ));
                }
                Err(why) => {
                    let _ = sender.send(Message::StageLayoutsLoaded(choice, Err(why)));
                }
            }
        });
    }

    /// Switches which sibling sector archives are built and displayed for the active stage.
    pub fn show_stage_sectors(&mut self, filter: SectorFilter) {
        let Some(stage) = &mut self.game.stage else {
            return;
        };
        if stage.sector_filter == filter {
            return;
        }
        stage.sector_filter = filter;
        stage.picked = None;
        stage.combine = CombineState::Immediate;
        self.build_layers();
    }

    /// Shows the layer `layer` of the stage, or hides it, updating instanced visibility in
    /// `O(instances)` without rebuilding geometry buffers.
    pub fn show_layer(&mut self, layer: Layer, shown: bool) {
        let Some(stage) = &mut self.game.stage else {
            return;
        };
        if shown {
            stage.showing.layers.insert(layer);
        } else {
            stage.showing.layers.remove(&layer);
        }
        stage.picked = None;
        let needs_layouts = shown
            && matches!(layer, Layer::Objects | Layer::ObjectCollision)
            && matches!(stage.plan.layouts_state, StageLayoutsState::Deferred { .. });
        if let Some(inst) = stage.instanced.as_mut() {
            let updated = Arc::make_mut(inst);
            stage.mesh = Some(updated.set_showing(&stage.showing).map(|mut mesh| {
                mesh.scene.lights.clone_from(&stage.lights);
                Arc::new(mesh)
            }));
        } else {
            stage.combine = CombineState::Immediate;
        }
        if needs_layouts {
            self.load_stage_layouts();
        } else {
            self.build_layers();
        }
    }

    /// Draws only the objects of the layout picked `at` (0 for every layout) in `O(instances)`.
    pub fn show_layout(&mut self, at: usize) {
        let Some(stage) = &mut self.game.stage else {
            return;
        };
        stage.showing.layout = at
            .checked_sub(1)
            .and_then(|layout| stage.plan.layouts.get(layout).cloned());
        stage.picked = None;
        if let Some(inst) = stage.instanced.as_mut() {
            let updated = Arc::make_mut(inst);
            stage.mesh = Some(updated.set_showing(&stage.showing).map(|mut mesh| {
                mesh.scene.lights.clone_from(&stage.lights);
                Arc::new(mesh)
            }));
        } else {
            stage.combine = CombineState::Immediate;
        }
    }

    pub(super) fn planned_stage(&mut self, result: Result<StageTreeBundle, String>) {
        match result {
            Ok(bundle) => {
                self.planned_with(Ok(bundle.plan), Some(bundle.meta), Some(*bundle.stage_tree));
            }
            Err(why) => {
                self.planned_with(Err(why), None, None);
            }
        }
    }

    pub(super) fn layouts_loaded(&mut self, result: Result<StageLayoutBundle, String>) {
        let Some(stage) = &mut self.game.stage else {
            return;
        };
        stage.layouts_loading = false;
        match result {
            Ok(StageLayoutBundle {
                plan,
                meta,
                stage_tree,
                files,
            }) => {
                self.game.files = Some(Ok(files));
                let mut labels = vec!["every layout".to_owned()];
                labels.extend(plan.layouts.iter().cloned());
                stage.layouts = Choices::new(labels);
                stage.plan = *plan;
                stage.lights = meta.lights;
                stage.auxiliary_count = meta.auxiliary_count;
                stage.deferred_count = meta.deferred_count;
                stage.auxiliary_lines = meta.auxiliary_lines;
                stage.deferred_lines = meta.deferred_lines;
                stage.stage_tree = Some(*stage_tree);
                stage.picked = None;
                stage.showing.layers.insert(Layer::Objects);
                stage.asked.clear();
                stage.combine = CombineState::Immediate;
                self.build_layers();
            }
            Err(why) => {
                self.game.stage_refused = Some(why);
            }
        }
    }

    pub(super) fn planned_with(
        &mut self,
        plan: Result<Box<StagePlan>, String>,
        meta: Option<StagePlanMeta>,
        stage_tree: Option<StageTree>,
    ) {
        let plan = match plan {
            Ok(plan) => *plan,
            Err(why) => {
                self.game.stage_refused = Some(why);
                return;
            }
        };
        let meta = meta.unwrap_or_default();
        let mut showing = Showing::default();
        if matches!(plan.layouts_state, StageLayoutsState::Deferred { .. }) {
            showing.layers.remove(&Layer::Objects);
        }
        let (layouts, combine, combining) = match self.game.preview_kind {
            PreviewKind::Stage => {
                let mut labels = vec!["every layout".to_owned()];
                labels.extend(plan.layouts.iter().cloned());
                (Choices::new(labels), CombineState::Immediate, false)
            }
            PreviewKind::Npc | PreviewKind::Enemy | PreviewKind::Equipment => (
                Choices::new(plan.layouts.clone()),
                CombineState::Clean,
                true,
            ),
        };
        let sector_choices = build_sector_choices(&meta.sectors);
        let stage_id = self.game.choice;
        self.game.stage = Some(StageView {
            stage_id,
            plan,
            showing,
            layouts,
            sectors: meta.sectors,
            sector_choices,
            sector_filter: SectorFilter::BaseOnly,
            lights: meta.lights,
            auxiliary_count: meta.auxiliary_count,
            deferred_count: meta.deferred_count,
            auxiliary_lines: meta.auxiliary_lines,
            deferred_lines: meta.deferred_lines,
            mesh: None,
            instanced: None,
            stage_tree,
            layouts_loading: false,
            orbit: None,
            picked: None,
            asked: BTreeSet::new(),
            combine,
            combining,
            last_combine: None,
            grounded: false,
            camera_control: CameraControl::Auto,
            show_zone_bounds: false,
            zone_overlay: None,
        });
        if self.game.preview_kind == PreviewKind::Stage {
            self.build_layers();
        }
    }

    pub(super) fn take_instanced_stage(
        &mut self,
        result: Result<(Arc<crate::model3d::Mesh>, Arc<InstancedStage>), String>,
    ) {
        let Some(stage) = &mut self.game.stage else {
            return;
        };
        stage.combining = false;
        let grounded = stage_scene::ground(&stage.plan).is_some();
        match result {
            Ok((mesh, instanced)) => {
                if stage.orbit.is_none()
                    || (grounded && !stage.grounded && stage.camera_control == CameraControl::Auto)
                {
                    stage.orbit = Some(Orbit::fitting(mesh.framing()));
                }
                if grounded {
                    stage.grounded = true;
                }
                stage.instanced = Some(instanced);
                stage.mesh = Some(Ok(mesh));
            }
            Err(why) => {
                stage.instanced = None;
                stage.mesh = Some(Err(why));
            }
        }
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
        let jobs = stage_scene::pending_layer_files(
            &stage.plan,
            &stage.showing,
            stage.sector_filter,
            &mut stage.asked,
        );
        let own = stage.plan.own.clone();
        let loaded: Vec<String> = stage
            .sectors
            .iter()
            .map(|sector| sector.archive.clone())
            .collect();
        let choice = self.game.choice;
        let cancel = self.client_cancel.clone();
        let repaint = Arc::clone(&self.repaint);
        for files in jobs {
            let (records, own, loaded, cancel, repaint) = (
                records.clone(),
                own.clone(),
                loaded.clone(),
                cancel.clone(),
                Arc::clone(&repaint),
            );
            self.run(move |sender| {
                stage_scene::build_batch(
                    &files,
                    &records,
                    &own,
                    &loaded,
                    &|| cancel.is_cancelled(),
                    &|at, built| {
                        let _ = sender.send(Message::StageBuilt(choice, at, built));
                    },
                    &|| repaint(),
                );
            });
        }
    }

    pub(super) fn stage_mesh_loaded(&mut self, choice: u64, mesh: Result<Arc<Mesh>, String>) {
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

    /// Prepares the instanced stage view on a worker whenever new files finish building.
    pub(super) fn combine_stage(&mut self) {
        if self.game.preview_kind != PreviewKind::Stage {
            return;
        }
        let choice = self.game.choice;
        let Some(stage) = &mut self.game.stage else {
            return;
        };
        if stage.combine == CombineState::Clean || stage.combining {
            return;
        }
        if stage.combine == CombineState::Debounced
            && !stage_scene::debounced_ready(
                &stage.plan,
                &stage.showing,
                matches!(&stage.mesh, Some(Ok(_))),
                stage.last_combine,
                STAGE_COMBINE_INTERVAL,
            )
        {
            return;
        }
        stage.combine = CombineState::Clean;
        stage.combining = true;
        stage.last_combine = Some(Instant::now());
        let stage_id = stage.stage_id;
        let plan = stage.plan.clone();
        let showing = stage.showing.clone();
        let sector_filter = stage.sector_filter;
        let lights = stage.lights.clone();
        self.run(move |sender| {
            let built = stage_scene::build_instanced_with(
                stage_id,
                &plan,
                &showing,
                sector_filter,
                &lights,
            )
            .map(|(inst, mesh)| (Arc::new(mesh), Arc::new(inst)));
            let _ = sender.send(Message::StageInstanced(choice, built));
        });
    }
}

fn build_sector_choices(sectors: &[StageSector]) -> Choices {
    if sectors.is_empty() {
        return Choices::default();
    }
    let mut labels = vec![
        "Base stage only".to_owned(),
        format!("All high-res sectors ({})", sectors.len()),
    ];
    for sector in sectors {
        let name = sector
            .archive
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(&sector.archive);
        labels.push(format!("Sector {:02} ({name})", sector.index));
    }
    Choices::new(labels)
}
