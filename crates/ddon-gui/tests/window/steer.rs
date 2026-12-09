//! The 3D view's camera steered by frames of input: a left drag orbits around the target, a right
//! drag turns in place about the eye (first-person look), a middle drag or Alt+left drag pans,
//! the wheel zooms toward the cursor (or tunes fly speed in right-button fly mode), the fly keys
//! move it freely at a distance-adaptive pace while the view listens, Shift only selects fast fly
//! pace, and a reset frames the mesh again.

use ddon_gui::model3d::{Framing, Orbit};
use ddon_gui::orbit::AxisView;
use ddon_gui::steer::{
    self, Alt, Button, Drag, FLY_WHEEL, FlyKey, FlyMode, Keyboard, LONGEST_FRAME, Moving, Pace,
    Reset, Steer,
};
use ddon_render::glam::{Vec2, Vec3};
use ddon_render::{Bounds, Projection};
use rstest::rstest;

/// A box from (-1, -1, -1) to (1, 1, 1).
const CUBE: Bounds = Bounds {
    min: Vec3::NEG_ONE,
    max: Vec3::ONE,
};

/// A square view 400 points on a side.
const SIZE: Vec2 = Vec2::splat(400.0);

fn framed() -> Orbit {
    Orbit::framing(CUBE)
}

fn close(a: Vec3, b: Vec3, within: f32) -> bool {
    (a - b).abs().max_element() < within
}

fn drag(button: Button, alt: Alt, delta: Vec2) -> Steer {
    Steer {
        drag: Some(Drag { button, alt, delta }),
        size: SIZE,
        ..Steer::default()
    }
}

fn steered(steer: &Steer) -> (Orbit, Moving) {
    let mut orbit = framed();
    let moving = steer::apply(&mut orbit, steer, Framing::whole(CUBE));
    (orbit, moving)
}

#[rstest]
#[case::bare(Pace::Normal)]
#[case::with_shift_fast_pace(Pace::Fast)]
fn a_left_drag_turns_about_the_target(#[case] pace: Pace) {
    let steer = Steer {
        pace,
        ..drag(Button::Primary, Alt::Up, Vec2::new(40.0, 0.0))
    };
    let (orbit, _) = steered(&steer);
    let before = framed();
    assert_eq!(orbit.target, before.target);
    assert!((orbit.yaw - (before.yaw - 40.0 * Orbit::TURN)).abs() < 1.0e-6);
}

#[rstest]
#[case::look_right(Vec2::new(40.0, 0.0), Pace::Normal, None)]
#[case::look_down(Vec2::new(0.0, 25.0), Pace::Normal, None)]
#[case::look_up(Vec2::new(0.0, -25.0), Pace::Normal, None)]
#[case::with_shift_fast_pace(Vec2::new(30.0, -15.0), Pace::Fast, None)]
#[case::clamps_up_pitch(Vec2::new(0.0, -1.0e4), Pace::Normal, Some(-Orbit::MAX_PITCH))]
#[case::clamps_down_pitch(Vec2::new(0.0, 1.0e4), Pace::Normal, Some(Orbit::MAX_PITCH))]
fn a_right_drag_looks_in_place_keeping_the_eye_fixed(
    #[case] delta: Vec2,
    #[case] pace: Pace,
    #[case] clamped_pitch: Option<f32>,
) {
    let before = framed();
    let before_eye = before.eye();
    let before_forward = (before.target - before_eye).normalize();
    let steer = Steer {
        pace,
        fly_mode: FlyMode::Active,
        ..drag(Button::Secondary, Alt::Up, delta)
    };
    let (orbit, _) = steered(&steer);
    assert!(
        close(orbit.eye(), before_eye, 1.0e-4),
        "eye moved: {} -> {}",
        before_eye,
        orbit.eye()
    );
    assert!((orbit.distance - before.distance).abs() < 1.0e-6);
    assert!((orbit.yaw - (before.yaw - delta.x * Orbit::TURN)).abs() < 1.0e-6);
    if let Some(pitch) = clamped_pitch {
        assert!((orbit.pitch - pitch).abs() < f32::EPSILON);
    } else {
        assert!((orbit.pitch - (before.pitch + delta.y * Orbit::TURN)).abs() < 1.0e-6);
    }
    let after_forward = (orbit.target - orbit.eye()).normalize();
    assert_ne!(after_forward, before_forward);
    if delta.x > 0.0 && delta.y == 0.0 {
        let right = before_forward.cross(Vec3::Y).normalize();
        assert!(
            after_forward.dot(right) > 0.0,
            "dragging right looks toward right"
        );
    }
    if delta.y < 0.0 && delta.x == 0.0 {
        assert!(
            after_forward.y > before_forward.y,
            "dragging up looks upward"
        );
    }
    if delta.y > 0.0 && delta.x == 0.0 {
        assert!(
            after_forward.y < before_forward.y,
            "dragging down looks downward"
        );
    }
}

