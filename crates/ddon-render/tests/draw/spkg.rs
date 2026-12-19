//! Offscreen GPU draw tests for `ShadingTier::NativeSpkg`, DX9 `@group(0)`/`@group(1)`
//! execution, deterministic fallback to Tier-1 `TechniqueMapped`, and `ShadingTier::Standard`.

use super::{BLUE, SIZE, center, renderer, solid_image, sub_quad, view};
use ddon_render::{
    BlendMode, DepthState, Look, Material, MatrixRegisterSlots, NativeChannelTransform,
    NativeEngineUniformSlots, NativeOutputEncode, NativePassKind, NativeShaderBinding,
    NativeVertexAttr, NativeVertexAttrKind, NativeVertexChannel, NativeVertexLayout,
    NativeVertexSlot, Sampler, Scene, Shading, ShadingTier, TechniqueFamily, TechniqueKind,
    Texture, UvTransform, View, Wrap,
};
use std::collections::BTreeMap;
use std::sync::Arc;

const NATIVE_VS_WGSL: &str = r"
@group(0) @binding(0) var<uniform> c: array<vec4<f32>, 256>;
@group(0) @binding(1) var<uniform> i: array<vec4<i32>, 16>;
@group(0) @binding(2) var<uniform> b: array<vec4<u32>, 16>;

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

const NATIVE_PS_WGSL: &str = r"
@group(0) @binding(3) var<uniform> c: array<vec4<f32>, 256>;
@group(1) @binding(0) var t0: texture_2d<f32>;
@group(1) @binding(1) var s0: sampler;

@fragment
fn main(@location(2) uv0: vec4<f32>) -> @location(0) vec4<f32> {
    let texel = textureSample(t0, s0, uv0.xy);
    return vec4<f32>(texel.rgb * c[4].rgb, 1.0);
}
";

fn native_binding(shader_id: u64, forward_compatible: bool, ps_wgsl: &str) -> NativeShaderBinding {
    NativeShaderBinding {
        shader_id,
        vs_index: 1,
        ps_index: 2,
        technique_name: Some("TMaterialStd".to_owned()),
        draw_pass: Some(12),
        vs_wgsl: Arc::from(NATIVE_VS_WGSL),
        ps_wgsl: Arc::from(ps_wgsl),
        // c[4] tints white texture to bright magenta (1.0, 0.0, 1.0, 1.0).
        vs_float_constants: Vec::new(),
        float_constants: vec![(4, [1.0, 0.0, 1.0, 1.0])],
        int_constants: Vec::new(),
        bool_constants: Vec::new(),
        matrix_slots: MatrixRegisterSlots {
            world_view_proj: Some(0),
            ..MatrixRegisterSlots::default()
        },
        engine_slots: NativeEngineUniformSlots::default(),
        sampler_slots: BTreeMap::from([(0, 0)]),
        sampler_roles: BTreeMap::new(),
        output_encode: NativeOutputEncode::Raw,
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
        forward_compatible,
        fallback_reason: if forward_compatible {
            None
        } else {
            Some("deferred G-buffer oC1+ test fallback".to_owned())
        },
    }
}

