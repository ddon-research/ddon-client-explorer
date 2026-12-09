//! Stage-specific background planning, on-demand layout loading, and `O(instances)` visibility
//! updates for [`Game`](super::Game) and [`StageView`](super::StageView).

use super::game::{CameraControl, CombineState, PreviewKind, STAGE_COMBINE_INTERVAL, StageView};
use super::{Message, State};
use crate::model3d;
use crate::objects::{self, Files};
use crate::orbit::Orbit;
use crate::pick::Choices;
use crate::stage_scene::{self, InstancedStage, Showing, StageLayoutsState, StagePlan};
use ddon_client::index::{StageLayouts, StageTree, stage_layout_count};
use ddon_export::stage::Layer;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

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
