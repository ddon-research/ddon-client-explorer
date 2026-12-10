//! Device-free 3D wireframe line-list primitives (`Aabb`, `Obb`, `Sphere`, `Cylinder`,
//! `Capsule`) and overlay collections.

use crate::camera::Bounds;
use glam::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

/// Stride in bytes of one packed wireframe vertex (`position: [f32; 3]`, `color: [f32; 4]`).
pub const WIRE_VERTEX_BYTES: u64 = 4 * (3 + 4);

/// Linear RGBA colour for wireframe overlay lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WireColor {
    /// Linear red channel.
    pub r: f32,
    /// Linear green channel.
    pub g: f32,
    /// Linear blue channel.
    pub b: f32,
    /// Alpha channel (`0.0` transparent to `1.0` opaque).
    pub a: f32,
}

impl WireColor {
    /// Opaque white.
    pub const WHITE: Self = Self::rgb(1.0, 1.0, 1.0);
    /// Opaque black.
    pub const BLACK: Self = Self::rgb(0.0, 0.0, 0.0);
    /// Opaque red.
    pub const RED: Self = Self::rgb(1.0, 0.0, 0.0);
    /// Opaque green.
    pub const GREEN: Self = Self::rgb(0.0, 1.0, 0.0);
    /// Opaque blue.
    pub const BLUE: Self = Self::rgb(0.0, 0.0, 1.0);
    /// Opaque yellow.
    pub const YELLOW: Self = Self::rgb(1.0, 1.0, 0.0);
    /// Opaque cyan.
    pub const CYAN: Self = Self::rgb(0.0, 1.0, 1.0);

    /// Linear RGBA colour from four components.
    #[must_use]
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Opaque linear RGB colour (`a = 1.0`).
    #[must_use]
    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    /// Converts 8-bit sRGB channels and linear alpha into a linear [`WireColor`].
    #[must_use]
    pub fn from_srgba([r, g, b, a]: [u8; 4]) -> Self {
        Self {
            r: srgb_byte_to_linear(r),
            g: srgb_byte_to_linear(g),
            b: srgb_byte_to_linear(b),
            a: f32::from(a) / 255.0,
        }
    }

    /// Returns `[r, g, b, a]`.
    #[must_use]
    pub const fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

impl Default for WireColor {
    fn default() -> Self {
        Self::WHITE
    }
}

impl From<[f32; 4]> for WireColor {
    fn from([r, g, b, a]: [f32; 4]) -> Self {
        Self { r, g, b, a }
    }
}

impl From<WireColor> for [f32; 4] {
    fn from(color: WireColor) -> Self {
        color.to_array()
    }
}

fn srgb_byte_to_linear(byte: u8) -> f32 {
    let s = f32::from(byte) / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// A single 3D line segment in world space with linear RGBA colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WireLine {
    /// Start point in world space.
    pub start: Vec3,
    /// End point in world space.
    pub end: Vec3,
    /// Linear RGBA line colour.
    pub color: WireColor,
}

impl WireLine {
    /// Creates a line segment from `start` to `end` in `color`.
    #[must_use]
    pub const fn new(start: Vec3, end: Vec3, color: WireColor) -> Self {
        Self { start, end, color }
    }
}

/// Whether wireframe overlay lines are depth-tested against scene geometry or drawn on top.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WireDepth {
    /// Depth-test against scene geometry (`GreaterEqual` reversed-Z, no depth write).
    #[default]
    Tested,
    /// Draw over all geometry regardless of depth (`Always`, no depth write).
    Always,
}

/// Parametric 3D wireframe primitive expanded into [`WireLine`] segments.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WireShape {
    /// Axis-aligned bounding box spanning `min` to `max`.
    Aabb {
        /// Minimum corner in world space.
        min: Vec3,
        /// Maximum corner in world space.
        max: Vec3,
    },
    /// Oriented bounding box centred at `center`, with `half_extents` rotated by `rotation`.
    Obb {
        /// Center in world space.
        center: Vec3,
        /// Half-size along each local axis.
        half_extents: Vec3,
        /// Orientation quaternion.
        rotation: Quat,
    },
    /// Three orthogonal great circles centred at `center` with `radius`.
    Sphere {
        /// Center in world space.
        center: Vec3,
        /// Sphere radius.
        radius: f32,
    },
    /// Y-aligned cylinder with two end rings and four vertical struts.
    Cylinder {
        /// Center in world space.
        center: Vec3,
        /// Cylinder radius.
        radius: f32,
        /// Half-height along the Y axis.
        half_height: f32,
    },
    /// Y-aligned capsule with two shaft rings, four struts, and four hemisphere arcs.
    Capsule {
        /// Center in world space.
        center: Vec3,
        /// Hemisphere and shaft radius.
        radius: f32,
        /// Half-height of the cylindrical shaft along the Y axis.
        half_height: f32,
    },
}

impl WireShape {
    /// Default circle subdivision segment count for curved shapes.
    pub const DEFAULT_SEGMENTS: usize = 24;

