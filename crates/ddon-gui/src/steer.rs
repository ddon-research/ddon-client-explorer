//! What one frame of input does to the 3D tab's camera ([`Orbit`]): a left drag orbits around the
//! target, a right drag turns in place about the eye (first-person look), a middle drag or
//! Alt+left drag pans, the wheel zooms toward the cursor (or tunes fly speed while in right-button
//! fly mode), W, A, S, D, Q and E fly freely (forward, left, back, right, down, up) while the view
//! has the keyboard or the right button is held, Shift flying faster and Ctrl slower, and a
//! double-click or F frames the mesh again.

use crate::orbit::{Framing, Orbit};
use ddon_render::glam::{Vec2, Vec3};

/// The button a drag is made with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// The left button.
    Primary,
    /// The right button.
    Secondary,
    /// The middle button.
    Middle,
}

/// Whether Alt was held through a drag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Alt {
    /// Alt held.
    Held,
    /// Alt not held.
    #[default]
    Up,
}

/// A drag this frame: its button, Alt modifier, and how far it moved in points (y down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drag {
    /// The button dragging.
    pub button: Button,
    /// Alt through the drag.
    pub alt: Alt,
    /// The movement this frame, in points, y down.
    pub delta: Vec2,
}

/// How fast a fly key moves the camera: Shift faster, Ctrl slower.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pace {
    /// No modifier.
    #[default]
    Normal,
    /// Shift held.
    Fast,
    /// Ctrl held.
    Slow,
}

impl Pace {
    /// The pace's multiplier on the camera's fly speed.
    pub const fn speed(self) -> f32 {
        match self {
            Self::Normal => 1.0,
            Self::Fast => 4.0,
            Self::Slow => 0.25,
        }
    }
}

/// A fly key, by the way it moves the camera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlyKey {
    /// W.
    Forward,
    /// S.
    Back,
    /// A.
    Left,
    /// D.
    Right,
    /// Q.
    Down,
    /// E.
    Up,
}

impl FlyKey {
    /// Every fly key.
    pub const ALL: [Self; 6] = [
        Self::Forward,
        Self::Back,
        Self::Left,
        Self::Right,
        Self::Down,
        Self::Up,
    ];

    /// The way the key moves: x to the view's right, y up, z forward.
    const fn way(self) -> Vec3 {
        match self {
            Self::Forward => Vec3::Z,
            Self::Back => Vec3::NEG_Z,
            Self::Left => Vec3::NEG_X,
            Self::Right => Vec3::X,
            Self::Down => Vec3::NEG_Y,
            Self::Up => Vec3::Y,
        }
    }
}

/// The direction `keys` fly together, each key counted once and a key and its opposite
/// cancelling.
fn direction(keys: &[FlyKey]) -> Vec3 {
    FlyKey::ALL
        .into_iter()
        .filter(|key| keys.contains(key))
        .map(FlyKey::way)
        .sum()
}

/// Whether the fly keys reach the camera: while the view has the keyboard or the right
/// button is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Keyboard {
    /// The view has the keyboard, or the right button is held.
    Listening,
    /// Neither.
    #[default]
    Ignored,
}

/// Whether the right button fly mode is active: the mouse wheel scales fly speed instead of
/// zooming.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlyMode {
    /// Right mouse button held over the view.
    Active,
    /// Right mouse button not held.
    #[default]
    Inactive,
}

/// Whether the mesh is framed again this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reset {
    /// A double-click, or F while the view has the keyboard.
    Asked,
    /// Neither.
    #[default]
    No,
}

/// One frame of the 3D view's input.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Steer {
    /// The drag over the view, if any.
    pub drag: Option<Drag>,
    /// The wheel's movement in points, up positive.
    pub wheel: f32,
    /// The cursor over the view, x and y from -1 to 1 (y up); `None` off it.
    pub cursor: Option<Vec2>,
    /// The fly keys held.
    pub keys: Vec<FlyKey>,
    /// Whether the fly keys reach the camera.
    pub keyboard: Keyboard,
    /// Whether right-button fly mode is active.
    pub fly_mode: FlyMode,
    /// How fast they fly.
    pub pace: Pace,
    /// The frame's length, in seconds.
    pub seconds: f32,
    /// The view's size, in points.
    pub size: Vec2,
    /// Whether to frame the mesh again.
    pub reset: Reset,
}

/// What the frame did: whether a fly key still moves the camera, so the next frame is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moving {
    /// A fly key moved it.
    Flying,
    /// No fly key did.
    Still,
}

/// The wheel points that zoom the camera by a factor of e.
pub const WHEEL: f32 = 200.0;

/// The wheel points that scale the fly speed multiplier by a factor of e while in fly mode.
pub const FLY_WHEEL: f32 = 200.0;

/// The longest frame a fly key moves the camera for, in seconds, so a stalled frame does not
/// jump.
pub const LONGEST_FRAME: f32 = 0.1;

/// Applies `steer` to `orbit`: fitting `framing` again on a reset, then the drag, the wheel
/// and the fly keys.
pub fn apply(orbit: &mut Orbit, steer: &Steer, framing: Framing) -> Moving {
    if steer.reset == Reset::Asked {
        let fly_speed = orbit.fly_speed;
        *orbit = Orbit::fitting(framing);
        orbit.set_fly_speed(fly_speed);
        return Moving::Still;
    }
    if let Some(drag) = steer.drag {
        match (drag.button, drag.alt) {
            (Button::Primary, Alt::Up) => orbit.rotate(drag.delta.x, drag.delta.y),
            (Button::Secondary, _) => orbit.look(drag.delta.x, drag.delta.y),
            (Button::Middle, _) | (Button::Primary, Alt::Held) => {
                orbit.pan(drag.delta.x, drag.delta.y, steer.size.y);
            }
        }
    }
    let in_fly_mode = steer.fly_mode == FlyMode::Active
        || matches!(
            steer.drag,
            Some(Drag {
                button: Button::Secondary,
                ..
            })
        );
    if steer.wheel.is_finite() && steer.wheel != 0.0 {
        if in_fly_mode {
            let exponent = (steer.wheel / FLY_WHEEL).clamp(-20.0, 20.0);
            orbit.scale_fly_speed(exponent.exp());
        } else {
            let factor = (-steer.wheel / WHEEL).exp();
            match steer.cursor {
                Some(at) => orbit.zoom_toward(factor, at, steer.size.x / steer.size.y),
                None => orbit.zoom(factor),
            }
        }
    }
    let way = direction(&steer.keys);
    if steer.keyboard == Keyboard::Ignored || way == Vec3::ZERO {
        return Moving::Still;
    }
    let seconds = if steer.seconds.is_finite() {
        steer.seconds.clamp(0.0, LONGEST_FRAME)
    } else {
        0.0
    };
    let step = orbit.fly_units_per_second() * steer.pace.speed() * seconds;
    orbit.fly(way.normalize_or_zero() * step);
    Moving::Flying
}
