//! The bounds of what is drawn and the camera that frames them.

use glam::{Mat3, Mat4, Vec3, Vec4};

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

    /// The tight axis-aligned box holding `self` after transforming by `matrix`.
    #[must_use]
    pub fn transformed(self, matrix: Mat4) -> Self {
        let center = (self.min + self.max) * 0.5;
        let half = (self.max - self.min) * 0.5;
        let world_center = matrix.transform_point3(center);
        let abs_mat = Mat3::from_cols(
            matrix.x_axis.truncate().abs(),
            matrix.y_axis.truncate().abs(),
            matrix.z_axis.truncate().abs(),
        );
        let world_half = abs_mat * half;
        let min = world_center - world_half;
        let max = world_center + world_half;
        if min.is_finite() && max.is_finite() {
            Self { min, max }
        } else {
            self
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

/// Six half-space planes `(nx, ny, nz, d)` extracted from a reversed-Z `[0, 1]` depth
/// view-projection matrix (`dot(n, p) + d >= 0` inside the frustum).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frustum {
    planes: [Vec4; 6],
}

impl Frustum {
    /// Extracts the six Gribb-Hartmann frustum planes for DirectX/wgpu clip space (`x, y in [-w, w]`,
    /// reversed-Z `z in [0, w]`).
    #[must_use]
    pub fn from_view_projection(vp: Mat4) -> Self {
        let r0 = vp.row(0);
        let r1 = vp.row(1);
        let r2 = vp.row(2);
        let r3 = vp.row(3);
        Self {
            planes: [
                r3 + r0, // left: x >= -w
                r3 - r0, // right: x <= w
                r3 + r1, // bottom: y >= -w
                r3 - r1, // top: y <= w
                r2,      // far (reversed-Z): z >= 0
                r3 - r2, // near (reversed-Z): z <= w
            ],
        }
    }

    /// The six plane equations `(nx, ny, nz, d)`.
    #[must_use]
    pub const fn planes(&self) -> [Vec4; 6] {
        self.planes
    }

    /// Whether `bounds` intersects or lies inside the frustum; non-finite bounds are kept.
    #[must_use]
    pub fn intersects_bounds(&self, bounds: Bounds) -> bool {
        if !bounds.min.is_finite() || !bounds.max.is_finite() {
            return true;
        }
        for plane in self.planes {
            let px = if plane.x >= 0.0 {
                bounds.max.x
            } else {
                bounds.min.x
            };
            let py = if plane.y >= 0.0 {
                bounds.max.y
            } else {
                bounds.min.y
            };
            let pz = if plane.z >= 0.0 {
                bounds.max.z
            } else {
                bounds.min.z
            };
            if plane.x * px + plane.y * py + plane.z * pz + plane.w < 0.0 {
                return false;
            }
        }
        true
    }
}

/// How a [`Camera`] projects world coordinates into clip space, with reversed depth from `1.0`
/// at `near` to `0.0` at `far` (or infinity for perspective).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Projection {
    /// Perspective projection with foreshortening.
    #[default]
    Perspective,
    /// Orthographic (parallel) projection, sized by `fov_y` at `(eye - target).length()`.
    Orthographic,
}

/// A camera looking at a target, with reversed depth from `1` at `near` toward `0` at `far`.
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
    /// Perspective or orthographic projection.
    pub projection: Projection,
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

    /// A perspective camera at [`Self::FROM`] that frames the sphere around `bounds` in an image
    /// of `aspect` (width over height), with a little margin; the near and far planes hold the
    /// sphere.
    pub fn fit(bounds: Bounds, aspect: f32) -> Self {
        Self::fit_with(bounds, aspect, Self::FOV_Y, Projection::Perspective)
    }

    /// A camera at [`Self::FROM`] that frames the sphere around `bounds` in an image of `aspect`
    /// (width over height) under `fov_y` and `projection`, with a little margin.
    pub fn fit_with(bounds: Bounds, aspect: f32, fov_y: f32, projection: Projection) -> Self {
        let aspect = valid_aspect(aspect);
        let fov_y = valid_fov(fov_y);
        let radius = bounds.radius().max(Self::MIN_RADIUS);
        let half_y = fov_y * 0.5;
        let margin = 1.05;
        let distance = match projection {
            Projection::Perspective => {
                // The narrower of the two fields of view frames the sphere.
                let half = if aspect < 1.0 {
                    half_y.min((half_y.tan() * aspect).atan())
                } else {
                    half_y
                };
                radius * margin / half.sin()
            }
            Projection::Orthographic => (radius * margin / aspect.min(1.0)) / half_y.tan(),
        };
        let target = bounds.center();
        Self {
            eye: target + Self::FROM.normalize() * distance,
            target,
            up: Vec3::Y,
            fov_y,
            aspect,
            near: (distance - radius * margin).max(distance * 1.0e-3),
            far: distance + radius * margin,
            projection,
        }
    }

    /// The world-to-view transform.
    #[must_use]
    pub fn view_matrix(&self) -> Mat4 {
        glam::camera::rh::view::look_at_mat4(self.eye, self.target, self.up)
    }

    /// The view-to-clip projection transform, using reversed-Z (`near` at 1.0, `far` or infinity at 0.0).
    #[must_use]
    pub fn projection_matrix(&self) -> Mat4 {
        let aspect = valid_aspect(self.aspect);
        let fov_y = valid_fov(self.fov_y);
        let near = if self.near.is_finite() && self.near > 0.0 {
            self.near
        } else {
            1.0e-4
        };
        let far = if self.far.is_finite() && self.far > near {
            self.far
        } else {
            near + 1.0
        };
        match self.projection {
            Projection::Perspective => {
                glam::camera::rh::proj::directx::perspective_infinite_reverse(fov_y, aspect, near)
            }
            Projection::Orthographic => {
                let distance = (self.eye - self.target).length().max(Self::MIN_RADIUS);
                let half_y = distance * (fov_y * 0.5).tan();
                let half_x = half_y * aspect;
                // Swapping near and far maps `near` to 1.0 and `far` to 0.0.
                glam::camera::rh::proj::directx::orthographic(
                    -half_x, half_x, -half_y, half_y, far, near,
                )
            }
        }
    }

    /// The world-to-clip transform, using reversed-Z (`near` at 1.0, `far` or infinity at 0.0).
    pub fn view_projection(&self) -> Mat4 {
        self.projection_matrix() * self.view_matrix()
    }
}

fn valid_aspect(aspect: f32) -> f32 {
    if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        1.0
    }
}

fn valid_fov(fov_y: f32) -> f32 {
    const MIN_FOV: f32 = 1.0 * std::f32::consts::PI / 180.0;
    const MAX_FOV: f32 = 179.0 * std::f32::consts::PI / 180.0;
    if fov_y.is_finite() && fov_y > 0.0 {
        fov_y.clamp(MIN_FOV, MAX_FOV)
    } else {
        Camera::FOV_Y
    }
}