    /// Generates line segments for `self` in `color` using [`Self::DEFAULT_SEGMENTS`].
    #[must_use]
    pub fn lines(&self, color: WireColor) -> Vec<WireLine> {
        self.lines_with_segments(color, Self::DEFAULT_SEGMENTS)
    }

    /// Generates line segments for `self` in `color` with `segments` subdivisions per ring.
    #[must_use]
    pub fn lines_with_segments(&self, color: WireColor, segments: usize) -> Vec<WireLine> {
        let mut out = Vec::new();
        self.push_lines_with_segments(color, segments, &mut out);
        out
    }

    /// Appends line segments for `self` in `color` using [`Self::DEFAULT_SEGMENTS`] to `out`.
    pub fn push_lines(&self, color: WireColor, out: &mut Vec<WireLine>) {
        self.push_lines_with_segments(color, Self::DEFAULT_SEGMENTS, out);
    }

    /// Appends line segments for `self` in `color` with `segments` subdivisions per ring to `out`.
    pub fn push_lines_with_segments(
        &self,
        color: WireColor,
        segments: usize,
        out: &mut Vec<WireLine>,
    ) {
        match *self {
            Self::Aabb { min, max } if min.is_finite() && max.is_finite() => {
                push_box(
                    (min + max) * 0.5,
                    (max - min) * 0.5,
                    Quat::IDENTITY,
                    color,
                    out,
                );
            }
            Self::Obb {
                center,
                half_extents,
                rotation,
            } if center.is_finite() && half_extents.is_finite() && rotation.is_finite() => {
                let rot = rotation.normalize();
                if rot.is_finite() {
                    push_box(center, half_extents, rot, color, out);
                }
            }
            Self::Sphere { center, radius }
                if center.is_finite() && radius.is_finite() && radius > 0.0 =>
            {
                let segs = segments.max(3);
                push_ring(center, Vec3::X * radius, Vec3::Y * radius, segs, color, out);
                push_ring(center, Vec3::X * radius, Vec3::Z * radius, segs, color, out);
                push_ring(center, Vec3::Y * radius, Vec3::Z * radius, segs, color, out);
            }
            Self::Cylinder {
                center,
                radius,
                half_height,
            } if center.is_finite()
                && radius.is_finite()
                && half_height.is_finite()
                && radius > 0.0
                && half_height >= 0.0 =>
            {
                push_cylinder(center, radius, half_height, segments.max(3), color, out);
            }
            Self::Capsule {
                center,
                radius,
                half_height,
            } if center.is_finite()
                && radius.is_finite()
                && half_height.is_finite()
                && radius > 0.0
                && half_height >= 0.0 =>
            {
                push_capsule(center, radius, half_height, segments.max(4), color, out);
            }
            _ => {}
        }
    }
}

fn push_box(center: Vec3, half: Vec3, rotation: Quat, color: WireColor, out: &mut Vec<WireLine>) {
    const EDGES: [(usize, usize); 12] = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 0),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 4),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    let corners = [
        Vec3::new(-half.x, -half.y, -half.z),
        Vec3::new(half.x, -half.y, -half.z),
        Vec3::new(half.x, half.y, -half.z),
        Vec3::new(-half.x, half.y, -half.z),
        Vec3::new(-half.x, -half.y, half.z),
        Vec3::new(half.x, -half.y, half.z),
        Vec3::new(half.x, half.y, half.z),
        Vec3::new(-half.x, half.y, half.z),
    ]
    .map(|offset| center + rotation * offset);
    for (a, b) in EDGES {
        out.push(WireLine::new(corners[a], corners[b], color));
    }
}

fn push_ring(
    center: Vec3,
    axis_a: Vec3,
    axis_b: Vec3,
    segments: usize,
    color: WireColor,
    out: &mut Vec<WireLine>,
) {
    push_arc(center, axis_a, axis_b, 0.0, TAU, segments, color, out);
}

#[expect(
    clippy::too_many_arguments,
    reason = "internal arc helper spans start/end angle over two orthogonal axes"
)]
fn push_arc(
    center: Vec3,
    axis_a: Vec3,
    axis_b: Vec3,
    start_angle: f32,
    sweep: f32,
    segments: usize,
    color: WireColor,
    out: &mut Vec<WireLine>,
) {
    if segments == 0 {
        return;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "segment count for wireframe rings is far below 2^24"
    )]
    let denom = segments as f32;
    let point = |idx: usize| -> Vec3 {
        #[expect(
            clippy::cast_precision_loss,
            reason = "segment index for wireframe rings is far below 2^24"
        )]
        let angle = start_angle + sweep * (idx as f32 / denom);
        let (sin, cos) = angle.sin_cos();
        center + axis_a * cos + axis_b * sin
    };
    let mut prev = point(0);
    for idx in 1..=segments {
        let next = point(idx);
        out.push(WireLine::new(prev, next, color));
        prev = next;
    }
}