#[rstest]
#[case::middle(Button::Middle, Alt::Up, Pace::Normal)]
#[case::shift_middle(Button::Middle, Alt::Up, Pace::Fast)]
#[case::alt_left(Button::Primary, Alt::Held, Pace::Normal)]
fn a_pan_drag_moves_what_is_under_the_cursor_with_it(
    #[case] button: Button,
    #[case] alt: Alt,
    #[case] pace: Pace,
) {
    let before = framed();
    let steer = Steer {
        pace,
        ..drag(button, alt, Vec2::new(40.0, -20.0))
    };
    let (orbit, _) = steered(&steer);
    assert_eq!((orbit.yaw, orbit.pitch), (before.yaw, before.pitch));
    assert!((orbit.distance - before.distance).abs() < 1.0e-6);
    // The old target is now 40 points right of the centre and 20 up: 0.2 and 0.1 across.
    let moved = orbit.project(1.0, before.target).expect("in front");
    assert!(
        close(moved, Vec3::new(0.2, 0.1, moved.z), 1.0e-3),
        "{moved}"
    );
}

#[rstest]
#[case::at_the_centre(Vec2::ZERO)]
#[case::off_centre(Vec2::new(0.5, -0.25))]
#[case::at_a_corner(Vec2::new(-1.0, 1.0))]
fn the_wheel_zooms_toward_the_cursor(#[case] cursor: Vec2) {
    let before = framed();
    let steer = Steer {
        wheel: 120.0,
        cursor: Some(cursor),
        size: SIZE,
        ..Steer::default()
    };
    let (orbit, _) = steered(&steer);
    assert!(
        orbit.distance < before.distance,
        "the wheel up comes closer"
    );
    // The point under the cursor on the target's plane stays under it.
    let half = before.distance * (ddon_render::Camera::FOV_Y * 0.5).tan();
    let forward = (before.target - before.eye()).normalize();
    let right = forward.cross(Vec3::Y).normalize();
    let up = right.cross(forward);
    let under = before.target + right * (cursor.x * half) + up * (cursor.y * half);
    let at = orbit.project(1.0, under).expect("in front");
    assert!(close(at, cursor.extend(at.z), 1.0e-3), "{at} {cursor}");
}

#[test]
fn the_wheel_off_the_view_zooms_about_the_target() {
    let before = framed();
    let (orbit, _) = steered(&Steer {
        wheel: -120.0,
        size: SIZE,
        ..Steer::default()
    });
    assert_eq!(orbit.target, before.target);
    assert!(orbit.distance > before.distance, "the wheel down goes back");
}

