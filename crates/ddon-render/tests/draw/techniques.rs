//! Offscreen GPU draw tests for MFX technique families, additive/alpha blending,
//! multi-layer terrain vertex-alpha blending, skin SSS wrap lighting, water/foliage/sky shaders,
//! and proxy/deferred role suppression.

use super::{BLUE, SIZE, center, renderer, solid_image, sub_quad, view};
use ddon_render::glam::Vec3;
use ddon_render::plan::SceneLight;
use ddon_render::{
    Alpha, BlendMode, Camera, DepthState, Draw, ExtendedSurfaceKind, Image, Look, Material,
    MaterialRole, Projection, Sampler, Scene, SceneImage, Shading, ShadowProxies, Shot,
    TechniqueFamily, TechniqueKind, Texture, UvTransform, Vertex, View, WaterParams, Wrap,
};

fn sampler_repeat() -> Sampler {
    Sampler {
        wrap_u: Wrap::Repeat,
        wrap_v: Wrap::Repeat,
        linear: true,
    }
}

fn front_shot(shading: Shading) -> Shot {
    Shot {
        camera: Camera {
            eye: Vec3::new(0.0, 0.0, 3.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_y: std::f32::consts::FRAC_PI_3,
            aspect: 1.0,
            near: 0.1,
            far: 20.0,
            projection: Projection::Perspective,
        },
        look: Look {
            shading,
            ..Look::default()
        },
        background: [0.0, 0.0, 0.0, 1.0],
    }
}

#[test]
fn additive_vfx_brightens_background_without_depth_occlusion() {
    let Some(renderer) = renderer() else { return };
    let mut bg = sub_quad(-0.9, -0.9, 0.9, 0.9, 0);
    for v in &mut bg.vertices {
        v.position[2] = -0.5;
    }
    let mut vfx_near = sub_quad(-0.6, -0.6, 0.6, 0.6, 1);
    for v in &mut vfx_near.vertices {
        v.position[2] = 0.5;
    }
    let mut alpha_mid = sub_quad(-0.6, -0.6, 0.6, 0.6, 2);
    for v in &mut alpha_mid.vertices {
        v.position[2] = 0.0;
    }

    let scene = Scene {
        draws: vec![bg, vfx_near, alpha_mid],
        materials: vec![
            Material {
                name: Some("bg-green".to_owned()),
                base_color: [0.0, 0.5, 0.0, 1.0],
                ..Material::default()
            },
            Material {
                name: Some("vfx-add-red".to_owned()),
                base_color: [0.8, 0.0, 0.0, 1.0],
                technique: Some("TGPUParticle".to_owned()),
                technique_kind: TechniqueKind::Particle,
                technique_family: TechniqueFamily::Vfx,
                blend_mode: BlendMode::Additive,
                depth: DepthState {
                    test: true,
                    write: false,
                },
                ..Material::default()
            },
            Material {
                name: Some("alpha-blue-mid".to_owned()),
                base_color: [0.0, 0.0, 0.8, 0.5],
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

    let image = renderer
        .draw_shot(&scene, &front_shot(Shading::Shaded), SIZE, SIZE)
        .expect("additive VFX draws");
    let px = center(&image).expect("center");
    // Background green (shaded) + alpha blue mid + additive red -> all three channels bright!
    assert!(
        px[0] > 150 && px[1] > 60 && px[2] > 100,
        "additive VFX must brighten underlying green & blue without occluding: {px:?}"
    );
}

#[test]
fn terrain_vertex_alpha_blend_samples_albedo_blend_texture_via_uv1() {
    let Some(renderer) = renderer() else { return };
    // Left half has vertex alpha = 0.0 (layer 0: red base texture), right half has vertex
    // alpha = 1.0 (layer 1: green/blue albedo_blend_texture sampled at uv1).
    let v = |x: f32, y: f32, uv: [f32; 2], uv1: [f32; 2], alpha: f32| Vertex {
        position: [x, y, 0.0],
        normal: [0.0, 0.0, 1.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
        uv,
        uv1,
        color: [1.0, 1.0, 1.0, alpha],
    };
    let left = Draw {
        vertices: vec![
            v(-0.9, -0.9, [0.0, 1.0], [0.25, 0.5], 0.0),
            v(0.0, -0.9, [1.0, 1.0], [0.25, 0.5], 0.0),
            v(0.0, 0.9, [1.0, 0.0], [0.25, 0.5], 0.0),
            v(-0.9, 0.9, [0.0, 0.0], [0.25, 0.5], 0.0),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        material: 0,
        mesh: 0,
        ..Draw::default()
    };
    let right = Draw {
        vertices: vec![
            v(0.0, -0.9, [0.0, 1.0], [0.75, 0.5], 1.0),
            v(0.9, -0.9, [1.0, 1.0], [0.75, 0.5], 1.0),
            v(0.9, 0.9, [1.0, 0.0], [0.75, 0.5], 1.0),
            v(0.0, 0.9, [0.0, 0.0], [0.75, 0.5], 1.0),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        material: 0,
        mesh: 1,
        ..Draw::default()
    };
    // 2x1 albedo_blend_texture: left texel blue, right texel green (proves uv1=[0.75,0.5] hits green).
    let blend_img = Image {
        width: 2,
        height: 1,
        pixels: vec![0, 0, 255, 255, 0, 255, 0, 255],
    };
    let nearest = Sampler {
        wrap_u: Wrap::ClampToEdge,
        wrap_v: Wrap::ClampToEdge,
        linear: false,
    };
    let mut mat = Material {
        name: Some("terrain".to_owned()),
        texture: Some(Texture {
            image: 0,
            sampler: nearest,
            transform: UvTransform::IDENTITY,
        }),
        technique: Some("TDDMaterialStdScrVtxAlpBld".to_owned()),
        technique_kind: TechniqueKind::TerrainVertexAlphaBlend,
        technique_family: TechniqueFamily::Stage,
        ..Material::default()
    };
    mat.extended.surface_kind = ExtendedSurfaceKind::VertexAlphaBlend;
    mat.extended.albedo_blend_texture = Some(Texture {
        image: 1,
        sampler: nearest,
        transform: UvTransform::IDENTITY,
    });

    let scene = Scene {
        draws: vec![left, right],
        materials: vec![mat],
        images: vec![
            SceneImage::Rgba(solid_image(2, 2, [255, 0, 0, 255])),
            SceneImage::Rgba(blend_img),
        ],
        ..Scene::default()
    };
    let image = renderer
        .draw_shot(&scene, &front_shot(Shading::Shaded), SIZE, SIZE)
        .expect("terrain draws");
    let left_px = image.pixel(SIZE * 3 / 8, SIZE / 2).expect("left");
    let right_px = image.pixel(SIZE * 5 / 8, SIZE / 2).expect("right");
    assert!(
        left_px[0] > 150 && left_px[1] < 50 && left_px[2] < 50,
        "alpha=0 uses base red layer: {left_px:?}"
    );
    assert!(
        right_px[1] > 150 && right_px[0] < 50 && right_px[2] < 50,
        "alpha=1 samples blend green layer via uv1: {right_px:?}"
    );
}

#[test]
fn skin_subsurface_wrap_lighting_warms_grazing_terminator() {
    let Some(renderer) = renderer() else { return };
    // Grazing directional light along +X perpendicular to +Z normal (ndotl == 0).
    let lights = vec![SceneLight::Directional {
        direction: [1.0, 0.0, 0.0],
        day_color: [1.5, 1.5, 1.5],
        night_color: [1.5, 1.5, 1.5],
    }];
    let make_scene = |kind: TechniqueKind, sss_factor: f32| {
        let mut mat = Material {
            base_color: [0.8, 0.7, 0.65, 1.0],
            technique_kind: kind,
            technique_family: kind.family(),
            ..Material::default()
        };
        mat.extended.sss_factor = sss_factor;
        mat.extended.sss_color = [1.0, 0.2, 0.1];
        Scene {
            draws: vec![sub_quad(-0.8, -0.8, 0.8, 0.8, 0)],
            materials: vec![mat],
            lights: lights.clone(),
            ..Scene::default()
        }
    };
    let std_img = renderer
        .draw_shot(
            &make_scene(TechniqueKind::Standard, 0.0),
            &front_shot(Shading::Shaded),
            SIZE,
            SIZE,
        )
        .expect("std draws");
    let sss_img = renderer
        .draw_shot(
            &make_scene(TechniqueKind::SubsurfaceScattering, 0.85),
            &front_shot(Shading::Shaded),
            SIZE,
            SIZE,
        )
        .expect("sss draws");
    let std_px = center(&std_img).expect("std center");
    let sss_px = center(&sss_img).expect("sss center");
    assert!(
        sss_px[0] > std_px[0] + 40,
        "TMaterialSSS must add subsurface wrap scatter at grazing angle: sss={sss_px:?} vs std={std_px:?}"
    );
}

#[test]
fn water_technique_renders_tinted_fresnel() {
    let Some(renderer) = renderer() else { return };
    let mut water_mat = Material {
        technique: Some("TWater".to_owned()),
        technique_kind: TechniqueKind::Water,
        technique_family: TechniqueFamily::Stage,
        double_sided: true,
        ..Material::default()
    };
    water_mat.extended.water = Some(WaterParams {
        tint: [0.05, 0.45, 0.6, 0.9],
        depth_fade: 1.0,
        fresnel_power: 2.0,
        uv_scroll: [0.0; 4],
    });
    let water_scene = Scene {
        draws: vec![sub_quad(-0.9, -0.9, 0.9, 0.9, 0)],
        materials: vec![water_mat],
        ..Scene::default()
    };
    let water_img = renderer
        .draw_shot(&water_scene, &front_shot(Shading::Shaded), SIZE, SIZE)
        .expect("water draws");
    let w_px = center(&water_img).expect("water center");
    assert!(
        w_px[2] > w_px[0] && w_px[1] > w_px[0],
        "water renders cyan/blue tint: {w_px:?}"
    );
}

#[test]
fn foliage_technique_renders_two_sided_cutout() {
    let Some(renderer) = renderer() else { return };
    let mut grass_draw = sub_quad(-0.9, -0.9, 0.9, 0.9, 0);
    // Reverse winding so it faces away from camera; two-sided TGrass must still render.
    grass_draw.indices = vec![0, 2, 1, 0, 3, 2];
    let grass_tex = Image {
        width: 2,
        height: 1,
        // Left texel alpha=10 (cut out), right texel green alpha=255 (kept).
        pixels: vec![0, 255, 0, 10, 0, 255, 0, 255],
    };
    let grass_mat = Material {
        texture: Some(Texture {
            image: 0,
            sampler: Sampler {
                wrap_u: Wrap::ClampToEdge,
                wrap_v: Wrap::ClampToEdge,
                linear: false,
            },
            transform: UvTransform::IDENTITY,
        }),
        technique: Some("TGrass".to_owned()),
        technique_kind: TechniqueKind::Grass,
        technique_family: TechniqueFamily::Stage,
        ..Material::default()
    };
    let grass_scene = Scene {
        draws: vec![grass_draw],
        materials: vec![grass_mat],
        images: vec![SceneImage::Rgba(grass_tex)],
        ..Scene::default()
    };
    let grass_img = renderer
        .draw_shot(&grass_scene, &front_shot(Shading::Shaded), SIZE, SIZE)
        .expect("grass draws");
    let g_cut = grass_img.pixel(SIZE * 3 / 8, SIZE / 2).expect("cutout");
    let g_leaf = grass_img.pixel(SIZE * 5 / 8, SIZE / 2).expect("leaf");
    assert_eq!(g_cut, [0, 0, 0, 255], "low-alpha grass pixel cut out");
    assert!(
        g_leaf[1] > 100 && g_leaf[0] < 30,
        "back-facing TGrass leaf renders two-sided: {g_leaf:?}"
    );
}

#[test]
fn sky_technique_renders_unlit_without_key_light_darkening() {
    let Some(renderer) = renderer() else { return };
    let mut sky_draw = sub_quad(-0.9, -0.9, 0.9, 0.9, 0);
    for v in &mut sky_draw.vertices {
        v.normal = [0.0, 0.0, -1.0];
    }
    let sky_scene = Scene {
        draws: vec![sky_draw],
        materials: vec![Material {
            base_color: [0.4, 0.7, 1.0, 1.0],
            double_sided: true,
            technique: Some("TSky".to_owned()),
            technique_kind: TechniqueKind::Sky,
            technique_family: TechniqueFamily::Stage,
            ..Material::default()
        }],
        lights: vec![SceneLight::Directional {
            direction: [0.0, 0.0, 1.0],
            day_color: [0.0, 0.0, 0.0],
            night_color: [0.0, 0.0, 0.0],
        }],
        ..Scene::default()
    };
    let sky_img = renderer
        .draw_shot(&sky_scene, &front_shot(Shading::Shaded), SIZE, SIZE)
        .expect("sky draws");
    let sky_px = center(&sky_img).expect("sky center");
    assert!(
        sky_px[2] > 230 && sky_px[1] > 180,
        "TSky renders unlit without directional key-light darkening: {sky_px:?}"
    );
}

#[test]
fn proxy_deferred_and_helper_materials_contribute_zero_pixels() {
    let Some(renderer) = renderer() else { return };
    // Visible green background at z = -0.5; foreground red proxies at z = 0.5 must be skipped.
    let mut bg = sub_quad(-0.9, -0.9, 0.9, 0.9, 0);
    for v in &mut bg.vertices {
        v.position[2] = -0.5;
    }
    let proxy_quad = |mat: usize| {
        let mut d = sub_quad(-0.9, -0.9, 0.9, 0.9, mat);
        for v in &mut d.vertices {
            v.position[2] = 0.5;
        }
        d
    };
    let red_role = |technique: &str, kind: TechniqueKind, role: MaterialRole| Material {
        base_color: [1.0, 0.0, 0.0, 1.0],
        technique: Some(technique.to_owned()),
        technique_kind: kind,
        technique_family: kind.family(),
        role,
        ..Material::default()
    };
    let scene = Scene {
        draws: vec![
            bg,
            proxy_quad(1),
            proxy_quad(2),
            proxy_quad(3),
            proxy_quad(4),
            proxy_quad(5),
        ],
        materials: vec![
            Material {
                base_color: [0.0, 1.0, 0.0, 1.0],
                texture: Some(Texture {
                    image: 0,
                    sampler: sampler_repeat(),
                    transform: UvTransform::IDENTITY,
                }),
                ..Material::default()
            },
            red_role("TMaterialNull", TechniqueKind::Null, MaterialRole::Helper),
            red_role(
                "TShadowCast",
                TechniqueKind::ShadowCast,
                MaterialRole::ShadowProxy,
            ),
            red_role(
                "TOcclusionQuery",
                TechniqueKind::OcclusionQuery,
                MaterialRole::OcclusionProxy,
            ),
            red_role(
                "TDeferredLighting",
                TechniqueKind::DeferredLighting,
                MaterialRole::DeferredPass,
            ),
            red_role(
                "TCollision",
                TechniqueKind::Collision,
                MaterialRole::Collision,
            ),
        ],
        images: vec![SceneImage::Rgba(solid_image(2, 2, [255, 255, 255, 255]))],
        ..Scene::default()
    };

    let img = renderer
        .draw(
            &scene,
            &View {
                look: Look {
                    shading: Shading::Shaded,
                    proxies: ShadowProxies::Hide,
                    ..Look::default()
                },
                ..view()
            },
        )
        .expect("scene draws");
    let px = center(&img).expect("center");
    assert!(
        px[1] > 180 && px[0] < 50 && px[2] < 50,
        "all helper/proxy/deferred materials suppressed leaving green: {px:?}"
    );
    assert_eq!(img.pixel(0, 0), Some(BLUE));
}
