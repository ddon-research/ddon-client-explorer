//! Offscreen GPU draw tests for Light Pre-Pass (`G-buffer -> deferred_light.wgsl -> pass=0`)
//! and `Depth32Float` `tDepthMap` sampling compatibility.

use super::{BLUE, SIZE, center, renderer, sub_quad};
use ddon_render::glam::Vec3;
use ddon_render::plan::SceneLight;
use ddon_render::{
    BlendMode, Camera, EngineRegisterSlot, Look, Material, MatrixRegisterSlots,
    NativeEngineUniformSlots, NativeOutputEncode, NativePassKind, NativeSamplerRole,
    NativeShaderBinding, NativeVertexAttr, NativeVertexAttrKind, Projection, Scene, Shading,
    ShadingTier, Shot,
};
use std::collections::BTreeMap;
use std::sync::Arc;

const LPP_VS_WGSL: &str = r"
@group(0) @binding(0) var<uniform> c: array<vec4<f32>, 256>;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(12) normal: vec4<f32>,
    @location(2) uv0: vec4<f32>,
}

@vertex
fn main(
    @location(0) in_pos: vec4<f32>,
    @location(1) in_normal: vec4<f32>,
    @location(3) in_uv: vec4<f32>,
) -> VsOut {
    var out: VsOut;
    let p = vec4<f32>(in_pos.xyz, 1.0);
    out.pos = p.x * c[0] + p.y * c[1] + p.z * c[2] + p.w * c[3];
    out.normal = vec4<f32>(in_normal.xyz, 0.0);
    out.uv0 = in_uv;
    return out;
}
";

const LPP_GBUFFER_1RT_PS_WGSL: &str = r"
@fragment
fn main(@location(12) normal: vec4<f32>) -> @location(0) vec4<f32> {
    let n = normalize(normal.xyz);
    let enc = n.xy / sqrt(max(n.z * 8.0 + 8.0, 1.0e-6)) + vec2<f32>(0.5, 0.5);
    return vec4<f32>(enc, 0.25, 0.0);
}
";

const LPP_GBUFFER_2RT_PS_WGSL: &str = r"
struct GbufferOut {
    @location(0) rt0: vec4<f32>,
    @location(1) rt1: vec4<f32>,
}

@fragment
fn main(@location(12) normal: vec4<f32>) -> GbufferOut {
    let n = normalize(normal.xyz);
    let enc = n.xy / sqrt(max(n.z * 8.0 + 8.0, 1.0e-6)) + vec2<f32>(0.5, 0.5);
    return GbufferOut(vec4<f32>(enc, 0.25, 0.0), vec4<f32>(0.5, 0.5, 0.5, 1.0));
}
";

const LPP_SHADE_PS_WGSL: &str = r"
@group(0) @binding(3) var<uniform> c: array<vec4<f32>, 256>;
@group(1) @binding(0) var t_light: texture_2d<f32>;
@group(1) @binding(1) var s_light: sampler;

@fragment
fn main(@builtin(position) clip: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = clip.xy * c[4].xy;
    let accum = textureSample(t_light, s_light, uv);
    return vec4<f32>(accum.rgb + vec3<f32>(accum.a * 0.2), 1.0);
}
";

const LPP_SHADE_WITH_DEPTH_PS_WGSL: &str = r"
@group(0) @binding(3) var<uniform> c: array<vec4<f32>, 256>;
@group(1) @binding(0) var t_light: texture_2d<f32>;
@group(1) @binding(1) var s_light: sampler;
@group(1) @binding(2) var t_depth: texture_2d<f32>;
@group(1) @binding(3) var s_depth: sampler;

@fragment
fn main(@builtin(position) clip: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = clip.xy * c[4].xy;
    let accum = textureSample(t_light, s_light, uv);
    let d = textureSample(t_depth, s_depth, uv).r;
    return vec4<f32>(accum.rgb * step(0.01, d), 1.0);
}
";

