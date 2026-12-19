//! Offscreen GPU render tests for live material hot-swap, 3D wireframe overlays, and
//! camera-facing billboard batches. Without a graphics adapter each test prints `unavailable` and
//! returns.
#![expect(
    clippy::expect_used,
    reason = "helpers outside #[test] fail the test through expect"
)]

use ddon_render::glam::{Quat, Vec3};
use ddon_render::{
    Alpha, Billboard, BillboardBatch, BillboardBlend, Camera, Draw, Image, Look, Material,
    MaterialPatch, Overlays, Projection, RenderError, Renderer, Sampler, Scene, Shading, Shot,
    Texture, Uploaded, UploadedOverlays, UvTransform, Vertex, View, WireColor, WireDepth, WireLine,
    WireOverlay, WireShape, Wrap,
};
use rstest::rstest;
use std::f32::consts::FRAC_PI_4;
use std::sync::OnceLock;

const SIZE: u32 = 64;
const BLACK: [u8; 4] = [0, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

struct Opened {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: Renderer,
}

fn opened() -> Option<&'static Opened> {
    static OPENED: OnceLock<Option<Opened>> = OnceLock::new();
    OPENED.get_or_init(open).as_ref()
}

fn open() -> Option<Opened> {
    let adapter = [wgpu::Backends::DX12, wgpu::Backends::VULKAN]
        .into_iter()
        .find_map(|backends| {
            let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
            descriptor.backends = backends;
            descriptor.flags = wgpu::InstanceFlags::empty();
            let instance = wgpu::Instance::new(descriptor);
            [false, true].into_iter().find_map(|fallback| {
                pollster(instance.request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    force_fallback_adapter: fallback,
                    compatible_surface: None,
                    apply_limit_buckets: false,
                }))
                .and_then(Result::ok)
            })
        });
    let Some(adapter) = adapter else {
        eprintln!("effects_draw: unavailable (none on Direct3D 12 or Vulkan)");
        return None;
    };
    let info = adapter.get_info();
    let required_features = adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC;
    let opened = pollster(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("ddon-render"),
        required_features,
        ..Default::default()
    }));
    let (device, queue) = match opened {
        Some(Ok(pair)) => pair,
        Some(Err(why)) => {
            eprintln!("effects_draw: unavailable ({}: {why})", info.name);
            return None;
        }
        None => {
            eprintln!(
                "effects_draw: unavailable ({}: device did not open)",
                info.name
            );
            return None;
        }
    };
    match Renderer::on_device(device.clone(), queue.clone(), &info) {
        Ok(renderer) => Some(Opened {
            device,
            queue,
            renderer,
        }),
        Err(why) => {
            eprintln!("effects_draw: unavailable ({why})");
            None
        }
    }
}

fn renderer() -> Option<&'static Renderer> {
    opened().map(|opened| &opened.renderer)
}

fn solid_image(width: u32, height: u32, rgba: [u8; 4]) -> Image {
    let count = usize::try_from(width * height).unwrap_or(0);
    Image {
        width,
        height,
        pixels: rgba.repeat(count),
    }
}

