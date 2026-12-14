//! Device-free tests for [`MaterialPatch`], wireframe shape builders, and billboard quad
//! planning.

use ddon_render::glam::{Quat, Vec3};
use ddon_render::plan::{SURFACE_BYTES, SurfaceTextureSlots, pack_surface_uniform};
use ddon_render::{
    Alpha, BILLBOARD_BASIS_BYTES, BILLBOARD_VERTEX_BYTES, Billboard, BillboardBatch,
    BillboardBlend, Camera, Image, Material, MaterialPatch, Projection, UvTransform,
    WIRE_VERTEX_BYTES, WireColor, WireDepth, WireLine, WireOverlay, WireShape, camera_basis,
    pack_billboard_basis,
};
use rstest::rstest;
use std::f32::consts::FRAC_PI_2;

fn f32s(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|chunk| f32::from_le_bytes(*chunk))
        .collect()
}

#[test]
fn material_patch_applies_scalars_metallic_and_alpha_modes() {
    let mut mat = Material::default();
    let patch = MaterialPatch {
        base_color_factor: Some([0.8, 0.4, 0.2, 0.9]),
        emissive_factor: Some([0.1, 0.2, 0.3]),
        roughness: Some(0.25),
        metallic: Some(1.0),
        normal_scale: Some(0.75),
        alpha_cutoff: Some(0.5),
        double_sided: Some(true),
        ..MaterialPatch::default()
    };
    patch.apply_to(&mut mat);
    assert_eq!(mat.base_color, [0.8, 0.4, 0.2, 0.9]);
    assert_eq!(mat.emissive_factor, [0.1, 0.2, 0.3]);
    assert!((mat.roughness - 0.25).abs() < 1e-6);
    assert_eq!(mat.specular_color, [0.8, 0.4, 0.2]);
    assert!((mat.normal_scale - 0.75).abs() < 1e-6);
    assert_eq!(mat.alpha, Alpha::Mask(0.5));
    assert!(mat.double_sided);

    // Explicit alpha overrides alpha_cutoff; negative cutoff clears mask to opaque.
    MaterialPatch {
        alpha_cutoff: Some(-1.0),
        ..MaterialPatch::default()
    }
    .apply_to(&mut mat);
    assert_eq!(mat.alpha, Alpha::Opaque);

    MaterialPatch {
        alpha_cutoff: Some(0.2),
        alpha: Some(Alpha::Blend),
        specular_color: Some([0.5, 0.5, 0.5]),
        ..MaterialPatch::default()
    }
    .apply_to(&mut mat);
    assert_eq!(mat.alpha, Alpha::Blend);
    assert_eq!(mat.specular_color, [0.5, 0.5, 0.5]);

    let packed = pack_surface_uniform(
        &mat,
        SurfaceTextureSlots {
            base_transform: Some(UvTransform::IDENTITY),
            has_normal: true,
            has_specular: true,
            has_emissive: true,
            ..SurfaceTextureSlots::default()
        },
    );
    assert_eq!(packed.len(), SURFACE_BYTES);
    let values = f32s(&packed);
    assert_eq!(&values[0..4], &[0.8, 0.4, 0.2, 0.9]);
    assert_eq!(values[12], -1.0);
    assert_eq!(values[13], 1.0);
    assert!((values[14] - 0.75).abs() < 1e-6);
    assert_eq!(values[15], 1.0);
    assert_eq!(&values[16..20], &[0.5, 0.5, 0.5, 0.25]);
    assert_eq!(&values[20..24], &[0.1, 0.2, 0.3, 1.0]);
}

#[test]
fn wire_color_conversions_preserve_channels() {
    let rgba = WireColor::rgba(0.2, 0.4, 0.6, 0.8);
    assert_eq!(rgba.to_array(), [0.2, 0.4, 0.6, 0.8]);
    assert_eq!(
        WireColor::from([0.1, 0.2, 0.3, 0.4]).to_array(),
        [0.1, 0.2, 0.3, 0.4]
    );
    let arr: [f32; 4] = rgba.into();
    assert_eq!(arr, [0.2, 0.4, 0.6, 0.8]);
    let linear = WireColor::from_srgba([255, 0, 128, 255]);
    assert!((linear.r - 1.0).abs() < 1e-5);
    assert_eq!(linear.g, 0.0);
    assert!(linear.b > 0.2 && linear.b < 0.25);
    assert_eq!(linear.a, 1.0);
}

