//! Device-free render planning: view defaults, size and readback layout, mipmap pyramids,
//! sampler deduplication, packed surface uniforms, geometry batch splitting, frame uniforms
//! and draw-list snapshots.

use ddon_render::glam::Vec3;
use ddon_render::plan::{
    BatchLimits, DrawList, FRAME_BYTES, ImagePlan, LIGHT, LightingTime, MAX_POINT_LIGHTS,
    PipelineKey, ReadbackLayout, SAMPLER_SLOTS, SceneLight, ScenePlan, SurfacePlan, VERTEX_BYTES,
    edges_bytes, fitted_shot, frame_uniform_bytes, frame_uniform_bytes_with_lights, sampler_index,
    validate_size,
};
use ddon_render::{
    Alpha, Draw, Fill, Image, Look, Material, RenderError, Sampler, Scene, Shading, ShadowProxies,
    Shot, Texture, UvTransform, Vertex, View, Wrap,
};
use rstest::rstest;
use std::collections::BTreeSet;

fn vertex(pos: [f32; 3], uv: [f32; 2], color: [f32; 4]) -> Vertex {
    Vertex {
        position: pos,
        normal: [0.0, 0.0, 1.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
        uv,
        uv1: [0.0, 0.0],
        color,
    }
}

fn triangle_draw(material: usize, mesh: usize, offset_x: f32) -> Draw {
    Draw {
        vertices: vec![
            vertex([offset_x, 0.0, 0.0], [0.0, 0.0], [1.0; 4]),
            vertex([offset_x + 1.0, 0.0, 0.0], [1.0, 0.0], [1.0; 4]),
            vertex([offset_x, 1.0, 0.0], [0.0, 1.0], [1.0; 4]),
        ],
        indices: vec![0, 1, 2],
        material,
        mesh,
        ..Draw::default()
    }
}

fn f32s(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|chunk| f32::from_le_bytes(*chunk))
        .collect()
}

#[test]
fn view_square_uses_default_background_and_look() {
    let view = View::square(128);
    assert_eq!(view.width, 128);
    assert_eq!(view.height, 128);
    assert_eq!(view.background, View::BACKGROUND);
    assert_eq!(view.look, Look::default());
}

#[rstest]
#[case::opaque_single(
    false,
    false,
    PipelineKey::faces(false, false),
    Some(0),
    false,
    false,
    "opaque-single"
)]
#[case::opaque_double(
    false,
    true,
    PipelineKey::faces(false, true),
    Some(1),
    false,
    true,
    "opaque-double"
)]
#[case::blended_single(
    true,
    false,
    PipelineKey::faces(true, false),
    Some(2),
    true,
    false,
    "blended-single"
)]
#[case::blended_double(
    true,
    true,
    PipelineKey::faces(true, true),
    Some(3),
    true,
    true,
    "blended-double"
)]
fn pipeline_key_faces_maps_properties(
    #[case] blend: bool,
    #[case] double_sided: bool,
    #[case] expected: PipelineKey,
    #[case] face_index: Option<usize>,
    #[case] is_blended: bool,
    #[case] is_double_sided: bool,
    #[case] label: &str,
) {
    let key = PipelineKey::faces(blend, double_sided);
    assert_eq!(key, expected);
    assert_eq!(key.face_index(), face_index);
    assert_eq!(key.is_blended(), is_blended);
    assert_eq!(key.is_double_sided(), is_double_sided);
    assert_eq!(key.label(), label);
}