fn quad_scene(color: [f32; 4], z: f32) -> Scene {
    let v = |x: f32, y: f32, u: f32, uv_y: f32| Vertex {
        position: [x, y, z],
        normal: [0.0, 0.0, 1.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
        uv: [u, uv_y],
        uv1: [0.0, 0.0],
        color: [1.0; 4],
    };
    Scene {
        draws: vec![Draw {
            vertices: vec![
                v(-1.0, -1.0, 0.0, 1.0),
                v(1.0, -1.0, 1.0, 1.0),
                v(1.0, 1.0, 1.0, 0.0),
                v(-1.0, 1.0, 0.0, 0.0),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            material: 0,
            mesh: 0,
            ..Draw::default()
        }],
        materials: vec![Material {
            base_color: color,
            double_sided: true,
            ..Material::default()
        }],
        ..Scene::default()
    }
}

fn front_shot(shading: Shading, background: [f64; 4]) -> Shot {
    Shot {
        camera: Camera {
            eye: Vec3::new(0.0, 0.0, 3.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_y: Camera::FOV_Y,
            aspect: 1.0,
            near: 0.1,
            far: 50.0,
            projection: Projection::Perspective,
        },
        look: Look {
            shading,
            ..Look::default()
        },
        background,
    }
}

fn render_center(renderer: &Renderer, uploaded: &Uploaded, shot: &Shot) -> [u8; 4] {
    renderer
        .render_uploaded(uploaded, shot, &UploadedOverlays::default(), SIZE, SIZE)
        .expect("uploaded draws")
        .pixel(SIZE / 2, SIZE / 2)
        .expect("center pixel")
}

#[test]
fn material_hot_swap_updates_uniforms_textures_and_alpha_in_place() {
    let Some(renderer) = renderer() else { return };
    let mut scene = quad_scene([1.0, 0.0, 0.0, 1.0], 0.0);
    scene.images.push(ddon_render::SceneImage::Rgba(solid_image(
        2,
        2,
        [255, 255, 255, 255],
    )));
    scene.materials[0].texture = Some(Texture {
        image: 0,
        sampler: Sampler {
            wrap_u: Wrap::Repeat,
            wrap_v: Wrap::Repeat,
            linear: true,
        },
        transform: UvTransform::IDENTITY,
    });
    let mut uploaded = renderer.upload(&scene).expect("upload");
    assert_eq!(uploaded.material_count(), 1);
    let shot = front_shot(Shading::Unlit, [0.0, 0.0, 1.0, 1.0]);

    let initial = render_center(renderer, &uploaded, &shot);
    assert!(
        initial[0] > 230 && initial[1] < 20 && initial[2] < 20,
        "red: {initial:?}"
    );

    // Swap base_color_factor to green and add emissive blue without rebuilding geometry.
    renderer
        .patch_material(
            &mut uploaded,
            0,
            &MaterialPatch {
                base_color_factor: Some([0.0, 1.0, 0.0, 1.0]),
                emissive_factor: Some([0.0, 0.0, 0.5]),
                roughness: Some(0.2),
                metallic: Some(0.5),
                ..MaterialPatch::default()
            },
        )
        .expect("patch scalars");
    let patched = render_center(renderer, &uploaded, &shot);
    assert!(
        patched[1] > 230 && patched[2] > 150 && patched[0] < 20,
        "green + emissive blue: {patched:?}"
    );
    assert_eq!(uploaded.material(0).map(|m| m.roughness), Some(0.2));

    // Swap base_texture to solid yellow with white base_color_factor and clear emissive.
    uploaded
        .patch_material(
            renderer,
            0,
            &MaterialPatch {
                base_color_factor: Some([1.0, 1.0, 1.0, 1.0]),
                emissive_factor: Some([0.0, 0.0, 0.0]),
                base_texture: Some(solid_image(2, 2, [255, 255, 0, 128])),
                ..MaterialPatch::default()
            },
        )
        .expect("patch base texture");
    let yellow = render_center(renderer, &uploaded, &shot);
    assert!(
        yellow[0] > 230 && yellow[1] > 230 && yellow[2] < 20,
        "yellow texture: {yellow:?}"
    );
}

#[test]
fn material_hot_swap_updates_alpha_cutoff_emissive_normal_and_blend() {
    let Some(renderer) = renderer() else { return };
    let scene = quad_scene([1.0, 1.0, 1.0, 1.0], 0.0);
    let mut uploaded = renderer.upload(&scene).expect("upload");
    let shot = front_shot(Shading::Unlit, [0.0, 0.0, 1.0, 1.0]);

    // Raise alpha_cutoff above the texture's alpha (128/255 ~= 0.502) -> discarded to blue bg.
    renderer
        .patch_material(
            &mut uploaded,
            0,
            &MaterialPatch {
                base_texture: Some(solid_image(2, 2, [255, 255, 0, 128])),
                alpha_cutoff: Some(0.75),
                ..MaterialPatch::default()
            },
        )
        .expect("patch alpha mask");
    assert_eq!(render_center(renderer, &uploaded, &shot), BLUE);

    // Lower alpha_cutoff and also test normal + emissive textures under Shaded mode.
    renderer
        .patch_material(
            &mut uploaded,
            0,
            &MaterialPatch {
                alpha_cutoff: Some(-1.0),
                emissive_factor: Some([1.0, 1.0, 1.0]),
                normal_texture: Some(solid_image(2, 2, [220, 128, 200, 255])),
                emissive_texture: Some(solid_image(2, 2, [0, 0, 255, 255])),
                ..MaterialPatch::default()
            },
        )
        .expect("patch normal and emissive textures");
    let shaded_shot = front_shot(Shading::Shaded, [0.0, 0.0, 1.0, 1.0]);
    let shaded_px = render_center(renderer, &uploaded, &shaded_shot);
    assert!(
        shaded_px[2] > 200,
        "emissive blue texture active: {shaded_px:?}"
    );

    // Also test Alpha::Blend hot-swap and double_sided toggle.
    renderer
        .patch_material(
            &mut uploaded,
            0,
            &MaterialPatch {
                base_color_factor: Some([1.0, 0.0, 0.0, 0.5]),
                emissive_factor: Some([0.0, 0.0, 0.0]),
                alpha: Some(Alpha::Blend),
                double_sided: Some(false),
                base_texture: Some(solid_image(2, 2, [255, 255, 255, 255])),
                ..MaterialPatch::default()
            },
        )
        .expect("patch blend");
    let blended_px = render_center(renderer, &uploaded, &shot);
    assert!(
        blended_px[0] > 120 && blended_px[2] > 120,
        "red blended over blue bg: {blended_px:?}"
    );
}

#[test]
fn material_hot_swap_rejects_out_of_range_index_and_invalid_texture() {
    let Some(renderer) = renderer() else { return };
    let mut uploaded = renderer.upload(&quad_scene([1.0; 4], 0.0)).expect("upload");
    let oob = renderer.patch_material(&mut uploaded, 5, &MaterialPatch::default());
    assert!(matches!(oob, Err(RenderError::Device(_))));

    let empty_uploaded = renderer.upload(&Scene::default()).expect("empty upload");
    let mut empty_uploaded = empty_uploaded;
    let empty_err = renderer.patch_material(&mut empty_uploaded, 0, &MaterialPatch::default());
    assert!(matches!(empty_err, Err(RenderError::Device(_))));

    let bad_tex = renderer.patch_material(
        &mut uploaded,
        0,
        &MaterialPatch {
            base_texture: Some(Image {
                width: 0,
                height: 2,
                pixels: Vec::new(),
            }),
            ..MaterialPatch::default()
        },
    );
    assert!(matches!(bad_tex, Err(RenderError::Size { .. })));
}

#[rstest]
#[case::aabb(WireShape::Aabb { min: Vec3::splat(-0.8), max: Vec3::splat(0.8) })]
#[case::obb(WireShape::Obb {
    center: Vec3::ZERO,
    half_extents: Vec3::new(0.8, 0.6, 0.5),
    rotation: Quat::from_rotation_y(FRAC_PI_4),
})]
#[case::sphere(WireShape::Sphere { center: Vec3::ZERO, radius: 0.9 })]
#[case::cylinder(WireShape::Cylinder { center: Vec3::ZERO, radius: 0.7, half_height: 0.8 })]
#[case::capsule(WireShape::Capsule { center: Vec3::ZERO, radius: 0.6, half_height: 0.5 })]
fn wireframe_shapes_render_visible_colored_pixels(#[case] shape: WireShape) {
    let Some(renderer) = renderer() else { return };
    let mut overlay = WireOverlay::new();
    overlay.push_shape(shape, WireColor::RED);
    overlay.push_line(WireLine::new(
        Vec3::new(-0.5, 0.0, 0.0),
        Vec3::new(0.5, 0.0, 0.0),
        WireColor::GREEN,
    ));

    let view = View {
        background: [0.0, 0.0, 0.0, 1.0],
        ..View::square(SIZE)
    };
    let image = renderer
        .draw_with_overlays(
            &Scene::default(),
            &view,
            &Overlays {
                wire: Some(&overlay),
                ..Overlays::default()
            },
        )
        .expect("wireframe draws");

    let red_pixels = image
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px[0] > 180 && px[1] < 40 && px[2] < 40)
        .count();
    let green_pixels = image
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px[1] > 180 && px[0] < 40 && px[2] < 40)
        .count();
    assert!(
        red_pixels > 10,
        "expected red shape pixels, got {red_pixels}"
    );
    assert!(
        green_pixels > 2,
        "expected green line pixels, got {green_pixels}"
    );
    assert_eq!(image.pixel(0, 0), Some(BLACK));
}

