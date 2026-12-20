//! Real-client SPKG -> WGSL -> GPU conformance row.
//!
//! Resolves a forward-compatible shader pair directly from the client's `DDOShaderPackage.mfx`
//! and `root.spkg`, lowers both stages to WGSL via `ddon-export`, uploads a matching quad scene
//! to `ddon-render`'s headless `Renderer`, and verifies that the native SPKG pipeline executes
//! and draws non-background pixels instead of falling back to Tier-1 `TechniqueMapped`.

use super::pc_shader_inputs;
use ddon_client::material::{ClassName, MaterialClass, NamedMaterial};
use ddon_client::shader::{Effect, ObjectBody, TECHNIQUE};
use ddon_client::shader_package::Package;
use ddon_client::shader_package::key::{
    AlphaTest, AmbientMask, ColorSpace, Dissolve, DrawState, Fog, Instancing, Lambert, Lighting,
    Placement,
};
use ddon_export::shader::{
    ResolvedSpkgBinding, SpkgPassKind, SpkgSamplerRole, probe_spkg_binding, resolve_program_pair,
};
use ddon_render::glam::Vec3;
use ddon_render::plan::SceneLight;
use ddon_render::{
    Camera, DepthState, Draw, Image, Look, Material, NativePassKind, NativeSamplerRole,
    NativeShaderBinding, Renderer, Sampler, Scene, Shading, ShadingTier, Shot, Texture,
    UvTransform, Vertex, Wrap,
};
use std::collections::BTreeMap;
use std::sync::Arc;

const SIZE: u32 = 64;
const CLEAR_BG: [f64; 4] = [0.0, 0.0, 1.0, 1.0];
const FALLBACK_BLUE: [u8; 4] = [0, 0, 255, 255];

fn empty_named_material(technique: &str) -> NamedMaterial {
    NamedMaterial {
        class: MaterialClass::Named(ClassName {
            class: "nDraw::MaterialStd".to_owned(),
            technique: technique.to_owned(),
        }),
        textures: BTreeMap::new(),
        functions: BTreeMap::new(),
        samplers: BTreeMap::new(),
        constants: BTreeMap::new(),
        unnamed: Vec::new(),
        raw: Vec::new(),
    }
}

fn find_forward_real_binding(effect: &Effect, pkg_core: &Package) -> Option<ResolvedSpkgBinding> {
    let pkg = ddon_client::shader_package::ShaderPackage {
        shader_version: effect.shader_version,
        data: ddon_client::shader_package::PackageData::V36(pkg_core.clone()),
    };
    let preferred = ["TMaterialStd", "TMaterialNull"];
    for tech_name in preferred {
        let named = empty_named_material(tech_name);
        for &encode_targets in &[0x0u32, 0x5, 0x6] {
            let mut draw_state = DrawState {
                weights: 0,
                inputlayout: 0,
                placement: Placement::World,
                scene_pass: 0,
                lambert: Lambert::Full,
                color: ColorSpace::Srgb,
                lighting: Lighting::Forward,
                alpha_test: AlphaTest::Off,
                fog: Fog::Default,
                ambient_mask: AmbientMask::Off,
                instancing: Instancing::Off,
                dissolve: Dissolve::Own,
                encode_targets,
            };
            if let Ok(resolved) =
                probe_spkg_binding(effect, &pkg, tech_name, &named, &mut draw_state, |_| None)
                && resolved.forward_compatible
                && !resolved.vs_wgsl.is_empty()
                && !resolved.ps_wgsl.is_empty()
            {
                return Some(resolved);
            }
        }
    }

    let tech_name = effect
        .objects
        .iter()
        .flatten()
        .find(|obj| obj.kind == TECHNIQUE && matches!(obj.body, ObjectBody::Technique(_)))
        .and_then(|obj| {
            obj.name
                .as_ref()
                .map(|n| String::from_utf8_lossy(n.as_bytes()).into_owned())
        })
        .unwrap_or_else(|| "TMaterialStd".to_owned());
    let named = empty_named_material(&tech_name);
    let mut first_non_empty_fwd: Option<ResolvedSpkgBinding> = None;
    for entry in &pkg_core.tables {
        let Ok(shader) = pkg_core.shader(entry.id) else {
            continue;
        };
        if let Ok(resolved) =
            resolve_program_pair(effect, pkg_core, entry.id, shader, &named, &tech_name, 0)
            && resolved.forward_compatible
            && !resolved.vs_wgsl.is_empty()
            && !resolved.ps_wgsl.is_empty()
        {
            if resolved.matrix_slots.world_view_proj.is_some()
                || resolved.matrix_slots.view_proj.is_some()
            {
                return Some(resolved);
            }
            if first_non_empty_fwd.is_none() {
                first_non_empty_fwd = Some(resolved);
            }
        }
    }
    first_non_empty_fwd
}

