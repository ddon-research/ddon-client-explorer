//! The two-bone limb solve, `uModel::calcIk`, which `uModel::calcBuiltInIK` calls for each
//! joint whose type is 23 to 28 (and 35 to 40, whose axes are not read here).
//!
//! The chain is the joints numbered N, N + 1 and N + 2 (root, middle, end; `mJointTable`), not
//! a walk to the root's children. The end joint's tracks are its target in the model's space:
//! its translation the point the end reaches, its rotation the end's rotation. The root is
//! placed at its rest offset under its parent, whatever its translation track holds.
//!
//! In the root's rest frame the hinge is `h = up × d`, with `d = normalize(mid.offset)` and
//! `up` the joint type's axis. The solve aims the frame (h, −d, d × h) at the target: −d along
//! the line from the target to the root's position `p0`, `D = p0 − T`, and h along the root's
//! animated hinge `w` taken perpendicular to it. When the target lies within the limb's
//! length, the law of cosines gives the angle `A` at the root and `B` at the middle joint;
//! the root turns by −A and the middle joint by π − B, both about the aimed hinge. Otherwise
//! the limb points at the target straight and its end stays at the chain's tip.

use super::{Chain, Error, Reach, Skeleton, Trs, Worlds};
use glam::{Mat3, Quat, Vec3};
use std::f32::consts::PI;

/// The axis `up` of a joint type (`uModel::calcIk`'s three tables of floats indexed by the
/// type − 23, x at 0x1C1C590, y at 0x1C1C540 and z at 0x1C1C4F0), `None` for a type whose
/// solve is not read.
pub(super) fn up(joint_type: u8) -> Option<Vec3> {
    match joint_type {
        23 => Some(Vec3::Z),
        24 => Some(Vec3::NEG_Z),
        25 => Some(Vec3::Y),
        26 => Some(Vec3::NEG_Y),
        27 => Some(Vec3::X),
        28 => Some(Vec3::NEG_X),
        _ => None,
    }
}

/// A limb: its three joints' indices, its root's number and its joint type.
pub(super) struct Limb {
    root: usize,
    mid: usize,
    end: usize,
    root_no: u8,
    joint_type: u8,
    up: Vec3,
}

/// The rest offsets of a limb's joints.
struct Offsets {
    root: Vec3,
    mid: Vec3,
    end: Vec3,
}

impl Limb {
    /// The limb whose root is the joint at `root`.
    pub(super) fn of(skeleton: &Skeleton, root: usize, joint_type: u8) -> Result<Self, Error> {
        let root_no = skeleton.bones.get(root).map_or(0, |bone| bone.no);
        let joint = |step: u16| {
            let missing = u16::from(root_no) + step;
            u8::try_from(missing)
                .ok()
                .and_then(|no| skeleton.index(no))
                .ok_or(Error::IncompleteChain { root_no, missing })
        };
        Ok(Self {
            root,
            mid: joint(1)?,
            end: joint(2)?,
            root_no,
            joint_type,
            up: up(joint_type).ok_or(Error::UnsupportedJointType(joint_type))?,
        })
    }

    fn degenerate(&self, why: &'static str) -> Error {
        Error::DegenerateChain {
            root_no: self.root_no,
            why,
        }
    }

    fn offsets(&self, skeleton: &Skeleton) -> Offsets {
        let offset = |index: usize| {
            skeleton
                .bones
                .get(index)
                .map_or(Vec3::ZERO, |bone| bone.offset)
        };
        Offsets {
            root: offset(self.root),
            mid: offset(self.mid),
            end: offset(self.end),
        }
    }

    /// Solves the limb in `locals`, `worlds` their world transforms under `placement`.
    pub(super) fn solve(
        &self,
        skeleton: &Skeleton,
        locals: &mut [Trs],
        worlds: &Worlds,
        placement: &Trs,
    ) -> Result<Chain, Error> {
        let offsets = self.offsets(skeleton);
        let parent = skeleton.bones.get(self.root).and_then(|bone| bone.parent);
        let (parent_matrix, parent_rotation) = worlds.parent(parent, placement);
        let local = |index: usize| locals.get(index).copied().unwrap_or(Trs::IDENTITY);
        let (root_local, end_local) = (local(self.root), local(self.end));

        let bone = offsets
            .mid
            .try_normalize()
            .ok_or_else(|| self.degenerate("the middle joint's offset is zero"))?;
        let bend_axis = self.up.cross(bone);
        let hinge = bend_axis
            .try_normalize()
            .ok_or_else(|| self.degenerate("the middle joint's offset lies along the axis"))?;
        let z_rest = bone.cross(hinge);
        let p0 = parent_matrix.transform_point3(offsets.root);
        let hinge_now = (parent_rotation * root_local.rotation) * bend_axis;
        let target = placement.matrix().transform_point3(end_local.translation);
        let to_root = p0 - target;
        let dist = to_root.length();
        let y_aim = to_root
            .try_normalize()
            .ok_or_else(|| self.degenerate("the target lies on the root"))?;
        let across = hinge_now.cross(to_root);
        let z_aim = across
            .try_normalize()
            .ok_or_else(|| self.degenerate("the hinge lies along the line to the target"))?;
        let x_aim = to_root.cross(across).normalize();
        let rest = Mat3::from_cols(hinge, -bone, z_rest);
        let aim = Mat3::from_cols(x_aim, y_aim, z_aim);
        let aim_rest = Quat::from_mat3(&(aim * rest.transpose())).normalize();

        let (l1, l2) = (offsets.mid.length(), offsets.end.length());
        if l2 == 0.0 {
            return Err(self.degenerate("the end joint's offset is zero"));
        }
        let (at_root, at_mid, reached) = if l1 + l2 > dist {
            let at_root = ((l1 * l1 - l2 * l2 + dist * dist) / (2.0 * dist * l1)).clamp(-1.0, 1.0);
            let at_mid = ((l1 * l1 + l2 * l2 - dist * dist) / (2.0 * l1 * l2)).clamp(-1.0, 1.0);
            (at_root.acos(), at_mid.acos(), Reach::Reached)
        } else {
            (0.0, PI, Reach::OutOfReach)
        };
        let swing = Quat::from_axis_angle(x_aim, -at_root);
        let w0 = (swing * aim_rest).normalize();
        let w1 = (swing * Quat::from_axis_angle(x_aim, PI - at_mid) * aim_rest).normalize();
        let mid_pos = p0 + w0 * offsets.mid;
        let end_rotation = placement.rotation * end_local.rotation;
        let end_pos = match reached {
            Reach::Reached => target,
            Reach::OutOfReach => mid_pos + w1 * offsets.end,
        };

        let set = |locals: &mut [Trs], index: usize, rotation: Quat, translation: Vec3| {
            if let Some(local) = locals.get_mut(index) {
                local.rotation = rotation.normalize();
                local.translation = translation;
            }
        };
        set(
            locals,
            self.root,
            parent_rotation.inverse() * w0,
            offsets.root,
        );
        set(locals, self.mid, w0.inverse() * w1, offsets.mid);
        let w1_back = w1.inverse();
        set(
            locals,
            self.end,
            w1_back * end_rotation,
            w1_back * (end_pos - mid_pos),
        );
        Ok(Chain {
            root_no: self.root_no,
            joint_type: self.joint_type,
            reached,
            hinge,
            target,
        })
    }
}
