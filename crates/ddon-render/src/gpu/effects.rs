//! GPU upload, update, and rendering passes for 3D wireframe overlays and camera-facing
//! billboard batches.

use super::frame::{copy, read_back};
use super::{COLOR, DEPTH, Renderer, SAMPLES, Target, Uploaded, now};
use crate::RenderError;
use crate::billboard::{
    BILLBOARD_BASIS_BYTES, BILLBOARD_VERTEX_BYTES, BillboardBatch, BillboardBlend, BillboardStep,
    pack_billboard_basis,
};
use crate::camera::{Camera, Frustum};
use crate::plan::{
    DrawList, EMPTY_BOUNDS, ImageKind, ReadbackLayout, Shot, View, frame_uniform_bytes,
    validate_size,
};
use crate::scene::{Image, Scene};
use crate::wire::{WIRE_VERTEX_BYTES, WireDepth, WireOverlay};
use std::hash::{DefaultHasher, Hash, Hasher};
use wgpu::{
    BindGroup, BindGroupLayout, BlendComponent, BlendFactor, BlendOperation, BlendState, Buffer,
    BufferUsages, ColorTargetState, ColorWrites, CommandEncoder, CompareFunction,
    DepthStencilState, FragmentState, MultisampleState, PipelineLayout, PrimitiveState,
    PrimitiveTopology, RenderPass, RenderPipeline, ShaderModule, VertexBufferLayout, VertexState,
    VertexStepMode,
};

/// Uploaded GPU vertex buffer for a [`WireOverlay`].
pub struct UploadedWire {
    buffer: Buffer,
    capacity: u64,
    vertex_count: u32,
    depth: WireDepth,
}

impl UploadedWire {
    /// Number of line segments stored on the GPU.
    #[must_use]
    pub const fn line_count(&self) -> u32 {
        self.vertex_count / 2
    }

    /// Depth testing mode of this wireframe overlay.
    #[must_use]
    pub const fn depth(&self) -> WireDepth {
        self.depth
    }

    /// Updates this GPU buffer in-place from `overlay`, growing only if needed.
    pub fn update(&mut self, renderer: &Renderer, overlay: &WireOverlay) {
        renderer.update_wire(self, overlay);
    }
}

/// Uploaded GPU geometry and textures for a [`BillboardBatch`].
pub struct UploadedBillboards {
    vertex_buffer: Buffer,
    vertex_capacity: u64,
    index_buffer: Buffer,
    index_capacity: u64,
    steps: Vec<BillboardStep>,
    default_bind_group: BindGroup,
    texture_bind_groups: Vec<BindGroup>,
    texture_hashes: Vec<u64>,
}

impl UploadedBillboards {
    /// Number of quads queued for drawing.
    #[must_use]
    pub fn quad_count(&self) -> u32 {
        self.steps.iter().map(|s| s.index_count / 6).sum()
    }

    /// Updates billboard quad geometry in-place and refreshes texture bind groups when textures change.
    pub fn update(&mut self, renderer: &Renderer, batch: &BillboardBatch, camera: Option<&Camera>) {
        renderer.update_billboards(self, batch, camera);
    }
}

/// Optional CPU-side overlays rendered alongside a [`Scene`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Overlays<'a> {
    /// Optional material variant index for the scene.
    pub variant: Option<usize>,
    /// Optional 3D wireframe line overlay.
    pub wire: Option<&'a WireOverlay>,
    /// Optional 3D camera-facing billboard batch.
    pub billboards: Option<&'a BillboardBatch>,
}

/// Optional uploaded GPU overlays rendered alongside an [`Uploaded`] scene.
#[derive(Clone, Copy, Default)]
pub struct UploadedOverlays<'a> {
    /// Optional material variant index for the scene.
    pub variant: Option<usize>,
    /// Optional uploaded 3D wireframe overlay.
    pub wire: Option<&'a UploadedWire>,
    /// Optional uploaded 3D billboard batch.
    pub billboards: Option<&'a UploadedBillboards>,
}