#[test]
fn native_spkg_shader_draws_with_group0_constants_and_group1_sampler() {
    let Some(renderer) = renderer() else { return };
    let scene = Scene {
        draws: vec![sub_quad(-0.8, -0.8, 0.8, 0.8, 0)],
        materials: vec![Material {
            name: Some("native-magenta".to_owned()),
            // Tier-1 base color is pure green so NativeSpkg magenta output proves the SPKG shader ran.
            base_color: [0.0, 1.0, 0.0, 1.0],
            texture: Some(Texture {
                image: 0,
                sampler: Sampler {
                    wrap_u: Wrap::Repeat,
                    wrap_v: Wrap::Repeat,
                    linear: true,
                },
                transform: UvTransform::IDENTITY,
            }),
            native_shader: Some(native_binding(0xaa01, true, NATIVE_PS_WGSL)),
            ..Material::default()
        }],
        images: vec![ddon_render::SceneImage::Rgba(solid_image(
            2,
            2,
            [255, 255, 255, 255],
        ))],
        ..Scene::default()
    };

    let native_view = View {
        look: Look {
            shading: Shading::Shaded,
            shading_tier: ShadingTier::NativeSpkg,
            ..Look::default()
        },
        ..view()
    };
    let img = renderer
        .draw(&scene, &native_view)
        .expect("native spkg draws");
    let px = center(&img).expect("center");
    assert!(
        px[0] > 220 && px[1] < 20 && px[2] > 220,
        "NativeSpkg shader must render magenta from c[4] * t0: {px:?}"
    );
    assert_eq!(img.pixel(0, 0), Some(BLUE));

    // Default ShadingTier::TechniqueMapped uses Tier-1 green base_color on the same scene.
    let tier1_img = renderer.draw(&scene, &view()).expect("tier1 draws");
    let t1_px = center(&tier1_img).expect("center");
    assert!(
        t1_px[1] > 180 && t1_px[0] < 20 && t1_px[2] < 20,
        "TechniqueMapped default must render Tier-1 green: {t1_px:?}"
    );
}

