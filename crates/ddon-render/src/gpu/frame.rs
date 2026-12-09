//! A scene's resources on the device, a frame of it encoded into a target, and one frame drawn
//! and read back.

use super::upload::{extent, push_indices, push_vertex};
use super::{
    COLOR, DEPTH, Fill, Look, Pipeline, Primitives, Renderer, SAMPLES, Shading, VERTEX_BYTES, View,
    now,
};
use crate::RenderError;
use crate::camera::{Bounds, Camera};
use crate::scene::{Alpha, Draw, Image, Material, Scene};
use glam::Vec3;
use std::sync::OnceLock;
use wgpu::{BindGroup, Buffer, BufferUsages, CommandEncoder, Texture, TextureView};

/// The direction towards the key light: above, to the camera's left and in front.
const LIGHT: Vec3 = Vec3::new(0.2, 0.8, 0.6);

/// The bounds framed when nothing is drawn: a unit box at the origin.
const EMPTY: Bounds = Bounds {
    min: Vec3::splat(-0.5),
    max: Vec3::splat(0.5),
};

/// A scene's resources on the device, made once and drawn in any number of frames: each
/// material's bind group by its index, merged geometry batches, and each draw's ranges.
pub struct Uploaded {
    surfaces: Vec<BindGroup>,
    batches: Vec<Batch>,
    meshes: Vec<Mesh>,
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
    edge_source: Vec<u32>,
}

