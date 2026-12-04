//! The bounds of what is drawn, and the camera fitted to them.

use ddon_render::glam::{Vec3, Vec4Swizzles};
use ddon_render::{Bounds, Camera};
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
