//! Offscreen GPU draw tests for `tMatrixMap` (`Rgba32Float` non-filtering) vertex skinning
//! via `Renderer::update_pose` and linear HDR `FOutputEncodeSRGB*` (`0x5`/`0x6`/`0x7`) decode.

use super::{BLUE, SIZE, center, renderer, sub_quad, view};
use ddon_render::glam::{Mat4, Vec3};
use ddon_render::{
    DepthState, DrawSkin, EngineRegisterSlot, Look, Material, MatrixRegisterSlots,
    NativeChannelTransform, NativeEngineUniformSlots, NativeOutputEncode, NativePassKind,
    NativeSamplerRole, NativeShaderBinding, NativeVertexAttr, NativeVertexAttrKind,
    NativeVertexChannel, NativeVertexLayout, NativeVertexSlot, Renderer, Scene, Shading,
    ShadingTier, Skin, SkinVertex, View,
};
use std::collections::BTreeMap;
use std::sync::Arc;

const SKIN_TMAP_VS_WGSL: &str = r"
@group(0) @binding(0) var<uniform> c: array<vec4<f32>, 256>;
@group(1) @binding(0) var t_mat: texture_2d<f32>;
@group(1) @binding(1) var s_mat: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
}

@vertex
fn main(@location(0) in_pos: vec4<f32>, @location(1) in_joint: vec4<f32>) -> VsOut {
    var out: VsOut;
    let uv = vec2<f32>(in_joint.x * c[4].x + c[4].y, c[4].z);
    let r0 = textureSampleLevel(t_mat, s_mat, uv + vec2<f32>(0.0, 0.0) * c[5].xy, 0.0);
    let r1 = textureSampleLevel(t_mat, s_mat, uv + vec2<f32>(1.0, 0.0) * c[5].xy, 0.0);
    let r2 = textureSampleLevel(t_mat, s_mat, uv + vec2<f32>(2.0, 0.0) * c[5].xy, 0.0);
    let p = vec4<f32>(in_pos.xyz, 1.0);
    let wp = vec4<f32>(dot(r0, p), dot(r1, p), dot(r2, p), 1.0);
    out.pos = wp.x * c[0] + wp.y * c[1] + wp.z * c[2] + wp.w * c[3];
    out.color = vec4<f32>(0.0, 1.0, 0.0, 1.0);
    return out;
}
";

const SOLID_COLOR_PS_WGSL: &str = r"
@fragment
fn main(@location(0) color: vec4<f32>) -> @location(0) vec4<f32> {
    return color;
}
";

const HDR_VS_WGSL: &str = r"
@group(0) @binding(0) var<uniform> c: array<vec4<f32>, 256>;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(2) uv0: vec4<f32>,
}

@vertex
fn main(@location(0) in_pos: vec4<f32>, @location(3) in_uv: vec4<f32>) -> VsOut {
    var out: VsOut;
    let p = vec4<f32>(in_pos.xyz, 1.0);
    out.pos = p.x * c[0] + p.y * c[1] + p.z * c[2] + p.w * c[3];
    out.uv0 = in_uv;
    return out;
}
";

const HDR_ENCODE_PS_WGSL: &str = r"
@group(0) @binding(3) var<uniform> c: array<vec4<f32>, 256>;

@fragment
fn main() -> @location(0) vec4<f32> {
    return c[4];
}
";

