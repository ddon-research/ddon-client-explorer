//! A motion on a model's joints, frame by frame: each joint's local transform and the model's
//! placement as the pose evaluator gives them, and each track's value as those transforms
//! give it back.
//!
//! A joint's track value is its local rotation, translation or scale, but for a limb's end,
//! whose rotation and translation tracks are targets in the model's space: there the value is
//! the end's transform in the model's space, the product of its ancestors' locals and its own.
//! The root tracks' values come from the placement: with the root values `T(0)` and `N(0)` at
//! the start frame, `T = T(0) + N(0) · position` and `N = N(0) · rotation`.

use super::sidecar::{ChainMap, JointMap, RootChoice, TrsMap};
use ddon_client::model::Joint;
use ddon_client::motion_list::track::{Motion, Track, Usage};
use ddon_client::pose::{self, Mirror, PoseOptions, RootMode, Skeleton, Trs};
use glam::{Quat, Vec3};
use std::collections::BTreeSet;

/// A model's joints: the skeleton the pose evaluator takes, and each joint's parent and rest
/// transform as the document holds them.
pub(super) struct Rig {
    skeleton: Skeleton,
    parents: Vec<Option<usize>>,
    rests: Vec<Trs>,
}

impl Rig {
    /// The rig of `joints`; a skeleton the evaluator refuses is refused with its reason.
    pub(super) fn new(joints: &[JointMap]) -> Result<Self, String> {
        let model_joints: Vec<Joint> = joints
            .iter()
            .map(|joint| Joint {
                no: joint.no,
                parent: joint
                    .parent
                    .and_then(|parent| u8::try_from(parent).ok())
                    .unwrap_or(u8::MAX),
                symmetry: joint.no,
                reserved: 0,
                radius: 0.0,
                length: 0.0,
                offset: joint.offset,
                local: [0.0; 16],
                inverse: [0.0; 16],
            })
            .collect();
        let skeleton = Skeleton::new(&model_joints).map_err(|error| error.to_string())?;
        Ok(Self {
            skeleton,
            parents: joints.iter().map(|joint| joint.parent).collect(),
            rests: joints.iter().map(|joint| trs(&joint.rest)).collect(),
        })
    }

    /// The index of the joint numbered `no`.
    pub(super) fn index(&self, no: u8) -> Option<usize> {
        self.skeleton.index(no)
    }

    /// The transform of joint `index` in the model's space under `locals`: its rotation and
    /// its position.
    fn model_space(&self, locals: &[Trs], index: usize) -> (Quat, Vec3) {
        let mut path = vec![index];
        let mut at = self.parents.get(index).copied().flatten();
        while let Some(parent) = at {
            if path.len() > self.parents.len() {
                break;
            }
            path.push(parent);
            at = self.parents.get(parent).copied().flatten();
        }
        let mut rotation = Quat::IDENTITY;
        let mut matrix = glam::Mat4::IDENTITY;
        for &joint in path.iter().rev() {
            let local = locals.get(joint).copied().unwrap_or(Trs::IDENTITY);
            rotation *= local.rotation;
            matrix *= local.matrix();
        }
        (rotation, matrix.w_axis.truncate())
    }
}

/// A [`TrsMap`] as a transform.
pub(super) fn trs(map: &TrsMap) -> Trs {
    Trs {
        translation: Vec3::from_array(map.translation),
        rotation: Quat::from_array(map.rotation),
        scale: Vec3::from_array(map.scale),
    }
}

/// One frame: each joint's local and the placement.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Frame {
    pub(super) locals: Vec<Trs>,
    pub(super) placement: Trs,
}

/// A limb by its joints' indices.
#[derive(Clone, Copy, Debug)]
pub(super) struct Limb {
    pub(super) end: usize,
    pub(super) map: ChainMap,
}

/// A motion baked on a rig: the joints its frames move, and each frame.
#[derive(Debug)]
pub(super) struct Baked {
    /// The joints a track or a limb moves, ascending.
    pub(super) animated: Vec<usize>,
    /// The joints a scale track moves, ascending.
    pub(super) scaled: Vec<usize>,
    pub(super) limbs: Vec<Limb>,
    /// The frames 0 to `frame_num − 1`, at least one.
    pub(super) frames: Vec<Frame>,
    /// The joint numbers the joint tracks name and the rig lacks, ascending.
    pub(super) unmatched: Vec<u8>,
    /// The root values at the start frame.
    pub(super) seed: Seed,
}

/// The root tracks' values at the start frame.
#[derive(Clone, Copy, Debug)]
pub(super) struct Seed {
    translation: Vec3,
    rotation: Quat,
}

/// The pose evaluator's options for `root`.
fn options(root: RootChoice) -> PoseOptions {
    PoseOptions {
        root: match root {
            RootChoice::Travel => RootMode::Travel,
            RootChoice::InPlace => RootMode::InPlace,
        },
        start_frame: 0.0,
        mirror: Mirror::Off,
    }
}

/// The frames a motion of `frame_num` frames is written at: 0 to `frame_num − 1`, at least one.
pub(super) fn frame_count(frame_num: u32) -> u32 {
    frame_num.max(1)
}