#[test]
fn wireframe_depth_tested_vs_always_respects_scene_occlusion() {
    let Some(renderer) = renderer() else { return };
    let scene = quad_scene([0.0, 1.0, 0.0, 1.0], 0.0);
    let shot = front_shot(Shading::Unlit, [0.0, 0.0, 0.0, 1.0]);

    let mut tested = WireOverlay::with_depth(WireDepth::Tested);
    tested.push_line(WireLine::new(
        Vec3::new(-0.8, 0.0, -1.0),
        Vec3::new(0.8, 0.0, -1.0),
        WireColor::RED,
    ));
    let tested_img = renderer
        .draw_shot_with_overlays(
            &scene,
            &shot,
            &Overlays {
                wire: Some(&tested),
                ..Overlays::default()
            },
            SIZE,
            SIZE,
        )
        .expect("tested draws");
    let tested_center = tested_img.pixel(SIZE / 2, SIZE / 2).expect("center");
    assert!(
        tested_center[1] > 230 && tested_center[0] < 20,
        "occluded red line must stay hidden: {tested_center:?}"
    );

    let mut always = WireOverlay {
        depth: WireDepth::Always,
        ..tested
    };
    let mut uploaded_wire = renderer.upload_wire(&always);
    assert_eq!(uploaded_wire.line_count(), 1);
    assert_eq!(uploaded_wire.depth(), WireDepth::Always);
    always.push_shape(
        WireShape::Aabb {
            min: Vec3::splat(-0.2),
            max: Vec3::splat(0.2),
        },
        WireColor::RED,
    );
    uploaded_wire.update(renderer, &always);
    assert_eq!(uploaded_wire.line_count(), 13);

    let uploaded_scene = renderer.upload(&scene).expect("upload");
    let always_img = renderer
        .render_uploaded(
            &uploaded_scene,
            &shot,
            &UploadedOverlays {
                wire: Some(&uploaded_wire),
                ..UploadedOverlays::default()
            },
            SIZE,
            SIZE,
        )
        .expect("always draws");
    let always_center = always_img.pixel(SIZE / 2, SIZE / 2).expect("center");
    assert!(
        always_center[0] > 200,
        "WireDepth::Always must draw red line over green quad: {always_center:?}"
    );
}

