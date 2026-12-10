//! GPU-instanced stage representation: one prototype scene per unique file and a flat
//! instance list filtered in `O(instances)` when layers or layouts toggle.

use super::{Showing, StagePlan, ground};
use crate::model3d::{Kind as MeshKind, Mesh};
use ddon_export::stage::Layer;
use ddon_render::glam::Mat4;
use ddon_render::{Bounds, InstanceInput, Scene};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// One placed instance referencing a prototype file in [`InstancedStage::prototypes`].
#[derive(Debug, Clone, PartialEq)]
pub struct StageInstance {
    /// Index into `StagePlan::placed`.
    pub placed_index: usize,
    /// Index into [`InstancedStage::prototypes`].
    pub prototype: usize,
    /// Stage layer of this placement.
    pub layer: Layer,
    /// Compact index into `StagePlan::layouts`, or `None` when no layout placed it.
    pub layout_id: Option<u32>,
    /// Object-to-world transform (including the stage's 0.01 scale frame).
    pub model: Mat4,
    /// Precomputed world-space bounds for reversed-Z frustum culling.
    pub world_bounds: Option<Bounds>,
}

/// Instanced stage state kept across layer/layout toggles without re-merging vertices or
/// re-uploading GPU meshes.
#[derive(Debug, Clone)]
pub struct InstancedStage {
    /// Unique identifier for the opened stage instance (stable across toggles and file arrivals).
    pub stage_id: u64,
    /// Stage number (`mStageNo`).
    pub number: u32,
    /// One prototype scene per `StagePlan::files` entry (`None` while unbuilt or refused).
    pub prototypes: Vec<Option<Arc<Scene>>>,
    /// Precomputed triangle counts per prototype.
    proto_triangles: Vec<usize>,
    /// Unique image count and shared duplicate image count across built prototypes.
    unique_images: usize,
    shared_images: usize,
    /// All placements across all layers whose prototype is built.
    pub instances: Vec<StageInstance>,
    /// Layout path -> compact `u32` id matching [`StageInstance::layout_id`].
    layout_map: BTreeMap<String, u32>,
    /// Current visibility filter.
    pub showing: Showing,
    /// Pre-resolved layout filter index matching `showing.layout`.
    layout_index: Option<u32>,
    /// Unbuilt/refused counts per layer for instant summary updates.
    waiting_by_layer: BTreeMap<Layer, usize>,
    refused_by_layer: BTreeMap<Layer, usize>,
    /// Framed stage ground bounds when `ScrollCollision` is built.
    ground_bounds: Option<Bounds>,
}

impl InstancedStage {
    /// Builds an [`InstancedStage`] and its lightweight summary [`Mesh`] (no vertex merging)
    /// from `plan` and `showing`.
    ///
    /// # Errors
    ///
    /// Nothing is drawn yet for `showing`.
    pub fn build(
        stage_id: u64,
        plan: &StagePlan,
        showing: &Showing,
    ) -> Result<(Self, Mesh), String> {
        let mut prototypes = Vec::with_capacity(plan.files.len());
        let mut local_bounds = Vec::with_capacity(plan.files.len());
        let mut proto_triangles = Vec::with_capacity(plan.files.len());
        let mut unique_hashes = BTreeSet::new();
        let mut total_images = 0usize;

        for file in &plan.files {
            if let Some(Ok(scene)) = &file.built {
                let tris: usize = scene.draws.iter().map(|d| d.indices.len() / 3).sum();
                proto_triangles.push(tris);
                local_bounds.push(scene.bounds());
                total_images += scene.images.len();
                if let Some(hashes) = file.cached_image_hashes(scene) {
                    unique_hashes.extend(hashes.iter().copied());
                } else {
                    unique_hashes.extend(super::images::image_hashes(scene));
                }
                prototypes.push(Some(Arc::clone(scene)));
            } else {
                proto_triangles.push(0);
                local_bounds.push(None);
                prototypes.push(None);
            }
        }

        let mut layout_map = BTreeMap::new();
        for (idx, path) in plan.layouts.iter().enumerate() {
            if let Ok(id) = u32::try_from(idx) {
                layout_map.insert(path.clone(), id);
            }
        }

        let mut instances = Vec::with_capacity(plan.placed.len());
        let mut waiting_by_layer: BTreeMap<Layer, usize> = BTreeMap::new();
        let mut refused_by_layer: BTreeMap<Layer, usize> = BTreeMap::new();
        for (placed_index, placed) in plan.placed.iter().enumerate() {
            let Some(file) = plan.files.get(placed.file) else {
                continue;
            };
            match &file.built {
                Some(Ok(_)) => {
                    let world_bounds = local_bounds
                        .get(placed.file)
                        .and_then(|b| *b)
                        .map(|b| b.transformed(placed.matrix));
                    let layout_id = placed
                        .layout
                        .as_deref()
                        .and_then(|path| layout_map.get(path).copied());
                    instances.push(StageInstance {
                        placed_index,
                        prototype: placed.file,
                        layer: placed.layer,
                        layout_id,
                        model: placed.matrix,
                        world_bounds,
                    });
                }
                Some(Err(_)) => *refused_by_layer.entry(placed.layer).or_default() += 1,
                None => *waiting_by_layer.entry(placed.layer).or_default() += 1,
            }
        }

        let unique_images = unique_hashes.len();
        let shared_images = total_images.saturating_sub(unique_images);
        let ground_bounds = ground(plan);
        let mut stage = Self {
            stage_id,
            number: plan.number,
            prototypes,
            proto_triangles,
            unique_images,
            shared_images,
            instances,
            layout_map,
            showing: showing.clone(),
            layout_index: None,
            waiting_by_layer,
            refused_by_layer,
            ground_bounds,
        };
        let mesh = stage.set_showing(showing)?;
        Ok((stage, mesh))
    }

