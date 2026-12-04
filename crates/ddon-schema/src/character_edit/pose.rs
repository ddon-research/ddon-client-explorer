//! A skeleton posed by a character's edit: each joint's world matrix as `uModel::updateJointWorldMatrix`
//! (0xf478e0) computes it, the parent's world matrix times the joint's local one, then adjusted
//! by the joint's constraints, before its children's.
//!
//! - A body constraint ([`body`](super::body)) adjusted by `cpCharacterEdit::adjustBody`
//!   (0x45bf70) sets the joint's axes to their directions at the constraint's scale, and its
//!   position to the parent's world matrix times its local translation with the components the
//!   constraint's `mTransFlag` names replaced by the constraint's.
//! - Joint 0's, adjusted by `cpCharacterEdit::adjustCOG` (0x45b390), sets its position to its
//!   local translation times the constraint's, in the model's space (here the scene's).
//! - Joint 152's, adjusted by `cpCharacterEdit::adjustWeaponNull` (0x45b4b0), sets its axes to
//!   their directions and its position to the parent's position plus the parent's axes'
//!   directions times its local translation times the height scale.
//! - A face constraint ([`face`](super::face)) adjusted by `cpCharacterEdit::adjustFacial`
//!   (0x45cc00) sets the joint's axes to those of the parent's world matrix times the posed
//!   rotation at the posed scale times `mHeadScale`, and its position to the parent's world
//!   matrix times the posed translation; for joint 106 the scale also times the neck
//!   constraint's, the translation's X and Z plus the neck's and its Y the neck's.
//!
//! Joint 106 has a body and a face constraint, and the face's is the one its pose shows
//! (inferred: `adjustFacial` folds the neck constraint into joint 106's pose, which it would not
//! need were `adjustBody` to run after it).

use super::body::{Adjust, BodyConstraint, BodyEdit};
use super::face::{FaceConstraint, FaceEdit, NECK_JOINT};
use glam::{Mat4, Vec3, Vec4};
use std::collections::BTreeMap;

/// A joint of the skeleton: its number, its parent's and its local matrix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkeletonJoint {
    pub no: u8,
    pub parent: Option<u8>,
    pub local: Mat4,
}

/// The edits a character's skeleton is posed by.
#[derive(Clone, Copy, Debug)]
pub struct CharacterPose<'a> {
    pub body: &'a BodyEdit,
    pub face: &'a FaceEdit,
}

impl CharacterPose<'_> {
    /// Each joint's local matrix posed, in `joints`' order, which has each parent before its
    /// children (a parent not before its child counts as the scene's origin).
    pub fn pose(&self, joints: &[SkeletonJoint]) -> Vec<Mat4> {
        let present: Vec<u8> = joints.iter().map(|joint| joint.no).collect();
        let mut worlds: BTreeMap<u8, Mat4> = BTreeMap::new();
        joints
            .iter()
            .map(|joint| {
                let parent = joint
                    .parent
                    .and_then(|parent| worlds.get(&parent))
                    .copied()
                    .unwrap_or(Mat4::IDENTITY);
                let world = self.world(joint, parent, &present);
                worlds.insert(joint.no, world);
                parent.inverse() * world
            })
            .collect()
    }

    /// The joint's world matrix under `parent`'s, adjusted.
    fn world(&self, joint: &SkeletonJoint, parent: Mat4, present: &[u8]) -> Mat4 {
        let world = parent * joint.local;
        if let Some(face) = self.face.joints().get(&joint.no) {
            return self.facial(joint, parent, face);
        }
        let Some(constraint) = self.body.joints().get(&joint.no) else {
            return world;
        };
        let constraint = match constraint.requires {
            Some(required) if !present.contains(&required) => &BodyConstraint::UNSET,
            _ => constraint,
        };
        let (_, _, translation) = joint.local.to_scale_rotation_translation();
        match constraint.adjust {
            Adjust::Cog => with_position(world, translation * constraint.translation),
            Adjust::Body => with_position(
                scaled_axes(world, constraint.scale),
                parent.transform_point3(constraint.translation_of(translation)),
            ),
            Adjust::WeaponNull => with_position(
                scaled_axes(world, Vec3::ONE),
                scaled_axes(parent, Vec3::ONE)
                    .transform_point3(translation * constraint.translation),
            ),
        }
    }

    /// `adjustFacial`'s world matrix.
    fn facial(&self, joint: &SkeletonJoint, parent: Mat4, face: &FaceConstraint) -> Mat4 {
        let posed = face.transform(joint.local);
        let mut scale = posed.scale * self.body.head_scale();
        let mut translation = posed.translation;
        if joint.no == NECK_JOINT {
            let neck = self.body.neck();
            scale *= neck.scale;
            translation.x += neck.translation.x;
            translation.y = neck.translation.y;
            translation.z += neck.translation.z;
        }
        let turned = parent * Mat4::from_quat(posed.rotation);
        with_position(
            scaled_axes(turned, scale),
            parent.transform_point3(translation),
        )
    }
}

/// `matrix` with each axis at its direction times `scale`'s component.
fn scaled_axes(matrix: Mat4, scale: Vec3) -> Mat4 {
    let axis =
        |column: Vec4, scale: f32| (column.truncate().normalize_or_zero() * scale).extend(0.0);
    Mat4::from_cols(
        axis(matrix.x_axis, scale.x),
        axis(matrix.y_axis, scale.y),
        axis(matrix.z_axis, scale.z),
        matrix.w_axis,
    )
}

/// `matrix` at `position`.
const fn with_position(matrix: Mat4, position: Vec3) -> Mat4 {
    Mat4::from_cols(
        matrix.x_axis,
        matrix.y_axis,
        matrix.z_axis,
        Vec4::new(position.x, position.y, position.z, 1.0),
    )
}