#[test]
fn frame_uniform_with_lights_selects_day_night_and_caps_point_lights() {
    let mut lights = vec![
        SceneLight::Directional {
            direction: [0.0, 2.0, 0.0],
            day_color: [1.0, 0.9, 0.8],
            night_color: [0.1, 0.2, 0.4],
        },
        SceneLight::Hemisphere {
            sky_day: [0.4, 0.5, 0.6],
            ground_day: [0.2, 0.1, 0.05],
            sky_night: [0.05, 0.08, 0.15],
            ground_night: [0.02, 0.02, 0.04],
        },
        SceneLight::Ambient {
            day_color: [0.1, 0.1, 0.1],
            night_color: [0.02, 0.03, 0.05],
        },
    ];
    for idx in 0..(MAX_POINT_LIGHTS + 4) {
        #[expect(clippy::cast_precision_loss, reason = "small loop index <= 36")]
        let x = idx as f32;
        lights.push(SceneLight::Point {
            position: [x, 2.0, 3.0],
            day_color: [0.9, 0.6, 0.3],
            night_color: [0.2, 0.4, 0.9],
            start: 1.0,
            end: 5.0,
        });
    }

    let base_view = View {
        look: Look {
            shading: Shading::Shaded,
            lighting_time: LightingTime::Day,
            ..Look::default()
        },
        ..View::square(64)
    };
    let day_shot = fitted_shot(&Scene::default(), &base_view);
    let day_vals = f32s(&frame_uniform_bytes_with_lights(&day_shot, &lights));
    assert_eq!(day_vals[16..20], [0.0, 1.0, 0.0, 3.0]);
    assert_eq!(day_vals[23], 1.0); // stage lights active
    assert_eq!(day_vals[24..28], [1.0, 0.9, 0.8, 32.0]);
    assert_eq!(day_vals[28..31], [0.4, 0.5, 0.6]);
    assert_eq!(day_vals[32..35], [0.2, 0.1, 0.05]);
    assert_eq!(day_vals[36..39], [0.1, 0.1, 0.1]);
    // First point light at offset 40 floats.
    assert_eq!(day_vals[40..44], [0.0, 2.0, 3.0, 1.0]);
    assert_eq!(day_vals[44..48], [0.9, 0.6, 0.3, 5.0]);

    let night_shot = Shot {
        look: Look {
            lighting_time: LightingTime::Night,
            ..day_shot.look
        },
        ..day_shot
    };
    let night_vals = f32s(&frame_uniform_bytes_with_lights(&night_shot, &lights));
    assert_eq!(night_vals[24..28], [0.1, 0.2, 0.4, 32.0]);
    assert_eq!(night_vals[44..48], [0.2, 0.4, 0.9, 5.0]);
}

#[test]
fn draw_list_double_sided_override_selects_double_sided_pipeline() {
    let scene = Scene {
        draws: vec![triangle_draw(0, 0, 0.0)],
        materials: vec![Material::default()],
        ..Scene::default()
    };
    let plan = ScenePlan::build(&scene, BatchLimits::from_max_buffer(1 << 20));
    let mut shot = fitted_shot(&scene, &View::square(64));
    let single = DrawList::build(
        &plan.meshes,
        scene.materials.len(),
        plan.batches.len(),
        &shot,
    );
    assert_eq!(single.steps[0].pipeline, PipelineKey::faces(false, false));

    shot.look.double_sided_override = true;
    let double = DrawList::build(
        &plan.meshes,
        scene.materials.len(),
        plan.batches.len(),
        &shot,
    );
    assert_eq!(double.steps[0].pipeline, PipelineKey::faces(false, true));
}

#[test]
fn pipeline_key_edges_properties() {
    assert_eq!(PipelineKey::EDGES.face_index(), None);
    assert!(!PipelineKey::EDGES.is_blended());
    assert!(PipelineKey::EDGES.is_double_sided());
    assert_eq!(PipelineKey::EDGES.label(), "edges");
}

#[rstest]
#[case::zero_width(0, 16, 8192, false)]
#[case::zero_height(16, 0, 8192, false)]
#[case::at_limit(8192, 8192, 8192, true)]
#[case::over_width(8193, 16, 8192, false)]
#[case::over_height(16, 8193, 8192, false)]
fn validate_size_checks_bounds(
    #[case] width: u32,
    #[case] height: u32,
    #[case] max_dim: u32,
    #[case] ok: bool,
) {
    let result = validate_size(width, height, max_dim);
    assert_eq!(result.is_ok(), ok, "{result:?}");
    if let Err(err) = result {
        assert!(matches!(err, RenderError::Size { .. }));
    }
}

