//! The bounds of what is drawn, and the camera fitted to them.

use ddon_render::glam::{Vec3, Vec4Swizzles};
use ddon_render::{Bounds, Camera, Projection};
use rstest::rstest;

#[rstest]
#[case::none(&[], None)]
#[case::one_point(&[Vec3::ONE], Some((Vec3::ONE, Vec3::ONE)))]
#[case::many(
    &[Vec3::new(1.0, -2.0, 3.0), Vec3::new(-1.0, 2.0, 0.0), Vec3::ZERO],
    Some((Vec3::new(-1.0, -2.0, 0.0), Vec3::new(1.0, 2.0, 3.0)))
)]
#[case::a_point_not_finite_is_left_out(
    &[Vec3::new(f32::NAN, 0.0, 0.0), Vec3::ZERO],
    Some((Vec3::ZERO, Vec3::ZERO))
)]
fn bounds_hold_every_finite_point(#[case] points: &[Vec3], #[case] expected: Option<(Vec3, Vec3)>) {
    let bounds = Bounds::of(points.iter().copied());
    assert_eq!(bounds.map(|bounds| (bounds.min, bounds.max)), expected);
}

fn corners(bounds: Bounds) -> [Vec3; 8] {
    let (lo, hi) = (bounds.min, bounds.max);
    [
        Vec3::new(lo.x, lo.y, lo.z),
        Vec3::new(hi.x, lo.y, lo.z),
        Vec3::new(lo.x, hi.y, lo.z),
        Vec3::new(hi.x, hi.y, lo.z),
        Vec3::new(lo.x, lo.y, hi.z),
        Vec3::new(hi.x, lo.y, hi.z),
        Vec3::new(lo.x, hi.y, hi.z),
        Vec3::new(hi.x, hi.y, hi.z),
    ]
}

#[rstest]
#[case::a_unit_cube_square(Bounds { min: Vec3::splat(-0.5), max: Vec3::splat(0.5) }, 1.0)]
#[case::a_tall_box_wide(Bounds { min: Vec3::new(0.0, 0.0, 0.0), max: Vec3::new(1.0, 2.0, 0.5) }, 2.0)]
#[case::a_wide_box_tall(Bounds { min: Vec3::new(-50.0, 0.0, -1.0), max: Vec3::new(50.0, 3.0, 1.0) }, 0.5)]
#[case::far_from_the_origin(Bounds { min: Vec3::splat(1000.0), max: Vec3::splat(1001.0) }, 1.0)]
#[case::a_flat_quad(Bounds { min: Vec3::new(-1.0, -1.0, 0.0), max: Vec3::new(1.0, 1.0, 0.0) }, 1.0)]
#[case::a_point(Bounds { min: Vec3::ONE, max: Vec3::ONE }, 1.0)]
#[case::no_aspect(Bounds { min: Vec3::ZERO, max: Vec3::ONE }, 0.0)]
fn a_fitted_camera_frames_every_corner(#[case] bounds: Bounds, #[case] aspect: f32) {
    let camera = Camera::fit(bounds, aspect);
    assert_eq!(camera.target, bounds.center());
    assert!(camera.near > 0.0 && camera.far > camera.near, "{camera:?}");
    let transform = camera.view_projection();
    for corner in corners(bounds) {
        let clip = transform * corner.extend(1.0);
        let ndc = clip.xyz() / clip.w;
        assert!(clip.w > 0.0, "{corner} is behind the camera");
        assert!(
            ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0,
            "{corner} is outside: {ndc}"
        );
        assert!(
            (0.0..=1.0).contains(&ndc.z),
            "{corner} is clipped in depth: {ndc}"
        );
    }
}