fn push_cylinder(
    center: Vec3,
    radius: f32,
    half_height: f32,
    segments: usize,
    color: WireColor,
    out: &mut Vec<WireLine>,
) {
    let top = center + Vec3::Y * half_height;
    let bottom = center - Vec3::Y * half_height;
    push_ring(
        top,
        Vec3::X * radius,
        Vec3::Z * radius,
        segments,
        color,
        out,
    );
    push_ring(
        bottom,
        Vec3::X * radius,
        Vec3::Z * radius,
        segments,
        color,
        out,
    );
    push_shaft_struts(center, radius, half_height, color, out);
}

fn push_capsule(
    center: Vec3,
    radius: f32,
    half_height: f32,
    segments: usize,
    color: WireColor,
    out: &mut Vec<WireLine>,
) {
    let top = center + Vec3::Y * half_height;
    let bottom = center - Vec3::Y * half_height;
    push_ring(
        top,
        Vec3::X * radius,
        Vec3::Z * radius,
        segments,
        color,
        out,
    );
    push_ring(
        bottom,
        Vec3::X * radius,
        Vec3::Z * radius,
        segments,
        color,
        out,
    );
    if half_height > 0.0 {
        push_shaft_struts(center, radius, half_height, color, out);
    }
    let half_segs = (segments / 2).max(2);
    push_arc(
        top,
        Vec3::X * radius,
        Vec3::Y * radius,
        0.0,
        PI,
        half_segs,
        color,
        out,
    );
    push_arc(
        top,
        Vec3::Z * radius,
        Vec3::Y * radius,
        0.0,
        PI,
        half_segs,
        color,
        out,
    );
    push_arc(
        bottom,
        Vec3::X * radius,
        Vec3::Y * radius,
        PI,
        PI,
        half_segs,
        color,
        out,
    );
    push_arc(
        bottom,
        Vec3::Z * radius,
        Vec3::Y * radius,
        PI,
        PI,
        half_segs,
        color,
        out,
    );
}

fn push_shaft_struts(
    center: Vec3,
    radius: f32,
    half_height: f32,
    color: WireColor,
    out: &mut Vec<WireLine>,
) {
    for dir in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
        let radial = dir * radius;
        let top = center + radial + Vec3::Y * half_height;
        let bottom = center + radial - Vec3::Y * half_height;
        out.push(WireLine::new(bottom, top, color));
    }
}

/// CPU-side collection of 3D wireframe lines and depth mode for overlay rendering.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WireOverlay {
    /// Line segments in world space.
    pub lines: Vec<WireLine>,
    /// Depth testing mode against scene geometry.
    pub depth: WireDepth,
}

impl WireOverlay {
    /// Creates an empty wireframe overlay with [`WireDepth::Tested`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            lines: Vec::new(),
            depth: WireDepth::Tested,
        }
    }

    /// Creates an empty wireframe overlay with `depth`.
    #[must_use]
    pub const fn with_depth(depth: WireDepth) -> Self {
        Self {
            lines: Vec::new(),
            depth,
        }
    }

    /// Appends a single line segment.
    pub fn push_line(&mut self, line: WireLine) {
        self.lines.push(line);
    }

    /// Appends line segments generated from `shape` in `color`.
    pub fn push_shape(&mut self, shape: WireShape, color: WireColor) {
        shape.push_lines(color, &mut self.lines);
    }

    /// Appends line segments generated from `shape` in `color` with `segments` subdivisions.
    pub fn push_shape_with_segments(
        &mut self,
        shape: WireShape,
        color: WireColor,
        segments: usize,
    ) {
        shape.push_lines_with_segments(color, segments, &mut self.lines);
    }

    /// Appends an iterator of [`WireLine`] segments.
    pub fn push_lines(&mut self, lines: impl IntoIterator<Item = WireLine>) {
        self.lines.extend(lines);
    }

    /// Removes all line segments while keeping capacity.
    pub fn clear(&mut self) {
        self.lines.clear();
    }

    /// Number of line segments.
    #[must_use]
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// Whether there are no line segments.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Axis-aligned bounds holding every finite endpoint; `None` when empty.
    #[must_use]
    pub fn bounds(&self) -> Option<Bounds> {
        Bounds::of(self.lines.iter().flat_map(|line| [line.start, line.end]))
    }

    /// Packs every line segment into a vertex byte buffer (`28` bytes per endpoint, `2`
    /// endpoints per line) for a `LineList` vertex buffer.
    #[must_use]
    pub fn pack_vertices(&self) -> Vec<u8> {
        let vertex_bytes = usize::try_from(WIRE_VERTEX_BYTES).unwrap_or(28);
        let mut bytes = Vec::with_capacity(self.lines.len() * 2 * vertex_bytes);
        for line in &self.lines {
            let color = line.color.to_array();
            for point in [line.start, line.end] {
                for value in [
                    point.x, point.y, point.z, color[0], color[1], color[2], color[3],
                ] {
                    bytes.extend_from_slice(&value.to_le_bytes());
                }
            }
        }
        bytes
    }
}