#[rstest]
#[case::faster(100.0, FlyMode::Active, None, (100.0_f32 / FLY_WHEEL).exp())]
#[case::slower(-100.0, FlyMode::Active, None, (-100.0_f32 / FLY_WHEEL).exp())]
#[case::via_secondary_drag(
    50.0,
    FlyMode::Inactive,
    Some(Drag { button: Button::Secondary, alt: Alt::Up, delta: Vec2::ZERO }),
    (50.0_f32 / FLY_WHEEL).exp()
)]
#[case::clamps_high(1.0e5, FlyMode::Active, None, Orbit::FLY_SPEED.1)]
#[case::clamps_low(-1.0e5, FlyMode::Active, None, Orbit::FLY_SPEED.0)]
#[case::non_finite_ignored(f32::NAN, FlyMode::Active, None, Orbit::DEFAULT_FLY_SPEED)]
fn the_wheel_in_fly_mode_adjusts_fly_speed_without_zooming(
    #[case] wheel: f32,
    #[case] fly_mode: FlyMode,
    #[case] drag: Option<Drag>,
    #[case] expected: f32,
) {
    let before = framed();
    let steer = Steer {
        drag,
        wheel,
        fly_mode,
        cursor: Some(Vec2::ZERO),
        size: SIZE,
        ..Steer::default()
    };
    let (orbit, _) = steered(&steer);
    assert!(
        (orbit.distance - before.distance).abs() < 1.0e-6,
        "wheel in fly mode does not zoom"
    );
    assert!(
        (orbit.fly_speed - expected).abs() < 1.0e-4,
        "{} != {expected}",
        orbit.fly_speed
    );
}

fn fly(keys: &[FlyKey], keyboard: Keyboard, pace: Pace, seconds: f32) -> Steer {
    Steer {
        keys: keys.to_vec(),
        keyboard,
        pace,
        seconds,
        size: SIZE,
        ..Steer::default()
    }
}

#[rstest]
#[case::forward(&[FlyKey::Forward], Pace::Normal, 0.05, Vec3::Z * 0.05)]
#[case::back_fast(&[FlyKey::Back], Pace::Fast, 0.05, Vec3::NEG_Z * 0.2)]
#[case::left_slow(&[FlyKey::Left], Pace::Slow, 0.04, Vec3::NEG_X * 0.01)]
#[case::right(&[FlyKey::Right], Pace::Normal, 0.05, Vec3::X * 0.05)]
#[case::down(&[FlyKey::Down], Pace::Normal, 0.05, Vec3::NEG_Y * 0.05)]
#[case::up(&[FlyKey::Up], Pace::Normal, 0.05, Vec3::Y * 0.05)]
#[case::forward_and_back_cancel(&[FlyKey::Forward, FlyKey::Back], Pace::Normal, 0.05, Vec3::ZERO)]
#[case::a_stalled_frame_moves_the_longest_frame(&[FlyKey::Forward], Pace::Normal, 5.0, Vec3::Z * LONGEST_FRAME)]
#[case::no_time(&[FlyKey::Forward], Pace::Normal, 0.0, Vec3::ZERO)]
fn a_fly_key_moves_the_camera_at_its_pace(
    #[case] keys: &[FlyKey],
    #[case] pace: Pace,
    #[case] seconds: f32,
    #[case] step_seconds: Vec3,
) {
    let before = framed();
    let (orbit, moving) = steered(&fly(keys, Keyboard::Listening, pace, seconds));
    let forward = (before.target - before.eye()).normalize();
    let right = forward.cross(Vec3::Y).normalize();
    let speed = before.fly_units_per_second();
    let expected = before.target
        + (right * step_seconds.x + Vec3::Y * step_seconds.y + forward * step_seconds.z) * speed;
    assert!(close(orbit.target, expected, 1.0e-4), "{}", orbit.target);
    assert!((orbit.distance - before.distance).abs() < 1.0e-6);
    let held = step_seconds != Vec3::ZERO || seconds == 0.0;
    assert_eq!(moving == Moving::Flying, held && keys.len() == 1);
}