#[rstest]
#[case::one_pixel(1, 2, 256, 256, 512)]
#[case::aligned_64(64, 4, 256, 256, 1024)]
#[case::unaligned_65(65, 3, 256, 512, 1536)]
fn readback_layout_unpacks_padded_rows(
    #[case] width: u32,
    #[case] height: u32,
    #[case] align: u32,
    #[case] expected_row: u32,
    #[case] expected_size: u64,
) {
    let layout = ReadbackLayout::new(width, height, align);
    assert_eq!(layout.bytes_per_row, expected_row);
    assert_eq!(layout.byte_size, expected_size);

    let mut raw = vec![0xAAu8; usize::try_from(expected_size).expect("small")];
    for y in 0..height {
        let row_start = usize::try_from(y * expected_row).expect("small");
        for x in 0..width {
            let px = row_start + usize::try_from(x * 4).expect("small");
            raw[px..px + 4].copy_from_slice(&[
                u8::try_from(x).unwrap_or(0),
                u8::try_from(y).unwrap_or(0),
                10,
                255,
            ]);
        }
    }
    let image = layout.unpack(&raw);
    assert_eq!(image.width, width);
    assert_eq!(image.height, height);
    assert_eq!(
        image.pixels.len(),
        usize::try_from(width * height * 4).expect("small")
    );
    assert_eq!(image.pixel(0, 0), Some([0, 0, 10, 255]));
    assert_eq!(
        image.pixel(width - 1, height - 1),
        Some([
            u8::try_from(width - 1).unwrap_or(0),
            u8::try_from(height - 1).unwrap_or(0),
            10,
            255
        ])
    );
}

#[test]
fn image_plan_validates_and_builds_mip_chain() {
    let bad_zero = Image {
        width: 0,
        height: 4,
        pixels: Vec::new(),
    };
    assert_eq!(ImagePlan::build(&bad_zero, 8192), None);

    let bad_len = Image {
        width: 2,
        height: 2,
        pixels: vec![0; 8],
    };
    assert_eq!(ImagePlan::build(&bad_len, 8192), None);

    let one_by_one = Image {
        width: 1,
        height: 1,
        pixels: vec![10, 20, 30, 255],
    };
    let plan_1 = ImagePlan::build(&one_by_one, 8192).expect("1x1 valid");
    assert_eq!(plan_1.mip_count, 1);
    assert_eq!(plan_1.downsampled, []);
    assert_eq!(ImagePlan::build(&one_by_one, 0), None);

    let npot = Image {
        width: 5,
        height: 7,
        pixels: [200, 100, 50, 255].repeat(35),
    };
    let plan = ImagePlan::build(&npot, 8).expect("5x7 valid");
    assert_eq!(plan.mip_count, 3);
    assert_eq!(
        plan.downsampled
            .iter()
            .map(|m| (m.level, m.width, m.height))
            .collect::<Vec<_>>(),
        vec![(1, 2, 3), (2, 1, 1)]
    );
    assert_eq!(plan.downsampled[1].pixels, vec![200, 100, 50, 255]);
    assert_eq!(ImagePlan::build(&npot, 6), None);
}

#[test]
fn sampler_index_assigns_unique_slot_per_combination() {
    let wraps = [Wrap::Repeat, Wrap::MirroredRepeat, Wrap::ClampToEdge];
    let mut seen = BTreeSet::new();
    for wrap_u in wraps {
        for wrap_v in wraps {
            for linear in [false, true] {
                let slot = sampler_index(Sampler {
                    wrap_u,
                    wrap_v,
                    linear,
                });
                assert!(slot < SAMPLER_SLOTS);
                assert!(seen.insert(slot), "duplicate sampler slot {slot}");
            }
        }
    }
    assert_eq!(seen.len(), SAMPLER_SLOTS);
}