#[rstest]
#[case::aabb(
    WireShape::Aabb {
        min: Vec3::new(-1.0, -2.0, -3.0),
        max: Vec3::new(1.0, 2.0, 3.0),
    },
    12
)]
#[case::obb(
    WireShape::Obb {
        center: Vec3::new(1.0, 2.0, 3.0),
        half_extents: Vec3::new(1.0, 2.0, 0.5),
        rotation: Quat::from_rotation_y(FRAC_PI_2),
    },
    12
)]
#[case::sphere(
    WireShape::Sphere {
        center: Vec3::ZERO,
        radius: 2.0,
    },
    WireShape::DEFAULT_SEGMENTS * 3
)]
#[case::cylinder(
    WireShape::Cylinder {
        center: Vec3::ZERO,
        radius: 1.5,
        half_height: 2.0,
    },
    WireShape::DEFAULT_SEGMENTS * 2 + 4
)]
#[case::capsule(
    WireShape::Capsule {
        center: Vec3::ZERO,
        radius: 1.0,
        half_height: 1.5,
    },
    WireShape::DEFAULT_SEGMENTS * 2 + 4 + (WireShape::DEFAULT_SEGMENTS / 2) * 4
)]
#[case::zero_height_capsule(
    WireShape::Capsule {
        center: Vec3::ZERO,
        radius: 1.0,
        half_height: 0.0,
    },
    WireShape::DEFAULT_SEGMENTS * 2 + (WireShape::DEFAULT_SEGMENTS / 2) * 4
)]
#[case::invalid_sphere(
    WireShape::Sphere {
        center: Vec3::ZERO,
        radius: 0.0,
    },
    0
)]
#[case::invalid_cylinder(
    WireShape::Cylinder {
        center: Vec3::ZERO,
        radius: 1.0,
        half_height: -0.5,
    },
    0
)]
#[case::non_finite_aabb(
    WireShape::Aabb {
        min: Vec3::NAN,
        max: Vec3::ONE,
    },
    0
)]
fn wire_shape_emits_expected_segment_count(#[case] shape: WireShape, #[case] expected: usize) {
    let lines = shape.lines(WireColor::CYAN);
    assert_eq!(lines.len(), expected);
    assert!(lines.iter().all(|line| line.color == WireColor::CYAN));
}

#[test]
fn wire_overlay_packs_vertices_and_computes_bounds() {
    let mut overlay = WireOverlay::with_depth(WireDepth::Always);
    assert!(overlay.is_empty());
    assert_eq!(overlay.bounds(), None);

    overlay.push_line(WireLine::new(
        Vec3::new(-2.0, 0.0, 0.0),
        Vec3::new(2.0, 1.0, 0.0),
        WireColor::RED,
    ));
    overlay.push_shape_with_segments(
        WireShape::Sphere {
            center: Vec3::new(0.0, 0.0, 1.0),
            radius: 1.0,
        },
        WireColor::GREEN,
        8,
    );
    assert_eq!(overlay.len(), 1 + 24);
    assert_eq!(overlay.depth, WireDepth::Always);

    let bounds = overlay.bounds().expect("bounds");
    assert!(bounds.min.x <= -2.0 && bounds.max.x >= 2.0);
    assert!(bounds.max.z >= 2.0);

    let bytes = overlay.pack_vertices();
    assert_eq!(
        bytes.len(),
        overlay.len() * 2 * usize::try_from(WIRE_VERTEX_BYTES).expect("small")
    );
    let first = f32s(&bytes[..28]);
    assert_eq!(first, vec![-2.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0]);

    overlay.clear();
    assert!(overlay.is_empty());
}

