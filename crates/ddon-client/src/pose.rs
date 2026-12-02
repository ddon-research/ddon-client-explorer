//! A model's pose at a frame of a motion: each joint's local and world transform, the model's
//! placement from the motion's root tracks, and the limbs the client solves each frame by
//! two-bone IK.
//!
//! The steps are `uModel::updateMotionParam`'s:
//!
//! 1. **The tracks**, each sampled at the frame as `nMotion::calcMotionKey` takes it
//!    ([`Track::sample`]): translations linear, rotations nlerp along the shorter arc. A frame
//!    lasts `1 / FRAMES_PER_SECOND` seconds at speed 1.
//! 2. **The joints' locals** (`uModel::updateMotionJointParamEx`): a joint's rotation track
//!    gives its rotation, otherwise none; its translation track its translation, otherwise its
//!    rest offset (`mOffset`); its scale track its scale, otherwise 1. A track finds its joint
//!    by number (`mJointTable[jnt_no]`); a track for a number the skeleton lacks is listed in
//!    [`Pose::unmatched`] and drives nothing.
//! 3. **The placement** (`uModel::updateMotionNullParam`): the model's position and rotation
//!    from the root tracks (usage 3 the rotation, usage 4 the translation), as the caller's
//!    [`RootMode`] takes them.
//! 4. **The limbs** (`uModel::calcBuiltInIK`, which calls `uModel::calcIk`): for each joint in
//!    index order whose tracks name a joint type from 23 to 28, the chain of joint numbers N,
//!    N + 1 and N + 2 is solved toward its end joint's translation track ([`Chain`]).
//!
//! No ground pass follows: `uModel::adjustFoot` does nothing for a `uDDOModel`, whose
//! constructor clears `mFootAdjust`, and the waist adjust is 0.
//!
//! The maths is in column form, world = parent · local, and a quaternion rotates `v` as
//! `q v q*`. The client's maths uses row vectors, world = local · parent: the same rotations
//! and quaternions, the products in the reverse order.

mod ik;
mod root;

use crate::model::Joint;
use crate::motion_list::track::{Motion, Track, Usage};
use glam::{Mat4, Quat, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// The motion frames per second at speed 1: `sDDOMain::sDDOMain` sets `sMain::mFps` to 30, and
/// a motion's frame advances by `mSpeed × mDeltaTime`.
pub const FRAMES_PER_SECOND: f32 = 30.0;

/// Why a skeleton or a pose was refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Error {
    /// Two joints with one number: `mJointTable` holds one joint per number.
    #[error("joints {first} and {second} both have the number {no}")]
    DuplicateJoint { no: u8, first: usize, second: usize },
    /// A joint that is its own ancestor.
    #[error("joint {index} is its own ancestor")]
    ParentCycle { index: usize },
    /// A track's joint type whose solve is not read: 1 to 22 (`calcIkFoot*`, `calcIkHand*` and
    /// others), 29 to 34 (`calcIk2`), and from 35 on.
    #[error("joint type {0} has no solve here")]
    UnsupportedJointType(u8),
    /// Two tracks of one joint that name different joint types.
    #[error("joint {no}'s tracks name joint types {first} and {second}")]
    ConflictingJointType { no: u8, first: u8, second: u8 },
    /// A limb whose chain lacks the joint number N + 1 or N + 2.
    #[error("the limb of joint {root_no} has no joint {missing}")]
    IncompleteChain { root_no: u8, missing: u16 },
    /// A limb whose solve has no direction to take.
    #[error("the limb of joint {root_no}: {why}")]
    DegenerateChain { root_no: u8, why: &'static str },
    /// A track that does not read or sample.
    #[error(transparent)]
    Track(#[from] crate::Error),
}

/// A joint's transform: translation, rotation and scale, applied scale first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trs {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Trs {
    /// No move.
    pub const IDENTITY: Self = Self {
        translation: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };

    /// The transform as a matrix.
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }
}

/// How the root tracks move the model (the motion's attr, which the client's caller passes to
/// `uModel::setMotionEx`, not the motion's own).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RootMode {
    /// Attr bit 1: the model stays where it is; only the joints move.
    InPlace,
    /// Attr 0: the model travels by the root tracks' change since the start frame,
    /// `pos = R(N(s)⁻¹) · (T(f) − T(s))` and `rot = N(s)⁻¹ · N(f)` from the origin.
    #[default]
    Travel,
}

