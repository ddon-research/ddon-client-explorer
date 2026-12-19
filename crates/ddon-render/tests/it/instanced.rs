//! Instanced draw planning and compressed BCn image layout validation.

use ddon_render::glam::{Mat4, Vec3};
use ddon_render::plan::{
    BatchLimits, CompressedImagePlan, DrawPass, INSTANCE_BYTES, ImageKind, InstanceInput,
    InstancedDrawList, InstancedPlan, LightingTime, PipelineKey, SceneLight, ScenePlan,
    frame_uniform_bytes_with_lights,
};
use ddon_render::{
    Alpha, Camera, CompressedFormat, CompressedImage, Draw, Look, Material, Projection, Scene,
    Shot, Vertex, View,
};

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

fn two_instanced_prototypes() -> (Scene, Scene, ScenePlan, ScenePlan) {
    let proto0 = Scene {
        draws: vec![triangle_draw(0, 0, 0.0), triangle_draw(1, 1, 0.0)],
        materials: vec![
            Material::default(),
            Material {
                alpha: Alpha::Blend,
                ..Material::default()
            },
        ],
        ..Scene::default()
    };
    let proto1 = Scene {
        draws: vec![triangle_draw(0, 0, 0.0)],
        materials: vec![Material::default()],
        ..Scene::default()
    };
    let plan0 = ScenePlan::build(&proto0, BatchLimits::from_max_buffer(1 << 20));
    let plan1 = ScenePlan::build(&proto1, BatchLimits::from_max_buffer(1 << 20));
    (proto0, proto1, plan0, plan1)
}

#[test]
fn instanced_plan_groups_prototypes_and_culls_offscreen_bounds() {
    use ddon_render::Bounds;
    use ddon_render::Frustum;

    let camera = Camera {
        eye: Vec3::ZERO,
        target: Vec3::new(0.0, 0.0, -10.0),
        up: Vec3::Y,
        fov_y: Camera::FOV_Y,
        aspect: 1.0,
        near: 0.5,
        far: 100.0,
        projection: Projection::Perspective,
    };
    let frustum = Frustum::from_view_projection(camera.view_projection());
    let visible_box = Bounds {
        min: Vec3::new(-1.0, -1.0, -6.0),
        max: Vec3::new(1.0, 1.0, -4.0),
    };
    let offscreen_box = Bounds {
        min: Vec3::new(500.0, 500.0, -5.0),
        max: Vec3::new(502.0, 502.0, -3.0),
    };
    let instances = [
        InstanceInput {
            prototype: 1,
            model: Mat4::from_translation(Vec3::new(0.0, 0.0, -5.0)),
            world_bounds: Some(visible_box),
        },
        InstanceInput {
            prototype: 0,
            model: Mat4::from_translation(Vec3::new(0.0, 0.0, -5.0)),
            world_bounds: Some(visible_box),
        },
        InstanceInput {
            prototype: 0,
            model: Mat4::from_translation(Vec3::new(501.0, 501.0, -4.0)),
            world_bounds: Some(offscreen_box),
        },
        InstanceInput {
            prototype: 0,
            model: Mat4::from_translation(Vec3::new(0.5, 0.0, -5.0)),
            world_bounds: Some(visible_box),
        },
    ];
    let instanced = InstancedPlan::build(&instances, Some(&frustum));
    assert_eq!(instanced.visible_instances, 3);
    assert_eq!(instanced.culled_instances, 1);
    assert_eq!(
        instanced.instance_bytes.len(),
        3 * usize::try_from(INSTANCE_BYTES).unwrap_or(64)
    );
    assert_eq!(instanced.ranges.len(), 2);
    assert_eq!(
        (
            instanced.ranges[0].prototype,
            instanced.ranges[0].first_instance,
            instanced.ranges[0].instance_count
        ),
        (0, 0, 2)
    );
    assert_eq!(
        (
            instanced.ranges[1].prototype,
            instanced.ranges[1].first_instance,
            instanced.ranges[1].instance_count
        ),
        (1, 2, 1)
    );
}

#[test]
fn instanced_draw_list_orders_opaque_before_blend_across_prototypes() {
    let (proto0, proto1, plan0, plan1) = two_instanced_prototypes();
    let instances = [
        InstanceInput {
            prototype: 1,
            model: Mat4::IDENTITY,
            world_bounds: None,
        },
        InstanceInput {
            prototype: 0,
            model: Mat4::IDENTITY,
            world_bounds: None,
        },
        InstanceInput {
            prototype: 0,
            model: Mat4::from_translation(Vec3::X),
            world_bounds: None,
        },
    ];
    let instanced = InstancedPlan::build(&instances, None);
    let shot = Shot {
        camera: Camera {
            eye: Vec3::ZERO,
            target: Vec3::new(0.0, 0.0, -10.0),
            up: Vec3::Y,
            fov_y: Camera::FOV_Y,
            aspect: 1.0,
            near: 0.5,
            far: 100.0,
            projection: Projection::Perspective,
        },
        look: Look::default(),
        background: View::BACKGROUND,
    };
    let list = InstancedDrawList::build(
        &[&plan0.meshes, &plan1.meshes],
        &[proto0.materials.len(), proto1.materials.len()],
        &[plan0.batches.len(), plan1.batches.len()],
        &instanced,
        &shot,
    );
    assert_eq!(
        list.steps
            .iter()
            .map(|s| (s.pass, s.prototype, s.first_instance, s.instance_count))
            .collect::<Vec<_>>(),
        vec![
            (DrawPass::Opaque, 0, 0, 2),
            (DrawPass::Opaque, 1, 2, 1),
            (DrawPass::Blend, 0, 0, 2),
        ]
    );
}