/// `motion` baked on `rig`, every frame's pose evaluated.
pub(super) fn bake(rig: &Rig, motion: &Motion<'_>, root: RootChoice) -> Result<Baked, String> {
    let tracks = motion.tracks().map_err(|error| error.to_string())?;
    let mut animated = BTreeSet::new();
    let mut scaled = BTreeSet::new();
    for track in &tracks {
        if let Some(index) = joint_track(track).and_then(|no| rig.index(no)) {
            animated.insert(index);
            if track.usage == Usage::Scale {
                scaled.insert(index);
            }
        }
    }
    let options = options(root);
    let mut frames = Vec::new();
    let mut limbs = Vec::new();
    let mut unmatched = Vec::new();
    for frame in 0..frame_count(motion.frame_num) {
        let at = frame_value(frame);
        let pose = pose::evaluate(&rig.skeleton, motion, at, &options)
            .map_err(|error| error.to_string())?;
        if frame == 0 {
            unmatched.clone_from(&pose.unmatched);
            for chain in &pose.chains {
                let indices = [0u8, 1, 2]
                    .map(|step| chain.root_no.checked_add(step).and_then(|no| rig.index(no)));
                if let [Some(root), Some(mid), Some(end)] = indices {
                    animated.extend([root, mid, end]);
                    limbs.push(Limb {
                        end,
                        map: ChainMap {
                            root_no: chain.root_no,
                            mid_no: chain.root_no.saturating_add(1),
                            end_no: chain.root_no.saturating_add(2),
                            joint_type: chain.joint_type,
                        },
                    });
                }
            }
        }
        let locals = rig
            .rests
            .iter()
            .enumerate()
            .map(|(index, rest)| {
                if animated.contains(&index) {
                    pose.locals.get(index).copied().unwrap_or(*rest)
                } else {
                    *rest
                }
            })
            .collect();
        frames.push(Frame {
            locals,
            placement: pose.placement,
        });
    }
    Ok(Baked {
        animated: animated.into_iter().collect(),
        scaled: scaled.into_iter().collect(),
        limbs,
        frames,
        unmatched,
        seed: seed(&tracks)?,
    })
}

/// The root values at the start frame, 0.
fn seed(tracks: &[Track<'_>]) -> Result<Seed, String> {
    let mut seed = Seed {
        translation: Vec3::ZERO,
        rotation: Quat::IDENTITY,
    };
    for track in tracks {
        let [x, y, z, w] = match track.usage {
            Usage::RootRotation | Usage::RootTranslation => {
                track.sample(0.0).map_err(|error| error.to_string())?
            }
            _ => continue,
        };
        if track.usage == Usage::RootRotation {
            seed.rotation = Quat::from_xyzw(x, y, z, w);
        } else {
            seed.translation = Vec3::new(x, y, z);
        }
    }
    Ok(seed)
}

/// A frame number as the evaluator takes it.
pub(crate) fn frame_value(frame: u32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a frame number is far below 2^24, which f32 holds exactly"
    )]
    let at = frame as f32;
    at
}

/// The joint number a joint track (usage 0, 1 or 2) names.
pub(super) fn joint_track(track: &Track<'_>) -> Option<u8> {
    matches!(
        track.usage,
        Usage::JointRotation | Usage::JointTranslation | Usage::Scale
    )
    .then_some(track.jnt_no)
}

/// Where a track's value comes from in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    /// The joint's local rotation, translation or scale.
    Local(usize),
    /// A limb end's transform in the model's space.
    Target(usize),
    /// The placement, through the root values at the start frame.
    Root,
    /// Nothing the document holds: the track is kept as it is.
    Unheld,
}

/// The role of `track` in `baked`, `root` how the document holds the root tracks.
pub(super) fn role(rig: &Rig, baked: &Baked, track: &Track<'_>, root: RootChoice) -> Role {
    match track.usage {
        Usage::RootRotation | Usage::RootTranslation => match root {
            RootChoice::Travel => Role::Root,
            RootChoice::InPlace => Role::Unheld,
        },
        Usage::JointRotation | Usage::JointTranslation | Usage::Scale => {
            let Some(index) = rig.index(track.jnt_no) else {
                return Role::Unheld;
            };
            let end = baked.limbs.iter().any(|limb| limb.end == index);
            if end && track.usage != Usage::Scale {
                Role::Target(index)
            } else {
                Role::Local(index)
            }
        }
        Usage::Other(_) => Role::Unheld,
    }
}

/// Whether `track` turns a limb's first or middle joint. The pose solves the limb to its end's
/// target, so that joint's rotation in a frame carries the target tracks' steps as well as the
/// track's own.
pub(super) fn solved(rig: &Rig, baked: &Baked, track: &Track<'_>) -> bool {
    track.usage == Usage::JointRotation
        && baked.limbs.iter().any(|limb| {
            [limb.map.root_no, limb.map.mid_no].contains(&track.jnt_no)
                && rig.index(track.jnt_no).is_some()
        })
}

/// The value of a track of `usage` and `role` in `frame`; `None` for [`Role::Unheld`].
pub(super) fn value(
    rig: &Rig,
    frame: &Frame,
    seed: &Seed,
    role: Role,
    usage: Usage,
) -> Option<[f32; 4]> {
    let rotation = |q: Quat| Some(q.normalize().to_array());
    let vector = |v: Vec3| Some([v.x, v.y, v.z, 0.0]);
    match role {
        Role::Unheld => None,
        Role::Root => match usage {
            Usage::RootRotation => rotation(seed.rotation * frame.placement.rotation),
            _ => vector(seed.translation + seed.rotation * frame.placement.translation),
        },
        Role::Local(index) => {
            let local = frame.locals.get(index)?;
            match usage {
                Usage::JointRotation => rotation(local.rotation),
                Usage::JointTranslation => vector(local.translation),
                _ => vector(local.scale),
            }
        }
        Role::Target(index) => {
            let (q, position) = rig.model_space(&frame.locals, index);
            match usage {
                Usage::JointRotation => rotation(q),
                _ => vector(position),
            }
        }
    }
}
