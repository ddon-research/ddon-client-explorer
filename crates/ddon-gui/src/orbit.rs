//! The camera the 3D tab looks through: it orbits a target at a distance, turns in place about
//! the eye for first-person look, pans and zooms toward a point, and flies freely with a
//! distance-adaptive speed.

use ddon_render::glam::{Vec2, Vec3, Vec4};
use ddon_render::{Bounds, Camera};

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
}

impl Orbit {
    /// The steepest pitch, short of straight up or down where the view turns over.
    pub const MAX_PITCH: f32 = 1.55;
    /// The radians a drag of one point turns the camera.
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

    /// The orbit that frames `bounds` from the direction a fitted camera looks from, in a
    /// square view.
    pub fn framing(bounds: Bounds) -> Self {
        Self::fitting(Framing::whole(bounds))
    }

    /// The orbit that frames `framing`'s framed box from the direction a fitted camera looks
    /// from, in a square view, its pan limit kept within the whole box.
    pub fn fitting(framing: Framing) -> Self {
        let Framing { framed, whole } = framing;
        let fitted = Camera::fit(framed, 1.0);
        let offset = fitted.eye - fitted.target;
        let distance = offset.length();
        let radius = framed.radius().max(1.0e-3);
        let extent = whole.radius().max(radius);
        let margin = Vec3::splat(extent * Self::MARGIN);
        Self {
            target: fitted.target,
            yaw: offset.x.atan2(offset.z),
            pitch: (offset.y / distance).asin(),
            distance,
            radius,
            extent,
            limit: Bounds {
                min: whole.min - margin,
                max: whole.max + margin,
            },
            fly_speed: Self::DEFAULT_FLY_SPEED,
        }
    }

    /// Turns the camera by a drag of `dx` and `dy` points: right turns it left about the
    /// target, down raises it.
    pub fn rotate(&mut self, dx: f32, dy: f32) {
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        self.yaw -= dx * Self::TURN;
        self.pitch = (self.pitch + dy * Self::TURN).clamp(-Self::MAX_PITCH, Self::MAX_PITCH);
    }

    /// Turns the camera in place about [`Self::eye`] by a drag of `dx` and `dy` points: right
    /// looks right, down looks down, keeping the eye anchored while moving [`Self::target`].
    pub fn look(&mut self, dx: f32, dy: f32) {
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        let eye = self.eye();
        self.yaw -= dx * Self::TURN;
        self.pitch = (self.pitch + dy * Self::TURN).clamp(-Self::MAX_PITCH, Self::MAX_PITCH);
        self.target = eye - self.offset();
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
        Camera {
            eye: self.eye(),
            target: self.target,
            up: Vec3::Y,
            fov_y: Camera::FOV_Y,
            aspect,
            near: (self.distance - reach).max(self.distance * 1.0e-3),
            far: self.distance + reach,
        }
    }

    /// Where `point` lands in the view, in clip space divided out: x and y from -1 to 1
    /// across the view, depth from 0 to 1; `None` behind the camera.
    pub fn project(&self, aspect: f32, point: Vec3) -> Option<Vec3> {
        let clip: Vec4 = self.camera(aspect).view_projection() * point.extend(1.0);
        (clip.w > 0.0).then(|| clip.truncate() / clip.w)
    }

    /// The world-space ray `(origin, unit_direction)` from the camera through `at` (x and y
    /// from -1 to 1, y up) in a view of `aspect` (width over height).
    pub fn ray(&self, at: Vec2, aspect: f32) -> (Vec3, Vec3) {
        let forward = self.forward();
        let (right, up) = self.across();
        let half_y = (Camera::FOV_Y * 0.5).tan();
        let half_x = half_y * valid_aspect(aspect);
        let dir = (forward + right * (at.x * half_x) + up * (at.y * half_y)).normalize_or_zero();
        (self.eye(), dir)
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
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        (right, right.cross(forward))
    }

    /// Half the view's height on the plane through the target.
    fn half_height(&self) -> f32 {
        half_height_at(self.distance)
    }

    /// The point under `at` on the plane at `distance` from the eye facing the camera.
    fn on_target_plane_at(&self, at: Vec2, aspect: f32, distance: f32) -> Vec3 {
        let (right, up) = self.across();
        let half = half_height_at(distance);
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
fn half_height_at(distance: f32) -> f32 {
    distance * (Camera::FOV_Y * 0.5).tan()
}

/// `aspect` when it is a positive number, 1 otherwise.
fn valid_aspect(aspect: f32) -> f32 {
    if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        1.0
    }
}