fn tmatrixmap_skin_scene() -> Scene {
    use NativeChannelTransform::Identity;
    use NativeVertexChannel as Ch;

    let mut quad = sub_quad(-0.85, -0.5, -0.35, 0.5, 0);
    for v in &mut quad.vertices {
        v.position[2] = 0.0;
    }
    let skin_verts = vec![
        SkinVertex {
            joints: [0, 0, 0, 0],
            weights: [1.0, 0.0, 0.0, 0.0],
        };
        quad.vertices.len()
    ];
    let binding = NativeShaderBinding {
        shader_id: 0xdd01,
        vs_index: 0,
        ps_index: 0,
        technique_name: Some("TMaterialStd".to_owned()),
        draw_pass: Some(0),
        vs_wgsl: Arc::from(SKIN_TMAP_VS_WGSL),
        ps_wgsl: Arc::from(SOLID_COLOR_PS_WGSL),
        vs_float_constants: Vec::new(),
        float_constants: Vec::new(),
        int_constants: Vec::new(),
        bool_constants: Vec::new(),
        matrix_slots: MatrixRegisterSlots {
            world_view_proj: Some(0),
            ..MatrixRegisterSlots::default()
        },
        engine_slots: NativeEngineUniformSlots {
            matrix_map_scale: EngineRegisterSlot::vs_only(4, 0, 1),
            matrix_map_offset: EngineRegisterSlot::vs_only(4, 1, 1),
            matrix_map_inv_size: EngineRegisterSlot::vs_only(5, 0, 1),
            ..NativeEngineUniformSlots::default()
        },
        sampler_slots: BTreeMap::new(),
        sampler_roles: BTreeMap::from([(0, NativeSamplerRole::MatrixMap)]),
        output_encode: NativeOutputEncode::Raw,
        vertex_streams: Vec::new(),
        vertex_layout: Some(NativeVertexLayout {
            slots: vec![
                NativeVertexSlot {
                    location: 0,
                    channels: [
                        (Ch::PositionX, Identity),
                        (Ch::PositionY, Identity),
                        (Ch::PositionZ, Identity),
                        (Ch::ConstOne, Identity),
                    ],
                },
                NativeVertexSlot {
                    location: 1,
                    channels: [
                        (Ch::JointIndex(0), Identity),
                        (Ch::JointWeight(0), Identity),
                        (Ch::ConstZero, Identity),
                        (Ch::ConstZero, Identity),
                    ],
                },
            ],
        }),
        pass_kind: NativePassKind::Forward,
        gbuffer_pass: None,
        forward_compatible: true,
        fallback_reason: None,
    };

    quad.skin = Some(DrawSkin {
        skin: 0,
        vertices: skin_verts,
    });
    Scene {
        draws: vec![quad],
        materials: vec![Material {
            base_color: [0.0, 0.0, 0.0, 1.0],
            native_shader: Some(binding),
            ..Material::default()
        }],
        skins: vec![Skin {
            joints: vec![0],
            joint_names: vec![Some("root".to_owned())],
            inverse_bind_matrices: vec![Mat4::IDENTITY],
            bind_worlds: vec![Mat4::IDENTITY],
        }],
        ..Scene::default()
    }
}

fn ortho_native_shot() -> ddon_render::Shot {
    ddon_render::Shot {
        camera: ddon_render::Camera {
            eye: Vec3::new(0.0, 0.0, 1.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_y: std::f32::consts::FRAC_PI_2,
            aspect: 1.0,
            near: 0.1,
            far: 10.0,
            projection: ddon_render::Projection::Orthographic,
        },
        look: Look {
            shading: Shading::Unlit,
            shading_tier: ShadingTier::NativeSpkg,
            ..Look::default()
        },
        background: [0.0, 0.0, 1.0, 1.0],
    }
}

#[test]
fn native_spkg_tmatrixmap_non_filtering_gpu_skinning_updates_via_update_pose() {
    let Some(renderer) = renderer() else { return };
    let _ = renderer;
    let scene = tmatrixmap_skin_scene();
    let shot = ortho_native_shot();

    let Some((device, queue, info)) = open_test_device() else {
        return;
    };
    let pose_renderer =
        Renderer::on_device(device.clone(), queue.clone(), &info).expect("on_device");
    let uploaded = pose_renderer.upload(&scene).expect("upload");
    let target = pose_renderer.target(SIZE, SIZE).expect("target");
    let blit = ddon_render::Blit::new(&pose_renderer, wgpu::TextureFormat::Rgba8UnormSrgb);
    let blit_src = blit.source(&pose_renderer, &target);

    let readback = || {
        encode_and_readback(
            &device,
            &queue,
            &pose_renderer,
            &uploaded,
            &shot,
            &target,
            &blit,
            &blit_src,
        )
        .expect("readback")
    };

    let rest_img = readback();
    let rest_left = rest_img.pixel(SIZE / 5, SIZE / 2).expect("rest left");
    let rest_right = rest_img.pixel(SIZE * 4 / 5, SIZE / 2).expect("rest right");
    assert!(
        rest_left[1] > 220 && rest_left[0] < 20,
        "rest left green: {rest_left:?}"
    );
    assert_eq!(rest_right, BLUE, "rest right blue");

    pose_renderer.update_pose(
        &uploaded,
        &scene,
        &[Mat4::from_translation(Vec3::new(1.2, 0.0, 0.0))],
    );
    let posed_img = readback();
    let posed_left = posed_img.pixel(SIZE / 5, SIZE / 2).expect("posed left");
    let posed_right = posed_img
        .pixel(SIZE * 4 / 5, SIZE / 2)
        .expect("posed right");
    assert_eq!(posed_left, BLUE, "posed left becomes blue");
    assert!(
        posed_right[1] > 220 && posed_right[0] < 20,
        "posed right becomes green: {posed_right:?}"
    );

    pose_renderer.update_pose(&uploaded, &scene, &[]);
    let reset_img = readback();
    let reset_left = reset_img.pixel(SIZE / 5, SIZE / 2).expect("reset left");
    assert!(
        reset_left[1] > 220 && reset_left[0] < 20,
        "reset left green: {reset_left:?}"
    );
}

fn open_test_device() -> Option<(wgpu::Device, wgpu::Queue, wgpu::AdapterInfo)> {
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};
    fn poll_now<F: Future>(f: F) -> Option<F::Output> {
        let mut f = pin!(f);
        match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(out) => Some(out),
            Poll::Pending => None,
        }
    }
    let adapter = [wgpu::Backends::DX12, wgpu::Backends::VULKAN]
        .into_iter()
        .find_map(|backends| {
            let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
            desc.backends = backends;
            desc.flags = wgpu::InstanceFlags::empty();
            let instance = wgpu::Instance::new(desc);
            [false, true].into_iter().find_map(|fallback| {
                poll_now(instance.request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    force_fallback_adapter: fallback,
                    compatible_surface: None,
                    apply_limit_buckets: false,
                }))
                .and_then(Result::ok)
            })
        })?;
    let info = adapter.get_info();
    let (device, queue) =
        poll_now(adapter.request_device(&wgpu::DeviceDescriptor::default()))?.ok()?;
    Some((device, queue, info))
}