#[rstest]
#[case::large_stage_zoomed_in(175.6, 10.0, 1.0, 10.0 * Orbit::FLY_DISTANCE_SCALE)]
#[case::large_stage_overview(175.6, 400.0, 1.0, 400.0 * Orbit::FLY_DISTANCE_SCALE)]
#[case::huge_sky_reduced_multiplier(2_480_000.0, 500_000.0, 0.01, 5_000.0 * Orbit::FLY_DISTANCE_SCALE)]
#[case::small_prop(0.5, 1.5, 1.0, 1.5 * Orbit::FLY_DISTANCE_SCALE)]
#[case::tiny_near_zero_distance(0.01, 0.0005, 1.0, Orbit::MIN_FLY_DISTANCE * Orbit::FLY_DISTANCE_SCALE)]
#[case::scaled_up_multiplier(10.0, 20.0, 3.0, 60.0 * Orbit::FLY_DISTANCE_SCALE)]
fn fly_speed_adapts_to_distance_scale_and_multiplier(
    #[case] half_extent: f32,
    #[case] distance: f32,
    #[case] multiplier: f32,
    #[case] expected_units_per_second: f32,
) {
    let bounds = Bounds {
        min: Vec3::splat(-half_extent),
        max: Vec3::splat(half_extent),
    };
    let mut orbit = Orbit::framing(bounds);
    orbit.distance = distance;
    orbit.set_fly_speed(multiplier);
    let dt = 0.1;
    let before = orbit.target;
    let moving = steer::apply(
        &mut orbit,
        &fly(&[FlyKey::Forward], Keyboard::Listening, Pace::Normal, dt),
        Framing::whole(bounds),
    );
    assert_eq!(moving, Moving::Flying);
    let moved = (orbit.target - before).length();
    let expected = expected_units_per_second * dt;
    assert!(
        (moved - expected).abs() <= expected.abs().max(1.0) * 1.0e-4,
        "moved {moved}, expected {expected}"
    );
}

#[test]
fn shift_fast_fly_coexists_with_lmb_orbit_and_rmb_look() {
    let before = framed();
    let lmb_fast = Steer {
        drag: Some(Drag {
            button: Button::Primary,
            alt: Alt::Up,
            delta: Vec2::new(30.0, 0.0),
        }),
        keys: vec![FlyKey::Forward],
        keyboard: Keyboard::Listening,
        pace: Pace::Fast,
        seconds: 0.05,
        size: SIZE,
        ..Steer::default()
    };
    let (orbited, moving) = steered(&lmb_fast);
    assert_eq!(moving, Moving::Flying);
    assert!((orbited.yaw - (before.yaw - 30.0 * Orbit::TURN)).abs() < 1.0e-6);
    let expected_step = before.fly_units_per_second() * Pace::Fast.speed() * 0.05;
    assert!(((orbited.target - before.target).length() - expected_step).abs() < 1.0e-4);

    let rmb_fast = Steer {
        drag: Some(Drag {
            button: Button::Secondary,
            alt: Alt::Up,
            delta: Vec2::new(30.0, -10.0),
        }),
        keys: vec![FlyKey::Forward],
        keyboard: Keyboard::Listening,
        fly_mode: FlyMode::Active,
        pace: Pace::Fast,
        seconds: 0.05,
        size: SIZE,
        ..Steer::default()
    };
    let (looked, moving) = steered(&rmb_fast);
    assert_eq!(moving, Moving::Flying);
    assert!((looked.yaw - (before.yaw - 30.0 * Orbit::TURN)).abs() < 1.0e-6);
    assert!((looked.pitch - (before.pitch - 10.0 * Orbit::TURN)).abs() < 1.0e-6);
    // Eye starts at `before.eye()`, rotates in place, then moves forward by `expected_step`.
    let eye_moved = (looked.eye() - before.eye()).length();
    assert!(
        (eye_moved - expected_step).abs() < 1.0e-4,
        "eye moved {eye_moved}, expected {expected_step}"
    );
}

#[test]
fn the_fly_keys_do_nothing_while_the_view_does_not_listen() {
    let (orbit, moving) = steered(&fly(
        &[FlyKey::Forward],
        Keyboard::Ignored,
        Pace::Fast,
        0.05,
    ));
    assert_eq!(orbit, framed());
    assert_eq!(moving, Moving::Still);
}