#[test]
fn surface_plan_packs_uniforms_tracks_white_fallback_and_deduplicates_samplers() {
    let empty = SurfacePlan::build(&[], &[], 256);
    assert_eq!(empty.surfaces, []);
    assert!(!empty.needs_white_fallback);
    assert_eq!(empty.distinct_sampler_slots, Vec::<usize>::new());
    assert_eq!(empty.uniform_slice(0), None);

    let linear_repeat = Sampler {
        wrap_u: Wrap::Repeat,
        wrap_v: Wrap::Repeat,
        linear: true,
    };
    let nearest_clamp_mirror = Sampler {
        wrap_u: Wrap::ClampToEdge,
        wrap_v: Wrap::MirroredRepeat,
        linear: false,
    };
    let materials = vec![
        Material {
            base_color: [0.25, 0.5, 0.75, 1.0],
            texture: Some(Texture {
                image: 0,
                sampler: linear_repeat,
                transform: UvTransform {
                    rows: [[2.0, 0.0, 0.5], [0.0, 3.0, 0.25]],
                },
            }),
            alpha: Alpha::Mask(0.4),
            ..Material::default()
        },
        Material {
            base_color: [1.0, 0.0, 0.0, 0.5],
            texture: Some(Texture {
                image: 1,
                sampler: nearest_clamp_mirror,
                transform: UvTransform::IDENTITY,
            }),
            alpha: Alpha::Blend,
            ..Material::default()
        },
        Material {
            base_color: [0.1, 0.2, 0.3, 1.0],
            texture: Some(Texture {
                image: 0,
                sampler: nearest_clamp_mirror,
                transform: UvTransform::IDENTITY,
            }),
            alpha: Alpha::Opaque,
            ..Material::default()
        },
    ];
    // Image 0 is valid, image 1 is missing/invalid so material 1 falls back to white.
    let plan = SurfacePlan::build(&materials, &[true, false], 256);
    assert_eq!(plan.uniform_stride, 256);
    assert_eq!(plan.uniform_bytes.len(), 3 * 256);
    assert!(plan.needs_white_fallback);
    assert_eq!(plan.surfaces[0].image, Some(0));
    assert_eq!(plan.surfaces[1].image, None);
    assert_eq!(plan.surfaces[2].image, Some(0));
    assert_eq!(plan.surfaces[0].uniform_offset, 0);
    assert_eq!(plan.surfaces[1].uniform_offset, 256);
    assert_eq!(plan.surfaces[2].uniform_offset, 512);
    // Materials 1 and 2 fall back / share samplers so there are only 2 distinct slots (default
    // linear_repeat for fallback + nearest_clamp_mirror for material 2).
    assert_eq!(
        plan.distinct_sampler_slots,
        vec![
            sampler_index(linear_repeat),
            sampler_index(nearest_clamp_mirror)
        ]
    );

    let mat0 = f32s(plan.uniform_slice(0).expect("material 0"));
    assert_eq!(mat0[0..4], [0.25, 0.5, 0.75, 1.0]);
    assert_eq!(mat0[4..7], [2.0, 0.0, 0.5]);
    assert_eq!(mat0[8..11], [0.0, 3.0, 0.25]);
    assert_eq!(mat0[12..14], [0.4, 1.0]);

    let mat1 = f32s(plan.uniform_slice(1).expect("material 1"));
    assert_eq!(mat1[12..14], [-1.0, 0.0]);
}