/// Whether the motion plays mirrored (attr 0x8100): the root tracks' T.x, N.y and N.z negated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mirror {
    #[default]
    Off,
    On,
}

/// The caller's choices for a pose.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PoseOptions {
    pub root: RootMode,
    /// The frame the motion started at, whose root values the travel is measured from.
    pub start_frame: f32,
    pub mirror: Mirror,
}

/// Whether a limb's end reaches its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// The end lies on the target.
    Reached,
    /// The target lies past the limb's length: the limb points at it straight, its end at the
    /// chain's tip.
    OutOfReach,
}

/// One limb's solve: the chain of joint numbers N, N + 1 and N + 2.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chain {
    /// N, the number of the joint whose tracks name the joint type.
    pub root_no: u8,
    /// The joint type, which picks the axis the hinge is taken from.
    pub joint_type: u8,
    pub reached: Reach,
    /// The axis the middle joint bends about, in the root joint's local space:
    /// `normalize(up × normalize(mid.offset))`.
    pub hinge: Vec3,
    /// The end joint's target: its translation track, placed with the model.
    pub target: Vec3,
}

/// A model's pose at one frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    /// Each joint's local transform, by joint index.
    pub locals: Vec<Trs>,
    /// Each joint's world transform, by joint index: the placement, then its ancestors' locals
    /// and its own.
    pub worlds: Vec<Mat4>,
    /// The model's placement from the root tracks.
    pub placement: Trs,
    /// The joint numbers the motion's joint tracks name and the skeleton lacks, ascending.
    pub unmatched: Vec<u8>,
    /// The limbs solved, by their root joint's index.
    pub chains: Vec<Chain>,
}

/// A joint of a skeleton.
#[derive(Clone, Copy, Debug)]
struct Bone {
    no: u8,
    parent: Option<usize>,
    offset: Vec3,
}

/// A model's joints, checked: one joint per number, and no joint its own ancestor.
#[derive(Clone, Debug)]
pub struct Skeleton {
    bones: Vec<Bone>,
    /// Each joint number's index (`mJointTable`).
    by_no: BTreeMap<u8, usize>,
    /// The joint indices, every parent before its children.
    order: Vec<usize>,
}

impl Skeleton {
    /// The skeleton of a model's joints. A joint's parent is its index into `joints`; one at
    /// or past their count makes it a root.
    pub fn new(joints: &[Joint]) -> Result<Self, Error> {
        let bones: Vec<Bone> = joints
            .iter()
            .map(|joint| Bone {
                no: joint.no,
                parent: Some(usize::from(joint.parent)).filter(|&parent| parent < joints.len()),
                offset: Vec3::from_array(joint.offset),
            })
            .collect();
        let mut by_no = BTreeMap::new();
        for (index, bone) in bones.iter().enumerate() {
            if let Some(first) = by_no.insert(bone.no, index) {
                return Err(Error::DuplicateJoint {
                    no: bone.no,
                    first,
                    second: index,
                });
            }
        }
        let mut depths = Vec::with_capacity(bones.len());
        for (index, bone) in bones.iter().enumerate() {
            let mut depth = 0;
            let mut at = bone.parent;
            while let Some(parent) = at {
                depth += 1;
                if depth > bones.len() {
                    return Err(Error::ParentCycle { index });
                }
                at = bones.get(parent).and_then(|bone| bone.parent);
            }
            depths.push((depth, index));
        }
        depths.sort_unstable();
        Ok(Self {
            bones,
            by_no,
            order: depths.into_iter().map(|(_, index)| index).collect(),
        })
    }

    /// The number of joints.
    pub fn len(&self) -> usize {
        self.bones.len()
    }

    /// Whether the skeleton has no joint.
    pub fn is_empty(&self) -> bool {
        self.bones.is_empty()
    }

    /// The index of the joint numbered `no`.
    pub fn index(&self, no: u8) -> Option<usize> {
        self.by_no.get(&no).copied()
    }

    /// The rest locals: each joint at its offset, unrotated.
    fn rest(&self) -> Vec<Trs> {
        self.bones
            .iter()
            .map(|bone| Trs {
                translation: bone.offset,
                ..Trs::IDENTITY
            })
            .collect()
    }

