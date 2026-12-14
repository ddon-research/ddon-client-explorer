//! A scene drawn on a device opened by its caller, as a window opens its own: put on the
//! device once, a frame encoded into a target through an orbiting camera, then drawn into the
//! caller's own pass of one sample with no depth. Without a device each test prints
//! `unavailable` with the reason and checks nothing.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_render::glam::Vec3;
use ddon_render::{
    Blit, Camera, Draw, Fill, Look, Material, Projection, Renderer, Scene, Shot, Vertex, View,
};
use rstest::rstest;
use support::Quad;

const SIZE: u32 = 32;

/// A device of the caller's, and the renderer on it.
struct Opened {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: Renderer,
}

/// The caller's device and the renderer on it, opened once for every test: a process's
/// devices on one adapter are one device; `None` without an adapter.
fn opened() -> Option<&'static Opened> {
    static OPENED: std::sync::OnceLock<Option<Opened>> = std::sync::OnceLock::new();
    OPENED.get_or_init(open).as_ref()
}

fn open() -> Option<Opened> {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::DX12 | wgpu::Backends::VULKAN;
    let instance = wgpu::Instance::new(descriptor);
    let adapter = pollster(instance.request_adapter(&wgpu::RequestAdapterOptions::default()));
    let Some(Ok(adapter)) = adapter else {
        eprintln!("window pass: unavailable (no adapter)");
        return None;
    };
    let Some(Ok((device, queue))) =
        pollster(adapter.request_device(&wgpu::DeviceDescriptor::default()))
    else {
        eprintln!("window pass: unavailable (the device did not open)");
        return None;
    };
    let renderer = Renderer::on_device(device.clone(), queue.clone(), &adapter.get_info())
        .expect("the renderer opens on the device");
    Some(Opened {
        device,
        queue,
        renderer,
    })
}

/// wgpu's native futures are ready when first polled.
fn pollster<F: std::future::Future>(future: F) -> Option<F::Output> {
    let mut future = std::pin::pin!(future);
    match future
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(output) => Some(output),
        std::task::Poll::Pending => None,
    }
}