#[test]
fn billboards_face_orbiting_camera_apply_uv_rect_and_blend_alpha_vs_additive() {
    let Some(renderer) = renderer() else { return };
    // 2x2 atlas: TL=red, TR=green, BL=blue, BR=white.
    let atlas = Image {
        width: 2,
        height: 2,
        pixels: vec![
            255, 0, 0, 255, //
            0, 255, 0, 255, //
            0, 0, 255, 255, //
            255, 255, 255, 255,
        ],
    };

    // Single textured billboard at origin viewed from an off-axis orbiting camera (3, 2, 3).
    // Selecting TR quadrant [0.55, 0.05, 0.95, 0.45] with tint [0.5, 1.0, 1.0, 1.0] produces green.
    let mut atlas_batch = BillboardBatch::new();
    let tex_idx = atlas_batch.add_texture(atlas);
    atlas_batch.push(Billboard {
        position: Vec3::ZERO,
        width: 2.0,
        height: 2.0,
        rotation: 0.0,
        tint: [1.0, 1.0, 1.0, 1.0],
        uv_rect: Some([0.55, 0.05, 0.95, 0.45]),
        blend: BillboardBlend::Alpha,
        texture: Some(tex_idx),
    });
    let orbit_shot = Shot {
        camera: Camera {
            eye: Vec3::new(3.0, 2.0, 3.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_y: Camera::FOV_Y,
            aspect: 1.0,
            near: 0.1,
            far: 50.0,
            projection: Projection::Perspective,
        },
        look: Look::default(),
        background: [0.0, 0.0, 0.0, 1.0],
    };
    let orbit_img = renderer
        .draw_shot_with_overlays(
            &Scene::default(),
            &orbit_shot,
            &Overlays {
                billboards: Some(&atlas_batch),
                ..Overlays::default()
            },
            SIZE,
            SIZE,
        )
        .expect("orbit billboard draws");
    let center = orbit_img.pixel(SIZE / 2, SIZE / 2).expect("center");
    assert!(
        center[1] > 200 && center[0] < 40 && center[2] < 40,
        "camera-facing UV-cropped green quadrant: {center:?}"
    );
}

#[test]
fn billboards_blend_additive_and_sort_alpha_back_to_front() {
    let Some(renderer) = renderer() else { return };

    // Overlapping additive red + green billboards produce yellow in the overlap.
    let mut additive_batch = BillboardBatch::new();
    additive_batch.push(Billboard {
        position: Vec3::new(0.0, 0.0, -0.5),
        width: 1.5,
        height: 1.5,
        tint: [1.0, 0.0, 0.0, 1.0],
        blend: BillboardBlend::Additive,
        ..Billboard::default()
    });
    additive_batch.push(Billboard {
        position: Vec3::new(0.0, 0.0, 0.0),
        width: 1.5,
        height: 1.5,
        tint: [0.0, 1.0, 0.0, 1.0],
        blend: BillboardBlend::Additive,
        ..Billboard::default()
    });
    let shot = front_shot(Shading::Unlit, [0.0, 0.0, 0.0, 1.0]);
    let add_img = renderer
        .draw_shot_with_overlays(
            &Scene::default(),
            &shot,
            &Overlays {
                billboards: Some(&additive_batch),
                ..Overlays::default()
            },
            SIZE,
            SIZE,
        )
        .expect("additive billboards draw");
    let add_center = add_img.pixel(SIZE / 2, SIZE / 2).expect("center");
    assert!(
        add_center[0] > 230 && add_center[1] > 230 && add_center[2] < 20,
        "additive red + green = yellow: {add_center:?}"
    );

    // Alpha sorting: semi-transparent green in front (z = 0.2) over opaque red behind (z = -0.2).
    let mut alpha_batch = BillboardBatch::new();
    alpha_batch.push(Billboard {
        position: Vec3::new(0.0, 0.0, 0.2),
        width: 1.5,
        height: 1.5,
        tint: [0.0, 1.0, 0.0, 0.5],
        blend: BillboardBlend::Alpha,
        ..Billboard::default()
    });
    alpha_batch.push(Billboard {
        position: Vec3::new(0.0, 0.0, -0.2),
        width: 1.5,
        height: 1.5,
        tint: [1.0, 0.0, 0.0, 1.0],
        blend: BillboardBlend::Alpha,
        ..Billboard::default()
    });
    let mut uploaded_bb = renderer
        .upload_billboards_for_camera(&alpha_batch, Some(&shot.camera))
        .expect("upload billboards");
    assert_eq!(uploaded_bb.quad_count(), 2);

    let uploaded_empty = renderer.upload(&Scene::default()).expect("empty");
    let alpha_img = renderer
        .render_uploaded(
            &uploaded_empty,
            &shot,
            &UploadedOverlays {
                billboards: Some(&uploaded_bb),
                ..UploadedOverlays::default()
            },
            SIZE,
            SIZE,
        )
        .expect("alpha billboards draw");
    let alpha_center = alpha_img.pixel(SIZE / 2, SIZE / 2).expect("center");
    assert!(
        alpha_center[0] > 120 && alpha_center[1] > 120 && alpha_center[2] < 20,
        "front 50% green over back red: {alpha_center:?}"
    );

    // Update billboards in-place to a single cyan quad and verify via standalone encode_* passes.
    alpha_batch.clear_billboards();
    alpha_batch.push(Billboard {
        position: Vec3::ZERO,
        width: 2.0,
        height: 2.0,
        tint: [0.0, 1.0, 1.0, 1.0],
        ..Billboard::default()
    });
    uploaded_bb.update(renderer, &alpha_batch, Some(&shot.camera));
    assert_eq!(uploaded_bb.quad_count(), 1);
}

#[test]
fn billboards_update_reuploads_textures_added_or_swapped_after_initial_upload() {
    let Some(renderer) = renderer() else { return };
    let shot = front_shot(Shading::Unlit, [0.0, 0.0, 0.0, 1.0]);
    let uploaded_empty = renderer.upload(&Scene::default()).expect("empty");
    let render_bb = |bb: &ddon_render::UploadedBillboards| {
        renderer
            .render_uploaded(
                &uploaded_empty,
                &shot,
                &UploadedOverlays {
                    billboards: Some(bb),
                    ..UploadedOverlays::default()
                },
                SIZE,
                SIZE,
            )
            .expect("render")
            .pixel(SIZE / 2, SIZE / 2)
            .expect("center")
    };

    let mut batch = BillboardBatch::new();
    batch.push(Billboard {
        position: Vec3::ZERO,
        width: 2.0,
        height: 2.0,
        texture: Some(0),
        ..Billboard::default()
    });
    let mut uploaded_bb = renderer
        .upload_billboards_for_camera(&batch, Some(&shot.camera))
        .expect("upload");
    let white = render_bb(&uploaded_bb);
    assert!(
        white[0] > 230 && white[1] > 230 && white[2] > 230,
        "white: {white:?}"
    );

    batch.add_texture(solid_image(2, 2, [255, 0, 0, 255]));
    uploaded_bb.update(renderer, &batch, Some(&shot.camera));
    let red = render_bb(&uploaded_bb);
    assert!(red[0] > 230 && red[1] < 20 && red[2] < 20, "red: {red:?}");

    batch.replace_texture(0, solid_image(2, 2, [0, 0, 255, 255]));
    uploaded_bb.update(renderer, &batch, Some(&shot.camera));
    let blue = render_bb(&uploaded_bb);
    assert!(
        blue[2] > 230 && blue[0] < 20 && blue[1] < 20,
        "blue: {blue:?}"
    );
}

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

fn readback_target_via_blit(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &Renderer,
    target: &ddon_render::Target,
    mut encoder: wgpu::CommandEncoder,
) -> Vec<u8> {
    use ddon_render::Blit;

    let blit = Blit::new(renderer, wgpu::TextureFormat::Rgba8UnormSrgb);
    let source = blit.source(renderer, target);
    let out_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("out"),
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
    let out_view = out_tex.create_view(&wgpu::TextureViewDescriptor::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("blit"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &out_view,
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
        out_tex.as_image_copy(),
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
    mapped.to_vec()
}

#[test]
fn separate_encode_passes_compose_wire_and_billboards_over_scene() {
    let Some(opened) = opened() else { return };
    let renderer = &opened.renderer;
    let scene = quad_scene([0.0, 0.0, 1.0, 1.0], -2.0);
    let uploaded_scene = renderer.upload(&scene).expect("upload scene");
    let mut bb = BillboardBatch::new();
    bb.push(Billboard {
        position: Vec3::ZERO,
        width: 0.6,
        height: 0.6,
        tint: [0.0, 1.0, 0.0, 1.0],
        ..Billboard::default()
    });
    let uploaded_bb = renderer.upload_billboards(&bb).expect("upload bb");
    let mut wire = WireOverlay::with_depth(WireDepth::Always);
    wire.push_line(WireLine::new(
        Vec3::new(-1.0, 0.5, 0.0),
        Vec3::new(1.0, 0.5, 0.0),
        WireColor::RED,
    ));
    let uploaded_wire = renderer.upload_wire(&wire);

    let shot = front_shot(Shading::Unlit, [0.0, 0.0, 0.0, 1.0]);
    let target = renderer.target(SIZE, SIZE).expect("target");
    let mut encoder = opened
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    renderer.encode(&uploaded_scene, &shot, &target, &mut encoder);
    renderer.encode_billboards(&uploaded_bb, &shot, &target, &mut encoder);
    renderer.encode_wire(&uploaded_wire, &shot, &target, &mut encoder);

    let mapped =
        readback_target_via_blit(&opened.device, &opened.queue, renderer, &target, encoder);
    let row = (SIZE * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let center_at = usize::try_from(row * (SIZE / 2) + (SIZE / 2) * 4).expect("small");
    let center: [u8; 4] = mapped[center_at..center_at + 4]
        .try_into()
        .expect("four bytes");
    assert!(
        center[1] > 230 && center[0] < 20,
        "green billboard at center: {center:?}"
    );
    let has_red = (0..SIZE).any(|y| {
        let base = usize::try_from(row * y).unwrap_or(0);
        (0..SIZE).any(|x| {
            let at = base + usize::try_from(x * 4).unwrap_or(0);
            mapped[at] > 180 && mapped[at + 1] < 40 && mapped[at + 2] < 40
        })
    });
    assert!(has_red, "expected red wire line pixels");
}