    /// Each joint's world transform and rotation under `placement`.
    fn worlds(&self, locals: &[Trs], placement: &Trs) -> Worlds {
        let mut worlds = Worlds {
            matrices: vec![Mat4::IDENTITY; self.bones.len()],
            rotations: vec![Quat::IDENTITY; self.bones.len()],
        };
        for &index in &self.order {
            let (Some(bone), Some(local)) = (self.bones.get(index), locals.get(index)) else {
                continue;
            };
            let (matrix, rotation) = worlds.parent(bone.parent, placement);
            worlds.matrices[index] = matrix * local.matrix();
            worlds.rotations[index] = rotation * local.rotation;
        }
        worlds
    }
}

/// The joints' world matrices, and their rotations, the product of their locals' rotations.
struct Worlds {
    matrices: Vec<Mat4>,
    rotations: Vec<Quat>,
}

impl Worlds {
    /// The world matrix and rotation of `parent`, or the placement's for a root joint.
    fn parent(&self, parent: Option<usize>, placement: &Trs) -> (Mat4, Quat) {
        parent
            .and_then(|parent| Some((*self.matrices.get(parent)?, *self.rotations.get(parent)?)))
            .unwrap_or((placement.matrix(), placement.rotation))
    }
}

/// The pose of `skeleton` at `frame` (0-based, fractional) of `motion`.
pub fn evaluate(
    skeleton: &Skeleton,
    motion: &Motion<'_>,
    frame: f32,
    options: &PoseOptions,
) -> Result<Pose, Error> {
    let tracks = motion.tracks()?;
    let mut locals = skeleton.rest();
    let mut types = BTreeMap::<usize, u8>::new();
    let mut unmatched = BTreeSet::new();
    let mut root = root::RootTracks::default();
    for track in &tracks {
        if track.jnt_type != 0 && ik::up(track.jnt_type).is_none() {
            return Err(Error::UnsupportedJointType(track.jnt_type));
        }
        match track.usage {
            Usage::RootRotation => root.rotation = Some(track),
            Usage::RootTranslation => root.translation = Some(track),
            Usage::JointRotation | Usage::JointTranslation | Usage::Scale => {
                let Some(index) = skeleton.index(track.jnt_no) else {
                    unmatched.insert(track.jnt_no);
                    continue;
                };
                joint_type(&mut types, index, track)?;
                if let Some(local) = locals.get_mut(index) {
                    apply(local, track, frame)?;
                }
            }
            Usage::Other(_) => {}
        }
    }
    let placement = root::placement(&root, frame, *options)?;
    let mut chains = Vec::new();
    for (&index, &joint_type) in types.iter().filter(|(_, ty)| **ty != 0) {
        let worlds = skeleton.worlds(&locals, &placement);
        let limb = ik::Limb::of(skeleton, index, joint_type)?;
        chains.push(limb.solve(skeleton, &mut locals, &worlds, &placement)?);
    }
    let worlds = skeleton.worlds(&locals, &placement).matrices;
    Ok(Pose {
        locals,
        worlds,
        placement,
        unmatched: unmatched.into_iter().collect(),
        chains,
    })
}

/// Records the joint type a track names for its joint; two that differ are refused.
fn joint_type(
    types: &mut BTreeMap<usize, u8>,
    index: usize,
    track: &Track<'_>,
) -> Result<(), Error> {
    let known = types.entry(index).or_insert(track.jnt_type);
    match (*known, track.jnt_type) {
        (_, 0) => Ok(()),
        (0, named) => {
            *known = named;
            Ok(())
        }
        (first, second) if first == second => Ok(()),
        (first, second) => Err(Error::ConflictingJointType {
            no: track.jnt_no,
            first,
            second,
        }),
    }
}

/// A joint track's value at `frame`, written into the joint's local.
fn apply(local: &mut Trs, track: &Track<'_>, frame: f32) -> Result<(), Error> {
    let [x, y, z, w] = track.sample(frame)?;
    match track.usage {
        Usage::JointRotation => local.rotation = Quat::from_xyzw(x, y, z, w),
        Usage::JointTranslation => local.translation = Vec3::new(x, y, z),
        Usage::Scale => local.scale = Vec3::new(x, y, z),
        Usage::RootRotation | Usage::RootTranslation | Usage::Other(_) => {}
    }
    Ok(())
}
