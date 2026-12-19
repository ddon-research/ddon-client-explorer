//! Pure-CPU tests for `PipelineKey`, all 70 MFX technique mappings, `MaterialRole`
//! filtering, opaque/transparent draw sorting, `uv1` vertex packing, and 240-byte surface
//! uniforms.

use ddon_render::glam::Vec3;
use ddon_render::plan::{
    BatchLimits, CullMode, DrawList, DrawPass, InstanceInput, InstancedDrawList, InstancedPlan,
    PipelineKey, SURFACE_BYTES, ScenePlan, SurfaceTextureSlots, TechniqueShaderKind, VERTEX_BYTES,
    pack_surface_uniform,
};
use ddon_render::{
    Alpha, BlendMode, Camera, DepthState, Draw, Look, Material, MaterialRole, Projection, Sampler,
    Scene, Shading, ShadowProxies, Shot, TechniqueKind, Texture, UvTransform, Vertex, View,
    WaterParams, Wrap,
};
use rstest::rstest;

const ALL_70_TECHNIQUES: &[&str] = &[
    "TMaterialStd",
    "TMaterialStdEst",
    "TMaterialStdCld",
    "TMaterialStdDM",
    "TMaterialStdPH",
    "TMaterialStdPN",
    "TMaterialStdCafeTes",
    "TMaterialSSS",
    "TSoftBody",
    "TTattoo",
    "TAdhesion",
    "TDDMaterialStdEstObj",
    "TDDMaterialStdEstScr",
    "TDDMaterialStdEstScrWater",
    "TDDMaterialStdEstVfx",
    "TDDMaterialStdScrVtxAlpBld",
    "TDDMaterialWaterDepth",
    "TWater",
    "TSimWaterSimpleTex",
    "TGrass",
    "TGrassDummy",
    "TGrassOutsourceing",
    "TGrassShadowDummy",
    "TSky",
    "TMirror",
    "TMirage",
    "TGPUParticle",
    "TInfParticle",
    "TPrimitive",
    "TLightShaft",
    "TTextureBlend",
    "TProceduralTexture",
    "TDeferredLighting",
    "TReflectiveShadowMap",
    "TShadowCast",
    "TShadowReceive",
    "TAmbientShadow",
    "TAntialiasing",
    "TBloomFilter",
    "TFilter",
    "TGSDOFFilter",
    "TImagePlaneFilter",
    "TLogAverage",
    "TRadialBlurFilter",
    "TTVNoiseFilter",
    "TTangentFilter",
    "TVarianceFilter",
    "TCubeMapFilter",
    "TAppCubeMapFilter",
    "TDualParaboloid",
    "TReCalcNormal",
    "TOcclusionQuery",
    "TModelFog",
    "TMaterialVelocity",
    "TMaterialVelocityTransparent",
    "TGUI",
    "TBrowserFont",
    "TPrimitive2D",
    "TDummy",
    "TMaterialDummy",
    "TMaterialDummyEdge",
    "TMaterialDummyPicker",
    "TMaterialNull",
    "TMaterialConstant",
    "TMaterialOutline",
    "TMaterialDebug",
    "TDevelop",
    "TCollision",
    "TBuilder",
    "TSystem",
];