fn lpp_vertex_streams() -> Vec<NativeVertexAttr> {
    vec![
        NativeVertexAttr {
            location: 0,
            kind: NativeVertexAttrKind::Position,
        },
        NativeVertexAttr {
            location: 1,
            kind: NativeVertexAttrKind::Normal,
        },
        NativeVertexAttr {
            location: 3,
            kind: NativeVertexAttrKind::Uv0,
        },
    ]
}

fn lpp_binding(shader_id: u64, mrt: bool, sample_depth: bool) -> NativeShaderBinding {
    let gb_ps = if mrt {
        LPP_GBUFFER_2RT_PS_WGSL
    } else {
        LPP_GBUFFER_1RT_PS_WGSL
    };
    let gbuffer = NativeShaderBinding {
        shader_id: shader_id + 1,
        vs_index: 0,
        ps_index: 1,
        technique_name: Some("TMaterialStd".to_owned()),
        draw_pass: Some(if mrt { 17 } else { 12 }),
        vs_wgsl: Arc::from(LPP_VS_WGSL),
        ps_wgsl: Arc::from(gb_ps),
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
        vertex_streams: lpp_vertex_streams(),
        vertex_layout: None,
        pass_kind: NativePassKind::Forward,
        gbuffer_pass: None,
        forward_compatible: true,
        fallback_reason: None,
    };

    let mut sampler_roles = BTreeMap::from([(0, NativeSamplerRole::LightAccumulation0)]);
    let ps_wgsl = if sample_depth {
        sampler_roles.insert(1, NativeSamplerRole::DepthMap);
        LPP_SHADE_WITH_DEPTH_PS_WGSL
    } else {
        LPP_SHADE_PS_WGSL
    };

    NativeShaderBinding {
        shader_id,
        vs_index: 0,
        ps_index: 0,
        technique_name: Some("TMaterialStd".to_owned()),
        draw_pass: Some(if mrt { 17 } else { 12 }),
        vs_wgsl: Arc::from(LPP_VS_WGSL),
        ps_wgsl: Arc::from(ps_wgsl),
        vs_float_constants: Vec::new(),
        float_constants: Vec::new(),
        int_constants: Vec::new(),
        bool_constants: Vec::new(),
        matrix_slots: MatrixRegisterSlots {
            world_view_proj: Some(0),
            ..MatrixRegisterSlots::default()
        },
        engine_slots: NativeEngineUniformSlots {
            screen_inv_size: EngineRegisterSlot::ps_only(4, 0, 1),
            ..NativeEngineUniformSlots::default()
        },
        sampler_slots: BTreeMap::new(),
        sampler_roles,
        output_encode: NativeOutputEncode::Raw,
        vertex_streams: lpp_vertex_streams(),
        vertex_layout: None,
        pass_kind: NativePassKind::LightPrePass {
            gbuffer_pass: if mrt { 2 } else { 1 },
            mrt,
        },
        gbuffer_pass: Some(Box::new(gbuffer)),
        forward_compatible: true,
        fallback_reason: None,
    }
}

