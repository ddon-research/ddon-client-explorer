//! The camera the 3D tab looks through: it orbits a target at a distance, turns in place about
//! the eye for first-person look, pans and zooms toward a point, and flies freely with a
//! distance-adaptive speed.

use ddon_render::glam::{Vec2, Vec3, Vec4};
use ddon_render::{Bounds, Camera, Projection};

/// Standard axis-aligned camera view presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisView {
    /// Looking down from +Y.
    Top,
    /// Looking from +Z toward the origin.
    Front,
    /// Looking from +X toward the origin.
    Right,
    /// Looking from -Z toward the origin.
    Back,
    /// Looking from -X toward the origin.
    Left,
    /// Looking up from -Y.
    Bottom,
}

impl AxisView {
    /// Every axis view preset in toolbar order.
    pub const ALL: [Self; 6] = [
        Self::Top,
        Self::Front,
        Self::Right,
        Self::Back,
        Self::Left,
        Self::Bottom,
    ];

    /// The short button label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Top => "Top",
            Self::Front => "Front",
            Self::Right => "Right",
            Self::Back => "Back",
            Self::Left => "Left",
            Self::Bottom => "Bottom",
        }
    }

    /// The keyboard shortcut hint.
    pub const fn shortcut(self) -> &'static str {
        match self {
            Self::Top => "7",
            Self::Front => "1",
            Self::Right => "3",
            Self::Back => "Ctrl+1",
            Self::Left => "Ctrl+3",
            Self::Bottom => "Ctrl+7",
        }
    }

    /// `(yaw, pitch)` in radians for this preset.
    pub const fn yaw_pitch(self) -> (f32, f32) {
        match self {
            Self::Top => (0.0, Orbit::MAX_PITCH),
            Self::Front => (0.0, 0.0),
            Self::Right => (std::f32::consts::FRAC_PI_2, 0.0),
            Self::Back => (std::f32::consts::PI, 0.0),
            Self::Left => (-std::f32::consts::FRAC_PI_2, 0.0),
            Self::Bottom => (0.0, -Orbit::MAX_PITCH),
        }
    }
}

/// User camera preferences persisted across meshes in the 3D view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraPrefs {
    /// Distance-adaptive fly speed multiplier.
    pub fly_speed: f32,
    /// Perspective or orthographic projection.
    pub projection: Projection,
    /// Vertical field of view, in radians.
    pub fov_y: f32,
    /// Orbit and look drag sensitivity multiplier.
    pub sensitivity: f32,
    /// Whether vertical orbit and look drag is inverted.
    pub invert_y: bool,
}

impl Default for CameraPrefs {
    fn default() -> Self {
        Self {
            fly_speed: Orbit::DEFAULT_FLY_SPEED,
            projection: Projection::Perspective,
            fov_y: Camera::FOV_Y,
            sensitivity: Orbit::DEFAULT_SENSITIVITY,
            invert_y: false,
        }
    }
}

/// The camera the 3D tab looks through: it orbits a target at a distance, turned by a yaw
/// about the vertical and a pitch above the horizontal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Orbit {
    /// The point looked at.
    pub target: Vec3,
    /// The turn about the vertical axis, in radians; 0 looks from +Z.
    pub yaw: f32,
    /// The angle above the horizontal, in radians, kept short of straight up or down.
    pub pitch: f32,
    /// The distance from the target.
    pub distance: f32,
    /// The radius of the sphere framed, which bounds the zoom.
    pub radius: f32,
    /// The radius of the whole mesh's sphere, which bounds the depth range.
    pub extent: f32,
    /// The box panning stays in: the whole mesh's bounds grown by [`Orbit::MARGIN`] of
    /// its radii on each side.
    pub limit: Bounds,
    /// The user-adjustable multiplier on the distance-adaptive fly speed, clamped to
    /// [`Orbit::FLY_SPEED`].
    pub fly_speed: f32,
    /// Perspective or orthographic projection.
    pub projection: Projection,
    /// Vertical field of view, in radians, clamped to [`Orbit::FOV_DEGREES`].
    pub fov_y: f32,
    /// Look and orbit drag sensitivity multiplier, clamped to [`Orbit::SENSITIVITY`].
    pub sensitivity: f32,
    /// Whether vertical orbit and look drag is inverted.
    pub invert_y: bool,
}

