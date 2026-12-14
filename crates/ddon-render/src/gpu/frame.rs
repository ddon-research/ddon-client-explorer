//! A scene's resources on the device, a frame of it encoded into a target, and one frame drawn
//! and read back.

pub use crate::plan::Shot;

use super::spkg::{NativeDrawStep, SpkgSurface, surviving_instance_models};
use super::upload::{SurfaceState, TextureCache, copy, read_back};
use super::{COLOR, DEPTH, Renderer, SAMPLES, View, now};
use crate::RenderError;
use crate::camera::Frustum;
use crate::plan::{
    BatchLimits, DrawList, DrawPass, INSTANCE_BYTES, InstanceInput, InstancedDrawList,
    InstancedPlan, MeshSlice, ReadbackLayout, ScenePlan, fitted_shot, image_kinds, validate_size,
};
use crate::scene::{Image, Material, MaterialPatch, Scene, SceneLight};
use glam::Mat4;
use std::sync::OnceLock;
use wgpu::{BindGroup, Buffer, BufferUsages, CommandEncoder, Texture, TextureView};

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
        Ok(Uploaded {
            surfaces: uploaded_surfaces.bind_groups,
            surface_buffer: uploaded_surfaces.uniform_buffer,
            surface_states: uploaded_surfaces.states,
            spkg_surfaces,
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
        }
    }

    /// One frame of `uploaded` as `shot` shows it, encoded into `encoder` to draw into
    /// `target`: the opaque and masked primitives first, then the blended ones over them; or
    /// every triangle's edges.
    pub fn encode(
        &self,
        uploaded: &Uploaded,
        shot: &Shot,
        target: &Target,
        encoder: &mut CommandEncoder,
    ) {
        self.encode_variant(uploaded, None, shot, target, encoder);
    }

    /// One frame of `uploaded` using material `variant` (`None` for the default materials) as
    /// `shot` shows it, encoded into `encoder` to draw into `target`.
    pub fn encode_variant(
        &self,
        uploaded: &Uploaded,
        variant: Option<usize>,
        shot: &Shot,
        target: &Target,
        encoder: &mut CommandEncoder,
    ) {
        let meshes = variant
            .and_then(|idx| uploaded.variant_meshes.get(idx))
            .map_or(uploaded.plan.meshes.as_slice(), Vec::as_slice);
        let draw_list = DrawList::build_with_lights(
            meshes,
            uploaded.surfaces.len(),
            uploaded.batches.len(),
            shot,
            &uploaded.lights,
        );
        let frame = self.frame(&draw_list.frame_uniform);
        let native_steps =
            self.prepare_spkg_draws(&uploaded.spkg_surfaces, &draw_list, &shot.camera);
        let [r, g, b, a] = draw_list.background;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ddon-render"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.color,
                depth_slice: None,
                resolve_target: Some(&target.resolved_view),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &target.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &frame, &[]);
        pass.set_vertex_buffer(1, self.identity_instance_buffer().slice(..));
        self.encode_steps(uploaded, &draw_list, &frame, &native_steps, &mut pass);
    }

    /// Updates `uploaded`'s vertex buffers with `scene` deformed into `joint_worlds` (or reset
    /// to bind pose when `joint_worlds` is empty) without re-uploading textures or index buffers.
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
    }

    /// `scene` drawn with material `variant` into an image of `view`'s size, through a camera
    /// fitted to its bounds.
    pub fn draw_variant(
        &self,
        scene: &Scene,
        variant: Option<usize>,
        view: &View,
    ) -> Result<Image, RenderError> {
        validate_size(
            view.width,
            view.height,
            self.device.limits().max_texture_dimension_2d,
        )?;
        let shot = fitted_shot(scene, view);
        draw_shot_variant(self, scene, variant, &shot, view.width, view.height)
    }

    /// Encodes an instanced frame over `prototypes` with `instances`, applying reversed-Z frustum
    /// culling against `shot.camera` and reusing `instance_buffer`.
    pub fn encode_instanced(
        &self,
        prototypes: &[Option<&Uploaded>],
        instances: &[InstanceInput],
        shot: &Shot,
        target: &Target,
        instance_buffer: &mut InstanceBuffer,
        encoder: &mut CommandEncoder,
    ) -> InstancedPlan {
        self.encode_instanced_with_lights(
            prototypes,
            instances,
            shot,
            &[],
            target,
            instance_buffer,
            encoder,
        )
    }

    /// Encodes an instanced frame over `prototypes` with `instances` and `lights`, applying
    /// reversed-Z frustum culling against `shot.camera` and reusing `instance_buffer`.
    #[expect(
        clippy::too_many_arguments,
        reason = "instanced frame encoding binds prototypes, instances, camera shot, lights, target, instance buffer, and encoder"
    )]
    pub fn encode_instanced_with_lights(
        &self,
        prototypes: &[Option<&Uploaded>],
        instances: &[InstanceInput],
        shot: &Shot,
        lights: &[SceneLight],
        target: &Target,
        instance_buffer: &mut InstanceBuffer,
        encoder: &mut CommandEncoder,
    ) -> InstancedPlan {
        let frustum = Frustum::from_view_projection(shot.camera.view_projection());
        let instanced = InstancedPlan::build(instances, Some(&frustum));
        let mut proto_meshes: Vec<&[MeshSlice]> = Vec::with_capacity(prototypes.len());
        let mut proto_surfaces: Vec<usize> = Vec::with_capacity(prototypes.len());
        let mut proto_batches: Vec<usize> = Vec::with_capacity(prototypes.len());
        for proto in prototypes {
            if let Some(uploaded) = proto {
                proto_meshes.push(&uploaded.plan.meshes);
                proto_surfaces.push(uploaded.surfaces.len());
                proto_batches.push(uploaded.batches.len());
            } else {
                proto_meshes.push(&[]);
                proto_surfaces.push(0);
                proto_batches.push(0);
            }
        }
        let draw_list = InstancedDrawList::build_with_lights(
            &proto_meshes,
            &proto_surfaces,
            &proto_batches,
            &instanced,
            shot,
            lights,
        );
        if !instanced.instance_bytes.is_empty() {
            let needed = u64::try_from(instanced.instance_bytes.len()).unwrap_or(u64::MAX);
            if needed > instance_buffer.capacity {
                *instance_buffer = InstanceBuffer::new(&self.device, needed.saturating_mul(2));
            }
            self.queue
                .write_buffer(&instance_buffer.buffer, 0, &instanced.instance_bytes);
        }
        let frame = self.frame(&draw_list.frame_uniform);
        let surviving_models = surviving_instance_models(instances, &frustum);
        let native_steps = self.prepare_spkg_instanced_draws(
            prototypes,
            &draw_list,
            &surviving_models,
            &shot.camera,
        );
        let [r, g, b, a] = draw_list.background;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ddon-render instanced"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.color,
                depth_slice: None,
                resolve_target: Some(&target.resolved_view),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &target.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &frame, &[]);
        pass.set_vertex_buffer(1, instance_buffer.buffer.slice(..));
        self.encode_instanced_steps(prototypes, &draw_list, &frame, &native_steps, &mut pass);
        instanced
    }

    fn encode_instanced_steps(
        &self,
        prototypes: &[Option<&Uploaded>],
        draw_list: &InstancedDrawList,
        frame: &BindGroup,
        native_steps: &[Option<NativeDrawStep>],
        pass: &mut wgpu::RenderPass<'_>,
    ) {
        let mut prev_native = false;
        for (idx, step) in draw_list.steps.iter().enumerate() {
            let Some(Some(uploaded)) = prototypes.get(step.prototype) else {
                continue;
            };
            let Some(batch) = uploaded.batches.get(step.batch) else {
                continue;
            };
            let index_buf = match step.pass {
                DrawPass::Opaque | DrawPass::Blend => &batch.triangles,
                DrawPass::Edges => {
                    let Some(edges) = batch.edges.get_or_init(|| {
                        uploaded
                            .plan
                            .batches
                            .get(step.batch)
                            .and_then(|planned| self.edges_buffer(&planned.edge_source))
                    }) else {
                        continue;
                    };
                    edges
                }
            };
            if let Some(Some(native)) = native_steps.get(idx) {
                pass.set_pipeline(&native.pipeline);
                pass.set_bind_group(0, &*native.group0, &[]);
                pass.set_bind_group(1, &native.group1, &[]);
                prev_native = true;
            } else if prev_native {
                pass.set_bind_group(0, frame, &[]);
                let pipeline = self.pipeline(step.pipeline);
                pass.set_pipeline(&pipeline);
                if let Some(surface) = uploaded.surfaces.get(step.material) {
                    pass.set_bind_group(1, surface, &[]);
                }
                prev_native = false;
            } else {
                if let Some(pipeline_key) = step.set_pipeline {
                    let pipeline = self.pipeline(pipeline_key);
                    pass.set_pipeline(&pipeline);
                }
                if step.set_surface
                    && let Some(surface) = uploaded.surfaces.get(step.material)
                {
                    pass.set_bind_group(1, surface, &[]);
                }
            }
            if step.set_batch {
                pass.set_vertex_buffer(0, batch.vertices.slice(..));
                pass.set_index_buffer(index_buf.slice(..), wgpu::IndexFormat::Uint32);
            }
            pass.draw_indexed(
                step.first_index..step.first_index + step.index_count,
                step.base_vertex,
                step.first_instance..step.first_instance + step.instance_count,
            );
        }
    }

    /// Draws an instanced scene (`prototypes` and `instances`) into an offscreen image of `width`
    /// by `height` pixels through `shot`.
    pub fn draw_instanced_shot(
        &self,
        prototypes: &[&Scene],
        instances: &[InstanceInput],
        shot: &Shot,
        width: u32,
        height: u32,
    ) -> Result<Image, RenderError> {
        self.draw_instanced_shot_with_lights(prototypes, instances, shot, &[], width, height)
    }

    /// Draws an instanced scene (`prototypes` and `instances`) with `lights` into an offscreen
    /// image of `width` by `height` pixels through `shot`.
    pub fn draw_instanced_shot_with_lights(
        &self,
        prototypes: &[&Scene],
        instances: &[InstanceInput],
        shot: &Shot,
        lights: &[SceneLight],
        width: u32,
        height: u32,
    ) -> Result<Image, RenderError> {
        validate_size(width, height, self.device.limits().max_texture_dimension_2d)?;
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut cache = TextureCache::new();
        let mut uploaded = Vec::with_capacity(prototypes.len());
        for proto in prototypes {
            uploaded.push(self.upload_cached(proto, &mut cache)?);
        }
        let refs: Vec<Option<&Uploaded>> = uploaded.iter().map(Some).collect();
        let mut instance_buffer = self.create_instance_buffer();
        let target = self.target(width, height)?;
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ddon-render instanced"),
            });
        self.encode_instanced_with_lights(
            &refs,
            instances,
            shot,
            lights,
            &target,
            &mut instance_buffer,
            &mut encoder,
        );
        let layout = ReadbackLayout::new(width, height, wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let readback = copy(self, &target.resolved, layout, &mut encoder);
        self.queue.submit([encoder.finish()]);
        if let Some(error) = now(scope.pop()).flatten() {
            return Err(RenderError::Device(error.to_string()));
        }
        read_back(self, &readback, layout)
    }

    pub(super) fn encode_steps(
        &self,
        uploaded: &Uploaded,
        draw_list: &DrawList,
        frame: &BindGroup,
        native_steps: &[Option<NativeDrawStep>],
        pass: &mut wgpu::RenderPass<'_>,
    ) {
        let mut prev_native = false;
        for (idx, step) in draw_list.steps.iter().enumerate() {
            let Some(batch) = uploaded.batches.get(step.batch) else {
                continue;
            };
            let index_buf = match step.pass {
                DrawPass::Opaque | DrawPass::Blend => &batch.triangles,
                DrawPass::Edges => {
                    let Some(edges) = batch.edges.get_or_init(|| {
                        uploaded
                            .plan
                            .batches
                            .get(step.batch)
                            .and_then(|planned| self.edges_buffer(&planned.edge_source))
                    }) else {
                        continue;
                    };
                    edges
                }
            };
            if let Some(Some(native)) = native_steps.get(idx) {
                pass.set_pipeline(&native.pipeline);
                pass.set_bind_group(0, &*native.group0, &[]);
                pass.set_bind_group(1, &native.group1, &[]);
                prev_native = true;
            } else if prev_native {
                pass.set_bind_group(0, frame, &[]);
                let pipeline = self.pipeline(step.pipeline);
                pass.set_pipeline(&pipeline);
                if let Some(surface) = uploaded.surfaces.get(step.material) {
                    pass.set_bind_group(1, surface, &[]);
                }
                prev_native = false;
            } else {
                if let Some(pipeline_key) = step.set_pipeline {
                    let pipeline = self.pipeline(pipeline_key);
                    pass.set_pipeline(&pipeline);
                }
                if let Some(material) = step.set_material
                    && let Some(surface) = uploaded.surfaces.get(material)
                {
                    pass.set_bind_group(1, surface, &[]);
                }
            }
            if step.set_batch.is_some() {
                pass.set_vertex_buffer(0, batch.vertices.slice(..));
                pass.set_index_buffer(index_buf.slice(..), wgpu::IndexFormat::Uint32);
            }
            pass.draw_indexed(
                step.first_index..step.first_index + step.index_count,
                step.base_vertex,
                0..1,
            );
        }
    }
}