    /// Updates visibility to `showing` in `O(instances)` without touching prototypes or GPU
    /// buffers, returning the updated summary [`Mesh`].
    ///
    /// # Errors
    ///
    /// Nothing is drawn under `showing`.
    pub fn set_showing(&mut self, showing: &Showing) -> Result<Mesh, String> {
        self.showing = showing.clone();
        self.layout_index = showing
            .layout
            .as_deref()
            .map(|path| self.layout_map.get(path).copied().unwrap_or(u32::MAX));

        let mut drawn = 0usize;
        let mut triangles = 0usize;
        let mut unique_protos = BTreeSet::new();
        let mut bounds: Option<Bounds> = None;

        for inst in &self.instances {
            if !self.shows_instance(inst) {
                continue;
            }
            drawn += 1;
            unique_protos.insert(inst.prototype);
            triangles += self
                .proto_triangles
                .get(inst.prototype)
                .copied()
                .unwrap_or(0);
            if let Some(wb) = inst.world_bounds {
                bounds = Some(match bounds {
                    Some(acc) => acc.union(wb),
                    None => wb,
                });
            }
        }

        let waiting: usize = self
            .showing
            .layers
            .iter()
            .filter_map(|layer| self.waiting_by_layer.get(layer))
            .sum();
        let refused: usize = self
            .showing
            .layers
            .iter()
            .filter_map(|layer| self.refused_by_layer.get(layer))
            .sum();

        let Some(bounds) = bounds.filter(|_| drawn > 0) else {
            return Err(format!(
                "nothing drawn yet: {waiting} places to build, {refused} refused"
            ));
        };
        let framed = self.ground_bounds.unwrap_or(bounds);
        let summary = format!(
            "stage {}: {drawn} places drawn ({} unique meshes), {triangles} triangles, {} images ({} shared); \
             {waiting} to build, {refused} refused",
            self.number,
            unique_protos.len(),
            self.unique_images,
            self.shared_images,
        );
        Ok(Mesh {
            kind: MeshKind::Stage,
            scene: Scene::default(),
            bounds,
            framed,
            summary,
        })
    }

    /// Collects every currently-visible instance in `O(instances)` for per-frame frustum
    /// culling and instanced encoding.
    #[must_use]
    pub fn visible_instances(&self) -> Vec<InstanceInput> {
        let mut out = Vec::with_capacity(self.instances.len());
        for inst in &self.instances {
            if self.shows_instance(inst) {
                out.push(InstanceInput {
                    prototype: inst.prototype,
                    model: inst.model,
                    world_bounds: inst.world_bounds,
                });
            }
        }
        out
    }

    /// Updates the model matrix and world bounds for `placed_index` in-place.
    pub fn update_placed_matrix(&mut self, placed_index: usize, model: Mat4) {
        for inst in &mut self.instances {
            if inst.placed_index != placed_index {
                continue;
            }
            inst.model = model;
            inst.world_bounds = self
                .prototypes
                .get(inst.prototype)
                .and_then(Option::as_ref)
                .and_then(|scene| scene.bounds())
                .map(|b| b.transformed(model));
        }
    }

    #[inline]
    fn shows_instance(&self, inst: &StageInstance) -> bool {
        self.showing.layers.contains(&inst.layer)
            && (self.layout_index.is_none()
                || inst.layout_id.is_none()
                || inst.layout_id == self.layout_index)
    }
}