/// The centre pixel of the quad drawn into a window's texture of `format`.
fn centre_in(
    Opened {
        device,
        queue,
        renderer,
    }: &Opened,
    format: wgpu::TextureFormat,
) -> [u8; 4] {
    let scene = support::read(&Quad::default().document()).expect("the document reads");
    let uploaded = renderer.upload(&scene).expect("the scene uploads");
    let target = renderer.target(SIZE, SIZE).expect("a target");
    let bounds = scene.bounds().expect("the quad has bounds");
    let shot = Shot {
        camera: Camera::fit(bounds, 1.0),
        look: Look::default(),
        background: View::BACKGROUND,
    };
    let blit = Blit::new(renderer, format);
    let source = blit.source(renderer, &target);
    let window = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("window"),
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = window.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    renderer.encode(&uploaded, &shot, &target, &mut encoder);
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("window"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        blit.paint(&mut pass, &source);
    }
    let row = (SIZE * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: u64::from(row * SIZE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        window.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(SIZE),
            },
        },
        wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    readback.map_async(wgpu::MapMode::Read, .., |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the device finishes");
    let mapped = readback.get_mapped_range(..).expect("the buffer maps");
    let at = usize::try_from(row * (SIZE / 2) + (SIZE / 2) * 4).expect("small");
    let mut pixel: [u8; 4] = mapped[at..at + 4].try_into().expect("four bytes");
    if format == wgpu::TextureFormat::Bgra8Unorm {
        pixel.swap(0, 2);
    }
    pixel
}

/// The quad's vertex colour (1, 0.5, 0.25), lit and stored as sRGB.
fn vertex_coloured([r, g, b, _]: [u8; 4]) -> bool {
    r > 180 && g > 100 && g < r && b < g
}

#[rstest]
#[case::an_srgb_window(wgpu::TextureFormat::Rgba8UnormSrgb)]
#[case::a_window_that_stores_values_as_they_come(wgpu::TextureFormat::Bgra8Unorm)]
fn a_frame_is_drawn_into_the_window_s_own_pass(#[case] format: wgpu::TextureFormat) {
    let Some(opened) = opened() else {
        return;
    };
    let pixel = centre_in(opened, format);
    assert!(vertex_coloured(pixel), "the centre is {pixel:?}");
}

fn draw_shot_centre(opened: &Opened, scene: &Scene, camera: Camera) -> [u8; 4] {
    let Opened {
        device,
        queue,
        renderer,
    } = opened;
    let uploaded = renderer.upload(scene).expect("uploads");
    let target = renderer.target(SIZE, SIZE).expect("target");
    let shot = Shot {
        camera,
        look: Look::default(),
        background: [0.0, 0.0, 1.0, 1.0],
    };
    let blit = Blit::new(renderer, wgpu::TextureFormat::Rgba8UnormSrgb);
    let source = blit.source(renderer, &target);
    let window = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("window"),
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = window.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    renderer.encode(&uploaded, &shot, &target, &mut encoder);
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("window"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        blit.paint(&mut pass, &source);
    }
    let row = (SIZE * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: u64::from(row * SIZE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        window.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(SIZE),
            },
        },
        wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    readback.map_async(wgpu::MapMode::Read, .., |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("finishes");
    let mapped = readback.get_mapped_range(..).expect("maps");
    let at = usize::try_from(row * (SIZE / 2) + (SIZE / 2) * 4).expect("small");
    mapped[at..at + 4].try_into().expect("four bytes")
}

fn quad_at(z: f32, half: f32, color: [f32; 4]) -> Draw {
    let v = |x: f32, y: f32| Vertex {
        position: [x, y, z],
        normal: [0.0, 0.0, 1.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
        uv: [0.0, 0.0],
        uv1: [0.0, 0.0],
        color,
    };
    Draw {
        vertices: vec![
            v(-half, -half),
            v(half, -half),
            v(half, half),
            v(-half, half),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        material: 0,
        mesh: 0,
    }
}

#[test]
fn reversed_z_resolves_close_distant_quads_and_orthographic_renders() {
    let Some(opened) = opened() else {
        return;
    };
    // Closer red quad drawn FIRST, farther green quad drawn SECOND at 10^6:1 far/near ratio.
    let scene = Scene {
        draws: vec![
            quad_at(-500.0, 50.0, [1.0, 0.0, 0.0, 1.0]),
            quad_at(-500.05, 50.0, [0.0, 1.0, 0.0, 1.0]),
        ],
        materials: vec![Material {
            double_sided: true,
            ..Material::default()
        }],
        images: Vec::new(),
        notes: Vec::new(),
        ..Scene::default()
    };
    let perspective = Camera {
        eye: Vec3::ZERO,
        target: Vec3::new(0.0, 0.0, -500.0),
        up: Vec3::Y,
        fov_y: Camera::FOV_Y,
        aspect: 1.0,
        near: 0.001,
        far: 1000.0,
        projection: Projection::Perspective,
    };
    let [r, g, b, _] = draw_shot_centre(opened, &scene, perspective);
    assert!(
        r > 180 && g < 20 && b < 20,
        "closer red must win: {r} {g} {b}"
    );

    let ortho = Camera {
        projection: Projection::Orthographic,
        near: 100.0,
        far: 900.0,
        ..perspective
    };
    let [r, g, b, _] = draw_shot_centre(opened, &scene, ortho);
    assert!(
        r > 180 && g < 20 && b < 20,
        "ortho closer red must win: {r} {g} {b}"
    );
}

#[test]
fn lazy_edges_buffer_is_deferred_until_edges_are_drawn_and_preserves_output() {
    let Some(opened) = opened() else {
        return;
    };
    let scene = support::read(&Quad::default().document()).expect("the document reads");
    let uploaded = opened.renderer.upload(&scene).expect("uploads");
    assert_eq!(uploaded.batch_count(), 1);
    assert!(
        !uploaded.has_edges(),
        "edges must not be allocated on upload"
    );

    let target = opened.renderer.target(SIZE, SIZE).expect("target");
    let camera = Camera::fit(scene.bounds().expect("bounds"), 1.0);
    let faces_shot = Shot {
        camera,
        look: Look {
            shading: ddon_render::Shading::Lit,
            fill: Fill::Faces,
            ..Look::default()
        },
        background: [0.0, 0.0, 1.0, 1.0],
    };
    let mut encoder = opened
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    opened
        .renderer
        .encode(&uploaded, &faces_shot, &target, &mut encoder);
    assert!(
        !uploaded.has_edges(),
        "Fill::Faces must not trigger edge buffer creation"
    );
    opened.queue.submit([encoder.finish()]);
    opened
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("finishes");

    let edges_shot = Shot {
        look: Look {
            shading: ddon_render::Shading::Lit,
            fill: Fill::Edges,
            ..Look::default()
        },
        ..faces_shot
    };
    let mut encoder = opened
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    opened
        .renderer
        .encode(&uploaded, &edges_shot, &target, &mut encoder);
    assert!(
        uploaded.has_edges(),
        "Fill::Edges must create edge buffer on first edge draw"
    );
    opened.queue.submit([encoder.finish()]);
    opened
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("finishes");

    // Verify rendered Fill::Edges output via Renderer::draw matches expected wireframe shape.
    let drawn = opened
        .renderer
        .draw(
            &scene,
            &View {
                width: SIZE,
                height: SIZE,
                background: [0.0, 0.0, 1.0, 1.0],
                look: edges_shot.look,
            },
        )
        .expect("draws edges");
    assert_eq!(
        drawn.pixel(SIZE / 2 + SIZE / 8, SIZE / 2 + SIZE / 16),
        Some([0, 0, 255, 255])
    );
    assert!(
        drawn
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[0] > 200 && pixel[1] > 200),
        "wireframe edges must appear"
    );
}

#[test]
fn bcn_texture_falls_back_to_rgba8_when_device_lacks_bc_feature() {
    use ddon_render::{
        CompressedFormat, CompressedImage, Image, Sampler, Shading, Texture, UvTransform, Wrap,
    };
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    let Some(opened) = opened() else { return };
    assert!(
        !opened.renderer.supports_bc(),
        "window_pass opens default device without TEXTURE_COMPRESSION_BC"
    );
    let fallback_called = Arc::new(AtomicBool::new(false));
    let called_flag = Arc::clone(&fallback_called);
    let scene = Scene {
        draws: vec![quad_at(-2.0, 2.0, [1.0; 4])],
        materials: vec![Material {
            texture: Some(Texture {
                image: 0,
                sampler: Sampler {
                    wrap_u: Wrap::Repeat,
                    wrap_v: Wrap::Repeat,
                    linear: true,
                },
                transform: UvTransform::IDENTITY,
            }),
            double_sided: true,
            ..Material::default()
        }],
        images: vec![Image {
            width: 4,
            height: 4,
            pixels: Vec::new(),
        }],
        compressed_images: vec![Some(CompressedImage {
            width: 4,
            height: 4,
            format: CompressedFormat::Bc1UnormSrgb,
            mips: vec![vec![0u8; 8]],
            fallback: Some(Arc::new(move || {
                called_flag.store(true, Ordering::SeqCst);
                Ok(Image {
                    width: 4,
                    height: 4,
                    pixels: [0, 255, 0, 255].repeat(16),
                })
            })),
        })],
        notes: Vec::new(),
        ..Scene::default()
    };
    let drawn = opened
        .renderer
        .draw(
            &scene,
            &View {
                width: SIZE,
                height: SIZE,
                background: [0.0, 0.0, 1.0, 1.0],
                look: Look {
                    shading: Shading::Unlit,
                    ..Look::default()
                },
            },
        )
        .expect("fallback renders");
    assert!(fallback_called.load(Ordering::SeqCst));
    let px = drawn.pixel(SIZE / 2, SIZE / 2).expect("center");
    assert!(
        px[1] > 220 && px[0] < 20 && px[2] < 20,
        "green fallback: {px:?}"
    );
}
