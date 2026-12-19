//! A scene's resources on the device, a frame of it encoded into a target, and one frame drawn
//! and read back.

mod encode;
mod instanced;
mod resources;
pub(super) mod steps;

pub use crate::plan::Shot;
pub(super) use encode::draw_shot_variant;

use super::spkg::{SpkgHdrTarget, SpkgLppTarget, SpkgSkinMaps, SpkgSurface, SpkgVertexCache};
use super::upload::{SurfaceState, copy, read_back};
use super::{Renderer, now};
use crate::RenderError;
use crate::plan::{INSTANCE_BYTES, MeshSlice, ReadbackLayout, ScenePlan};
use crate::scene::{Image, Material, MaterialPatch, SceneLight};
use std::sync::OnceLock;
use wgpu::{
    BindGroup, Buffer, BufferUsages, CommandEncoder, ErrorScopeGuard, Texture, TextureView,
};

/// Reusable GPU vertex buffer holding packed per-instance transforms for slot 1.
pub struct InstanceBuffer {
    buffer: Buffer,
    capacity: u64,
}

impl InstanceBuffer {
    /// Allocates an instance buffer with initial capacity for at least `min_bytes`.
    fn new(device: &wgpu::Device, min_bytes: u64) -> Self {
        let capacity = min_bytes.max(INSTANCE_BYTES * 64).next_multiple_of(256);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ddon-render instances"),
            size: capacity,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { buffer, capacity }
    }
}

/// A scene's resources on the device, made once and drawn in any number of frames: each
/// material's bind group by its index, merged geometry batches, and the planned draw slices.
pub struct Uploaded {
    pub(super) surfaces: Vec<BindGroup>,
    surface_buffer: Option<Buffer>,
    surface_states: Vec<SurfaceState>,
    pub(super) spkg_surfaces: Vec<Option<SpkgSurface>>,
    pub(super) spkg_vertices: SpkgVertexCache,
    pub(super) spkg_skin_maps: SpkgSkinMaps,
    pub(super) batches: Vec<Batch>,
    pub(super) plan: ScenePlan,
    pub(super) variant_meshes: Vec<Vec<MeshSlice>>,
    pub(super) lights: Vec<SceneLight>,
}

impl Uploaded {
    /// Whether any wireframe edge buffer has been allocated on the device.
    pub fn has_edges(&self) -> bool {
        self.batches.iter().any(|batch| batch.edges.get().is_some())
    }

    /// How many merged GPU geometry batches hold this scene's meshes.
    pub fn batch_count(&self) -> usize {
        self.batches.len()
    }

    /// Planned mesh slices uploaded on this prototype.
    #[must_use]
    pub fn meshes(&self) -> &[MeshSlice] {
        &self.plan.meshes
    }

    /// Number of materials uploaded on this scene.
    #[must_use]
    pub fn material_count(&self) -> usize {
        self.surface_states.len()
    }

    /// Current live [`Material`] state for `index`, or `None` when out of range.
    #[must_use]
    pub fn material(&self, index: usize) -> Option<&Material> {
        self.surface_states.get(index).map(|state| &state.material)
    }

    /// Updates material `material_index` in-place on the GPU from `patch` without rebuilding
    /// vertex or index buffers.
    pub fn patch_material(
        &mut self,
        renderer: &Renderer,
        material_index: usize,
        patch: &MaterialPatch,
    ) -> Result<(), RenderError> {
        let Some(buffer) = self.surface_buffer.as_ref() else {
            return Err(RenderError::Device(format!(
                "material index {material_index} out of range (scene has no materials)"
            )));
        };
        let (Some(state), Some(bind_group)) = (
            self.surface_states.get_mut(material_index),
            self.surfaces.get_mut(material_index),
        ) else {
            return Err(RenderError::Device(format!(
                "material index {material_index} out of range"
            )));
        };
        renderer.apply_surface_patch(buffer, state, bind_group, patch)?;
        let views_swapped = patch.base_texture.is_some()
            || patch.normal_texture.is_some()
            || patch.specular_texture.is_some()
            || patch.emissive_texture.is_some();
        if views_swapped && let Some(Some(surf)) = self.spkg_surfaces.get(material_index) {
            surf.invalidate_group1();
        }
        for slice in &mut self.plan.meshes {
            if slice.material == material_index {
                slice.sync_from_material(&state.material);
            }
        }
        for variant in &mut self.variant_meshes {
            for slice in variant {
                if slice.material == material_index {
                    slice.sync_from_material(&state.material);
                }
            }
        }
        Ok(())
    }
}

/// One merged geometry batch on the device: vertices, triangle indices, and wireframe edge
/// indices built lazily on first edge draw.
pub(super) struct Batch {
    pub(super) vertices: Buffer,
    pub(super) triangles: Buffer,
    pub(super) edges: OnceLock<Option<Buffer>>,
}

/// What a frame is drawn into: the multisampled colour and depth, and the colour resolved to
/// one sample per pixel, which is read back or sampled into a window ([`super::Blit`]).
pub struct Target {
    width: u32,
    height: u32,
    pub(super) color: TextureView,
    pub(super) depth: TextureView,
    pub(super) resolved: Texture,
    pub(super) resolved_view: TextureView,
    pub(super) spkg_hdr: OnceLock<SpkgHdrTarget>,
    pub(super) spkg_lpp: OnceLock<SpkgLppTarget>,
}

impl Target {
    /// The width and height in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// The resolved colour, as a texture view to sample.
    pub(super) fn resolved_view(&self) -> &TextureView {
        &self.resolved_view
    }
}

fn finish_readback(
    renderer: &Renderer,
    target: &Target,
    mut encoder: CommandEncoder,
    scope: ErrorScopeGuard,
    width: u32,
    height: u32,
) -> Result<Image, RenderError> {
    let layout = ReadbackLayout::new(width, height, wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = copy(renderer, &target.resolved, layout, &mut encoder);
    renderer.queue.submit([encoder.finish()]);
    if let Some(error) = now(scope.pop()).flatten() {
        return Err(RenderError::Device(error.to_string()));
    }
    read_back(renderer, &readback, layout)
}