pub(super) fn draw(renderer: &Renderer, scene: &Scene, view: &View) -> Result<Image, RenderError> {
    validate_size(
        view.width,
        view.height,
        renderer.device.limits().max_texture_dimension_2d,
    )?;
    let shot = fitted_shot(scene, view);
    draw_shot(renderer, scene, &shot, view.width, view.height)
}

pub(super) fn draw_shot(
    renderer: &Renderer,
    scene: &Scene,
    shot: &Shot,
    width: u32,
    height: u32,
) -> Result<Image, RenderError> {
    draw_shot_variant(renderer, scene, None, shot, width, height)
}

fn draw_shot_variant(
    renderer: &Renderer,
    scene: &Scene,
    variant: Option<usize>,
    shot: &Shot,
    width: u32,
    height: u32,
) -> Result<Image, RenderError> {
    validate_size(
        width,
        height,
        renderer.device.limits().max_texture_dimension_2d,
    )?;
    let scope = renderer
        .device
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let uploaded = renderer.upload(scene)?;
    let target = renderer.target(width, height)?;
    let mut encoder = renderer
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("ddon-render"),
        });
    renderer.encode_variant(&uploaded, variant, shot, &target, &mut encoder);
    let layout = ReadbackLayout::new(width, height, wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = copy(renderer, &target.resolved, layout, &mut encoder);
    renderer.queue.submit([encoder.finish()]);
    if let Some(error) = now(scope.pop()).flatten() {
        return Err(RenderError::Device(error.to_string()));
    }
    read_back(renderer, &readback, layout)
}