#[test]
fn a_long_pan_keeps_the_target_within_the_box_around_the_mesh() {
    let mut orbit = framed();
    let steer = drag(Button::Middle, Alt::Up, Vec2::new(-1.0e6, 1.0e6));
    for _ in 0..1000 {
        steer::apply(&mut orbit, &steer, Framing::whole(CUBE));
    }
    let reach = Vec3::splat(1.0 + orbit.radius * Orbit::MARGIN + 1.0e-4);
    assert!(
        orbit.target.abs().cmple(reach).all(),
        "{} past {reach}",
        orbit.target
    );
    assert_ne!(orbit.target, framed().target, "it moved to the box's side");
    // The mesh stays within the camera's depth range.
    for corner in [CUBE.min, CUBE.max, Vec3::new(1.0, -1.0, 1.0)] {
        if let Some(at) = orbit.project(1.0, corner) {
            assert!((0.0..=1.0).contains(&at.z), "{corner} at depth {}", at.z);
        }
    }
}

#[test]
fn flying_traverses_freely_past_initial_bounds() {
    let mut orbit = framed();
    let steer = fly(
        &[FlyKey::Forward, FlyKey::Up, FlyKey::Left],
        Keyboard::Listening,
        Pace::Fast,
        LONGEST_FRAME,
    );
    for _ in 0..200 {
        steer::apply(&mut orbit, &steer, Framing::whole(CUBE));
    }
    let limit_reach = orbit.limit.max.abs().max(orbit.limit.min.abs());
    assert!(
        orbit.target.abs().cmpgt(limit_reach * 2.0).any(),
        "target {} stalled near limit {:?}",
        orbit.target,
        orbit.limit
    );
    // Looking in place outside the initial bounds still keeps the eye anchored.
    let eye_before_look = orbit.eye();
    orbit.look(45.0, -20.0);
    assert!(
        close(orbit.eye(), eye_before_look, 1.0e-4),
        "eye moved during look outside bounds"
    );
    // Zooming outside the initial bounds does not snap the target back inside `limit`.
    let target_before_zoom = orbit.target;
    orbit.zoom_toward(0.8, Vec2::new(0.2, -0.1), 1.0);
    assert!(
        (orbit.target - target_before_zoom).length() < orbit.distance,
        "zoom snapped target back: {} -> {}",
        target_before_zoom,
        orbit.target
    );
    let camera = orbit.camera(1.0);
    assert!(camera.near > 0.0 && camera.far > camera.near);
}

#[test]
fn a_reset_frames_the_mesh_again() {
    let mut orbit = framed();
    steer::apply(
        &mut orbit,
        &drag(Button::Middle, Alt::Up, Vec2::new(90.0, 30.0)),
        Framing::whole(CUBE),
    );
    orbit.zoom(3.0);
    orbit.fly(Vec3::new(10.0, 5.0, 20.0));
    orbit.set_fly_speed(2.5);
    assert_ne!(orbit, framed());
    let reset = Steer {
        reset: Reset::Asked,
        ..drag(Button::Primary, Alt::Up, Vec2::new(10.0, 0.0))
    };
    assert_eq!(
        steer::apply(&mut orbit, &reset, Framing::whole(CUBE)),
        Moving::Still
    );
    let mut expected = framed();
    expected.set_fly_speed(2.5);
    assert_eq!(orbit, expected);
}

