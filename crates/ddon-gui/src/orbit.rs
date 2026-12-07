//! The camera the 3D tab looks through: it orbits a target at a distance, and the target pans,
//! flies and zooms toward a point within a box around what is framed, so the view cannot lose
//! it.

use ddon_render::glam::{Vec2, Vec3, Vec4};
use ddon_render::{Bounds, Camera};

/// The camera the 3D tab looks through: it orbits a target at a distance, turned by a yaw
/// about the vertical and a pitch above the horizontal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Orbit {
    /// The point looked at, kept within `limit`.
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
    /// The box the target stays in: the whole mesh's bounds grown by [`Orbit::MARGIN`] of
    /// its radii on each side.
    pub limit: Bounds,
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
    /// The closest and farthest zoom, in framed radii.
    pub const ZOOM: (f32, f32) = (0.05, 50.0);
    /// How far past the framed bounds the target may go, in framed radii.
    pub const MARGIN: f32 = 1.0;

    /// The orbit that frames `bounds` from the direction a fitted camera looks from, in a
    /// square view.
    pub fn framing(bounds: Bounds) -> Self {
        Self::fitting(Framing::whole(bounds))
    }

    /// The orbit that frames `framing`'s framed box from the direction a fitted camera looks
    /// from, in a square view, its target kept within the whole box.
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
        }
    }

    /// Turns the camera by a drag of `dx` and `dy` points: right turns it left about the
    /// target, down raises it.
    pub fn rotate(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * Self::TURN;
        self.pitch = (self.pitch + dy * Self::TURN).clamp(-Self::MAX_PITCH, Self::MAX_PITCH);
    }

    /// Moves the camera `factor` times as far from the target, within [`Self::ZOOM`].
    pub fn zoom(&mut self, factor: f32) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let (near, far) = Self::ZOOM;
        self.distance = (self.distance * factor).clamp(self.radius * near, self.radius * far);
    }

    /// Zooms by `factor` toward the point under `at`, the cursor's place in a view of
    /// `aspect` (x and y from -1 to 1, y up): that point, on the plane through the target
    /// facing the camera, stays under the cursor.
    pub fn zoom_toward(&mut self, factor: f32, at: Vec2, aspect: f32) {
        let before = self.distance;
        let under = self.on_target_plane(at, aspect);
        self.zoom(factor);
        let scale = self.distance / before;
        self.move_target(under + (self.target - under) * scale - self.target);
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
    /// world's vertical, z forward along the view.
    pub fn fly(&mut self, step: Vec3) {
        let forward = (self.target - self.eye()).normalize_or_zero();
        let (right, _) = self.across();
        self.move_target(right * step.x + Vec3::Y * step.y + forward * step.z);
    }

    /// Where the camera is.
    pub fn eye(&self) -> Vec3 {
        let (yaw_sin, yaw_cos) = self.yaw.sin_cos();
        let (pitch_sin, pitch_cos) = self.pitch.sin_cos();
        self.target + Vec3::new(yaw_sin * pitch_cos, pitch_sin, yaw_cos * pitch_cos) * self.distance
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

    /// The view's right and up, unit vectors across it.
    fn across(&self) -> (Vec3, Vec3) {
        let forward = (self.target - self.eye()).normalize_or_zero();
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        (right, right.cross(forward))
    }

    /// Half the view's height on the plane through the target.
    fn half_height(&self) -> f32 {
        self.distance * (Camera::FOV_Y * 0.5).tan()
    }

    /// The point under `at` on the plane through the target facing the camera.
    fn on_target_plane(&self, at: Vec2, aspect: f32) -> Vec3 {
        let (right, up) = self.across();
        let half = self.half_height();
        self.target + right * (at.x * half * valid_aspect(aspect)) + up * (at.y * half)
    }

    /// Moves the target by `step`, kept within the limit; a step that is not finite is
    /// dropped.
    fn move_target(&mut self, step: Vec3) {
        if step.is_finite() {
            self.target = (self.target + step).clamp(self.limit.min, self.limit.max);
        }
    }
}

/// `aspect` when it is a positive number, 1 otherwise.
fn valid_aspect(aspect: f32) -> f32 {
    if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        1.0
    }
}