#[test]
fn a_fitted_camera_looks_from_the_front_above() {
    let camera = Camera::fit(
        Bounds {
            min: Vec3::splat(-1.0),
            max: Vec3::splat(1.0),
        },
        1.0,
    );
    let from = camera.eye - camera.target;
    assert!(from.z > 0.0 && from.y > 0.0, "{from}");
    assert!(
        from.normalize()
            .abs_diff_eq(Camera::FROM.normalize(), 1.0e-6)
    );
}

#[rstest]
#[case::perspective(Projection::Perspective, 1.0)]
#[case::perspective_narrow(Projection::Perspective, 0.5)]
#[case::perspective_wide(Projection::Perspective, 2.0)]
#[case::orthographic_square(Projection::Orthographic, 1.0)]
#[case::orthographic_narrow(Projection::Orthographic, 0.5)]
#[case::orthographic_wide(Projection::Orthographic, 2.0)]
fn fit_with_projection_frames_every_corner_in_reversed_z(
    #[case] projection: Projection,
    #[case] aspect: f32,
) {
    let bounds = Bounds {
        min: Vec3::new(-4.0, -1.0, -2.0),
        max: Vec3::new(4.0, 3.0, 2.0),
    };
    let camera = Camera::fit_with(bounds, aspect, Camera::FOV_Y, projection);
    let transform = camera.view_projection();
    for corner in corners(bounds) {
        let clip = transform * corner.extend(1.0);
        let ndc = clip.xyz() / clip.w;
        assert!(clip.w > 0.0, "{corner} is behind the camera");
        assert!(
            ndc.x.abs() <= 1.0001 && ndc.y.abs() <= 1.0001,
            "{corner} outside: {ndc}"
        );
        assert!(
            (0.0..=1.0).contains(&ndc.z),
            "{corner} clipped in reversed-Z depth: {ndc}"
        );
    }
}

#[test]
fn reversed_z_maps_near_to_one_and_preserves_order_across_high_depth_ratio() {
    let camera = Camera {
        eye: Vec3::ZERO,
        target: Vec3::new(0.0, 0.0, -10.0),
        up: Vec3::Y,
        fov_y: Camera::FOV_Y,
        aspect: 1.0,
        near: 0.01,
        far: 10_000.0,
        projection: Projection::Perspective,
    };
    let vp = camera.view_projection();
    let project_z = |z: f32| {
        let clip = vp * Vec3::new(0.0, 0.0, z).extend(1.0);
        clip.z / clip.w
    };
    assert!((project_z(-0.01) - 1.0).abs() < 1.0e-6);
    // Two surfaces separated by 1 cm at 5 km distance remain strictly ordered at 10^6:1 ratio.
    let closer = project_z(-5_000.0);
    let farther = project_z(-5_000.01);
    assert!(closer > farther && farther > 0.0, "{closer} vs {farther}");
}

#[test]
fn orthographic_camera_maps_reversed_z_and_has_no_foreshortening() {
    let camera = Camera {
        eye: Vec3::new(0.0, 0.0, 10.0),
        target: Vec3::ZERO,
        up: Vec3::Y,
        fov_y: Camera::FOV_Y,
        aspect: 2.0,
        near: 1.0,
        far: 21.0,
        projection: Projection::Orthographic,
    };
    let vp = camera.view_projection();
    let near_pt = vp * Vec3::new(0.0, 0.0, 9.0).extend(1.0);
    let far_pt = vp * Vec3::new(0.0, 0.0, -11.0).extend(1.0);
    assert!((near_pt.z - 1.0).abs() < 1.0e-6);
    assert!(far_pt.z.abs() < 1.0e-6);

    // Same X/Y at different depths project to identical screen coordinates.
    let a = vp * Vec3::new(1.5, 0.75, 5.0).extend(1.0);
    let b = vp * Vec3::new(1.5, 0.75, -5.0).extend(1.0);
    assert!((a.w - 1.0).abs() < 1.0e-6 && (b.w - 1.0).abs() < 1.0e-6);
    assert!((a.x - b.x).abs() < 1.0e-6 && (a.y - b.y).abs() < 1.0e-6);
}
