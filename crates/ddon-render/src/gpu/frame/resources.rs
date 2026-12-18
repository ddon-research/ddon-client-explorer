//! Device resource upload, target allocation, and skeletal pose updates for [`Renderer`].

use super::super::spkg::{SpkgSkinMaps, SpkgVertexCache};
use super::super::upload::TextureCache;
use super::super::{COLOR, DEPTH, Renderer, SAMPLES, now};
use super::{Batch, InstanceBuffer, Target, Uploaded};
use crate::RenderError;
use crate::plan::{BatchLimits, INSTANCE_BYTES, ScenePlan, image_kinds, validate_size};
use crate::scene::{MaterialPatch, Scene};
use glam::Mat4;
use std::sync::OnceLock;
use wgpu::{BufferUsages, TextureView};

impl Renderer {
    /// `scene`'s materials, images and triangles as device resources.
    ///
    /// # Errors
    ///
    /// The device refused the one-pixel texture a material without one reads, or ran out of
    /// memory.
    pub fn upload(&self, scene: &Scene) -> Result<Uploaded, RenderError> {
        self.upload_internal(scene, None)
    }

    /// `scene`'s materials, images and triangles as device resources, reusing texture views in
    /// `cache` across scenes.
    ///
    /// # Errors
    ///
    /// The device refused the one-pixel texture a material without one reads, or ran out of
    /// memory.
    pub fn upload_cached(
        &self,
        scene: &Scene,
        cache: &mut TextureCache,
    ) -> Result<Uploaded, RenderError> {
        self.upload_internal(scene, Some(cache))
    }

    fn upload_internal(
        &self,
        scene: &Scene,
        mut cache: Option<&mut TextureCache>,
    ) -> Result<Uploaded, RenderError> {
        // The images go first, the largest part: where they leave the device short of memory,
        // the triangles are not put on it.
        let kinds = image_kinds(&scene.materials, scene.images.len());
        let textures = self.within_memory(|| {
            Ok(scene
                .images
                .iter()
                .enumerate()
                .zip(&kinds)
                .map(|((idx, image), &kind)| {
                    let compressed = scene.compressed_images.get(idx).and_then(Option::as_ref);
                    self.upload_image(image, compressed, kind, cache.as_deref_mut())
                })
                .collect::<Vec<_>>())
        })?;
        self.within_memory(|| self.upload_with(scene, &textures))
    }

    /// Allocates a reusable per-frame instance vertex buffer on the device.
    #[must_use]
    pub fn create_instance_buffer(&self) -> InstanceBuffer {
        InstanceBuffer::new(&self.device, INSTANCE_BYTES * 64)
    }

    /// `make`'s result, or the device's error where it ran out of memory while `make` ran.
    fn within_memory<T>(
        &self,
        make: impl FnOnce() -> Result<T, RenderError>,
    ) -> Result<T, RenderError> {
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let made = make();
        match now(scope.pop()) {
            Some(Some(error)) => {
                // What was made is let go, and the writes queued for it are sent and waited
                // for, so the device frees their memory at once.
                drop(made);
                self.queue.submit([]);
                let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
                Err(RenderError::OutOfMemory(error.to_string()))
            }
            _ => made,
        }
    }

    fn upload_with(
        &self,
        scene: &Scene,
        textures: &[Option<TextureView>],
    ) -> Result<Uploaded, RenderError> {
        let uploaded_surfaces = self.surfaces(&scene.materials, textures)?;
        let spkg_surfaces = self.create_spkg_surfaces(&scene.materials, textures)?;
        let plan = ScenePlan::build(
            scene,
            BatchLimits::from_max_buffer(self.device.limits().max_buffer_size),
        );
        let batches = plan
            .batches
            .iter()
            .map(|batch| Batch {
                vertices: self.buffer_aligned(&batch.vertices, BufferUsages::VERTEX),
                triangles: self.buffer_aligned(&batch.triangle_indices, BufferUsages::INDEX),
                edges: OnceLock::new(),
            })
            .collect();
        let variant_meshes = (0..scene.variants().len())
            .map(|variant| plan.meshes_for_variant(scene, variant))
            .collect();
        let spkg_vertices = SpkgVertexCache::new(scene, &plan);
        let spkg_skin_maps = SpkgSkinMaps::new(self, scene, &plan);
        Ok(Uploaded {
            surfaces: uploaded_surfaces.bind_groups,
            surface_buffer: uploaded_surfaces.uniform_buffer,
            surface_states: uploaded_surfaces.states,
            spkg_surfaces,
            spkg_vertices,
            spkg_skin_maps,
            batches,
            plan,
            variant_meshes,
            lights: scene.lights.clone(),
        })
    }

    /// Updates material `material_index` on `uploaded` in-place from `patch` without rebuilding
    /// vertex or index buffers.
    pub fn patch_material(
        &self,
        uploaded: &mut Uploaded,
        material_index: usize,
        patch: &MaterialPatch,
    ) -> Result<(), RenderError> {
        uploaded.patch_material(self, material_index, patch)
    }

    /// A target of `width` by `height` pixels.
    ///
    /// # Errors
    ///
    /// The size is zero or past the device's largest texture, or the device ran out of memory.
    pub fn target(&self, width: u32, height: u32) -> Result<Target, RenderError> {
        validate_size(width, height, self.device.limits().max_texture_dimension_2d)?;
        self.within_memory(|| Ok(self.target_unscoped(width, height)))
    }

    fn target_unscoped(&self, width: u32, height: u32) -> Target {
        let default = wgpu::TextureViewDescriptor::default();
        let resolved = self.texture_target(width, height, COLOR, 1);
        Target {
            width,
            height,
            color: self
                .texture_target(width, height, COLOR, SAMPLES)
                .create_view(&default),
            depth: self
                .texture_target(width, height, DEPTH, SAMPLES)
                .create_view(&default),
            resolved_view: resolved.create_view(&default),
            resolved,
            spkg_hdr: OnceLock::new(),
        }
    }

    /// Updates `uploaded`'s vertex buffers and `tMatrixMap` skin textures with `scene` deformed
    /// into `joint_worlds` (or reset to bind pose when `joint_worlds` is empty).
    pub fn update_pose(&self, uploaded: &Uploaded, scene: &Scene, joint_worlds: &[Mat4]) {
        if !scene.has_skin() {
            return;
        }
        let posed = uploaded.plan.pack_posed_batches(scene, joint_worlds);
        for (batch, bytes) in uploaded.batches.iter().zip(&posed) {
            if !bytes.is_empty() {
                self.queue.write_buffer(&batch.vertices, 0, bytes);
            }
        }
        uploaded
            .spkg_skin_maps
            .update_pose(self, scene, joint_worlds);
    }
}