#[test]
fn native_spkg_falls_back_to_tier1_when_incompatible_or_invalid_wgsl() {
    let Some(renderer) = renderer() else { return };
    // Left half: forward_compatible = false; Right half: invalid WGSL caught by error scope.
    let left_draw = sub_quad(-0.9, -0.8, -0.05, 0.8, 0);
    let right_draw = sub_quad(0.05, -0.8, 0.9, 0.8, 1);

    let scene = Scene {
        draws: vec![left_draw, right_draw],
        materials: vec![
            Material {
                name: Some("fallback-flag".to_owned()),
                base_color: [0.0, 1.0, 0.0, 1.0],
                native_shader: Some(native_binding(0xbb01, false, NATIVE_PS_WGSL)),
                ..Material::default()
            },
            Material {
                name: Some("fallback-invalid-wgsl".to_owned()),
                base_color: [1.0, 1.0, 0.0, 1.0],
                native_shader: Some(native_binding(
                    0xbb02,
                    true,
                    "@fragment fn main() -> @location(0) vec4<f32> { return broken_symbol; }",
                )),
                ..Material::default()
            },
        ],
        images: vec![ddon_render::SceneImage::Rgba(solid_image(
            2,
            2,
            [255, 255, 255, 255],
        ))],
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
        .expect("fallback to Tier-1 must succeed without validation error");
    let left_px = img.pixel(SIZE * 3 / 8, SIZE / 2).expect("left");
    let right_px = img.pixel(SIZE * 5 / 8, SIZE / 2).expect("right");
    assert!(
        left_px[1] > 220 && left_px[0] < 20 && left_px[2] < 20,
        "forward_compatible=false falls back to Tier-1 green: {left_px:?}"
    );
    assert!(
        right_px[0] > 220 && right_px[1] > 220 && right_px[2] < 20,
        "invalid WGSL falls back gracefully to Tier-1 yellow: {right_px:?}"
    );
}

#[test]
fn native_spkg_alpha_ref_none_preserves_overlapping_and_ignores_oob_component() {
    let Some(renderer) = renderer() else { return };
    let ps_wgsl = r"
@group(0) @binding(3) var<uniform> c: array<vec4<f32>, 256>;
@group(1) @binding(0) var t0: texture_2d<f32>;
@group(1) @binding(1) var s0: sampler;

@fragment
fn main() -> @location(0) vec4<f32> {
    return vec4<f32>(c[10].x, c[11].x, 0.0, 1.0);
}
";
    // Left: exposure writes 1.0 to c[10].x and overlapping alpha_ref (None) must preserve it.
    let mut overlap_binding = native_binding(0xcc01, true, ps_wgsl);
    overlap_binding.float_constants = vec![(10, [0.0, 0.0, 0.0, 1.0]), (11, [0.0, 0.0, 0.0, 1.0])];
    overlap_binding.engine_slots = NativeEngineUniformSlots {
        exposure: ddon_render::EngineRegisterSlot::ps_only(10, 0, 1),
        alpha_ref: ddon_render::EngineRegisterSlot::ps_only(10, 0, 1),
        ..NativeEngineUniformSlots::default()
    };

    // Right: exposure writes 1.0 to c[11].x and alpha_ref at c[10].comp=4 must not bleed into c[11].x.
    let mut oob_binding = native_binding(0xcc02, true, ps_wgsl);
    oob_binding.float_constants = vec![(10, [0.0, 0.0, 0.0, 1.0]), (11, [0.0, 0.0, 0.0, 1.0])];
    oob_binding.engine_slots = NativeEngineUniformSlots {
        exposure: ddon_render::EngineRegisterSlot::ps_only(11, 0, 1),
        alpha_ref: ddon_render::EngineRegisterSlot::ps_only(10, 4, 1),
        ..NativeEngineUniformSlots::default()
    };

    let scene = Scene {
        draws: vec![
            sub_quad(-0.9, -0.8, -0.05, 0.8, 0),
            sub_quad(0.05, -0.8, 0.9, 0.8, 1),
        ],
        materials: vec![
            Material {
                name: Some("alpha-overlap".to_owned()),
                native_shader: Some(overlap_binding),
                ..Material::default()
            },
            Material {
                name: Some("alpha-oob".to_owned()),
                native_shader: Some(oob_binding),
                ..Material::default()
            },
        ],
        images: vec![ddon_render::SceneImage::Rgba(solid_image(
            2,
            2,
            [255, 255, 255, 255],
        ))],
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
        .expect("native spkg alpha_ref cache parity draws");
    let left_px = img.pixel(SIZE * 3 / 8, SIZE / 2).expect("left");
    let right_px = img.pixel(SIZE * 5 / 8, SIZE / 2).expect("right");
    assert!(
        left_px[0] > 220 && left_px[1] < 20,
        "overlapping alpha_ref=None must preserve exposure=1.0 in c[10].x (red): {left_px:?}"
    );
    assert!(
        right_px[1] > 220 && right_px[0] < 20,
        "alpha_ref component>=4 must not bleed into c[11].x (green): {right_px:?}"
    );
}

#[test]
fn standard_tier_routes_sky_through_fs_main_while_preserving_additive_blend() {
    let Some(renderer) = renderer() else { return };
    let mut bg = sub_quad(-0.9, -0.9, 0.9, 0.9, 0);
    for v in &mut bg.vertices {
        v.position[2] = -0.5;
    }
    let mut fg = sub_quad(-0.6, -0.6, 0.6, 0.6, 1);
    for v in &mut fg.vertices {
        v.position[2] = 0.5;
    }
    let scene = Scene {
        draws: vec![bg, fg],
        materials: vec![
            Material {
                base_color: [0.0, 0.6, 0.0, 1.0],
                ..Material::default()
            },
            Material {
                base_color: [0.6, 0.0, 0.0, 1.0],
                technique_kind: TechniqueKind::VfxPrimitive,
                technique_family: TechniqueFamily::Vfx,
                blend_mode: BlendMode::Additive,
                depth: DepthState {
                    test: true,
                    write: false,
                },
                ..Material::default()
            },
        ],
        ..Scene::default()
    };
    let std_view = View {
        look: Look {
            shading: Shading::Shaded,
            shading_tier: ShadingTier::Standard,
            ..Look::default()
        },
        ..view()
    };
    let img = renderer
        .draw(&scene, &std_view)
        .expect("standard tier draws");
    let px = center(&img).expect("center");
    assert!(
        px[0] > 120 && px[1] > 80,
        "Standard tier still honors Additive blend over green background: {px:?}"
    );
}

const COPACKED_VS_WGSL: &str = r"
@group(0) @binding(0) var<uniform> c: array<vec4<f32>, 256>;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
}

@vertex
fn main(@location(0) in_v0: vec4<f32>, @location(1) in_v1: vec4<f32>) -> VsOut {
    var out: VsOut;
    let p = vec4<f32>(in_v0.xyz, 1.0);
    out.pos = p.x * c[0] + p.y * c[1] + p.z * c[2] + p.w * c[3];
    let n = in_v1.xyz * 2.0 - vec3<f32>(1.0, 1.0, 1.0);
    out.color = vec4<f32>(abs(n.z), in_v1.w, 0.0, 1.0);
    return out;
}
";

const COPACKED_PS_WGSL: &str = r"
@fragment
fn main(@location(0) color: vec4<f32>) -> @location(0) vec4<f32> {
    return color;
}
";

fn copacked_test_binding() -> NativeShaderBinding {
    use NativeChannelTransform::{Identity, SignedNormToUnorm};
    use NativeVertexChannel as Ch;

    NativeShaderBinding {
        shader_id: 0xcc01,
        vs_index: 0,
        ps_index: 0,
        technique_name: Some("TMaterialStd".to_owned()),
        draw_pass: Some(12),
        vs_wgsl: Arc::from(COPACKED_VS_WGSL),
        ps_wgsl: Arc::from(COPACKED_PS_WGSL),
        vs_float_constants: Vec::new(),
        float_constants: Vec::new(),
        int_constants: Vec::new(),
        bool_constants: Vec::new(),
        matrix_slots: MatrixRegisterSlots {
            world_view_proj: Some(0),
            ..MatrixRegisterSlots::default()
        },
        engine_slots: NativeEngineUniformSlots::default(),
        sampler_slots: BTreeMap::new(),
        sampler_roles: BTreeMap::new(),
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
                        (Ch::NormalX, SignedNormToUnorm),
                        (Ch::NormalY, SignedNormToUnorm),
                        (Ch::NormalZ, SignedNormToUnorm),
                        (Ch::Occlusion, Identity),
                    ],
                },
            ],
        }),
        pass_kind: NativePassKind::Forward,
        gbuffer_pass: None,
        forward_compatible: true,
        fallback_reason: None,
    }
}