impl Renderer {
    /// Uploads `overlay`'s line segments onto the GPU.
    #[must_use]
    pub fn upload_wire(&self, overlay: &WireOverlay) -> UploadedWire {
        let bytes = overlay.pack_vertices();
        let min_size = WIRE_VERTEX_BYTES.max(64);
        let capacity = u64::try_from(bytes.len()).unwrap_or(u64::MAX).max(min_size);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ddon-render wire"),
            size: capacity,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        if !bytes.is_empty() {
            self.queue.write_buffer(&buffer, 0, &bytes);
        }
        let vertex_count = u32::try_from(overlay.len().saturating_mul(2)).unwrap_or(u32::MAX);
        UploadedWire {
            buffer,
            capacity,
            vertex_count,
            depth: overlay.depth,
        }
    }

    /// Updates `uploaded` in-place from `overlay`, reallocating the GPU buffer only when larger.
    pub fn update_wire(&self, uploaded: &mut UploadedWire, overlay: &WireOverlay) {
        let bytes = overlay.pack_vertices();
        let needed = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if needed > uploaded.capacity {
            let new_cap = needed.saturating_mul(2).max(64);
            uploaded.buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ddon-render wire"),
                size: new_cap,
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            uploaded.capacity = new_cap;
        }
        if !bytes.is_empty() {
            self.queue.write_buffer(&uploaded.buffer, 0, &bytes);
        }
        uploaded.vertex_count = u32::try_from(overlay.len().saturating_mul(2)).unwrap_or(u32::MAX);
        uploaded.depth = overlay.depth;
    }

    /// Uploads `batch`'s textures and billboard quads onto the GPU.
    pub fn upload_billboards(
        &self,
        batch: &BillboardBatch,
    ) -> Result<UploadedBillboards, RenderError> {
        self.upload_billboards_for_camera(batch, None)
    }

    /// Uploads `batch` onto the GPU, sorting alpha-blended quads back-to-front for `camera`.
    pub fn upload_billboards_for_camera(
        &self,
        batch: &BillboardBatch,
        camera: Option<&Camera>,
    ) -> Result<UploadedBillboards, RenderError> {
        let white = self.white_view()?.clone();
        let default_bind_group = self.billboard_texture_bind_group(&white);
        let texture_bind_groups = self.billboard_texture_bind_groups(&batch.textures)?;
        let plan = batch.plan_draws(camera);
        let vertex_capacity = u64::try_from(plan.vertex_bytes.len())
            .unwrap_or(u64::MAX)
            .max(BILLBOARD_VERTEX_BYTES * 4);
        let index_capacity = u64::try_from(plan.index_bytes.len())
            .unwrap_or(u64::MAX)
            .max(24);
        let vertex_buffer = self.create_rw_buffer(
            "ddon-render billboard vertices",
            vertex_capacity,
            BufferUsages::VERTEX,
        );
        let index_buffer = self.create_rw_buffer(
            "ddon-render billboard indices",
            index_capacity,
            BufferUsages::INDEX,
        );
        if !plan.vertex_bytes.is_empty() {
            self.queue
                .write_buffer(&vertex_buffer, 0, &plan.vertex_bytes);
        }
        if !plan.index_bytes.is_empty() {
            self.queue.write_buffer(&index_buffer, 0, &plan.index_bytes);
        }
        let texture_hashes = hash_textures(&batch.textures);
        Ok(UploadedBillboards {
            vertex_buffer,
            vertex_capacity,
            index_buffer,
            index_capacity,
            steps: plan.steps,
            default_bind_group,
            texture_bind_groups,
            texture_hashes,
        })
    }