#[test]
fn scene_plan_splits_batches_and_omits_out_of_range_materials() {
    let scene = Scene {
        draws: vec![
            triangle_draw(0, 0, 0.0),
            triangle_draw(99, 1, 5.0),
            triangle_draw(1, 2, 10.0),
            triangle_draw(0, 3, 20.0),
        ],
        materials: vec![
            Material::default(),
            Material {
                alpha: Alpha::Blend,
                double_sided: true,
                ..Material::default()
            },
        ],
        images: Vec::new(),
        notes: Vec::new(),
        ..Scene::default()
    };

    // Single-batch limits merge all 3 valid draws into one batch.
    let single = ScenePlan::build(&scene, BatchLimits::from_max_buffer(1 << 20));
    assert_eq!(single.batches.len(), 1);
    assert_eq!(single.meshes.len(), 3);
    assert_eq!(single.meshes[0].base_vertex, 0);
    assert_eq!(single.meshes[1].base_vertex, 3);
    assert_eq!(single.meshes[2].base_vertex, 6);
    assert_eq!(single.meshes[1].first_index, 3);
    assert_eq!(single.meshes[2].first_index, 6);
    assert_eq!(
        single.batches[0].vertices.len(),
        9 * usize::try_from(VERTEX_BYTES).unwrap_or(48)
    );
    assert_eq!(single.batches[0].edge_source.len(), 9);

    // Byte limit of 1 triangle's vertices forces one batch per draw.
    let one_draw_bytes = VERTEX_BYTES * 3;
    let split = ScenePlan::build(&scene, BatchLimits::from_max_buffer(one_draw_bytes));
    assert_eq!(split.batches.len(), 3);
    assert_eq!(
        split.meshes.iter().map(|m| m.batch).collect::<Vec<_>>(),
        vec![0, 1, 2]
    );
    assert!(
        split
            .meshes
            .iter()
            .all(|m| m.base_vertex == 0 && m.first_index == 0)
    );

    // Edge generation: empty -> None; one triangle [0,1,2] -> 6 line indices [0,1,1,2,2,0].
    assert_eq!(edges_bytes(&[]), None);
    let edge_bytes = edges_bytes(&[0, 1, 2]).expect("edges");
    let edge_indices: Vec<u32> = edge_bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|chunk| u32::from_le_bytes(*chunk))
        .collect();
    assert_eq!(edge_indices, vec![0, 1, 1, 2, 2, 0]);
}

#[test]
fn fitted_shot_and_frame_uniform_encode_camera_light_and_shading() {
    let empty_scene = Scene::default();
    let zero_h = View {
        width: 100,
        height: 0,
        background: View::BACKGROUND,
        look: Look::default(),
    };
    let shot = fitted_shot(&empty_scene, &zero_h);
    assert_eq!(shot.camera.aspect, 1.0);
    assert_eq!(shot.camera.target, Vec3::ZERO);

    let lit_bytes = frame_uniform_bytes(&shot);
    let lit = f32s(&lit_bytes);
    assert_eq!(lit.len(), FRAME_BYTES / 4);
    let expected_vp = shot.camera.view_projection().to_cols_array();
    assert_eq!(&lit[0..16], &expected_vp);
    let expected_light = LIGHT.normalize();
    assert!((lit[16] - expected_light.x).abs() < 1.0e-6);
    assert!((lit[17] - expected_light.y).abs() < 1.0e-6);
    assert!((lit[18] - expected_light.z).abs() < 1.0e-6);
    assert_eq!(lit[19], 0.0);
    assert_eq!(&lit[20..23], &shot.camera.eye.to_array());

    let normals_shot = Shot {
        look: Look {
            shading: Shading::Normals,
            fill: Fill::Edges,
            proxies: ShadowProxies::Hide,
            ..Look::default()
        },
        ..shot
    };
    let normals = f32s(&frame_uniform_bytes(&normals_shot));
    assert_eq!(normals[19], 1.0);
}

