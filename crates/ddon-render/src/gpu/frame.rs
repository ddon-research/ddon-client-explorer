//! A scene's resources on the device, a frame of it encoded into a target, and one frame drawn
//! and read back.

pub use crate::plan::Shot;

use super::upload::extent;
use super::{COLOR, DEPTH, Renderer, SAMPLES, View, now};
use crate::RenderError;
use crate::plan::{
    BatchLimits, DrawList, DrawPass, ReadbackLayout, ScenePlan, fitted_shot, image_kinds,
    validate_size,
};
use crate::scene::{Image, Scene};
use std::sync::OnceLock;
use wgpu::{BindGroup, Buffer, BufferUsages, CommandEncoder, Texture, TextureView};

/// A scene's resources on the device, made once and drawn in any number of frames: each
/// material's bind group by its index, merged geometry batches, and the planned draw slices.
pub struct Uploaded {
    surfaces: Vec<BindGroup>,
    batches: Vec<Batch>,
    plan: ScenePlan,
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
}

/// One merged geometry batch on the device: vertices, triangle indices, and wireframe edge
/// indices built lazily on first edge draw.
struct Batch {
    vertices: Buffer,
    triangles: Buffer,
    edges: OnceLock<Option<Buffer>>,
}

/// What a frame is drawn into: the multisampled colour and depth, and the colour resolved to
/// one sample per pixel, which is read back or sampled into a window ([`super::Blit`]).
pub struct Target {
    width: u32,
    height: u32,
    color: TextureView,
    depth: TextureView,
    resolved: Texture,
    resolved_view: TextureView,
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
        // The images go first, the largest part: where they leave the device short of memory,
        // the triangles are not put on it.
        let kinds = image_kinds(&scene.materials, scene.images.len());
        let textures = self.within_memory(|| {
            Ok(scene
                .images
                .iter()
                .zip(&kinds)
                .map(|(image, &kind)| self.texture(image, kind))
                .collect::<Vec<_>>())
        })?;
        self.within_memory(|| self.upload_with(scene, &textures))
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
        let surfaces = self.surfaces(&scene.materials, textures)?;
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
        Ok(Uploaded {
            surfaces,
            batches,
            plan,
        })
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
        let draw_list = DrawList::build(
            &uploaded.plan.meshes,
            uploaded.surfaces.len(),
            uploaded.batches.len(),
            shot,
        );
        let frame = self.frame(&draw_list.frame_uniform);
        let [r, g, b, a] = draw_list.background;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ddon-render"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.color,
                depth_slice: None,
                resolve_target: Some(&target.resolved_view),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &target.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &frame, &[]);
        self.encode_steps(uploaded, &draw_list, &mut pass);
    }

    fn encode_steps(
        &self,
        uploaded: &Uploaded,
        draw_list: &DrawList,
        pass: &mut wgpu::RenderPass<'_>,
    ) {
        for step in &draw_list.steps {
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
            if let Some(pipeline) = step.set_pipeline {
                pass.set_pipeline(self.pipeline(pipeline));
            }
            if let Some(material) = step.set_material
                && let Some(surface) = uploaded.surfaces.get(material)
            {
                pass.set_bind_group(1, surface, &[]);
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
    renderer.encode(&uploaded, shot, &target, &mut encoder);
    let layout = ReadbackLayout::new(width, height, wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = copy(renderer, &target.resolved, layout, &mut encoder);
    renderer.queue.submit([encoder.finish()]);
    if let Some(error) = now(scope.pop()).flatten() {
        return Err(RenderError::Device(error.to_string()));
    }
    read_back(renderer, &readback, layout)
}

/// A buffer the resolved image is copied into, with `layout`.
fn copy(
    renderer: &Renderer,
    resolved: &Texture,
    layout: ReadbackLayout,
    encoder: &mut CommandEncoder,
) -> Buffer {
    let readback = renderer.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ddon-render readback"),
        size: layout.byte_size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: resolved,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(layout.bytes_per_row),
                rows_per_image: Some(layout.height),
            },
        },
        extent(layout.width, layout.height),
    );
    readback
}

/// The image in `readback`, laid out by `layout`.
fn read_back(
    renderer: &Renderer,
    readback: &Buffer,
    layout: ReadbackLayout,
) -> Result<Image, RenderError> {
    let failed = |error: &dyn std::fmt::Display| RenderError::Readback(error.to_string());
    let (sender, receiver) = std::sync::mpsc::channel();
    readback.map_async(wgpu::MapMode::Read, .., move |result| {
        sender.send(result).ok();
    });
    renderer
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| failed(&error))?;
    receiver
        .recv()
        .map_err(|error| failed(&error))?
        .map_err(|error| failed(&error))?;
    let mapped = readback
        .get_mapped_range(..)
        .map_err(|error| failed(&error))?;
    let image = layout.unpack(&mapped);
    drop(mapped);
    readback.unmap();
    Ok(image)
}
