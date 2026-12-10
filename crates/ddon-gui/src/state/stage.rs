//! Stage-specific background planning, on-demand layout loading, and `O(instances)` visibility
//! updates for [`Game`](super::Game) and [`StageView`](super::StageView).

use super::game::{PreviewKind, STAGE_COMBINE_INTERVAL};
use super::{Message, State};
use crate::content::Records;
use crate::model3d::{self, Mesh};
use crate::objects::{self, Files};
use crate::orbit::Orbit;
use crate::pick::Choices;
use crate::stage_scene::{self, InstancedStage, Showing, StageLayoutsState, StagePlan};
use ddon_client::index::{StageLayouts, StageTree, stage_layout_count};
use ddon_export::stage::Layer;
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

/// Resolved stage layouts and updated file tree returned from an on-demand layout load job.
pub struct StageLayoutBundle {
    /// Updated stage plan including newly resolved layout placements.
    pub plan: Box<StagePlan>,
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
            match stage_scene::plan_with(&records, &tree, effect.as_ref(), &id, StageLayouts::Skip)
            {
                Ok((mut plan, _, mut stage_tree)) => {
                    let count = stage_layout_count(&records.index, &stage_tree.own);
                    if count > 0 && count <= HEAVY_STAGE_LAYOUT_THRESHOLD {
                        let _ = stage_scene::load_layouts(
                            &records,
                            &tree,
                            effect.as_ref(),
                            &mut stage_tree,
                            &mut plan,
                        );
                    }
                    let summary_files =
                        objects::stage_files_from_tree(&records, &tree, &stage_tree);
                    let _ = sender.send(Message::ObjectFiles(choice, Ok(summary_files)));
                    let _ = sender.send(Message::StageTreePlanned(
                        choice,
                        Ok((Box::new(plan), Box::new(stage_tree))),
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
            match stage_scene::load_layouts(
                &records,
                &tree,
                effect.as_ref(),
                &mut stage_tree,
                &mut plan,
            ) {
                Ok(_) => {
                    let files = objects::stage_files_from_tree(&records, &tree, &stage_tree);
                    let _ = sender.send(Message::StageLayoutsLoaded(
                        choice,
                        Ok(StageLayoutBundle {
                            plan: Box::new(plan),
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
            stage.mesh = Some(updated.set_showing(&stage.showing).map(Arc::new));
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
            stage.mesh = Some(updated.set_showing(&stage.showing).map(Arc::new));
        } else {
            stage.combine = CombineState::Immediate;
        }
    }

    pub(super) fn planned_stage(
        &mut self,
        result: Result<(Box<StagePlan>, Box<StageTree>), String>,
    ) {
        match result {
            Ok((plan, stage_tree)) => {
                self.planned_with(Ok(plan), Some(*stage_tree));
            }
            Err(why) => {
                self.planned_with(Err(why), None);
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
                stage_tree,
                files,
            }) => {
                self.game.files = Some(Ok(files));
                let mut labels = vec!["every layout".to_owned()];
                labels.extend(plan.layouts.iter().cloned());
                stage.layouts = Choices::new(labels);
                stage.plan = *plan;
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
        stage_tree: Option<StageTree>,
    ) {
        let plan = match plan {
            Ok(plan) => *plan,
            Err(why) => {
                self.game.stage_refused = Some(why);
                return;
            }
        };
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
        let stage_id = self.game.choice;
        self.game.stage = Some(StageView {
            stage_id,
            plan,
            showing,
            layouts,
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
        self.run(move |sender| {
            let built = stage_scene::build_instanced(stage_id, &plan, &showing)
                .map(|(inst, mesh)| (Arc::new(mesh), Arc::new(inst)));
            let _ = sender.send(Message::StageInstanced(choice, built));
        });
    }
}