#[test]
fn draw_list_orders_opaque_before_blend_deduplicates_state_and_snapshots() {
    let scene = Scene {
        draws: vec![
            triangle_draw(1, 0, 0.0), // blended double-sided
            triangle_draw(0, 1, 2.0), // opaque single-sided
            triangle_draw(2, 2, 4.0), // masked single-sided (same pipeline & batch as draw 1)
            Draw {
                vertices: Vec::new(),
                indices: Vec::new(),
                material: 0,
                mesh: 3,
                ..Draw::default()
            },
        ],
        materials: vec![
            Material::default(),
            Material {
                alpha: Alpha::Blend,
                double_sided: true,
                ..Material::default()
            },
            Material {
                alpha: Alpha::Mask(0.5),
                ..Material::default()
            },
        ],
        images: Vec::new(),
        notes: Vec::new(),
        ..Scene::default()
    };
    let plan = ScenePlan::build(&scene, BatchLimits::from_max_buffer(1 << 20));
    let base_shot = fitted_shot(&scene, &View::square(64));

    let faces = DrawList::build(
        &plan.meshes,
        scene.materials.len(),
        plan.batches.len(),
        &base_shot,
    );
    assert_eq!(
        faces.snapshot(),
        "\
frame shading=lit fill=faces bg=[0.180,0.180,0.200,1.000] steps=3
  #0 pass=opaque pipe=opaque-single +pipe(opaque-single) +mat(0) +batch(0) draw(3..6, base=3)
  #1 pass=opaque pipe=opaque-single +mat(2) draw(6..9, base=6)
  #2 pass=blend pipe=blended-double +pipe(blended-double) +mat(1) draw(0..3, base=0)
"
    );

    let edges_shot = Shot {
        look: Look {
            shading: Shading::Normals,
            fill: Fill::Edges,
            proxies: ShadowProxies::Hide,
            ..Look::default()
        },
        background: [0.0, 0.0, 1.0, 1.0],
        ..base_shot
    };
    let edges = DrawList::build(
        &plan.meshes,
        scene.materials.len(),
        plan.batches.len(),
        &edges_shot,
    );
    assert_eq!(
        edges.snapshot(),
        "\
frame shading=normals fill=edges bg=[0.000,0.000,1.000,1.000] steps=3
  #0 pass=edges pipe=edges +pipe(edges) +mat(1) +batch(0) draw(0..6, base=0)
  #1 pass=edges pipe=edges +mat(0) draw(6..12, base=3)
  #2 pass=edges pipe=edges +mat(2) draw(12..18, base=6)
"
    );
}

#[test]
fn draw_list_hides_helper_meshes_by_default_and_shows_when_requested() {
    let scene = Scene {
        draws: vec![triangle_draw(0, 0, 0.0), triangle_draw(1, 1, 2.0)],
        materials: vec![
            Material::default(),
            Material {
                is_helper: true,
                ..Material::default()
            },
        ],
        images: Vec::new(),
        notes: Vec::new(),
        ..Scene::default()
    };
    let plan = ScenePlan::build(&scene, BatchLimits::from_max_buffer(1 << 20));
    let hidden_shot = fitted_shot(&scene, &View::square(64));
    let hidden = DrawList::build(
        &plan.meshes,
        scene.materials.len(),
        plan.batches.len(),
        &hidden_shot,
    );
    assert_eq!(hidden.steps.len(), 1);
    assert_eq!(hidden.steps[0].material, 0);

    let shown_shot = Shot {
        look: Look {
            proxies: ShadowProxies::Show,
            ..Look::default()
        },
        ..hidden_shot
    };
    let shown = DrawList::build(
        &plan.meshes,
        scene.materials.len(),
        plan.batches.len(),
        &shown_shot,
    );
    assert_eq!(shown.steps.len(), 2);
}

#[test]
fn image_kinds_marks_normal_and_specular_only_images_as_linear() {
    use ddon_render::plan::{ImageKind, image_kinds};

    let tex = |image: usize| {
        Some(Texture {
            image,
            sampler: Sampler {
                wrap_u: Wrap::Repeat,
                wrap_v: Wrap::Repeat,
                linear: true,
            },
            transform: UvTransform::IDENTITY,
        })
    };
    let materials = vec![Material {
        texture: tex(0),
        normal_texture: tex(1),
        specular_texture: tex(2),
        emissive_texture: tex(3),
        ..Material::default()
    }];
    assert_eq!(
        image_kinds(&materials, 4),
        vec![
            ImageKind::ColorSrgb,
            ImageKind::DataLinear,
            ImageKind::DataLinear,
            ImageKind::ColorSrgb,
        ]
    );
}