/// What a camera frames: a part of a mesh, and the whole mesh it stays within.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Framing {
    /// The box fitted to the view.
    pub framed: Bounds,
    /// The box holding every vertex.
    pub whole: Bounds,
}

impl Framing {
    /// The framing of every vertex of `bounds`.
    pub const fn whole(bounds: Bounds) -> Self {
        Self {
            framed: bounds,
            whole: bounds,
        }
    }

    /// Frames `selection` within `whole`, or falls back to `self` when `selection` is `None`.
    #[must_use]
    pub const fn with_selection(self, selection: Option<Bounds>) -> Self {
        match selection {
            Some(framed) => Self {
                framed,
                whole: self.whole,
            },
            None => self,
        }
    }
}

impl Orbit {
    /// The steepest pitch, just short of straight up or down so zenith and nadir views stay clean.
    pub const MAX_PITCH: f32 = std::f32::consts::FRAC_PI_2 - 1.0e-3;
    /// The radians a drag of one point turns the camera at `1.0x` sensitivity.
    pub const TURN: f32 = 0.01;
    /// The closest zoom in framed radii (for tiny props) and the farthest zoom in whole-scene radii.
    pub const ZOOM: (f32, f32) = (0.05, 100.0);
    /// The scene-independent closest zoom floor in world units for normal and large scenes.
    pub const MIN_DISTANCE: f32 = 0.01;
    /// The minimum zoom floor even for tiny props.
    pub const TINY_MIN_DISTANCE: f32 = 1.0e-5;
    /// How far past the framed bounds panning may go, in framed radii.
    pub const MARGIN: f32 = 1.0;
    /// The minimum distance, in world units, used when scaling fly speed, so zooming very
    /// close never stalls flight.
    pub const MIN_FLY_DISTANCE: f32 = 0.05;
    /// The fraction of the camera's distance flown per second at normal pace and `1.0x` fly
    /// speed.
    pub const FLY_DISTANCE_SCALE: f32 = 0.25;
    /// The default fly speed multiplier.
    pub const DEFAULT_FLY_SPEED: f32 = 1.0;
    /// The lowest and highest fly speed multipliers.
    pub const FLY_SPEED: (f32, f32) = (0.01, 100.0);
    /// The lowest and highest vertical field of view in degrees.
    pub const FOV_DEGREES: (f32, f32) = (20.0, 90.0);
    /// The default vertical field of view in degrees.
    pub const DEFAULT_FOV_DEGREES: f32 = 40.0;
    /// The default look sensitivity multiplier.
    pub const DEFAULT_SENSITIVITY: f32 = 1.0;
    /// The lowest and highest look sensitivity multipliers.
    pub const SENSITIVITY: (f32, f32) = (0.1, 5.0);

    /// The orbit that frames `bounds` from the direction a fitted camera looks from, in a
    /// square view.
    pub fn framing(bounds: Bounds) -> Self {
        Self::fitting(Framing::whole(bounds))
    }

    /// The orbit that frames `framing`'s framed box from the direction a fitted camera looks
    /// from, in a square view, its pan limit kept within the whole box.
    pub fn fitting(framing: Framing) -> Self {
        Self::fitting_with(framing, 1.0, Camera::FOV_Y, Projection::Perspective)
    }

    /// The orbit that frames `framing`'s framed box in a view of `aspect` (width over height),
    /// its pan limit kept within the whole box.
    pub fn fitting_aspect(framing: Framing, aspect: f32) -> Self {
        Self::fitting_with(framing, aspect, Camera::FOV_Y, Projection::Perspective)
    }