fn to_native_binding(
    resolved: &ResolvedSpkgBinding,
    fallback_image: usize,
) -> NativeShaderBinding {
    let mut sampler_slots = BTreeMap::new();
    let mut sampler_roles = BTreeMap::new();
    for s in &resolved.samplers {
        let role = match s.role {
            SpkgSamplerRole::MatrixMap => NativeSamplerRole::MatrixMap,
            SpkgSamplerRole::LightAccumulation0 => NativeSamplerRole::LightAccumulation0,
            SpkgSamplerRole::DepthMap => NativeSamplerRole::DepthMap,
            SpkgSamplerRole::LightMaskWhite => NativeSamplerRole::LightMaskWhite,
            SpkgSamplerRole::SceneTexture(()) => {
                sampler_slots.insert(s.sampler_index, fallback_image);
                NativeSamplerRole::SceneTexture(fallback_image)
            }
        };
        sampler_roles.insert(s.sampler_index, role);
    }
    let pass_kind = match resolved.pass_kind {
        SpkgPassKind::Forward => NativePassKind::Forward,
        SpkgPassKind::LightPrePass { gbuffer_pass, mrt } => {
            NativePassKind::LightPrePass { gbuffer_pass, mrt }
        }
    };
    let gbuffer_pass = resolved
        .gbuffer_pass
        .as_deref()
        .map(|gb| Box::new(to_native_binding(gb, fallback_image)));
    NativeShaderBinding {
        shader_id: resolved.shader_id,
        vs_index: resolved.vs_index,
        ps_index: resolved.ps_index,
        technique_name: Some(resolved.technique_name.clone()),
        draw_pass: Some(resolved.draw_pass),
        vs_wgsl: Arc::clone(&resolved.vs_wgsl),
        ps_wgsl: Arc::clone(&resolved.ps_wgsl),
        vs_float_constants: resolved.vs_float_constants.clone(),
        float_constants: resolved.float_constants.clone(),
        int_constants: resolved.int_constants.clone(),
        bool_constants: resolved.bool_constants.clone(),
        matrix_slots: resolved.matrix_slots,
        engine_slots: resolved.engine_slots,
        sampler_slots,
        sampler_roles,
        output_encode: resolved.output_encode,
        vertex_streams: resolved.vertex_streams.clone(),
        vertex_layout: resolved.vertex_layout.clone(),
        pass_kind,
        gbuffer_pass,
        forward_compatible: resolved.forward_compatible,
        fallback_reason: resolved.fallback_reason.clone(),
    }
}

