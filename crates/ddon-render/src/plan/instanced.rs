//! Device-free instanced draw planning and reversed-Z frustum culling.

use super::{
    DrawPass, FRAME_BYTES, MeshSlice, PipelineKey, frame_uniform_bytes_with_lights, role_visible,
};
use crate::camera::{Bounds, Frustum};
use crate::plan::{Fill, Shading, Shot};
use crate::scene::{SceneLight, ShadingTier};
use glam::Mat4;

/// Size in bytes of one packed instance transform (`4 * vec4<f32>`).
pub const INSTANCE_BYTES: u64 = 64;

/// One instance placement submitted to [`InstancedPlan::build`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InstanceInput {
    /// Prototype index into the caller's uploaded scenes slice.
    pub prototype: usize,
    /// Object-to-world 4x4 column-major transform.
    pub model: Mat4,
    /// Optional world-space bounding box used for frustum culling (`None` keeps the instance).
    pub world_bounds: Option<Bounds>,
}

/// Contiguous instance range inside [`InstancedPlan::instance_bytes`] for one prototype.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstanceRange {
    /// Prototype index.
    pub prototype: usize,
    /// First instance index in the packed instance buffer.
    pub first_instance: u32,
    /// Number of surviving instances for `prototype`.
    pub instance_count: u32,
}

/// Packed instance matrices and per-prototype instance ranges after visibility and frustum
/// culling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstancedPlan {
    /// Packed `mat4x4<f32>` column-major matrices (`64` bytes per surviving instance).
    pub instance_bytes: Vec<u8>,
    /// Sorted unique prototype ranges with `instance_count > 0`.
    pub ranges: Vec<InstanceRange>,
    /// Number of instances surviving frustum culling.
    pub visible_instances: usize,
    /// Number of instances rejected by frustum culling.
    pub culled_instances: usize,
}

impl InstancedPlan {
    /// Groups visible `instances` by `prototype`, culls against `frustum` when provided, and
    /// packs their 4x4 matrices into [`Self::instance_bytes`].
    #[must_use]
    pub fn build(instances: &[InstanceInput], frustum: Option<&Frustum>) -> Self {
        if instances.is_empty() {
            return Self {
                instance_bytes: Vec::new(),
                ranges: Vec::new(),
                visible_instances: 0,
                culled_instances: 0,
            };
        }
        let max_proto = instances.iter().map(|i| i.prototype).max().unwrap_or(0);
        let mut counts = vec![0u32; max_proto + 1];
        let mut culled_instances = 0usize;
        let mut visible_instances = 0usize;
        let mut keep = Vec::with_capacity(instances.len());
        for instance in instances {
            let visible = match (frustum, instance.world_bounds) {
                (Some(f), Some(bounds)) => f.intersects_bounds(bounds),
                _ => true,
            };
            keep.push(visible);
            if visible {
                counts[instance.prototype] = counts[instance.prototype].saturating_add(1);
                visible_instances += 1;
            } else {
                culled_instances += 1;
            }
        }
        if visible_instances == 0 {
            return Self {
                instance_bytes: Vec::new(),
                ranges: Vec::new(),
                visible_instances: 0,
                culled_instances,
            };
        }
        let mut ranges = Vec::new();
        let mut offsets = vec![0usize; max_proto + 1];
        let mut cursor = 0u32;
        for (prototype, &count) in counts.iter().enumerate() {
            offsets[prototype] = usize::try_from(cursor).unwrap_or(0);
            if count > 0 {
                ranges.push(InstanceRange {
                    prototype,
                    first_instance: cursor,
                    instance_count: count,
                });
                cursor = cursor.saturating_add(count);
            }
        }
        let stride = usize::try_from(INSTANCE_BYTES).unwrap_or(64);
        let mut instance_bytes = vec![0u8; visible_instances * stride];
        for (instance, visible) in instances.iter().zip(keep) {
            if !visible {
                continue;
            }
            let slot = offsets[instance.prototype];
            offsets[instance.prototype] += 1;
            let start = slot * stride;
            let floats = instance.model.to_cols_array();
            for (dst, value) in instance_bytes[start..start + stride]
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(floats)
            {
                *dst = value.to_le_bytes();
            }
        }
        Self {
            instance_bytes,
            ranges,
            visible_instances,
            culled_instances,
        }
    }
}

/// One instanced draw command across multiple uploaded prototypes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstancedDrawStep {
    /// Pass stage (`Opaque`, `Blend`, or `Edges`).
    pub pass: DrawPass,
    /// Pipeline active for this draw.
    pub pipeline: PipelineKey,
    /// `Some(key)` when the active pipeline changes before this draw.
    pub set_pipeline: Option<PipelineKey>,
    /// Prototype index whose surface and batch buffers are bound.
    pub prototype: usize,
    /// Material index inside `prototype`.
    pub material: usize,
    /// Batch index inside `prototype`.
    pub batch: usize,
    /// Whether the active surface bind group `(prototype, material)` changed.
    pub set_surface: bool,
    /// Whether the active vertex/index batch `(prototype, batch)` changed.
    pub set_batch: bool,
    /// Base vertex added to each index.
    pub base_vertex: i32,
    /// First index in the active index buffer.
    pub first_index: u32,
    /// Number of indices drawn.
    pub index_count: u32,
    /// First instance in the shared instance buffer.
    pub first_instance: u32,
    /// Number of instances drawn.
    pub instance_count: u32,
}

