//! The bounds of what is drawn and the camera that frames them.

use glam::{Mat4, Vec3};

/// An axis-aligned box in world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl Bounds {
    /// The smallest box holding every finite point; `None` without one.
    pub fn of(points: impl IntoIterator<Item = Vec3>) -> Option<Self> {
        points.into_iter().filter(|point| point.is_finite()).fold(
            None,
            |bounds: Option<Self>, point| {
                Some(match bounds {
                    None => Self {
                        min: point,
                        max: point,
                    },
                    Some(bounds) => Self {
                        min: bounds.min.min(point),
                        max: bounds.max.max(point),
                    },
                })
            },
        )
    }

    /// The box holding both.
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    /// The box's centre.
    pub fn center(self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    /// The radius of the sphere around the centre that holds the box.
    pub fn radius(self) -> f32 {
        (self.max - self.min).length() * 0.5
    }
}

/// A perspective camera looking at a target, with depth from 0 at `near` to 1 at `far`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub eye: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    /// The vertical field of view, in radians.
    pub fov_y: f32,
    /// Width over height.
    pub aspect: f32,
    pub near: f32,
    pub far: f32,
}

impl Camera {
    /// The vertical field of view a fitted camera has: 40 degrees.
    pub const FOV_Y: f32 = 40.0 * std::f32::consts::PI / 180.0;

    /// The direction a fitted camera looks from, towards the target: in front of the model
    /// (+Z, the side a glTF asset faces), a little to its left and above, so its front and one
    /// side show.
    pub const FROM: Vec3 = Vec3::new(0.45, 0.3, 1.0);

    /// The radius a box of no extent is framed at, so a point or an empty scene still has a
    /// camera.
    const MIN_RADIUS: f32 = 1.0e-3;

    /// A camera at [`Self::FROM`] that frames the sphere around `bounds` in an image of
    /// `aspect` (width over height), with a little margin; the near and far planes hold the
    /// sphere.
    pub fn fit(bounds: Bounds, aspect: f32) -> Self {
        let aspect = if aspect.is_finite() && aspect > 0.0 {
            aspect
        } else {
            1.0
        };
        let radius = bounds.radius().max(Self::MIN_RADIUS);
        let half_y = Self::FOV_Y * 0.5;
        // The narrower of the two fields of view frames the sphere.
        let half_x = (half_y.tan() * aspect).atan();
        let half = half_y.min(half_x);
        let margin = 1.05;
        let distance = radius * margin / half.sin();
        let target = bounds.center();
        Self {
            eye: target + Self::FROM.normalize() * distance,
            target,
            up: Vec3::Y,
            fov_y: Self::FOV_Y,
            aspect,
            near: (distance - radius * margin).max(distance * 1.0e-3),
            far: distance + radius * margin,
        }
    }

    /// The world-to-clip transform.
    pub fn view_projection(&self) -> Mat4 {
        let view = glam::camera::rh::view::look_at_mat4(self.eye, self.target, self.up);
        let projection = glam::camera::rh::proj::directx::perspective(
            self.fov_y,
            self.aspect,
            self.near,
            self.far,
        );
        projection * view
    }
}
