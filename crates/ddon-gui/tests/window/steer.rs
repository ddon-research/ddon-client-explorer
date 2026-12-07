//! The 3D view's camera steered by frames of input: a left drag turns it, a right, middle or
//! Shift+left drag pans it, the wheel zooms toward the cursor, the fly keys move it at their
//! pace while the view listens, a reset frames the mesh again, and the target stays within
//! the box around the mesh.

use ddon_gui::model3d::{Framing, Orbit};
use ddon_gui::steer::{
    self, Button, Drag, FlyKey, Keyboard, LONGEST_FRAME, Moving, Pace, Reset, Shift, Steer,
};
use ddon_render::Bounds;
use ddon_render::glam::{Vec2, Vec3};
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

fn drag(button: Button, shift: Shift, delta: Vec2) -> Steer {
    Steer {
        drag: Some(Drag {
            button,
            shift,
            delta,
        }),
        size: SIZE,
        ..Steer::default()
    }
}

fn steered(steer: &Steer) -> (Orbit, Moving) {
    let mut orbit = framed();
    let moving = steer::apply(&mut orbit, steer, Framing::whole(CUBE));
    (orbit, moving)
}

#[test]
fn a_left_drag_turns_about_the_target() {
    let (orbit, _) = steered(&drag(Button::Primary, Shift::Up, Vec2::new(40.0, 0.0)));
    let before = framed();
    assert_eq!(orbit.target, before.target);
    assert!((orbit.yaw - (before.yaw - 40.0 * Orbit::TURN)).abs() < 1.0e-6);
}

#[rstest]
#[case::right(Button::Secondary, Shift::Up)]
#[case::middle(Button::Middle, Shift::Up)]
#[case::shift_left(Button::Primary, Shift::Held)]
#[case::shift_right(Button::Secondary, Shift::Held)]
fn a_pan_drag_moves_what_is_under_the_cursor_with_it(#[case] button: Button, #[case] shift: Shift) {
    let before = framed();
    let (orbit, _) = steered(&drag(button, shift, Vec2::new(40.0, -20.0)));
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
    #[case] radii: Vec3,
) {
    let before = framed();
    let (orbit, moving) = steered(&fly(keys, Keyboard::Listening, pace, seconds));
    let forward = (before.target - before.eye()).normalize();
    let right = forward.cross(Vec3::Y).normalize();
    let expected =
        before.target + (right * radii.x + Vec3::Y * radii.y + forward * radii.z) * before.radius;
    assert!(close(orbit.target, expected, 1.0e-4), "{}", orbit.target);
    assert!((orbit.distance - before.distance).abs() < 1.0e-6);
    let held = radii != Vec3::ZERO || seconds == 0.0;
    assert_eq!(moving == Moving::Flying, held && keys.len() == 1);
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

#[rstest]
#[case::a_long_pan(drag(Button::Secondary, Shift::Up, Vec2::new(-1.0e6, 1.0e6)))]
#[case::a_long_flight(fly(&[FlyKey::Forward, FlyKey::Up, FlyKey::Left], Keyboard::Listening, Pace::Fast, LONGEST_FRAME))]
fn the_target_stays_within_the_box_around_the_mesh(#[case] steer: Steer) {
    let mut orbit = framed();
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
fn a_reset_frames_the_mesh_again() {
    let mut orbit = framed();
    steer::apply(
        &mut orbit,
        &drag(Button::Secondary, Shift::Up, Vec2::new(90.0, 30.0)),
        Framing::whole(CUBE),
    );
    orbit.zoom(3.0);
    assert_ne!(orbit, framed());
    let reset = Steer {
        reset: Reset::Asked,
        ..drag(Button::Primary, Shift::Up, Vec2::new(10.0, 0.0))
    };
    assert_eq!(
        steer::apply(&mut orbit, &reset, Framing::whole(CUBE)),
        Moving::Still
    );
    assert_eq!(orbit, framed());
}