fn quad_scene(native_shader: NativeShaderBinding) -> Scene {
    let vertex = |position: [f32; 3], uv: [f32; 2]| Vertex {
        position,
        normal: [0.0, 0.0, 1.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
        uv,
        uv1: uv,
        color: [1.0, 1.0, 1.0, 1.0],
    };
    let solid = Image {
        width: 2,
        height: 2,
        pixels: [200, 180, 60, 255].repeat(4),
    };
    Scene {
        draws: vec![Draw {
            material: 0,
            mesh: 0,
            vertices: vec![
                vertex([-0.8, -0.8, 0.0], [0.0, 0.0]),
                vertex([0.8, -0.8, 0.0], [1.0, 0.0]),
                vertex([0.8, 0.8, 0.0], [1.0, 1.0]),
                vertex([-0.8, 0.8, 0.0], [0.0, 1.0]),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            ..Draw::default()
        }],
        materials: vec![Material {
            name: Some("real-spkg-quad".to_owned()),
            // Distinctive magenta base color so silent Tier-1 fallback is immediately detectable.
            base_color: [1.0, 0.0, 1.0, 1.0],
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
            depth: DepthState::default(),
            native_shader: Some(native_shader),
            ..Material::default()
        }],
        images: vec![ddon_render::SceneImage::Rgba(solid)],
        lights: vec![SceneLight::Directional {
            direction: [0.0, 0.0, 1.0],
            day_color: [1.0, 0.9, 0.75],
            night_color: [0.3, 0.3, 0.4],
        }],
        ..Scene::default()
    }
}

fn front_shot(shading_tier: ShadingTier) -> Shot {
    let bounds = ddon_render::Bounds {
        min: Vec3::new(-1.0, -1.0, -0.1),
        max: Vec3::new(1.0, 1.0, 0.1),
    };
    Shot {
        camera: Camera::fit(bounds, 1.0),
        look: Look {
            shading: Shading::Shaded,
            shading_tier,
            double_sided_override: true,
            ..Look::default()
        },
        background: CLEAR_BG,
    }
}

/// Resolves a real client `DDOShaderPackage.mfx` + `root.spkg` shader pair, lowers it to WGSL,
/// and renders an offscreen quad via `ddon-render`'s headless `Renderer`.
#[test]
fn native_spkg_wgsl_gpu_draw() {
    let Some(inputs) = pc_shader_inputs() else {
        return;
    };
    let renderer = match Renderer::new() {
        Ok(renderer) => renderer,
        Err(why) => {
            eprintln!("conformance: native_spkg_wgsl_gpu_draw unavailable (no GPU adapter: {why})");
            return;
        }
    };

    let resolved = find_forward_real_binding(&inputs.effect, &inputs.package).expect(
        "expected at least one forward-compatible shader pair in DDOShaderPackage.mfx + root.spkg",
    );
    let binding = to_native_binding(&resolved, 0);
    let scene = quad_scene(binding);

    let tier1_img = renderer
        .draw_shot(&scene, &front_shot(ShadingTier::TechniqueMapped), SIZE, SIZE)
        .expect("tier1 fallback renders");
    let native_img = renderer
        .draw_shot(&scene, &front_shot(ShadingTier::NativeSpkg), SIZE, SIZE)
        .expect("native spkg renders");

    let center = native_img.pixel(SIZE / 2, SIZE / 2).expect("center pixel");
    let non_bg_pixels = native_img
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| **px != FALLBACK_BLUE)
        .count();
    eprintln!(
        "conformance: native_spkg_wgsl_gpu_draw: tech={} id={:#018x} vs={} ps={} encode={:?} playout_slots={:?} center={center:?} non_bg={non_bg_pixels}/{}",
        resolved.technique_name,
        resolved.shader_id,
        resolved.vs_index,
        resolved.ps_index,
        resolved.output_encode,
        resolved.vertex_layout.as_ref().map(|l| l.slots.len()),
        SIZE * SIZE,
    );
    assert_eq!(native_img.width, SIZE);
    assert_eq!(native_img.height, SIZE);
    assert_eq!(
        native_img.pixels.len(),
        usize::try_from(SIZE * SIZE * 4).expect("size")
    );
    assert_ne!(
        native_img.pixels, tier1_img.pixels,
        "native SPKG output matched Tier-1 fallback: tech={} id={:#018x} vs={} ps={}",
        resolved.technique_name, resolved.shader_id, resolved.vs_index, resolved.ps_index
    );
    assert!(
        non_bg_pixels > 0,
        "native SPKG drew no non-background pixels (0/{}): tech={} id={:#018x} vs={} ps={} vs_vp={:?} ps_light_param0={:?}",
        SIZE * SIZE,
        resolved.technique_name,
        resolved.shader_id,
        resolved.vs_index,
        resolved.ps_index,
        resolved.engine_slots.view_proj.vs.map(|s| (s.reg, s.count)),
        resolved
            .engine_slots
            .light_param0
            .ps
            .map(|s| (s.reg, s.count)),
    );
    assert_ne!(
        center, FALLBACK_BLUE,
        "center pixel stayed clear background blue: tech={} id={:#018x} vs={} ps={}",
        resolved.technique_name, resolved.shader_id, resolved.vs_index, resolved.ps_index
    );
}

fn find_lpp_real_binding(
    inputs: &super::PcShaderInputs,
) -> Result<ResolvedSpkgBinding, String> {
    let tech_name = "TDDMaterialStdEstObj";
    let named = empty_named_material(tech_name);
    let mut shade_candidate: Option<ResolvedSpkgBinding> = None;
    let mut gbuffer_candidate: Option<ResolvedSpkgBinding> = None;

    for entry in &inputs.package.tables {
        if shade_candidate.is_some() && gbuffer_candidate.is_some() {
            break;
        }
        let Ok(shader) = inputs.package.shader(entry.id) else {
            continue;
        };
        let Ok(resolved) = resolve_program_pair(
            &inputs.effect,
            &inputs.package,
            entry.id,
            shader,
            &named,
            tech_name,
            0,
        ) else {
            continue;
        };
        if !resolved.forward_compatible
            || resolved.vs_wgsl.is_empty()
            || resolved.ps_wgsl.is_empty()
            || resolved.vertex_layout.is_none()
        {
            continue;
        }
        let samples_light_accum = resolved
            .samplers
            .iter()
            .any(|s| matches!(s.role, SpkgSamplerRole::LightAccumulation0));
        if samples_light_accum {
            if shade_candidate.is_none() {
                shade_candidate = Some(resolved);
            }
        } else if gbuffer_candidate.is_none() {
            gbuffer_candidate = Some(resolved);
        }
    }

    let mut shade = shade_candidate.ok_or_else(|| {
        "no forward-compatible root.spkg shader sampling tLightAccumulationTexture0 with playout"
            .to_owned()
    })?;
    let gb = gbuffer_candidate.ok_or_else(|| {
        "no forward-compatible root.spkg G-buffer candidate shader with playout".to_owned()
    })?;
    shade.pass_kind = SpkgPassKind::LightPrePass {
        gbuffer_pass: 1,
        mrt: false,
    };
    shade.gbuffer_pass = Some(Box::new(gb));
    Ok(shade)
}

/// Resolves a real deferred `TDDMaterialStdEstObj` / `TDDMaterialStdEstScr` Light Pre-Pass pair
/// (`pass=1/2` G-buffer -> `light_accum0` -> `pass=0` shading) with active `playout` co-packing
/// from `DDOShaderPackage.mfx` + `root.spkg`, and verifies nonzero lit pixel output on the GPU.
#[test]
fn native_spkg_playout_light_pre_pass_gpu_draw() {
    let Some(inputs) = pc_shader_inputs() else {
        return;
    };
    let renderer = match Renderer::new() {
        Ok(renderer) => renderer,
        Err(why) => {
            eprintln!(
                "conformance: native_spkg_playout_light_pre_pass_gpu_draw unavailable (no GPU adapter: {why})"
            );
            return;
        }
    };

    let resolved = find_lpp_real_binding(inputs)
        .expect("expected a LightPrePass binding in DDOShaderPackage.mfx + root.spkg");
    let SpkgPassKind::LightPrePass { gbuffer_pass, mrt } = resolved.pass_kind else {
        assert!(
            matches!(resolved.pass_kind, SpkgPassKind::LightPrePass { .. }),
            "expected LightPrePass binding"
        );
        return;
    };
    let gb = resolved.gbuffer_pass.as_deref().expect("paired gbuffer_pass");
    let binding = to_native_binding(&resolved, 0);
    let scene = quad_scene(binding);

    let tier1_img = renderer
        .draw_shot(&scene, &front_shot(ShadingTier::TechniqueMapped), SIZE, SIZE)
        .expect("tier1 fallback renders");
    let native_img = renderer
        .draw_shot(&scene, &front_shot(ShadingTier::NativeSpkg), SIZE, SIZE)
        .expect("native spkg LPP renders");

    let center = native_img.pixel(SIZE / 2, SIZE / 2).expect("center pixel");
    let non_bg_pixels = native_img
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| **px != FALLBACK_BLUE)
        .count();
    let max_luma = native_img
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| **px != FALLBACK_BLUE)
        .map(|px| u32::from(px[0]) + u32::from(px[1]) + u32::from(px[2]))
        .max()
        .unwrap_or(0);
    eprintln!(
        "conformance: native_spkg_playout_light_pre_pass_gpu_draw: tech={} pass={} mrt={} gb_id={:#018x} gb_vs={} gb_ps={} gb_playout={:?} shade_id={:#018x} shade_vs={} shade_ps={} shade_playout={:?} center={center:?} non_bg={non_bg_pixels}/{} max_luma={max_luma}",
        resolved.technique_name,
        gbuffer_pass,
        mrt,
        gb.shader_id,
        gb.vs_index,
        gb.ps_index,
        gb.vertex_layout.as_ref().map(|l| l.slots.len()),
        resolved.shader_id,
        resolved.vs_index,
        resolved.ps_index,
        resolved.vertex_layout.as_ref().map(|l| l.slots.len()),
        SIZE * SIZE,
    );
    assert!(
        non_bg_pixels > 0,
        "LPP drew no non-background pixels (0/{}): tech={}",
        SIZE * SIZE,
        resolved.technique_name
    );
    assert!(
        max_luma > 0,
        "LPP drew only zero-luminance pixels: tech={} center={center:?}",
        resolved.technique_name
    );
    assert_ne!(
        center, FALLBACK_BLUE,
        "LPP center pixel stayed clear background blue: tech={}",
        resolved.technique_name
    );
    assert_ne!(
        native_img.pixels, tier1_img.pixels,
        "LPP output matched Tier-1 fallback: tech={}",
        resolved.technique_name
    );
}