/// One draw's slice within a [`Batch`], its material and the pipeline its faces take.
struct Mesh {
    batch: usize,
    base_vertex: i32,
    first_index: u32,
    triangle_indices: u32,
    edge_first: u32,
    edge_indices: u32,
    material: usize,
    pipeline: Pipeline,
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

/// What one frame shows: the camera, how the scene is drawn and what shows behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub camera: Camera,
    pub look: Look,
    /// Linear RGBA.
    pub background: [f64; 4],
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
        let textures = self.within_memory(|| {
            Ok(scene
                .images
                .iter()
                .map(|image| self.texture(image))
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
        let (batches, meshes) = self.build_batches(scene);
        Ok(Uploaded {
            surfaces,
            batches,
            meshes,
        })
    }

    fn build_batches(&self, scene: &Scene) -> (Vec<Batch>, Vec<Mesh>) {
        let max_buf = self.device.limits().max_buffer_size;
        let max_verts = usize::try_from(i32::MAX).unwrap_or(usize::MAX);
        let max_edges = usize::try_from(u32::MAX).unwrap_or(usize::MAX);
        let mut batches = Vec::new();
        let mut meshes = Vec::with_capacity(scene.draws.len());
        let mut pending: Vec<(&Draw, &Material)> = Vec::new();
        let (mut v_bytes, mut i_bytes, mut v_count, mut i_count) = (0u64, 0u64, 0usize, 0usize);

        for draw in &scene.draws {
            let Some(material) = scene.materials.get(draw.material) else {
                continue;
            };
            let draw_v_bytes = u64::try_from(draw.vertices.len())
                .unwrap_or(u64::MAX)
                .saturating_mul(VERTEX_BYTES);
            let draw_i_bytes = u64::try_from(draw.indices.len())
                .unwrap_or(u64::MAX)
                .saturating_mul(4);
            let fits = v_bytes.saturating_add(draw_v_bytes) <= max_buf
                && i_bytes.saturating_add(draw_i_bytes).saturating_mul(2) <= max_buf
                && v_count.saturating_add(draw.vertices.len()) <= max_verts
                && i_count.saturating_add(draw.indices.len()).saturating_mul(2) <= max_edges;
            if !pending.is_empty() && !fits {
                let batch_idx = batches.len();
                batches.push(self.flush_batch(&pending, batch_idx, &mut meshes));
                pending.clear();
                (v_bytes, i_bytes, v_count, i_count) = (0, 0, 0, 0);
            }
            v_bytes = v_bytes.saturating_add(draw_v_bytes);
            i_bytes = i_bytes.saturating_add(draw_i_bytes);
            v_count = v_count.saturating_add(draw.vertices.len());
            i_count = i_count.saturating_add(draw.indices.len());
            pending.push((draw, material));
        }
        if !pending.is_empty() {
            let batch_idx = batches.len();
            batches.push(self.flush_batch(&pending, batch_idx, &mut meshes));
        }
        (batches, meshes)
    }

    fn flush_batch(
        &self,
        pending: &[(&Draw, &Material)],
        batch_idx: usize,
        meshes: &mut Vec<Mesh>,
    ) -> Batch {
        let total_v: usize = pending.iter().map(|(d, _)| d.vertices.len()).sum();
        let total_i: usize = pending.iter().map(|(d, _)| d.indices.len()).sum();
        let total_tris: usize = pending
            .iter()
            .map(|(d, _)| d.indices.as_chunks::<3>().0.len() * 3)
            .sum();
        let mut v_bytes = Vec::with_capacity(total_v * usize::try_from(VERTEX_BYTES).unwrap_or(48));
        let mut t_bytes = Vec::with_capacity(total_i * 4);
        let mut edge_source = Vec::with_capacity(total_tris);
        let (mut v_cursor, mut i_cursor) = (0usize, 0usize);

        for &(draw, material) in pending {
            let tri_slice = draw.indices.as_chunks::<3>().0.as_flattened();
            let base_vertex = i32::try_from(v_cursor).unwrap_or(0);
            let first_index = u32::try_from(i_cursor).unwrap_or(0);
            let triangle_indices = u32::try_from(draw.indices.len()).unwrap_or(0);
            let edge_first = u32::try_from(edge_source.len() * 2).unwrap_or(0);
            let edge_indices = u32::try_from(tri_slice.len() * 2).unwrap_or(0);
            for vertex in &draw.vertices {
                push_vertex(&mut v_bytes, vertex);
            }
            push_indices(&mut t_bytes, &draw.indices);
            edge_source.extend_from_slice(tri_slice);
            v_cursor += draw.vertices.len();
            i_cursor += draw.indices.len();
            meshes.push(Mesh {
                batch: batch_idx,
                base_vertex,
                first_index,
                triangle_indices,
                edge_first,
                edge_indices,
                material: draw.material,
                pipeline: Pipeline {
                    blend: material.alpha == Alpha::Blend,
                    double_sided: material.double_sided,
                },
            });
        }
        Batch {
            vertices: self.buffer_aligned(&v_bytes, BufferUsages::VERTEX),
            triangles: self.buffer_aligned(&t_bytes, BufferUsages::INDEX),
            edges: OnceLock::new(),
            edge_source,
        }
    }

    /// A target of `width` by `height` pixels.
    ///
    /// # Errors
    ///
    /// The size is zero or past the device's largest texture, or the device ran out of memory.
    pub fn target(&self, width: u32, height: u32) -> Result<Target, RenderError> {
        check_size(self, width, height)?;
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
        let shading = match shot.look.shading {
            Shading::Lit => 0.0,
            Shading::Normals => 1.0,
        };
        let frame = self.frame(
            shot.camera.view_projection(),
            LIGHT.normalize().extend(shading),
        );
        let [r, g, b, a] = shot.background;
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
        self.encode_passes(uploaded, shot.look.fill, &mut pass);
    }

    fn encode_passes(&self, uploaded: &Uploaded, fill: Fill, pass: &mut wgpu::RenderPass<'_>) {
        // `Some(blended)` draws the faces of the opaque or the blended primitives, `None` the
        // edges of every primitive.
        let passes: &[Option<bool>] = match fill {
            Fill::Faces => &[Some(false), Some(true)],
            Fill::Edges => &[None],
        };
        let mut current_batch = None;
        let mut current_pipeline = None;
        let mut current_material = None;
        for &blended in passes {
            for mesh in &uploaded.meshes {
                let Some(surface) = uploaded.surfaces.get(mesh.material) else {
                    continue;
                };
                let Some(batch) = uploaded.batches.get(mesh.batch) else {
                    continue;
                };
                let (primitives, index_buf, first, count, pipeline_key) = match blended {
                    Some(blended) if mesh.pipeline.blend != blended => continue,
                    Some(_) => (
                        Primitives::Faces(mesh.pipeline),
                        &batch.triangles,
                        mesh.first_index,
                        mesh.triangle_indices,
                        u8::try_from(mesh.pipeline.index()).unwrap_or(0),
                    ),
                    None => {
                        let Some(edges) = batch
                            .edges
                            .get_or_init(|| self.edges_buffer(&batch.edge_source))
                        else {
                            continue;
                        };
                        (
                            Primitives::Edges,
                            edges,
                            mesh.edge_first,
                            mesh.edge_indices,
                            4,
                        )
                    }
                };
                if count == 0 {
                    continue;
                }
                if current_pipeline != Some(pipeline_key) {
                    pass.set_pipeline(self.pipeline(primitives));
                    current_pipeline = Some(pipeline_key);
                }
                if current_material != Some(mesh.material) {
                    pass.set_bind_group(1, surface, &[]);
                    current_material = Some(mesh.material);
                }
                if current_batch != Some(mesh.batch) {
                    pass.set_vertex_buffer(0, batch.vertices.slice(..));
                    pass.set_index_buffer(index_buf.slice(..), wgpu::IndexFormat::Uint32);
                    current_batch = Some(mesh.batch);
                }
                pass.draw_indexed(first..first + count, mesh.base_vertex, 0..1);
            }
        }
    }
}

pub(super) fn draw(renderer: &Renderer, scene: &Scene, view: &View) -> Result<Image, RenderError> {
    #[expect(
        clippy::cast_precision_loss,
        reason = "an image side is at most the device's largest texture, far below 2^24"
    )]
    let aspect = view.width as f32 / view.height as f32;
    let shot = Shot {
        camera: Camera::fit(scene.bounds().unwrap_or(EMPTY), aspect),
        look: view.look,
        background: view.background,
    };
    draw_shot(renderer, scene, &shot, view.width, view.height)
}