#[test]
fn large_stage_zooms_down_to_one_centimetre_and_tiny_prop_scales_smoothly() {
    // st0200 scale: radius ~ 175.6 m (half-extent ~ 101.4 m).
    let st0200 = Bounds {
        min: Vec3::splat(-101.4),
        max: Vec3::splat(101.4),
    };
    let mut orbit = Orbit::framing(st0200);
    assert!((orbit.radius - 175.6).abs() < 0.2, "{}", orbit.radius);
    let steer_in = Steer {
        wheel: 600.0,
        cursor: Some(Vec2::ZERO),
        size: SIZE,
        ..Steer::default()
    };
    for _ in 0..10 {
        steer::apply(&mut orbit, &steer_in, Framing::whole(st0200));
    }
    assert!(
        (orbit.distance - Orbit::MIN_DISTANCE).abs() < 1.0e-5,
        "large stage reached 0.01 m floor instead of old 8.78 m wall: {}",
        orbit.distance
    );
    // Panning and ray direction remain well-conditioned at 0.01 m far from origin.
    orbit.target = Vec3::new(500.0, 25.0, -300.0);
    let (origin, dir) = orbit.ray(Vec2::ZERO, 1.0);
    assert!((dir.length() - 1.0).abs() < 1.0e-5);
    assert!((origin - orbit.eye()).length() < 1.0e-5);

    // Tiny prop (radius ~ 0.05 m) scales smoothly below MIN_DISTANCE.
    let tiny = Bounds {
        min: Vec3::splat(-0.025),
        max: Vec3::splat(0.025),
    };
    let mut tiny_orbit = Orbit::framing(tiny);
    tiny_orbit.zoom(1.0e-6);
    assert!(
        tiny_orbit.distance < Orbit::MIN_DISTANCE,
        "tiny prop scales below 0.01 m: {}",
        tiny_orbit.distance
    );
}

#[test]
fn oblique_and_empty_sky_cursor_zoom_does_not_drift_across_limit() {
    let stage = Bounds {
        min: Vec3::new(-100.0, -10.0, -100.0),
        max: Vec3::new(100.0, 10.0, 100.0),
    };
    let mut orbit = Orbit::framing(stage);
    orbit.pitch = 0.12;
    orbit.yaw = 0.7;
    let pivot_before = orbit.target;

    // Zooming out repeatedly with cursor over empty sky/corner must not push target away.
    let zoom_out = Steer {
        wheel: -240.0,
        cursor: Some(Vec2::new(0.85, 0.9)),
        size: SIZE,
        ..Steer::default()
    };
    for _ in 0..8 {
        steer::apply(&mut orbit, &zoom_out, Framing::whole(stage));
    }
    assert!(
        close(orbit.target, pivot_before, 1.0e-5),
        "zoom-out drifted pivot: {} -> {}",
        pivot_before,
        orbit.target
    );

    // Zooming in repeatedly at an oblique angle with off-centre cursor stays strictly within limit.
    let zoom_in = Steer {
        wheel: 120.0,
        cursor: Some(Vec2::new(0.95, 0.95)),
        size: SIZE,
        ..Steer::default()
    };
    for _ in 0..16 {
        steer::apply(&mut orbit, &zoom_in, Framing::whole(stage));
        assert!(
            orbit.target.cmpge(orbit.limit.min).all() && orbit.target.cmple(orbit.limit.max).all(),
            "target {} left limit {:?}",
            orbit.target,
            orbit.limit
        );
    }
}

#[test]
fn viewport_aspect_framing_and_reset_preserve_preferences() {
    let square = Orbit::fitting_aspect(Framing::whole(CUBE), 1.0);
    let narrow = Orbit::fitting_aspect(Framing::whole(CUBE), 0.4);
    assert!(
        narrow.distance > square.distance * 2.0,
        "narrow viewport pulls back: {} vs {}",
        narrow.distance,
        square.distance
    );
    for dx in [-1.0_f32, 1.0] {
        for dy in [-1.0_f32, 1.0] {
            for dz in [-1.0_f32, 1.0] {
                let p = narrow
                    .project(0.4, Vec3::new(dx, dy, dz))
                    .expect("in front");
                assert!(p.x.abs() <= 1.0 && p.y.abs() <= 1.0, "outside: {p}");
            }
        }
    }

    let mut orbit = framed();
    orbit.projection = Projection::Orthographic;
    orbit.set_fov_degrees(65.0);
    orbit.set_sensitivity(2.2);
    orbit.invert_y = true;
    orbit.set_fly_speed(3.5);
    orbit.target = Vec3::new(2.0, 3.0, 4.0);
    let reset = Steer {
        reset: Reset::Asked,
        size: Vec2::new(200.0, 500.0),
        ..Steer::default()
    };
    steer::apply(&mut orbit, &reset, Framing::whole(CUBE));
    assert_eq!(orbit.target, Vec3::ZERO);
    assert_eq!(orbit.projection, Projection::Orthographic);
    assert!((orbit.fov_degrees() - 65.0).abs() < 1.0e-4);
    assert!((orbit.sensitivity - 2.2).abs() < 1.0e-6);
    assert!(orbit.invert_y);
    assert!((orbit.fly_speed - 3.5).abs() < 1.0e-6);
    assert!(orbit.distance > square.distance);
}