#[rstest]
#[case::lit(Shading::Lit, 0.0)]
#[case::normals(Shading::Normals, 1.0)]
#[case::unlit(Shading::Unlit, 2.0)]
#[case::shaded(Shading::Shaded, 3.0)]
fn frame_uniform_encodes_all_shading_modes(#[case] shading: Shading, #[case] flag: f32) {
    let view = View {
        look: Look {
            shading,
            ..Look::default()
        },
        ..View::square(64)
    };
    let shot = fitted_shot(&Scene::default(), &view);
    let values = f32s(&frame_uniform_bytes(&shot));
    assert_eq!(values[19], flag);
}

#[rstest]
#[case::inside_center(Vec3::new(0.0, 0.0, -5.0), Vec3::splat(1.0), true)]
#[case::behind_camera(Vec3::new(0.0, 0.0, 5.0), Vec3::splat(1.0), false)]
#[case::far_right_outside(Vec3::new(50.0, 0.0, -5.0), Vec3::splat(1.0), false)]
#[case::far_top_outside(Vec3::new(0.0, 50.0, -5.0), Vec3::splat(1.0), false)]
#[case::partial_overlap_left(Vec3::new(-4.0, 0.0, -5.0), Vec3::new(3.0, 1.0, 1.0), true)]
#[case::distant_perspective_infinite_far(Vec3::new(0.0, 0.0, -5000.0), Vec3::splat(10.0), true)]
fn reversed_z_perspective_frustum_culls_bounds(
    #[case] center: Vec3,
    #[case] half: Vec3,
    #[case] expected: bool,
) {
    use ddon_render::{Bounds, Camera, Frustum, Projection};

    let camera = Camera {
        eye: Vec3::ZERO,
        target: Vec3::new(0.0, 0.0, -1.0),
        up: Vec3::Y,
        fov_y: std::f32::consts::FRAC_PI_4,
        aspect: 1.0,
        near: 0.5,
        far: 100.0,
        projection: Projection::Perspective,
    };
    let frustum = Frustum::from_view_projection(camera.view_projection());
    let bounds = Bounds {
        min: center - half,
        max: center + half,
    };
    assert_eq!(frustum.intersects_bounds(bounds), expected);
}

#[rstest]
#[case::inside(Vec3::new(0.0, 0.0, -5.0), true)]
#[case::in_front_of_near(Vec3::new(0.0, 0.0, -0.2), false)]
#[case::beyond_far(Vec3::new(0.0, 0.0, -25.0), false)]
fn reversed_z_orthographic_frustum_culls_near_and_far(
    #[case] center: Vec3,
    #[case] expected: bool,
) {
    use ddon_render::{Bounds, Camera, Frustum, Projection};

    let camera = Camera {
        eye: Vec3::ZERO,
        target: Vec3::new(0.0, 0.0, -1.0),
        up: Vec3::Y,
        fov_y: std::f32::consts::FRAC_PI_2,
        aspect: 1.0,
        near: 1.0,
        far: 10.0,
        projection: Projection::Orthographic,
    };
    let frustum = Frustum::from_view_projection(camera.view_projection());
    let bounds = Bounds {
        min: center - Vec3::splat(0.25),
        max: center + Vec3::splat(0.25),
    };
    assert_eq!(frustum.intersects_bounds(bounds), expected);
}

#[test]
fn bounds_transformed_encloses_rotated_and_translated_box() {
    use ddon_render::Bounds;
    use ddon_render::glam::Mat4;

    let local = Bounds {
        min: Vec3::new(-1.0, -2.0, -0.5),
        max: Vec3::new(1.0, 2.0, 0.5),
    };
    let mat = Mat4::from_translation(Vec3::new(10.0, 0.0, 0.0))
        * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let world = local.transformed(mat);
    assert!((world.min.x - 8.0).abs() < 1.0e-5);
    assert!((world.max.x - 12.0).abs() < 1.0e-5);
    assert!((world.min.y - -1.0).abs() < 1.0e-5);
    assert!((world.max.y - 1.0).abs() < 1.0e-5);
}