#[test]
fn compressed_image_plan_validates_alignment_mips_and_srgb_kind() {
    let valid_8x8 = CompressedImage {
        width: 8,
        height: 8,
        format: CompressedFormat::Bc1UnormSrgb,
        // 8x8 -> 2x2 blocks (32B), 4x4 -> 1x1 block (8B), 2x2 -> 1x1 block (8B), 1x1 -> 1x1 block (8B).
        mips: vec![vec![0u8; 32], vec![0u8; 8], vec![0u8; 8], vec![0u8; 8]],
        fallback: None,
    };
    let srgb_plan =
        CompressedImagePlan::build(&valid_8x8, ImageKind::ColorSrgb, 8192).expect("valid srgb");
    assert_eq!(srgb_plan.format, CompressedFormat::Bc1UnormSrgb);
    assert_eq!(srgb_plan.mips.len(), 4);
    assert_eq!(srgb_plan.mips[2].physical_width, 4);
    assert_eq!(srgb_plan.mips[2].physical_height, 4);

    let linear_plan =
        CompressedImagePlan::build(&valid_8x8, ImageKind::DataLinear, 8192).expect("valid linear");
    assert_eq!(linear_plan.format, CompressedFormat::Bc1Unorm);

    // Non-4x4 level 0 rejected.
    let unaligned = CompressedImage {
        width: 6,
        height: 4,
        ..valid_8x8.clone()
    };
    assert_eq!(
        CompressedImagePlan::build(&unaligned, ImageKind::ColorSrgb, 8192),
        None
    );

    // Truncated mip rejected.
    let truncated = CompressedImage {
        mips: vec![vec![0u8; 16]],
        ..valid_8x8
    };
    assert_eq!(
        CompressedImagePlan::build(&truncated, ImageKind::ColorSrgb, 8192),
        None
    );
}

#[test]
fn instanced_draw_list_honors_double_sided_override_and_lighting_time_with_lights() {
    let (proto0, _, plan0, _) = two_instanced_prototypes();
    let instances = [InstanceInput {
        prototype: 0,
        model: Mat4::IDENTITY,
        world_bounds: None,
    }];
    let instanced = InstancedPlan::build(&instances, None);
    let mut shot = Shot {
        camera: Camera {
            eye: Vec3::ZERO,
            target: Vec3::new(0.0, 0.0, -10.0),
            up: Vec3::Y,
            fov_y: Camera::FOV_Y,
            aspect: 1.0,
            near: 0.5,
            far: 100.0,
            projection: Projection::Perspective,
        },
        look: Look {
            lighting_time: LightingTime::Night,
            double_sided_override: true,
            ..Look::default()
        },
        background: View::BACKGROUND,
    };
    let lights = [
        SceneLight::Directional {
            direction: [0.0, 1.0, 0.0],
            day_color: [1.0, 0.9, 0.8],
            night_color: [0.1, 0.2, 0.4],
        },
        SceneLight::Point {
            position: [1.0, 2.0, 3.0],
            day_color: [0.9, 0.6, 0.3],
            night_color: [0.2, 0.4, 0.9],
            start: 1.0,
            end: 5.0,
        },
    ];

    let overridden = InstancedDrawList::build_with_lights(
        &[&plan0.meshes],
        &[proto0.materials.len()],
        &[plan0.batches.len()],
        &instanced,
        &shot,
        &lights,
    );
    assert_eq!(
        overridden
            .steps
            .iter()
            .map(|s| s.pipeline)
            .collect::<Vec<_>>(),
        vec![
            PipelineKey::faces(false, true),
            PipelineKey::faces(true, true),
        ]
    );
    assert_eq!(
        overridden.frame_uniform,
        frame_uniform_bytes_with_lights(&shot, &lights)
    );

    shot.look.double_sided_override = false;
    shot.look.lighting_time = LightingTime::Day;
    let single = InstancedDrawList::build(
        &[&plan0.meshes],
        &[proto0.materials.len()],
        &[plan0.batches.len()],
        &instanced,
        &shot,
    );
    assert_eq!(
        single.steps.iter().map(|s| s.pipeline).collect::<Vec<_>>(),
        vec![
            PipelineKey::faces(false, false),
            PipelineKey::faces(true, false),
        ]
    );
    assert_eq!(
        single.frame_uniform,
        frame_uniform_bytes_with_lights(&shot, &[])
    );
}
