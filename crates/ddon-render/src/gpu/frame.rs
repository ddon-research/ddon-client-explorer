//! One scene drawn and read back.

use super::upload::extent;
use super::{COLOR, DEPTH, Pipeline, Renderer, SAMPLES, View, now};
use crate::RenderError;
use crate::camera::{Bounds, Camera};
use crate::scene::{Alpha, Image, Scene};
use glam::Vec3;
use wgpu::{BindGroup, Buffer, CommandEncoder, Texture, TextureView};

/// The direction towards the key light: above, to the camera's left and in front.
const LIGHT: Vec3 = Vec3::new(0.2, 0.8, 0.6);

/// The bounds framed when nothing is drawn: a unit box at the origin.
const EMPTY: Bounds = Bounds {
    min: Vec3::splat(-0.5),
    max: Vec3::splat(0.5),
};

/// A scene's resources on the device: the camera and light, each material's bind group by
/// its index, and each draw's vertex and index buffers.
struct Resources {
    frame: BindGroup,
    surfaces: Vec<BindGroup>,
    meshes: Vec<(Buffer, Buffer)>,
}

/// What a frame is drawn into: the multisampled colour and depth, and the colour resolved to
/// one sample per pixel, which is read back.
struct Targets {
    color: TextureView,
    depth: TextureView,
    resolved: Texture,
    resolved_view: TextureView,
}

pub(super) fn draw(renderer: &Renderer, scene: &Scene, view: &View) -> Result<Image, RenderError> {
    check_size(renderer, view)?;
    let scope = renderer
        .device
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let resources = resources(renderer, scene, view)?;
    let targets = targets(renderer, view);
    let mut encoder = renderer
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("ddon-render"),
        });
    encode(renderer, scene, &resources, &targets, view, &mut encoder);
    let row = (view.width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = copy(renderer, &targets.resolved, row, view, &mut encoder);
    renderer.queue.submit([encoder.finish()]);
    if let Some(error) = now(scope.pop()).flatten() {
        return Err(RenderError::Device(error.to_string()));
    }
    read_back(renderer, &readback, row, view)
}

fn check_size(renderer: &Renderer, view: &View) -> Result<(), RenderError> {
    let largest = renderer.device.limits().max_texture_dimension_2d;
    let refused = |reason: String| RenderError::Size {
        width: view.width,
        height: view.height,
        reason,
    };
    if view.width == 0 || view.height == 0 {
        return Err(refused("an image needs a pixel".to_owned()));
    }
    if view.width > largest || view.height > largest {
        return Err(refused(format!(
            "the device's largest image is {largest} pixels a side"
        )));
    }
    Ok(())
}

fn resources(renderer: &Renderer, scene: &Scene, view: &View) -> Result<Resources, RenderError> {
    #[expect(
        clippy::cast_precision_loss,
        reason = "an image side is at most the device's largest texture, far below 2^24"
    )]
    let aspect = view.width as f32 / view.height as f32;
    let camera = Camera::fit(scene.bounds().unwrap_or(EMPTY), aspect);
    let white = renderer
        .white()
        .ok_or_else(|| RenderError::Device("a one-pixel texture was refused".to_owned()))?;
    let textures: Vec<_> = scene
        .images
        .iter()
        .map(|image| renderer.texture(image))
        .collect();
    Ok(Resources {
        frame: renderer.frame(camera.view_projection(), LIGHT.normalize()),
        surfaces: scene
            .materials
            .iter()
            .map(|material| renderer.surface(material, &textures, &white))
            .collect(),
        meshes: scene.draws.iter().map(|draw| renderer.mesh(draw)).collect(),
    })
}

fn targets(renderer: &Renderer, view: &View) -> Targets {
    let (width, height) = (view.width, view.height);
    let default = wgpu::TextureViewDescriptor::default();
    let resolved = renderer.target(width, height, COLOR, 1);
    Targets {
        color: renderer
            .target(width, height, COLOR, SAMPLES)
            .create_view(&default),
        depth: renderer
            .target(width, height, DEPTH, SAMPLES)
            .create_view(&default),
        resolved_view: resolved.create_view(&default),
        resolved,
    }
}

/// The render pass: the opaque and masked primitives first, then the blended ones over them.
fn encode(
    renderer: &Renderer,
    scene: &Scene,
    resources: &Resources,
    targets: &Targets,
    view: &View,
    encoder: &mut CommandEncoder,
) {
    let [r, g, b, a] = view.background;
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("ddon-render"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &targets.color,
            depth_slice: None,
            resolve_target: Some(&targets.resolved_view),
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                store: wgpu::StoreOp::Discard,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &targets.depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Discard,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_bind_group(0, &resources.frame, &[]);
    for blended in [false, true] {
        for (draw, (vertices, indices)) in scene.draws.iter().zip(&resources.meshes) {
            let (Some(material), Some(surface)) = (
                scene.materials.get(draw.material),
                resources.surfaces.get(draw.material),
            ) else {
                continue;
            };
            if (material.alpha == Alpha::Blend) != blended {
                continue;
            }
            let pipeline = Pipeline {
                blend: blended,
                double_sided: material.double_sided,
            };
            let Ok(count) = u32::try_from(draw.indices.len()) else {
                continue;
            };
            let pipeline = renderer.pipeline(pipeline);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, surface, &[]);
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..count, 0, 0..1);
        }
    }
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