#[test]
fn billboard_quad_corners_and_rotation_align_to_camera_basis() {
    let camera = Camera {
        eye: Vec3::new(0.0, 0.0, 5.0),
        target: Vec3::ZERO,
        up: Vec3::Y,
        fov_y: Camera::FOV_Y,
        aspect: 1.0,
        near: 0.1,
        far: 100.0,
        projection: Projection::Perspective,
    };
    let (right, up) = camera_basis(&camera);
    assert!((right - Vec3::X).length() < 1e-5);
    assert!((up - Vec3::Y).length() < 1e-5);

    let bb = Billboard {
        position: Vec3::new(1.0, 2.0, 0.0),
        width: 2.0,
        height: 4.0,
        rotation: 0.0,
        ..Billboard::default()
    };
    let corners = bb.quad_corners(right, up);
    assert!((corners[0] - Vec3::new(0.0, 4.0, 0.0)).length() < 1e-5);
    assert!((corners[1] - Vec3::new(2.0, 4.0, 0.0)).length() < 1e-5);
    assert!((corners[2] - Vec3::new(2.0, 0.0, 0.0)).length() < 1e-5);
    assert!((corners[3] - Vec3::new(0.0, 0.0, 0.0)).length() < 1e-5);

    let rotated = Billboard {
        rotation: FRAC_PI_2,
        ..bb
    };
    let r_corners = rotated.quad_corners(right, up);
    assert!((r_corners[0] - Vec3::new(-1.0, 1.0, 0.0)).length() < 1e-5);

    // Pole-aligned camera still produces orthonormal basis vectors.
    let top_down = Camera {
        eye: Vec3::new(0.0, 10.0, 0.0),
        target: Vec3::ZERO,
        up: Vec3::Y,
        ..camera
    };
    let (pr, pu) = camera_basis(&top_down);
    assert!((pr.length() - 1.0).abs() < 1e-5);
    assert!((pu.length() - 1.0).abs() < 1e-5);
    assert!(pr.dot(pu).abs() < 1e-5);

    let basis_bytes = pack_billboard_basis(&camera);
    assert_eq!(basis_bytes.len(), BILLBOARD_BASIS_BYTES);
    let basis_f32 = f32s(&basis_bytes);
    assert_eq!(&basis_f32[16..20], &[1.0, 0.0, 0.0, 0.0]);
    assert_eq!(&basis_f32[20..24], &[0.0, 1.0, 0.0, 0.0]);
}

#[test]
fn billboard_batch_sorts_alpha_back_to_front_and_coalesces_steps() {
    let camera = Camera {
        eye: Vec3::new(0.0, 0.0, 10.0),
        target: Vec3::ZERO,
        up: Vec3::Y,
        fov_y: Camera::FOV_Y,
        aspect: 1.0,
        near: 0.1,
        far: 100.0,
        projection: Projection::Perspective,
    };
    let mut batch = BillboardBatch::new();
    let tex0 = batch.add_texture(Image {
        width: 1,
        height: 1,
        pixels: vec![255; 4],
    });
    // Near alpha (z = 5), additive (z = 2), far alpha (z = -5), same texture -> sorted and coalesced.
    batch.push(Billboard {
        position: Vec3::new(0.0, 0.0, 5.0),
        blend: BillboardBlend::Alpha,
        texture: Some(tex0),
        ..Billboard::default()
    });
    batch.push(Billboard {
        position: Vec3::new(0.0, 0.0, 2.0),
        blend: BillboardBlend::Additive,
        texture: Some(99), // out-of-range falls back to None
        ..Billboard::default()
    });
    batch.push(Billboard {
        position: Vec3::new(0.0, 0.0, -5.0),
        blend: BillboardBlend::Alpha,
        texture: Some(tex0),
        uv_rect: Some([0.25, 0.5, 0.75, 1.0]),
        ..Billboard::default()
    });
    assert_eq!(batch.len(), 3);
    assert!(batch.bounds().is_some());

    let plan = batch.plan_draws(Some(&camera));
    assert_eq!(
        plan.vertex_bytes.len(),
        3 * 4 * usize::try_from(BILLBOARD_VERTEX_BYTES).expect("small")
    );
    assert_eq!(plan.index_bytes.len(), 3 * 6 * 4);
    assert_eq!(plan.steps.len(), 2);
    assert_eq!(plan.steps[0].blend, BillboardBlend::Alpha);
    assert_eq!(plan.steps[0].texture, Some(0));
    assert_eq!(plan.steps[0].index_count, 12);
    assert_eq!(plan.steps[1].blend, BillboardBlend::Additive);
    assert_eq!(plan.steps[1].texture, None);
    assert_eq!(plan.steps[1].index_count, 6);

    // Far alpha (z = -5) must come first in vertex buffer.
    let first_z = f32s(&plan.vertex_bytes[8..12])[0];
    assert!((first_z - (-5.0)).abs() < 1e-5);
}