    /// The orbit that frames `framing`'s framed box in a view of `aspect` under `fov_y` and
    /// `projection`, its pan limit kept within the whole box.
    pub fn fitting_with(framing: Framing, aspect: f32, fov_y: f32, projection: Projection) -> Self {
        let Framing { framed, whole } = framing;
        let fov_y = valid_fov(fov_y);
        let fitted = Camera::fit_with(framed, aspect, fov_y, projection);
        let distance = (fitted.eye - fitted.target).length();
        let dir = Camera::FROM.normalize();
        let radius = framed.radius().max(1.0e-3);
        let extent = whole.radius().max(radius);
        let margin = Vec3::splat(extent * Self::MARGIN);
        Self {
            target: fitted.target,
            yaw: dir.x.atan2(dir.z),
            pitch: dir.y.asin(),
            distance,
            radius,
            extent,
            limit: Bounds {
                min: whole.min - margin,
                max: whole.max + margin,
            },
            fly_speed: Self::DEFAULT_FLY_SPEED,
            projection,
            fov_y,
            sensitivity: Self::DEFAULT_SENSITIVITY,
            invert_y: false,
        }
    }

    /// Re-frames `framing` in a view of `aspect`, preserving the current camera preferences.
    pub fn reset_framing(&mut self, framing: Framing, aspect: f32) {
        let prefs = self.prefs();
        *self = Self::fitting_with(framing, aspect, prefs.fov_y, prefs.projection);
        self.apply_prefs(prefs);
    }

    /// Updates [`Self::distance`] so the current framed sphere fits a viewport of `aspect`.
    pub fn fit_distance_for(&mut self, aspect: f32) {
        let aspect = valid_aspect(aspect);
        let fov_y = valid_fov(self.fov_y);
        let radius = self.radius.max(1.0e-3);
        let half_y = fov_y * 0.5;
        let margin = 1.05;
        self.distance = match self.projection {
            Projection::Perspective => {
                let half = if aspect < 1.0 {
                    half_y.min((half_y.tan() * aspect).atan())
                } else {
                    half_y
                };
                radius * margin / half.sin()
            }
            Projection::Orthographic => (radius * margin / aspect.min(1.0)) / half_y.tan(),
        };
    }

    /// The current camera preferences.
    pub const fn prefs(&self) -> CameraPrefs {
        CameraPrefs {
            fly_speed: self.fly_speed,
            projection: self.projection,
            fov_y: self.fov_y,
            sensitivity: self.sensitivity,
            invert_y: self.invert_y,
        }
    }

    /// Applies saved camera preferences to this orbit.
    pub fn apply_prefs(&mut self, prefs: CameraPrefs) {
        self.set_fly_speed(prefs.fly_speed);
        self.projection = prefs.projection;
        self.set_fov_degrees(prefs.fov_y.to_degrees());
        self.set_sensitivity(prefs.sensitivity);
        self.invert_y = prefs.invert_y;
    }

    /// Snaps yaw and pitch to an axis-aligned view preset, keeping target and distance.
    pub fn set_axis_view(&mut self, view: AxisView) {
        let (yaw, pitch) = view.yaw_pitch();
        self.yaw = yaw;
        self.pitch = pitch;
    }

    /// Toggles between perspective and orthographic projection.
    pub fn toggle_projection(&mut self) {
        self.projection = match self.projection {
            Projection::Perspective => Projection::Orthographic,
            Projection::Orthographic => Projection::Perspective,
        };
    }

    /// Sets [`Self::fov_y`] from `degrees`, clamped to [`Self::FOV_DEGREES`].
    pub fn set_fov_degrees(&mut self, degrees: f32) {
        if !degrees.is_finite() {
            return;
        }
        let (low, high) = Self::FOV_DEGREES;
        self.fov_y = degrees.clamp(low, high).to_radians();
    }

    /// The vertical field of view in degrees.
    pub fn fov_degrees(&self) -> f32 {
        valid_fov(self.fov_y).to_degrees()
    }