    /// Updates `uploaded`'s quad buffers in-place from `batch`, rebuilding texture bind groups when
    /// `batch.textures` changes.
    pub fn update_billboards(
        &self,
        uploaded: &mut UploadedBillboards,
        batch: &BillboardBatch,
        camera: Option<&Camera>,
    ) {
        let new_hashes = hash_textures(&batch.textures);
        if new_hashes != uploaded.texture_hashes
            && let Ok(groups) = self.billboard_texture_bind_groups(&batch.textures)
        {
            uploaded.texture_bind_groups = groups;
            uploaded.texture_hashes = new_hashes;
        }
        let plan = batch.plan_draws(camera);
        let v_needed = u64::try_from(plan.vertex_bytes.len()).unwrap_or(u64::MAX);
        if v_needed > uploaded.vertex_capacity {
            let cap = v_needed.saturating_mul(2).max(BILLBOARD_VERTEX_BYTES * 4);
            uploaded.vertex_buffer =
                self.create_rw_buffer("ddon-render billboard vertices", cap, BufferUsages::VERTEX);
            uploaded.vertex_capacity = cap;
        }
        let i_needed = u64::try_from(plan.index_bytes.len()).unwrap_or(u64::MAX);
        if i_needed > uploaded.index_capacity {
            let cap = i_needed.saturating_mul(2).max(24);
            uploaded.index_buffer =
                self.create_rw_buffer("ddon-render billboard indices", cap, BufferUsages::INDEX);
            uploaded.index_capacity = cap;
        }
        if !plan.vertex_bytes.is_empty() {
            self.queue
                .write_buffer(&uploaded.vertex_buffer, 0, &plan.vertex_bytes);
        }
        if !plan.index_bytes.is_empty() {
            self.queue
                .write_buffer(&uploaded.index_buffer, 0, &plan.index_bytes);
        }
        uploaded.steps = plan.steps;
    }