fn lpp_shot(shading_tier: ShadingTier) -> Shot {
    Shot {
        camera: Camera {
            eye: Vec3::new(0.0, 0.0, 2.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_y: std::f32::consts::FRAC_PI_3,
            aspect: 1.0,
            near: 0.1,
            far: 10.0,
            projection: Projection::Perspective,
        },
        look: Look {
            shading: Shading::Shaded,
            shading_tier,
            ..Look::default()
        },
        background: [0.0, 0.0, 1.0, 1.0],
    }
}

fn lpp_scene(shader_id: u64, mrt: bool, sample_depth: bool) -> Scene {
    Scene {
        draws: vec![sub_quad(-0.8, -0.8, 0.8, 0.8, 0)],
        materials: vec![Material {
            name: Some("lpp-mat".to_owned()),
            base_color: [0.2, 0.8, 0.2, 1.0],
            native_shader: Some(lpp_binding(shader_id, mrt, sample_depth)),
            ..Material::default()
        }],
        lights: vec![SceneLight::Directional {
            direction: [0.0, 0.0, 1.0],
            day_color: [1.0, 0.4, 0.1],
            night_color: [0.1, 0.1, 0.2],
        }],
        ..Scene::default()
    }
}

#[test]
fn native_spkg_lpp_1rt_and_2rt_produce_nonzero_lit_output_and_preserve_forward_tiers() {
    let Some(renderer) = renderer() else { return };

    let scene_1rt = lpp_scene(0xf100, false, false);
    let img_1rt = renderer
        .draw_shot(&scene_1rt, &lpp_shot(ShadingTier::NativeSpkg), SIZE, SIZE)
        .expect("1-RT LPP pipeline draws cleanly");
    let c1 = center(&img_1rt).expect("center");
    assert_eq!(img_1rt.pixel(0, 0), Some(BLUE));
    assert!(
        c1[0] > 180 && c1[1] > c1[2] && c1[2] > 20,
        "1-RT LPP must light quad with warm directional light: {c1:?}"
    );

    let scene_2rt = lpp_scene(0xf200, true, false);
    let img_2rt = renderer
        .draw_shot(&scene_2rt, &lpp_shot(ShadingTier::NativeSpkg), SIZE, SIZE)
        .expect("2-RT MRT LPP pipeline draws cleanly");
    let c2 = center(&img_2rt).expect("center");
    assert_eq!(img_2rt.pixel(0, 0), Some(BLUE));
    assert_eq!(c2, c1, "2-RT MRT LPP must match 1-RT lit output");

    // Standard and TechniqueMapped remain untouched and render the green material base color.
    let img_std = renderer
        .draw_shot(&scene_1rt, &lpp_shot(ShadingTier::Standard), SIZE, SIZE)
        .expect("standard draws");
    let img_mapped = renderer
        .draw_shot(
            &scene_1rt,
            &lpp_shot(ShadingTier::TechniqueMapped),
            SIZE,
            SIZE,
        )
        .expect("technique mapped draws");
    let cs = center(&img_std).expect("center");
    let cm = center(&img_mapped).expect("center");
    assert!(
        cs[1] > cs[0] && cs[1] > cs[2],
        "standard stays green: {cs:?}"
    );
    assert!(
        cm[1] > cm[0] && cm[1] > cm[2],
        "technique mapped stays green: {cm:?}"
    );
}

#[test]
fn native_spkg_lpp_depth_map_binding_check() {
    let Some(renderer) = renderer() else { return };
    let scene = lpp_scene(0xf300, false, true);
    let img = renderer
        .draw_shot(&scene, &lpp_shot(ShadingTier::NativeSpkg), SIZE, SIZE)
        .expect("Depth32Float bound to texture_2d<f32> with non-filtering sampler");
    let c = center(&img).expect("center");
    assert!(
        c[0] > 180 && c[1] > c[2],
        "depth-sampled LPP pass must produce warm lit pixel: {c:?}"
    );
}

#[test]
fn native_spkg_lpp_mixed_1rt_and_2rt_alpha_blend_both_render_lit() {
    let Some(renderer) = renderer() else { return };
    let scene = Scene {
        draws: vec![
            sub_quad(-0.9, -0.8, -0.1, 0.8, 0),
            sub_quad(0.1, -0.8, 0.9, 0.8, 1),
        ],
        materials: vec![
            Material {
                name: Some("lpp-1rt".to_owned()),
                base_color: [0.2, 0.8, 0.2, 1.0],
                native_shader: Some(lpp_binding(0xf400, false, false)),
                ..Material::default()
            },
            Material {
                name: Some("lpp-2rt-alpha-blend".to_owned()),
                base_color: [0.2, 0.8, 0.2, 1.0],
                blend_mode: BlendMode::AlphaBlend,
                native_shader: Some(lpp_binding(0xf500, true, false)),
                ..Material::default()
            },
        ],
        lights: vec![SceneLight::Directional {
            direction: [0.0, 0.0, 1.0],
            day_color: [1.0, 0.4, 0.1],
            night_color: [0.1, 0.1, 0.2],
        }],
        ..Scene::default()
    };
    let img = renderer
        .draw_shot(&scene, &lpp_shot(ShadingTier::NativeSpkg), SIZE, SIZE)
        .expect("mixed 1-RT and 2-RT AlphaBlend LPP shot draws with zero validation errors");
    let left = img.pixel(SIZE / 4, SIZE / 2).expect("left quad center");
    let right = img
        .pixel(SIZE * 3 / 4, SIZE / 2)
        .expect("right quad center");
    assert_eq!(img.pixel(0, 0), Some(BLUE));
    assert!(
        left[0] > 180 && left[1] > left[2] && left[2] > 20,
        "1-RT LPP quad must render warm lit: {left:?}"
    );
    assert!(
        right[0] > 180 && right[1] > right[2] && right[2] > 20,
        "2-RT AlphaBlend LPP quad (rt0.w == 0.0) must not wipe gbuffer0: {right:?}"
    );
}

#[test]
fn native_spkg_lpp_direct_backlight_and_gbuffer_failure_fallback() {
    let Some(renderer) = renderer() else { return };

    // Light opposite the view direction (l == -view_dir) must not produce NaN.
    let mut backlight_scene = lpp_scene(0xf600, false, false);
    backlight_scene.lights = vec![SceneLight::Directional {
        direction: [0.0, 0.0, -1.0],
        day_color: [1.0, 0.5, 0.25],
        night_color: [0.1, 0.1, 0.2],
    }];
    let img_back = renderer
        .draw_shot(
            &backlight_scene,
            &lpp_shot(ShadingTier::NativeSpkg),
            SIZE,
            SIZE,
        )
        .expect("direct backlight LPP shot draws cleanly");
    let cb = center(&img_back).expect("center");
    assert_eq!(
        cb,
        [0, 0, 0, 255],
        "direct backlight with full Lambert must produce zero lit output, not NaN: {cb:?}"
    );

    // Failed G-buffer prep paired with a valid LPP material must fall back to neutral light.
    let mut broken_binding = lpp_binding(0xf700, false, false);
    if let Some(gb) = broken_binding.gbuffer_pass.as_deref_mut() {
        gb.ps_wgsl = Arc::from("not valid wgsl");
    }
    let mixed_fail = Scene {
        draws: vec![
            sub_quad(-0.9, -0.8, -0.1, 0.8, 0),
            sub_quad(0.1, -0.8, 0.9, 0.8, 1),
        ],
        materials: vec![
            Material {
                name: Some("lpp-valid".to_owned()),
                base_color: [0.2, 0.8, 0.2, 1.0],
                native_shader: Some(lpp_binding(0xf800, false, false)),
                ..Material::default()
            },
            Material {
                name: Some("lpp-broken-gb".to_owned()),
                base_color: [0.2, 0.8, 0.2, 1.0],
                native_shader: Some(broken_binding),
                ..Material::default()
            },
        ],
        lights: vec![SceneLight::Directional {
            direction: [0.0, 0.0, 1.0],
            day_color: [1.0, 0.4, 0.1],
            night_color: [0.1, 0.1, 0.2],
        }],
        ..Scene::default()
    };
    let img_fail = renderer
        .draw_shot(&mixed_fail, &lpp_shot(ShadingTier::NativeSpkg), SIZE, SIZE)
        .expect("mixed valid + failed G-buffer LPP shot draws cleanly");
    let valid_px = img_fail.pixel(SIZE / 4, SIZE / 2).expect("valid quad");
    let fallback_px = img_fail
        .pixel(SIZE * 3 / 4, SIZE / 2)
        .expect("fallback quad");
    assert!(
        valid_px[0] > 180 && valid_px[1] > valid_px[2] && valid_px[2] > 20,
        "valid LPP quad stays warm lit: {valid_px:?}"
    );
    assert!(
        fallback_px[0] > 180
            && fallback_px[1] > 180
            && fallback_px[2] > 180
            && (i32::from(fallback_px[0]) - i32::from(fallback_px[2])).abs() <= 5,
        "failed G-buffer prep must bind neutral fallback light instead of black/stale target: {fallback_px:?}"
    );
}