    /// Sets [`Self::sensitivity`], clamped to [`Self::SENSITIVITY`].
    pub fn set_sensitivity(&mut self, sensitivity: f32) {
        if !sensitivity.is_finite() || sensitivity <= 0.0 {
            return;
        }
        let (low, high) = Self::SENSITIVITY;
        self.sensitivity = sensitivity.clamp(low, high);
    }

    /// Turns the camera by a drag of `dx` and `dy` points: right turns it left about the
    /// target, down raises it (flipped when [`Self::invert_y`] is set).
    pub fn rotate(&mut self, dx: f32, dy: f32) {
        let Some((turn_x, turn_y)) = self.turn_delta(dx, dy) else {
            return;
        };
        self.yaw -= turn_x;
        self.pitch = (self.pitch + turn_y).clamp(-Self::MAX_PITCH, Self::MAX_PITCH);
    }

    /// Turns the camera in place about [`Self::eye`] by a drag of `dx` and `dy` points: right
    /// looks right, down looks down (flipped when [`Self::invert_y`] is set), keeping the eye
    /// anchored while moving [`Self::target`].
    pub fn look(&mut self, dx: f32, dy: f32) {
        let Some((turn_x, turn_y)) = self.turn_delta(dx, dy) else {
            return;
        };
        let eye = self.eye();
        self.yaw -= turn_x;
        self.pitch = (self.pitch + turn_y).clamp(-Self::MAX_PITCH, Self::MAX_PITCH);
        self.target = eye - self.offset();
    }

    fn turn_delta(&self, dx: f32, dy: f32) -> Option<(f32, f32)> {
        if !dx.is_finite() || !dy.is_finite() {
            return None;
        }
        let (low, high) = Self::SENSITIVITY;
        let sensitivity = if self.sensitivity.is_finite() && self.sensitivity > 0.0 {
            self.sensitivity.clamp(low, high)
        } else {
            Self::DEFAULT_SENSITIVITY
        };
        let dy = if self.invert_y { -dy } else { dy };
        Some((dx * Self::TURN * sensitivity, dy * Self::TURN * sensitivity))
    }

    /// The closest and farthest camera distances allowed for the current framing and extent.
    pub fn zoom_bounds(&self) -> (f32, f32) {
        let near = (self.radius * Self::ZOOM.0).clamp(Self::TINY_MIN_DISTANCE, Self::MIN_DISTANCE);
        let far = (self.extent.max(self.radius) * Self::ZOOM.1).max(near);
        (near, far)
    }