/// Complete device-free instanced draw plan for a single frame.
#[derive(Clone, Debug, PartialEq)]
pub struct InstancedDrawList {
    /// Packed 96-byte frame uniform buffer.
    pub frame_uniform: [u8; FRAME_BYTES],
    /// Linear RGBA clear colour.
    pub background: [f64; 4],
    /// Surface shading mode.
    pub shading: Shading,
    /// Active shading tier.
    pub shading_tier: ShadingTier,
    /// Primitive fill mode.
    pub fill: Fill,
    /// Ordered instanced draw steps, all `Opaque` before all `Blend`.
    pub steps: Vec<InstancedDrawStep>,
}

impl InstancedDrawList {
    /// Builds ordered instanced draw steps across `prototypes` for surviving `instanced.ranges`
    /// using default lighting.
    #[must_use]
    pub fn build(
        prototype_meshes: &[&[MeshSlice]],
        prototype_surface_counts: &[usize],
        prototype_batch_counts: &[usize],
        instanced: &InstancedPlan,
        shot: &Shot,
    ) -> Self {
        Self::build_with_lights(
            prototype_meshes,
            prototype_surface_counts,
            prototype_batch_counts,
            instanced,
            shot,
            &[],
        )
    }

    /// Builds ordered instanced draw steps across `prototypes` for surviving `instanced.ranges`
    /// with `lights`, honoring `shot.look.double_sided_override` and `shot.look.lighting_time`.
    #[must_use]
    pub fn build_with_lights(
        prototype_meshes: &[&[MeshSlice]],
        prototype_surface_counts: &[usize],
        prototype_batch_counts: &[usize],
        instanced: &InstancedPlan,
        shot: &Shot,
        lights: &[SceneLight],
    ) -> Self {
        let passes: &[DrawPass] = match shot.look.fill {
            Fill::Faces => &[DrawPass::Opaque, DrawPass::Blend],
            Fill::Edges => &[DrawPass::Edges],
        };
        let mut steps = Vec::new();
        let mut current_pipeline = None;
        let mut current_surface: Option<(usize, usize)> = None;
        let mut current_batch: Option<(usize, usize)> = None;

        for &pass in passes {
            for &range in &instanced.ranges {
                if range.instance_count == 0 {
                    continue;
                }
                let Some(&meshes) = prototype_meshes.get(range.prototype) else {
                    continue;
                };
                let surface_count = prototype_surface_counts
                    .get(range.prototype)
                    .copied()
                    .unwrap_or(0);
                let batch_count = prototype_batch_counts
                    .get(range.prototype)
                    .copied()
                    .unwrap_or(0);
                for mesh in meshes {
                    if mesh.material >= surface_count || mesh.batch >= batch_count {
                        continue;
                    }
                    if !role_visible(mesh, shot.look.proxies) {
                        continue;
                    }
                    let (pipeline, first_index, index_count) = match pass {
                        DrawPass::Opaque if mesh.is_blended() => continue,
                        DrawPass::Blend if !mesh.is_blended() => continue,
                        DrawPass::Opaque | DrawPass::Blend => (
                            mesh.pipeline_key_for_tier(
                                shot.look.double_sided_override,
                                shot.look.shading_tier,
                            ),
                            mesh.first_index,
                            mesh.triangle_indices,
                        ),
                        DrawPass::Edges => (PipelineKey::EDGES, mesh.edge_first, mesh.edge_indices),
                    };
                    if index_count == 0 {
                        continue;
                    }
                    let set_pipeline = if current_pipeline == Some(pipeline) {
                        None
                    } else {
                        current_pipeline = Some(pipeline);
                        Some(pipeline)
                    };
                    let surf_key = (range.prototype, mesh.material);
                    let set_surface = current_surface != Some(surf_key);
                    current_surface = Some(surf_key);
                    let batch_key = (range.prototype, mesh.batch);
                    let set_batch = current_batch != Some(batch_key);
                    current_batch = Some(batch_key);
                    steps.push(InstancedDrawStep {
                        pass,
                        pipeline,
                        set_pipeline,
                        prototype: range.prototype,
                        material: mesh.material,
                        batch: mesh.batch,
                        set_surface,
                        set_batch,
                        base_vertex: mesh.base_vertex,
                        first_index,
                        index_count,
                        first_instance: range.first_instance,
                        instance_count: range.instance_count,
                    });
                }
            }
        }

        Self {
            frame_uniform: frame_uniform_bytes_with_lights(shot, lights),
            background: shot.background,
            shading: shot.look.shading,
            shading_tier: shot.look.shading_tier,
            fill: shot.look.fill,
            steps,
        }
    }
}