fn quad_at(z: f32, material: usize) -> Draw {
    let v = |x: f32, y: f32, uv1: [f32; 2]| Vertex {
        position: [x, y, z],
        normal: [0.0, 0.0, 1.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
        uv: [0.0, 0.0],
        uv1,
        color: [1.0; 4],
    };
    Draw {
        vertices: vec![
            v(-1.0, -1.0, [0.1, 0.2]),
            v(1.0, -1.0, [0.9, 0.2]),
            v(1.0, 1.0, [0.9, 0.8]),
        ],
        indices: vec![0, 1, 2],
        material,
        mesh: material,
        ..Draw::default()
    }
}

#[test]
fn all_70_mfx_techniques_map_deterministically_to_valid_pipelines() {
    assert_eq!(ALL_70_TECHNIQUES.len(), 70);
    for &name in ALL_70_TECHNIQUES {
        let kind = TechniqueKind::of(name);
        assert_ne!(
            kind,
            TechniqueKind::Unknown,
            "technique {name} must classify cleanly"
        );
        let mat = Material {
            technique: Some(name.to_owned()),
            technique_kind: kind,
            technique_family: kind.family(),
            ..Material::default()
        };
        let key_a = PipelineKey::from_material(&mat, false);
        let key_b = PipelineKey::from_material(&mat, false);
        assert_eq!(key_a, key_b);
        assert!(!key_a.is_edges());
        assert_ne!(key_a.technique_shader.fragment_entry(), "");
        if kind == TechniqueKind::Grass {
            assert_eq!(key_a.cull_mode, CullMode::None);
        }
    }
}

#[rstest]
#[case::opaque(Alpha::Opaque, BlendMode::Opaque, true, false, false)]
#[case::mask(Alpha::Mask(0.5), BlendMode::Mask, true, false, false)]
#[case::alpha_blend(Alpha::Blend, BlendMode::Opaque, true, false, true)]
#[case::additive(Alpha::Opaque, BlendMode::Additive, true, false, true)]
#[case::premul(Alpha::Opaque, BlendMode::PremultipliedAlpha, true, false, true)]
#[case::subtract(Alpha::Opaque, BlendMode::Subtract, true, false, true)]
fn pipeline_key_resolves_blend_and_depth_write(
    #[case] alpha: Alpha,
    #[case] blend_mode: BlendMode,
    #[case] mat_depth_write: bool,
    #[case] double_sided: bool,
    #[case] expect_blended: bool,
) {
    let mat = Material {
        alpha,
        blend_mode,
        depth: DepthState {
            test: true,
            write: mat_depth_write,
        },
        double_sided,
        ..Material::default()
    };
    let key = PipelineKey::from_material(&mat, false);
    assert_eq!(key.is_blended(), expect_blended);
    assert_eq!(key.depth.write, !expect_blended && mat_depth_write);
    assert_eq!(
        key.cull_mode,
        if double_sided {
            CullMode::None
        } else {
            CullMode::Back
        }
    );
}

fn test_shot(proxies: ShadowProxies) -> Shot {
    Shot {
        camera: Camera {
            eye: Vec3::new(0.0, 0.0, 10.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_y: Camera::FOV_Y,
            aspect: 1.0,
            near: 0.1,
            far: 50.0,
            projection: Projection::Perspective,
        },
        look: Look {
            shading: Shading::Shaded,
            proxies,
            ..Look::default()
        },
        background: View::BACKGROUND,
    }
}

#[test]
fn role_filtering_skips_helpers_proxies_and_deferred_passes() {
    let roles = [
        MaterialRole::Standard,
        MaterialRole::Helper,
        MaterialRole::ShadowProxy,
        MaterialRole::OcclusionProxy,
        MaterialRole::DeferredPass,
        MaterialRole::Collision,
        MaterialRole::DebugOverlay,
    ];
    let scene = Scene {
        draws: (0..roles.len()).map(|i| quad_at(0.0, i)).collect(),
        materials: roles
            .iter()
            .map(|&role| Material {
                role,
                ..Material::default()
            })
            .collect(),
        ..Scene::default()
    };
    let plan = ScenePlan::build(&scene, BatchLimits::from_max_buffer(1 << 20));
    let hidden = DrawList::build(
        &plan.meshes,
        scene.materials.len(),
        plan.batches.len(),
        &test_shot(ShadowProxies::Hide),
    );
    assert_eq!(
        hidden.steps.iter().map(|s| s.material).collect::<Vec<_>>(),
        vec![0],
        "standard viewport pass keeps only MaterialRole::Standard"
    );

    let shown = DrawList::build(
        &plan.meshes,
        scene.materials.len(),
        plan.batches.len(),
        &test_shot(ShadowProxies::Show),
    );
    assert_eq!(
        shown.steps.iter().map(|s| s.material).collect::<Vec<_>>(),
        vec![0, 1, 2, 3, 5, 6],
        "Show proxies reveals helper/shadow/occlusion/collision/debug but still suppresses DeferredPass"
    );

    let instanced = InstancedPlan::build(
        &[InstanceInput {
            prototype: 0,
            model: ddon_render::glam::Mat4::IDENTITY,
            world_bounds: None,
        }],
        None,
    );
    let inst_list = InstancedDrawList::build(
        &[&plan.meshes],
        &[scene.materials.len()],
        &[plan.batches.len()],
        &instanced,
        &test_shot(ShadowProxies::Hide),
    );
    assert_eq!(
        inst_list
            .steps
            .iter()
            .map(|s| s.material)
            .collect::<Vec<_>>(),
        vec![0]
    );
}

#[test]
fn draw_list_sorts_opaque_before_back_to_front_additive_and_alpha() {
    let scene = Scene {
        draws: vec![
            quad_at(2.0, 0),  // mat 0: near additive VFX (closest to camera at z=10)
            quad_at(-4.0, 1), // mat 1: far alpha blend
            quad_at(-8.0, 2), // mat 2: opaque terrain
            quad_at(0.0, 3),  // mat 3: opaque depth-write-off
        ],
        materials: vec![
            Material {
                technique_kind: TechniqueKind::Particle,
                blend_mode: BlendMode::Additive,
                depth: DepthState {
                    test: true,
                    write: false,
                },
                ..Material::default()
            },
            Material {
                technique_kind: TechniqueKind::Water,
                alpha: Alpha::Blend,
                blend_mode: BlendMode::AlphaBlend,
                ..Material::default()
            },
            Material {
                technique_kind: TechniqueKind::TerrainVertexAlphaBlend,
                ..Material::default()
            },
            Material {
                depth: DepthState {
                    test: true,
                    write: false,
                },
                ..Material::default()
            },
        ],
        ..Scene::default()
    };
    let plan = ScenePlan::build(&scene, BatchLimits::from_max_buffer(1 << 20));
    let shot = Shot {
        camera: Camera {
            eye: Vec3::new(0.0, 0.0, 10.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_y: Camera::FOV_Y,
            aspect: 1.0,
            near: 0.1,
            far: 50.0,
            projection: Projection::Perspective,
        },
        look: Look {
            shading: Shading::Shaded,
            ..Look::default()
        },
        background: View::BACKGROUND,
    };
    let list = DrawList::build(
        &plan.meshes,
        scene.materials.len(),
        plan.batches.len(),
        &shot,
    );
    assert_eq!(
        list.steps
            .iter()
            .map(|s| (s.pass, s.material, s.pipeline.depth.write))
            .collect::<Vec<_>>(),
        vec![
            (DrawPass::Opaque, 2, true),
            (DrawPass::Opaque, 3, false),
            (DrawPass::Blend, 1, false), // z=-4 farther from eye=10 than z=2
            (DrawPass::Blend, 0, false), // z=2 nearer additive draws last
        ]
    );
    assert_eq!(
        list.steps[2].pipeline.technique_shader,
        TechniqueShaderKind::Water
    );
    assert_eq!(
        list.steps[3].pipeline.technique_shader,
        TechniqueShaderKind::Vfx
    );
}

#[test]
fn vertex_uv1_and_extended_surface_uniform_pack_at_expected_offsets() {
    assert_eq!(VERTEX_BYTES, 72);
    assert_eq!(SURFACE_BYTES, 240);

    let tex = Texture {
        image: 0,
        sampler: Sampler {
            wrap_u: Wrap::Repeat,
            wrap_v: Wrap::Repeat,
            linear: true,
        },
        transform: UvTransform::IDENTITY,
    };
    let mut mat = Material {
        technique_kind: TechniqueKind::SubsurfaceScattering,
        ..Material::default()
    };
    mat.extended.tint_color = [0.2, 0.4, 0.6, 0.8];
    mat.extended.dd_material_factor = [0.5, 0.25, 0.1, 0.0];
    mat.extended.dd_material_uv_scale = [2.0, 3.0];
    mat.extended.dd_material_uv_offset = [0.5, -0.25];
    mat.extended.sss_factor = 0.75;
    mat.extended.sss_color = [0.9, 0.3, 0.2];
    mat.extended.water = Some(WaterParams {
        tint: [0.1, 0.3, 0.5, 0.7],
        depth_fade: 2.5,
        fresnel_power: 4.0,
        uv_scroll: [0.1, 0.2, 0.3, 0.4],
    });
    mat.extended.albedo_ex_texture = Some(tex);
    mat.extended.lightmap_texture = Some(tex);

    let packed = pack_surface_uniform(
        &mat,
        SurfaceTextureSlots {
            has_albedo_ex: true,
            has_lightmap: true,
            ..SurfaceTextureSlots::default()
        },
    );
    let floats: Vec<f32> = packed
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect();
    assert_eq!(&floats[24..28], &[0.2, 0.4, 0.6, 0.8]);
    assert_eq!(&floats[28..32], &[0.5, 0.25, 0.1, 0.0]);
    assert_eq!(&floats[32..36], &[2.0, 3.0, 0.5, -0.25]);
    assert_eq!(&floats[36..40], &[0.9, 0.3, 0.2, 0.75]);
    assert_eq!(&floats[40..44], &[0.1, 0.3, 0.5, 0.7]);
    assert_eq!(&floats[44..48], &[2.5, 4.0, 0.1, 0.2]);
    assert_eq!(&floats[48..52], &[1.0, 0.0, 0.0, 1.0]);

    let scene = Scene {
        draws: vec![quad_at(0.0, 0)],
        materials: vec![mat],
        ..Scene::default()
    };
    let plan = ScenePlan::build(&scene, BatchLimits::from_max_buffer(1 << 20));
    let v0_uv1_x = f32::from_le_bytes(plan.batches[0].vertices[48..52].try_into().expect("4B"));
    let v0_uv1_y = f32::from_le_bytes(plan.batches[0].vertices[52..56].try_into().expect("4B"));
    assert_eq!((v0_uv1_x, v0_uv1_y), (0.1, 0.2));
}