    fn create_rw_buffer(&self, label: &'static str, size: u64, usage: BufferUsages) -> Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage: usage | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Encodes `wire` onto `target` preserving its existing colour and depth attachments.
    pub fn encode_wire(
        &self,
        wire: &UploadedWire,
        shot: &Shot,
        target: &Target,
        encoder: &mut CommandEncoder,
    ) {
        if wire.vertex_count == 0 {
            return;
        }
        let frame_bytes = frame_uniform_bytes(shot);
        let frame = self.frame(&frame_bytes);
        let mut pass = begin_load_pass(encoder, target, "ddon-render wire");
        self.encode_wire_in_pass(wire, &frame, &mut pass);
    }

    /// Encodes `billboards` onto `target` preserving its existing colour and depth attachments.
    pub fn encode_billboards(
        &self,
        billboards: &UploadedBillboards,
        shot: &Shot,
        target: &Target,
        encoder: &mut CommandEncoder,
    ) {
        if billboards.steps.is_empty() {
            return;
        }
        let basis_bytes = pack_billboard_basis(&shot.camera);
        let basis = self.billboard_basis_bind_group(&basis_bytes);
        let mut pass = begin_load_pass(encoder, target, "ddon-render billboards");
        self.encode_billboards_in_pass(billboards, &basis, &mut pass);
    }

    /// Encodes `uploaded` and optional `overlays` into `target` in one render pass.
    pub fn encode_with_overlays(
        &self,
        uploaded: &Uploaded,
        shot: &Shot,
        overlays: &UploadedOverlays<'_>,
        target: &Target,
        encoder: &mut CommandEncoder,
    ) {
        let meshes = overlays
            .variant
            .and_then(|idx| uploaded.variant_meshes.get(idx))
            .map_or(uploaded.plan.meshes.as_slice(), Vec::as_slice);
        let draw_list = DrawList::build(
            meshes,
            uploaded.surfaces.len(),
            uploaded.batches.len(),
            shot,
        );
        let frame = self.frame(&draw_list.frame_uniform);
        let basis_group = overlays
            .billboards
            .filter(|bb| !bb.steps.is_empty())
            .map(|_| self.billboard_basis_bind_group(&pack_billboard_basis(&shot.camera)));
        let [r, g, b, a] = draw_list.background;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ddon-render overlays"),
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
        self.encode_steps(uploaded, &draw_list, &mut pass);
        if let (Some(billboards), Some(basis)) = (overlays.billboards, basis_group.as_ref()) {
            self.encode_billboards_in_pass(billboards, basis, &mut pass);
        }
        if let Some(wire) = overlays.wire {
            self.encode_wire_in_pass(wire, &frame, &mut pass);
        }
    }

    /// Draws `scene` with `overlays` into an image of `view`'s size through a fitted camera.
    pub fn draw_with_overlays(
        &self,
        scene: &Scene,
        view: &View,
        overlays: &Overlays<'_>,
    ) -> Result<Image, RenderError> {
        validate_size(
            view.width,
            view.height,
            self.device.limits().max_texture_dimension_2d,
        )?;
        #[expect(
            clippy::cast_precision_loss,
            reason = "an image side is at most the device's largest texture, far below 2^24"
        )]
        let aspect = view.width as f32 / view.height as f32;
        let mut bounds = scene.bounds();
        if let Some(wb) = overlays.wire.and_then(WireOverlay::bounds) {
            bounds = Some(bounds.map_or(wb, |b| b.union(wb)));
        }
        if let Some(bb) = overlays.billboards.and_then(BillboardBatch::bounds) {
            bounds = Some(bounds.map_or(bb, |b| b.union(bb)));
        }
        let shot = Shot {
            camera: Camera::fit(bounds.unwrap_or(EMPTY_BOUNDS), aspect),
            look: view.look,
            background: view.background,
        };
        self.draw_shot_with_overlays(scene, &shot, overlays, view.width, view.height)
    }

    /// Draws `scene` with `overlays` into an image of `width` by `height` pixels through `shot`.
    pub fn draw_shot_with_overlays(
        &self,
        scene: &Scene,
        shot: &Shot,
        overlays: &Overlays<'_>,
        width: u32,
        height: u32,
    ) -> Result<Image, RenderError> {
        validate_size(width, height, self.device.limits().max_texture_dimension_2d)?;
        let _frustum = Frustum::from_view_projection(shot.camera.view_projection());
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let uploaded = self.upload(scene)?;
        let uploaded_wire = overlays.wire.map(|w| self.upload_wire(w));
        let uploaded_billboards = overlays
            .billboards
            .map(|b| self.upload_billboards_for_camera(b, Some(&shot.camera)))
            .transpose()?;
        let target = self.target(width, height)?;
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ddon-render overlays"),
            });
        self.encode_with_overlays(
            &uploaded,
            shot,
            &UploadedOverlays {
                variant: overlays.variant,
                wire: uploaded_wire.as_ref(),
                billboards: uploaded_billboards.as_ref(),
            },
            &target,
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

    /// Renders already-uploaded `uploaded` and `overlays` into an offscreen image of `width` by
    /// `height` pixels through `shot`.
    pub fn render_uploaded(
        &self,
        uploaded: &Uploaded,
        shot: &Shot,
        overlays: &UploadedOverlays<'_>,
        width: u32,
        height: u32,
    ) -> Result<Image, RenderError> {
        validate_size(width, height, self.device.limits().max_texture_dimension_2d)?;
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let target = self.target(width, height)?;
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ddon-render uploaded"),
            });
        self.encode_with_overlays(uploaded, shot, overlays, &target, &mut encoder);
        let layout = ReadbackLayout::new(width, height, wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let readback = copy(self, &target.resolved, layout, &mut encoder);
        self.queue.submit([encoder.finish()]);
        if let Some(error) = now(scope.pop()).flatten() {
            return Err(RenderError::Device(error.to_string()));
        }
        read_back(self, &readback, layout)
    }

    fn encode_wire_in_pass(
        &self,
        wire: &UploadedWire,
        frame: &BindGroup,
        pass: &mut RenderPass<'_>,
    ) {
        if wire.vertex_count == 0 {
            return;
        }
        pass.set_pipeline(self.wire_pipeline(wire.depth));
        pass.set_bind_group(0, frame, &[]);
        pass.set_vertex_buffer(0, wire.buffer.slice(..));
        pass.draw(0..wire.vertex_count, 0..1);
    }

    fn encode_billboards_in_pass(
        &self,
        billboards: &UploadedBillboards,
        basis: &BindGroup,
        pass: &mut RenderPass<'_>,
    ) {
        if billboards.steps.is_empty() {
            return;
        }
        pass.set_bind_group(0, basis, &[]);
        pass.set_vertex_buffer(0, billboards.vertex_buffer.slice(..));
        pass.set_index_buffer(billboards.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        let mut current_blend = None;
        let mut current_tex: Option<Option<usize>> = None;
        for step in &billboards.steps {
            if current_blend != Some(step.blend) {
                pass.set_pipeline(self.billboard_pipeline(step.blend));
                current_blend = Some(step.blend);
            }
            if current_tex != Some(step.texture) {
                let bg = step
                    .texture
                    .and_then(|idx| billboards.texture_bind_groups.get(idx))
                    .unwrap_or(&billboards.default_bind_group);
                pass.set_bind_group(1, bg, &[]);
                current_tex = Some(step.texture);
            }
            pass.draw_indexed(
                step.first_index..step.first_index + step.index_count,
                0,
                0..1,
            );
        }
    }

    fn wire_pipeline(&self, depth: WireDepth) -> &RenderPipeline {
        let idx = match depth {
            WireDepth::Tested => 0,
            WireDepth::Always => 1,
        };
        self.wire_pipelines[idx].get_or_init(|| {
            let module = self.wire_shader_module();
            let layout = self.wire_layout();
            create_wire_pipeline(&self.device, module, layout, depth)
        })
    }

    fn wire_shader_module(&self) -> &ShaderModule {
        self.wire_module.get_or_init(|| {
            self.device
                .create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("ddon-render wire"),
                    source: wgpu::ShaderSource::Wgsl(include_str!("../wire.wgsl").into()),
                })
        })
    }

    fn wire_layout(&self) -> &PipelineLayout {
        self.wire_pipeline_layout.get_or_init(|| {
            self.device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("ddon-render wire"),
                    bind_group_layouts: &[Some(&self.frame_layout)],
                    immediate_size: 0,
                })
        })
    }

    fn billboard_texture_bind_groups(
        &self,
        images: &[Image],
    ) -> Result<Vec<BindGroup>, RenderError> {
        let mut groups = Vec::with_capacity(images.len());
        for image in images {
            let view =
                self.texture(image, ImageKind::ColorSrgb)
                    .ok_or_else(|| RenderError::Size {
                        width: image.width,
                        height: image.height,
                        reason: "billboard texture dimensions or pixel length invalid".to_owned(),
                    })?;
            groups.push(self.billboard_texture_bind_group(&view));
        }
        Ok(groups)
    }

    fn billboard_tex_group_layout(&self) -> &BindGroupLayout {
        self.billboard_tex_layout.get_or_init(|| {
            super::layout(
                &self.device,
                &[super::texture_entry(0), super::sampler_entry(1)],
            )
        })
    }

    fn billboard_sampler_cached(&self) -> &wgpu::Sampler {
        self.billboard_sampler.get_or_init(|| {
            self.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("ddon-render billboard"),
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..wgpu::SamplerDescriptor::default()
            })
        })
    }

    fn billboard_texture_bind_group(&self, view: &wgpu::TextureView) -> BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ddon-render billboard texture"),
            layout: self.billboard_tex_group_layout(),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(self.billboard_sampler_cached()),
                },
            ],
        })
    }

    fn billboard_basis_bind_group(&self, bytes: &[u8; BILLBOARD_BASIS_BYTES]) -> BindGroup {
        let buffer = self.buffer_aligned(bytes, BufferUsages::UNIFORM);
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ddon-render billboard basis"),
            layout: &self.frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
    }

    fn billboard_pipeline(&self, blend: BillboardBlend) -> &RenderPipeline {
        let idx = match blend {
            BillboardBlend::Alpha => 0,
            BillboardBlend::Additive => 1,
        };
        self.billboard_pipelines[idx].get_or_init(|| {
            let module = self.billboard_module.get_or_init(|| {
                self.device
                    .create_shader_module(wgpu::ShaderModuleDescriptor {
                        label: Some("ddon-render billboard"),
                        source: wgpu::ShaderSource::Wgsl(include_str!("../billboard.wgsl").into()),
                    })
            });
            let layout = self.billboard_pipeline_layout.get_or_init(|| {
                self.device
                    .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some("ddon-render billboard"),
                        bind_group_layouts: &[
                            Some(&self.frame_layout),
                            Some(self.billboard_tex_group_layout()),
                        ],
                        immediate_size: 0,
                    })
            });
            create_billboard_pipeline(&self.device, module, layout, blend)
        })
    }
}

