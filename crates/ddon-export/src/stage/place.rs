//! A layout record's place as a matrix, and back.
//!
//! `cLayoutSetOm::createUnitOm` places a unit at `mPosition`, turned by `mAngle` in radians in
//! `uCoord`'s order `ORDER_ZXY` (Z applied first) and scaled by `mScale`: the matrix
//! `T(mPosition) · Ry · Rx · Rz · S(mScale)`, column-major.

use ddon_client::stage_layout::set_info::Coord;
use ddon_client::tbl2::types::F32;
use glam::{EulerRot, Mat3, Mat4, Quat, Vec3};

/// How far a translation may lie from a record's position, in centimetres, and still be the
/// record's, where the position's `f32` steps are finer than this.
const POSITION_TOLERANCE: f32 = 1e-3;
/// How many of its `f32` steps a translation may lie from a record's position and still be the
/// record's: an editor that writes a node's place through its parent's matrix, as Blender
/// does, rounds it by a step, and past 16,384 cm a step is coarser than the tolerance.
const POSITION_STEPS: f32 = 4.0;
/// How far an element of two rotations' matrices may lie apart and the two still be one
/// rotation.
const ROTATION_TOLERANCE: f32 = 1e-5;
/// How far a scale may lie from a record's, relative to it, and still be the record's.
const SCALE_TOLERANCE: f32 = 1e-5;

/// The rotation of `mAngle`'s `[x, y, z]`: `Ry · Rx · Rz`.
fn rotation(angle: [f32; 3]) -> Quat {
    let [x, y, z] = angle;
    Quat::from_rotation_y(y) * Quat::from_rotation_x(x) * Quat::from_rotation_z(z)
}

/// A record's place: `T(mPosition) · Ry · Rx · Rz · S(mScale)` (column-major), the angles of
/// `mAngle` in radians.
pub fn placement(coord: &Coord) -> Mat4 {
    Mat4::from_scale_rotation_translation(
        Vec3::from_array(coord.scale.0.map(|value| value.0)),
        rotation(coord.angle.0.map(|angle| angle.0)),
        Vec3::from_array(coord.position.0.map(|value| value.0)),
    )
}

/// Whether `translation` lies past the tolerance from `position` on an axis: the larger of
/// [`POSITION_TOLERANCE`] and [`POSITION_STEPS`] of the position's `f32` steps.
fn moved(translation: Vec3, position: Vec3) -> bool {
    let step = |value: f32| {
        let size = value.abs();
        f32::from_bits(size.to_bits().saturating_add(1)) - size
    };
    translation
        .to_array()
        .into_iter()
        .zip(position.to_array())
        .any(|(to, from)| (to - from).abs() > POSITION_TOLERANCE.max(POSITION_STEPS * step(from)))
}

/// What of a record's place a matrix changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changed {
    /// The position moved past its tolerance.
    pub position: bool,
    /// The rotation turned past its tolerance.
    pub angle: bool,
    /// The scale changed past its tolerance.
    pub scale: bool,
}

impl Changed {
    /// Whether any of the three changed.
    pub const fn any(self) -> bool {
        self.position || self.angle || self.scale
    }
}

/// `coord` placed at `matrix`: each of its position, angle and scale that the matrix changes
/// past its tolerance set from the matrix, the others kept as the record holds them, so a
/// record the matrix does not move keeps its bytes. The angles come back in the order the
/// placement turns them (`Ry · Rx · Rz`).
pub fn place_at(coord: &mut Coord, matrix: &Mat4) -> Changed {
    let (scale, turn, translation) = matrix.to_scale_rotation_translation();
    let position = Vec3::from_array(coord.position.0.map(|value| value.0));
    let kept_scale = Vec3::from_array(coord.scale.0.map(|value| value.0));
    let kept_turn = rotation(coord.angle.0.map(|angle| angle.0));
    let changed = Changed {
        position: moved(translation, position),
        angle: !Mat3::from_quat(turn).abs_diff_eq(Mat3::from_quat(kept_turn), ROTATION_TOLERANCE),
        scale: ((scale - kept_scale).abs() - kept_scale.abs().max(Vec3::ONE) * SCALE_TOLERANCE)
            .max_element()
            > 0.0,
    };
    let floats = |values: Vec3| ddon_client::tbl2::types::Array(values.to_array().map(F32));
    if changed.position {
        coord.position = floats(translation);
    }
    if changed.angle {
        let (y, x, z) = turn.to_euler(EulerRot::YXZ);
        coord.angle = floats(Vec3::new(x, y, z));
    }
    if changed.scale {
        coord.scale = floats(scale);
    }
    changed
}