#[test]
fn native_spkg_copacked_vertex_layout_draws_across_mixed_batch_steps() {
    let Some(renderer) = renderer() else { return };
    // Draw 0 (left): Tier-1 red; Draw 1 (center, base_vertex > 0): co-packed yellow; Draw 2 (right): Tier-1 blue.
    let scene = Scene {
        draws: vec![
            sub_quad(-0.9, -0.8, -0.35, 0.8, 0),
            sub_quad(-0.25, -0.8, 0.25, 0.8, 1),
            sub_quad(0.35, -0.8, 0.9, 0.8, 2),
        ],
        materials: vec![
            Material {
                base_color: [1.0, 0.0, 0.0, 1.0],
                ..Material::default()
            },
            Material {
                base_color: [0.0, 0.0, 0.0, 1.0],
                native_shader: Some(copacked_test_binding()),
                ..Material::default()
            },
            Material {
                base_color: [0.0, 0.0, 1.0, 1.0],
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
        .expect("mixed co-packed and standard batch draws");
    let left_px = img.pixel(SIZE / 4, SIZE / 2).expect("left");
    let mid_px = center(&img).expect("center");
    let right_px = img.pixel(SIZE * 3 / 4, SIZE / 2).expect("right");
    assert!(
        left_px[0] > 220 && left_px[1] < 20 && left_px[2] < 20,
        "left Tier-1 draw must stay red: {left_px:?}"
    );
    assert!(
        mid_px[0] > 220 && mid_px[1] > 220 && mid_px[2] < 20,
        "center co-packed NativeSpkg draw must decode normal.z + occlusion to yellow: {mid_px:?}"
    );
    assert!(
        right_px[2] > 220 && right_px[0] < 20 && right_px[1] < 20,
        "right Tier-1 draw after co-packed buffer must rebind standard batch vertices: {right_px:?}"
    );
}