#[expect(
    clippy::too_many_arguments,
    reason = "test helper encodes one frame, blits resolved target, and reads back RGBA pixels"
)]
fn encode_and_readback(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &Renderer,
    uploaded: &ddon_render::Uploaded,
    shot: &ddon_render::Shot,
    target: &ddon_render::Target,
    blit: &ddon_render::Blit,
    blit_src: &wgpu::BindGroup,
) -> Result<ddon_render::Image, String> {
    let out_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("spkg pose readback tex"),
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
    let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    renderer.encode(uploaded, shot, target, &mut enc);
    {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("spkg pose blit"),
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
        blit.paint(&mut pass, blit_src);
    }
    let layout =
        ddon_render::plan::ReadbackLayout::new(SIZE, SIZE, wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("spkg pose staging"),
        size: layout.byte_size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &out_tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &staging,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(layout.bytes_per_row),
                rows_per_image: Some(SIZE),
            },
        },
        wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([enc.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    staging.map_async(wgpu::MapMode::Read, .., move |r| {
        tx.send(r).ok();
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| e.to_string())?;
    rx.recv()
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let mapped = staging.get_mapped_range(..).map_err(|e| e.to_string())?;
    let img = layout.unpack(&mapped);
    drop(mapped);
    staging.unmap();
    Ok(img)
}

fn hdr_binding(shader_id: u64, encode: NativeOutputEncode, c4: [f32; 4]) -> NativeShaderBinding {
    NativeShaderBinding {
        shader_id,
        vs_index: 0,
        ps_index: 0,
        technique_name: Some("TMaterialStd".to_owned()),
        draw_pass: Some(0),
        vs_wgsl: Arc::from(HDR_VS_WGSL),
        ps_wgsl: Arc::from(HDR_ENCODE_PS_WGSL),
        vs_float_constants: Vec::new(),
        float_constants: vec![(4, c4)],
        int_constants: Vec::new(),
        bool_constants: Vec::new(),
        matrix_slots: MatrixRegisterSlots {
            world_view_proj: Some(0),
            ..MatrixRegisterSlots::default()
        },
        engine_slots: NativeEngineUniformSlots::default(),
        sampler_slots: BTreeMap::new(),
        sampler_roles: BTreeMap::new(),
        output_encode: encode,
        vertex_streams: vec![
            NativeVertexAttr {
                location: 0,
                kind: NativeVertexAttrKind::Position,
            },
            NativeVertexAttr {
                location: 3,
                kind: NativeVertexAttrKind::Uv0,
            },
        ],
        vertex_layout: None,
        pass_kind: NativePassKind::Forward,
        gbuffer_pass: None,
        forward_compatible: true,
        fallback_reason: None,
    }
}

#[test]
fn native_spkg_hdr_output_encode_0x5_0x6_0x7_decodes_to_accurate_srgb_pixels() {
    let Some(renderer) = renderer() else { return };
    let scene = Scene {
        draws: vec![
            sub_quad(-0.9, -0.8, -0.35, 0.8, 0),
            sub_quad(-0.25, -0.8, 0.25, 0.8, 1),
            sub_quad(0.35, -0.8, 0.9, 0.8, 2),
        ],
        materials: vec![
            Material {
                native_shader: Some(hdr_binding(
                    0xee05,
                    NativeOutputEncode::Srgb0x5,
                    [0.5, 0.0, 0.0, 1.0],
                )),
                ..Material::default()
            },
            Material {
                native_shader: Some(hdr_binding(
                    0xee06,
                    NativeOutputEncode::SrgbRcRgb0x6,
                    [0.5, 0.0, 0.0, 1.0],
                )),
                ..Material::default()
            },
            Material {
                native_shader: Some(hdr_binding(
                    0xee07,
                    NativeOutputEncode::SrgbRrRgbI0x7,
                    [1.0, 0.0, 0.0, 0.25],
                )),
                ..Material::default()
            },
        ],
        ..Scene::default()
    };

    let native_view = View {
        look: Look {
            shading: Shading::Unlit,
            shading_tier: ShadingTier::NativeSpkg,
            ..Look::default()
        },
        ..view()
    };
    let img = renderer
        .draw(&scene, &native_view)
        .expect("hdr encoded native spkg draws cleanly");
    let px05 = img.pixel(SIZE / 4, SIZE / 2).expect("0x5");
    let px06 = center(&img).expect("0x6");
    let px07 = img.pixel(SIZE * 3 / 4, SIZE / 2).expect("0x7");
    assert_eq!(img.pixel(0, 0), Some(BLUE));
    assert!(
        (125..=150).contains(&px05[0]) && px05[1] < 5 && px05[2] < 5,
        "0x5 sqrt(0.25)=0.5 must decode to linear 0.25 (~137 sRGB): {px05:?}"
    );
    assert!(
        (125..=150).contains(&px06[0]) && px06[1] < 5 && px06[2] < 5,
        "0x6 sqrt(0.25)=0.5 must decode to linear 0.25 (~137 sRGB): {px06:?}"
    );
    assert!(
        px07[0] >= 250 && px07[1] < 5 && px07[2] < 5,
        "0x7 RGBI (1.0,0,0,0.25) must decode to HDR 4.0 -> 255 red: {px07:?}"
    );
}

#[test]
fn canary_a1_mixed_hdr_0x6_opaque_and_raw_alpha_blend_in_same_batch() {
    use ddon_render::{Alpha, BlendMode};

    let Some(renderer) = renderer() else { return };
    let mut blend_quad = sub_quad(-0.4, -0.4, 0.4, 0.4, 1);
    for v in &mut blend_quad.vertices {
        v.position[2] = 0.2;
    }
    let scene = Scene {
        draws: vec![sub_quad(-0.9, -0.8, 0.9, 0.8, 0), blend_quad],
        materials: vec![
            Material {
                native_shader: Some(hdr_binding(
                    0xaa11,
                    NativeOutputEncode::SrgbRcRgb0x6,
                    [1.0, 0.0, 0.0, 1.0],
                )),
                ..Material::default()
            },
            Material {
                base_color: [0.0, 1.0, 0.0, 0.5],
                alpha: Alpha::Blend,
                blend_mode: BlendMode::AlphaBlend,
                depth: DepthState {
                    test: true,
                    write: false,
                },
                ..Material::default()
            },
        ],
        ..Scene::default()
    };
    let img = renderer
        .draw_shot(&scene, &ortho_native_shot(), SIZE, SIZE)
        .expect("mixed HDR opaque and Raw AlphaBlend must draw with zero validation errors");
    let hdr_only = img.pixel(SIZE / 6, SIZE / 2).expect("hdr outer");
    let blended = center(&img).expect("blended center");
    assert!(
        hdr_only[0] > 230 && hdr_only[1] < 10 && hdr_only[2] < 10,
        "outer HDR 0x6 quad must remain red: {hdr_only:?}"
    );
    assert!(
        blended[0] > 80 && blended[1] > 80 && blended[2] < 10,
        "Raw AlphaBlend draw must blend over HDR 0x6 opaque quad: {blended:?}"
    );
}

#[test]
fn canary_a2_wire_always_overlay_remains_visible_over_hdr_0x6_quad() {
    use ddon_render::{Overlays, WireColor, WireDepth, WireLine, WireOverlay};

    let Some(renderer) = renderer() else { return };
    let scene = Scene {
        draws: vec![sub_quad(-0.8, -0.8, 0.8, 0.8, 0)],
        materials: vec![Material {
            native_shader: Some(hdr_binding(
                0xaa22,
                NativeOutputEncode::SrgbRcRgb0x6,
                [1.0, 0.0, 0.0, 1.0],
            )),
            ..Material::default()
        }],
        ..Scene::default()
    };
    let mut wire = WireOverlay::with_depth(WireDepth::Always);
    wire.push_line(WireLine::new(
        Vec3::new(-0.9, 0.0, -0.5),
        Vec3::new(0.9, 0.0, -0.5),
        WireColor::GREEN,
    ));
    let overlays = Overlays {
        wire: Some(&wire),
        ..Overlays::default()
    };
    let img = renderer
        .draw_shot_with_overlays(&scene, &ortho_native_shot(), &overlays, SIZE, SIZE)
        .expect("HDR quad with WireDepth::Always overlay draws cleanly");
    let line_px = center(&img).expect("center wire");
    let quad_px = img.pixel(SIZE / 2, SIZE / 4).expect("quad above wire");
    assert!(
        line_px[1] > 200,
        "WireDepth::Always line must remain visible over HDR 0x6 quad: {line_px:?}"
    );
    assert!(
        quad_px[0] > 230 && quad_px[1] < 10 && quad_px[2] < 10,
        "HDR 0x6 quad away from wire remains red: {quad_px:?}"
    );
}

#[test]
fn canary_b_hdr_msaa_edge_pixels_have_zero_dark_halo_over_blue_background() {
    use ddon_render::{Draw, Vertex};

    let Some(renderer) = renderer() else { return };
    let vertex = |x: f32, y: f32| Vertex {
        position: [x, y, 0.0],
        normal: [0.0, 0.0, 1.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
        uv: [0.0, 0.0],
        uv1: [0.0, 0.0],
        color: [1.0; 4],
    };
    let tri = Draw {
        vertices: vec![vertex(-0.8, -0.8), vertex(0.8, -0.8), vertex(0.8, 0.8)],
        indices: vec![0, 1, 2],
        material: 0,
        mesh: 0,
        ..Draw::default()
    };
    let scene = Scene {
        draws: vec![tri],
        materials: vec![Material {
            native_shader: Some(hdr_binding(
                0xbb33,
                NativeOutputEncode::SrgbRcRgb0x6,
                [1.0, 0.0, 0.0, 1.0],
            )),
            ..Material::default()
        }],
        ..Scene::default()
    };
    let img = renderer
        .draw_shot(&scene, &ortho_native_shot(), SIZE, SIZE)
        .expect("HDR triangle draws cleanly");

    let mut edge_pixels = 0usize;
    for chunk in img.pixels.as_chunks::<4>().0 {
        let [r, g, b, a] = *chunk;
        assert_eq!(a, 255, "no pixel may have alpha < 255: {chunk:?}");
        let is_pure_red = r >= 250 && b <= 5;
        let is_pure_blue = b >= 250 && r <= 5;
        if !is_pure_red && !is_pure_blue {
            edge_pixels += 1;
            assert!(
                g < 10 && u16::from(r) + u16::from(b) >= 240,
                "MSAA edge pixel has dark halo instead of clean red+blue blend: {chunk:?}"
            );
        }
    }
    assert!(
        edge_pixels > 0,
        "diagonal edge must produce MSAA blended pixels"
    );
}