    /// Moves the camera `factor` times as far from the target, within [`Self::zoom_bounds`].
    pub fn zoom(&mut self, factor: f32) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let (near, far) = self.zoom_bounds();
        self.distance = (self.distance * factor).clamp(near, far);
    }

    /// Zooms by `factor` toward the point under `at`, the cursor's place in a view of
    /// `aspect` (x and y from -1 to 1, y up): when zooming in, that point on the plane through
    /// the target facing the camera stays under the cursor within the target bounds; when
    /// zooming out, the pivot stays fixed so off-centre or empty-sky zooming never drifts.
    pub fn zoom_toward(&mut self, factor: f32, at: Vec2, aspect: f32) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let before = self.distance;
        self.zoom(factor);
        if !at.is_finite() || !before.is_finite() || before <= 0.0 {
            return;
        }
        let scale = self.distance / before;
        if !scale.is_finite() || scale >= 1.0 {
            return;
        }
        let clamped_at = at.clamp(Vec2::splat(-1.0), Vec2::splat(1.0));
        let under = self.on_target_plane_at(clamped_at, aspect, before);
        let min = self.limit.min.min(self.target);
        let max = self.limit.max.max(self.target);
        let bounded_under = under.clamp(min, max);
        self.move_target((bounded_under - self.target) * (1.0 - scale));
    }

    /// Slides the target and the camera across the view by a drag of `dx` and `dy` points in a
    /// view `height` points tall, so what is under the cursor follows it.
    pub fn pan(&mut self, dx: f32, dy: f32, height: f32) {
        if !height.is_finite() || height <= 0.0 {
            return;
        }
        let per_point = 2.0 * self.half_height() / height;
        let (right, up) = self.across();
        self.move_target((up * dy - right * dx) * per_point);
    }

    /// Moves the target and the camera together by `step`: x to the view's right, y up the
    /// world's vertical, z forward along the view. Flight traverses freely past [`Self::limit`].
    pub fn fly(&mut self, step: Vec3) {
        let forward = self.forward();
        let (right, _) = self.across();
        let delta = right * step.x + Vec3::Y * step.y + forward * step.z;
        if delta.is_finite() {
            self.target += delta;
        }
    }

    /// The camera's distance- and scale-adaptive fly speed in world units per second at normal
    /// pace, floored at [`Self::MIN_FLY_DISTANCE`] and scaled by [`Self::fly_speed`].
    pub fn fly_units_per_second(&self) -> f32 {
        let distance = if self.distance.is_finite() {
            self.distance.max(Self::MIN_FLY_DISTANCE)
        } else {
            Self::MIN_FLY_DISTANCE
        };
        let (low, high) = Self::FLY_SPEED;
        let multiplier = if self.fly_speed.is_finite() {
            self.fly_speed.clamp(low, high)
        } else {
            Self::DEFAULT_FLY_SPEED
        };
        distance * Self::FLY_DISTANCE_SCALE * multiplier
    }

    /// Scales [`Self::fly_speed`] by `factor`, clamped to [`Self::FLY_SPEED`]; non-finite or
    /// non-positive factors are ignored.
    pub fn scale_fly_speed(&mut self, factor: f32) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let (low, high) = Self::FLY_SPEED;
        self.fly_speed = (self.fly_speed * factor).clamp(low, high);
    }

    /// Sets [`Self::fly_speed`] directly, clamped to [`Self::FLY_SPEED`]; non-finite or
    /// non-positive values are ignored.
    pub fn set_fly_speed(&mut self, multiplier: f32) {
        if !multiplier.is_finite() || multiplier <= 0.0 {
            return;
        }
        let (low, high) = Self::FLY_SPEED;
        self.fly_speed = multiplier.clamp(low, high);
    }

    /// Formats [`Self::fly_units_per_second`] with scale-appropriate precision.
    pub fn fly_speed_label(&self) -> String {
        let speed = self.fly_units_per_second();
        if speed >= 100.0 {
            format!("{speed:.0} u/s")
        } else if speed >= 10.0 {
            format!("{speed:.1} u/s")
        } else if speed >= 0.1 {
            format!("{speed:.2} u/s")
        } else {
            format!("{speed:.3} u/s")
        }
    }

    /// Whether pose (`target`, `yaw`, `pitch`, `distance`) changed relative to `before`.
    pub fn pose_changed(&self, before: &Self) -> bool {
        self.target != before.target
            || (self.yaw - before.yaw).abs() > f32::EPSILON
            || (self.pitch - before.pitch).abs() > f32::EPSILON
            || (self.distance - before.distance).abs() > f32::EPSILON
    }

    /// Where the camera is.
    pub fn eye(&self) -> Vec3 {
        self.target + self.offset()
    }

    /// The vector from [`Self::target`] to [`Self::eye`].
    fn offset(&self) -> Vec3 {
        let (yaw_sin, yaw_cos) = self.yaw.sin_cos();
        let (pitch_sin, pitch_cos) = self.pitch.sin_cos();
        Vec3::new(yaw_sin * pitch_cos, pitch_sin, yaw_cos * pitch_cos) * self.distance
    }

    /// The camera in a view of `aspect` (width over height), its depth range holding the
    /// whole mesh's sphere wherever the target has moved to.
    pub fn camera(&self, aspect: f32) -> Camera {
        let aspect = valid_aspect(aspect);
        let reach = self.extent * 1.05 + (self.target - self.limit.center()).length();
        let (_, up) = self.across();
        Camera {
            eye: self.eye(),
            target: self.target,
            up,
            fov_y: valid_fov(self.fov_y),
            aspect,
            near: (self.distance - reach).max(self.distance * 1.0e-3),
            far: self.distance + reach,
            projection: self.projection,
        }
    }

    /// Where `point` lands in the view, in clip space divided out: x and y from -1 to 1
    /// across the view, reversed depth from 1 near to 0 far; `None` behind the camera.
    pub fn project(&self, aspect: f32, point: Vec3) -> Option<Vec3> {
        let clip: Vec4 = self.camera(aspect).view_projection() * point.extend(1.0);
        (clip.w > 0.0).then(|| clip.truncate() / clip.w)
    }

    /// The world-space ray `(origin, unit_direction)` from the camera through `at` (x and y
    /// from -1 to 1, y up) in a view of `aspect` (width over height).
    pub fn ray(&self, at: Vec2, aspect: f32) -> (Vec3, Vec3) {
        let forward = self.forward();
        let (right, up) = self.across();
        let aspect = valid_aspect(aspect);
        match self.projection {
            Projection::Perspective => {
                let half_y = (valid_fov(self.fov_y) * 0.5).tan();
                let half_x = half_y * aspect;
                let dir =
                    (forward + right * (at.x * half_x) + up * (at.y * half_y)).normalize_or_zero();
                (self.eye(), dir)
            }
            Projection::Orthographic => {
                let half = self.half_height();
                let origin = self.eye() + right * (at.x * half * aspect) + up * (at.y * half);
                (origin, forward)
            }
        }
    }

    /// The unit forward vector from [`Self::eye`] toward [`Self::target`].
    fn forward(&self) -> Vec3 {
        let (yaw_sin, yaw_cos) = self.yaw.sin_cos();
        let (pitch_sin, pitch_cos) = self.pitch.sin_cos();
        -Vec3::new(yaw_sin * pitch_cos, pitch_sin, yaw_cos * pitch_cos)
    }

    /// The view's right and up, unit vectors across it.
    fn across(&self) -> (Vec3, Vec3) {
        let forward = self.forward();
        let (yaw_sin, yaw_cos) = self.yaw.sin_cos();
        let right = Vec3::new(yaw_cos, 0.0, -yaw_sin);
        (right, right.cross(forward))
    }

    /// Half the view's height on the plane through the target.
    fn half_height(&self) -> f32 {
        half_height_at(self.distance, self.fov_y)
    }

    /// The point under `at` on the plane at `distance` from the eye facing the camera.
    fn on_target_plane_at(&self, at: Vec2, aspect: f32, distance: f32) -> Vec3 {
        let (right, up) = self.across();
        let half = half_height_at(distance, self.fov_y);
        self.target + right * (at.x * half * valid_aspect(aspect)) + up * (at.y * half)
    }

    /// Moves the target by `step`, kept within the union of [`Self::limit`] and the current
    /// target so panning from inside the box stays bounded while never snapping back after
    /// flying past it; a step that is not finite is dropped.
    fn move_target(&mut self, step: Vec3) {
        if step.is_finite() {
            let min = self.limit.min.min(self.target);
            let max = self.limit.max.max(self.target);
            self.target = (self.target + step).clamp(min, max);
        }
    }
}

/// Half the view's height on a camera-facing plane at `distance` from the eye.
fn half_height_at(distance: f32, fov_y: f32) -> f32 {
    distance * (valid_fov(fov_y) * 0.5).tan()
}

/// `fov_y` clamped to [`Orbit::FOV_DEGREES`], or `Camera::FOV_Y` when non-finite/non-positive.
fn valid_fov(fov_y: f32) -> f32 {
    let (low, high) = Orbit::FOV_DEGREES;
    if fov_y.is_finite() && fov_y > 0.0 {
        fov_y.clamp(low.to_radians(), high.to_radians())
    } else {
        Camera::FOV_Y
    }
}

/// `aspect` when it is a positive number, 1 otherwise.
pub fn valid_aspect(aspect: f32) -> f32 {
    if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        1.0
    }
}