#[rstest]
#[case::top(AxisView::Top, Vec3::NEG_Y)]
#[case::bottom(AxisView::Bottom, Vec3::Y)]
#[case::front(AxisView::Front, Vec3::NEG_Z)]
#[case::back(AxisView::Back, Vec3::Z)]
#[case::right(AxisView::Right, Vec3::NEG_X)]
#[case::left(AxisView::Left, Vec3::X)]
fn axis_presets_align_forward_and_keep_zenith_nadir_finite(
    #[case] preset: AxisView,
    #[case] expected_dir: Vec3,
) {
    let mut orbit = framed();
    orbit.target = Vec3::new(3.0, -2.0, 5.0);
    let before_dist = orbit.distance;
    orbit.set_axis_view(preset);
    assert_eq!(orbit.target, Vec3::new(3.0, -2.0, 5.0));
    assert!((orbit.distance - before_dist).abs() < 1.0e-6);
    let forward = (orbit.target - orbit.eye()).normalize();
    assert!(
        forward.dot(expected_dir) > 0.999,
        "{preset:?}: forward {forward} vs {expected_dir}"
    );
    let cam = orbit.camera(1.6);
    assert!(cam.view_projection().is_finite());
    let (_, ray_dir) = orbit.ray(Vec2::ZERO, 1.6);
    assert!(ray_dir.is_finite() && (ray_dir.length() - 1.0).abs() < 1.0e-5);
}

#[test]
fn sensitivity_invert_y_fov_and_orthographic_ray_work_consistently() {
    let mut orbit = framed();
    orbit.set_fov_degrees(120.0);
    assert!((orbit.fov_degrees() - Orbit::FOV_DEGREES.1).abs() < 1.0e-4);
    orbit.set_fov_degrees(5.0);
    assert!((orbit.fov_degrees() - Orbit::FOV_DEGREES.0).abs() < 1.0e-4);
    orbit.set_fov_degrees(f32::NAN);
    assert!((orbit.fov_degrees() - Orbit::FOV_DEGREES.0).abs() < 1.0e-4);

    orbit.set_sensitivity(2.0);
    orbit.invert_y = true;
    let before = orbit;
    orbit.rotate(10.0, 20.0);
    assert!((orbit.yaw - (before.yaw - 20.0 * Orbit::TURN)).abs() < 1.0e-6);
    assert!((orbit.pitch - (before.pitch - 40.0 * Orbit::TURN)).abs() < 1.0e-6);

    let eye_before = orbit.eye();
    let pitch_before = orbit.pitch;
    orbit.look(0.0, 10.0);
    assert!(close(orbit.eye(), eye_before, 1.0e-4));
    assert!((orbit.pitch - (pitch_before - 20.0 * Orbit::TURN)).abs() < 1.0e-6);

    orbit.set_fov_degrees(60.0);
    orbit.projection = Projection::Orthographic;
    let (o0, d0) = orbit.ray(Vec2::ZERO, 1.5);
    let (o1, d1) = orbit.ray(Vec2::new(0.5, -0.5), 1.5);
    assert!(close(d0, d1, 1.0e-6), "ortho rays are parallel");
    assert!(
        (o0 - o1).length() > 0.1,
        "ortho ray origin shifts laterally"
    );
    let projected = orbit
        .project(1.5, o1 + d1 * orbit.distance)
        .expect("in front");
    assert!(close(projected, Vec3::new(0.5, -0.5, projected.z), 1.0e-3));
}