fn begin_load_pass<'a>(
    encoder: &'a mut CommandEncoder,
    target: &'a Target,
    label: &'static str,
) -> RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &target.color,
            depth_slice: None,
            resolve_target: Some(&target.resolved_view),
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &target.depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

fn create_wire_pipeline(
    device: &wgpu::Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
    depth: WireDepth,
) -> RenderPipeline {
    let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4];
    let compare = match depth {
        WireDepth::Tested => CompareFunction::GreaterEqual,
        WireDepth::Always => CompareFunction::Always,
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ddon-render wire"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some("vs_wire"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(VertexBufferLayout {
                array_stride: WIRE_VERTEX_BYTES,
                step_mode: VertexStepMode::Vertex,
                attributes: &attributes,
            })],
        },
        primitive: PrimitiveState {
            topology: PrimitiveTopology::LineList,
            cull_mode: None,
            ..PrimitiveState::default()
        },
        depth_stencil: Some(DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(false),
            depth_compare: Some(compare),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: MultisampleState {
            count: SAMPLES,
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        fragment: Some(FragmentState {
            module,
            entry_point: Some("fs_wire"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(ColorTargetState {
                format: COLOR,
                blend: Some(BlendState::ALPHA_BLENDING),
                write_mask: ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn create_billboard_pipeline(
    device: &wgpu::Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
    blend: BillboardBlend,
) -> RenderPipeline {
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x2,
        2 => Float32x2,
        3 => Float32x4
    ];
    let blend_state = match blend {
        BillboardBlend::Alpha => BlendState::ALPHA_BLENDING,
        BillboardBlend::Additive => BlendState {
            color: BlendComponent {
                src_factor: BlendFactor::SrcAlpha,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
            alpha: BlendComponent {
                src_factor: BlendFactor::Zero,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
        },
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ddon-render billboard"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some("vs_billboard"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(VertexBufferLayout {
                array_stride: BILLBOARD_VERTEX_BYTES,
                step_mode: VertexStepMode::Vertex,
                attributes: &attributes,
            })],
        },
        primitive: PrimitiveState {
            topology: PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..PrimitiveState::default()
        },
        depth_stencil: Some(DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(false),
            depth_compare: Some(CompareFunction::GreaterEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: MultisampleState {
            count: SAMPLES,
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        fragment: Some(FragmentState {
            module,
            entry_point: Some("fs_billboard"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(ColorTargetState {
                format: COLOR,
                blend: Some(blend_state),
                write_mask: ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn hash_textures(textures: &[Image]) -> Vec<u64> {
    textures
        .iter()
        .map(|img| {
            let mut h = DefaultHasher::new();
            img.width.hash(&mut h);
            img.height.hash(&mut h);
            img.pixels.hash(&mut h);
            h.finish()
        })
        .collect()
}