pub(super) fn draw_shot(
    renderer: &Renderer,
    scene: &Scene,
    shot: &Shot,
    width: u32,
    height: u32,
) -> Result<Image, RenderError> {
    check_size(renderer, width, height)?;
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
    let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let view = View {
        width,
        height,
        background: shot.background,
        look: shot.look,
    };
    let readback = copy(renderer, &target.resolved, row, &view, &mut encoder);
    renderer.queue.submit([encoder.finish()]);
    if let Some(error) = now(scope.pop()).flatten() {
        return Err(RenderError::Device(error.to_string()));
    }
    read_back(renderer, &readback, row, &view)
}

fn check_size(renderer: &Renderer, width: u32, height: u32) -> Result<(), RenderError> {
    let largest = renderer.device.limits().max_texture_dimension_2d;
    let refused = |reason: String| RenderError::Size {
        width,
        height,
        reason,
    };
    if width == 0 || height == 0 {
        return Err(refused("an image needs a pixel".to_owned()));
    }
    if width > largest || height > largest {
        return Err(refused(format!(
            "the device's largest image is {largest} pixels a side"
        )));
    }
    Ok(())
}

/// A buffer the resolved image is copied into, rows `row` bytes apart.
fn copy(
    renderer: &Renderer,
    resolved: &Texture,
    row: u32,
    view: &View,
    encoder: &mut CommandEncoder,
) -> Buffer {
    let readback = renderer.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ddon-render readback"),
        size: u64::from(row) * u64::from(view.height),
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
                bytes_per_row: Some(row),
                rows_per_image: Some(view.height),
            },
        },
        extent(view.width, view.height),
    );
    readback
}

/// The image in `readback`, rows `row` bytes apart.
fn read_back(
    renderer: &Renderer,
    readback: &Buffer,
    row: u32,
    view: &View,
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
    let width = usize::try_from(view.width * 4).map_err(|error| failed(&error))?;
    let stride = usize::try_from(row).map_err(|error| failed(&error))?;
    let pixels = mapped
        .chunks(stride)
        .flat_map(|line| line.get(..width).unwrap_or_default())
        .copied()
        .collect();
    drop(mapped);
    readback.unmap();
    Ok(Image {
        width: view.width,
        height: view.height,
        pixels,
    })
}
