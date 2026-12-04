//! The face edit: the face joints' constraints as `cpCharacterEdit::calcFacialEdit` (0x45f630)
//! sets them from an edit's eye, nose and mouth presets and its face sliders, and each face
//! joint's local transform as `cpCharacterEdit::adjustFacial` (0x45cc00) poses it.
//!
//! `cpCharacterEdit::createConstraint` (0x45a980) gives each face joint `FacialJntNo[n]`
//! (0x24fc570) the constraint `mpCnsEdit[69 + n]`, `n` from 0 to 64. `calcFacialEdit` sets each
//! constraint from record `n` of the normal face's joint preset
//! (`RES_ID_FACIAL_NORMAL_JOINT_FEDT_JNTPRESET`): its original translation, scale and rotation
//! (`mRot` in degrees, `nDDOMath::calcQuaternionFromRotationXYZ` 0x5b2d70: `qz · qy · qx`), the
//! translation the sliders move starting at the original, the scale at 1 and the rotation at
//! none. Then record `i` of the eye, nose and mouth presets gives the constraint
//! `EyePresetJntTbl[i]` (0x24fc680, 18 records), `NosePresetJntTbl[i]` (0x24fc710, 7) and
//! `MouthPresetJntTbl[i]` (0x24fc750, 16) names its difference from the normal face: the
//! translation and scale less the original's, and the rotation `original⁻¹ · preset`. Then the
//! sliders add their terms ([`terms`]), and the eyelids' constraints take the scale of their
//! vertical motion: the distance between an upper and a lower lid's translations over the
//! normal face's.
//!
//! `adjustFacial` poses the joint's local transform `(t, r, s)` (its motion's, here its bind
//! pose's) as translation `(t − original) + translation + preset` (the `y` of `t − original`
//! times the eyelid scale), rotation `preset · rotation · original⁻¹ · r` and scale
//! `(s − original + scale + preset) · mHeadScale`. `mHeadScale` is the body edit's
//! (`cpCharacterEdit::calcBodyEdit`), and joint 106 also takes the body edit's neck constraint
//! `mpCnsEdit[31]`: neither is part of the face edit, so [`FaceEdit::pose`] takes the head scale
//! as 1 and leaves joint [`NECK_JOINT`] as it is. [`super::pose`] poses a skeleton with both.

mod terms;

use super::EditValues;
use crate::Error;
use crate::tbl2::CFacialEditJointPreset;
use glam::{EulerRot, Mat4, Quat, Vec3};
use std::collections::BTreeMap;

/// The first face constraint's number in `cpCharacterEdit::mpCnsEdit`.
const FIRST_CONSTRAINT: u8 = 69;

/// `FacialJntNo` (0x24fc570): the joint number of each face constraint, from constraint 69.
const FACIAL_JOINTS: [u8; 65] = [
    80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 101, 102,
    103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120, 200,
    201, 202, 203, 204, 205, 206, 207, 208, 209, 210, 211, 212, 213, 214, 215, 216, 217, 218, 219,
    220, 221, 222, 223,
];

/// The joint `adjustFacial` also poses by the body edit's neck constraint.
pub const NECK_JOINT: u8 = 106;

/// `EyePresetJntTbl` (0x24fc680): the constraint of each record of an eye preset.
const EYE_CONSTRAINTS: [u8; 18] = [
    76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 116, 117, 118, 119,
];
/// `NosePresetJntTbl` (0x24fc710): the constraint of each record of a nose preset.
const NOSE_CONSTRAINTS: [u8; 7] = [90, 91, 121, 122, 123, 124, 125];
/// `MouthPresetJntTbl` (0x24fc750): the constraint of each record of a mouth preset.
const MOUTH_CONSTRAINTS: [u8; 16] = [
    96, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 132, 133,
];

/// The eyelids' pairs of an upper and a lower lid's constraints: each takes the scale
/// `(upper.y − lower.y) / (normal upper.y − normal lower.y)`, 0 where the normal face's
/// distance is at most `f32::EPSILON` (`calcFacialEdit`, after `calcKuchi`).
const EYELIDS: [(u8, u8); 4] = [(78, 82), (79, 81), (85, 89), (86, 88)];

/// A component of a vector.
#[derive(Clone, Copy, Debug)]
enum Axis {
    X,
    Y,
    Z,
}

/// The member of a constraint a term moves.
#[derive(Clone, Copy, Debug)]
enum Member {
    /// `mTrans`.
    Trans,
    /// `mScl`.
    Scale,
}

/// What a term reads.
#[derive(Clone, Copy, Debug)]
enum Input {
    /// A slider's value, by its `cEditParam` member's name.
    Value(&'static str),
    /// `mMabisasijyouge` as `cpCharacterEdit::calcMemoto` reads it: `-v / 2` at or under 0,
    /// `-v` above.
    BrowDepth,
}

/// `member.axis += input · factor` on constraint `cns`.
#[derive(Clone, Copy, Debug)]
struct Term {
    cns: u8,
    member: Member,
    axis: Axis,
    input: Input,
    factor: f32,
}

/// `mQuat = mQuat · rotation(axis, value · degrees)` on constraint `cns`.
#[derive(Clone, Copy, Debug)]
struct Turn {
    cns: u8,
    axis: Axis,
    value: &'static str,
    degrees: f32,
}

/// The joint presets a face edit reads, each `rFacialEditJointPreset`'s records.
#[derive(Clone, Copy, Debug)]
pub struct FacePresets<'a> {
    /// The normal face, `facial_normal_joint`.
    pub normal: &'a [CFacialEditJointPreset],
    /// The eye preset `mEyePresetNo` names, `eye<n>`.
    pub eye: &'a [CFacialEditJointPreset],
    /// The nose preset `mNosePresetNo` names, `nose<n>`.
    pub nose: &'a [CFacialEditJointPreset],
    /// The mouth preset `mMouthPresetNo` names, `mouth<n>`.
    pub mouth: &'a [CFacialEditJointPreset],
}

/// A translation, a rotation and a scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

/// One face constraint, `uCnsEdit`, as `calcFacialEdit` leaves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceConstraint {
    /// `mOrgTrans`, `mOrgQuat` and `mOrgScl`: the normal face's.
    pub original: Transform,
    /// `mPresetTrans`, `mPresetQuat` and `mPresetScl`: the preset's difference from it.
    pub preset: Transform,
    /// `mTrans`, `mQuat` and `mScl`: what the sliders give.
    pub edit: Transform,
    /// `mEyeAnimScaleY`: the scale of the joint's vertical motion.
    pub eye_scale_y: f32,
}

impl FaceConstraint {
    /// The joint's local transform `local` posed as `adjustFacial` poses it, at a head scale
    /// of 1.
    pub fn pose(&self, local: Mat4) -> Mat4 {
        let posed = self.transform(local);
        Mat4::from_scale_rotation_translation(posed.scale, posed.rotation, posed.translation)
    }

    /// The translation, rotation and scale `adjustFacial` gives the joint of local transform
    /// `local`, before the head scale.
    pub fn transform(&self, local: Mat4) -> Transform {
        let (scale, rotation, translation) = local.to_scale_rotation_translation();
        let mut moved = translation - self.original.translation;
        moved.y *= self.eye_scale_y;
        Transform {
            translation: moved + self.edit.translation + self.preset.translation,
            rotation: self.preset.rotation
                * self.edit.rotation
                * inverse(self.original.rotation)
                * rotation,
            scale: scale - self.original.scale + self.edit.scale + self.preset.scale,
        }
    }
}

/// The face edit: each face joint's constraint by its joint number.
#[derive(Clone, Debug, PartialEq)]
pub struct FaceEdit {
    joints: BTreeMap<u8, FaceConstraint>,
}

impl FaceEdit {
    /// The constraints `values` and `presets` give; refused where a preset has fewer records
    /// than its table reads.
    pub fn new(values: &EditValues, presets: &FacePresets<'_>) -> Result<Self, Error> {
        let mut constraints = normal_face(presets.normal)?;
        for (records, table, what) in [
            (presets.eye, &EYE_CONSTRAINTS[..], "the eye preset"),
            (presets.nose, &NOSE_CONSTRAINTS[..], "the nose preset"),
            (presets.mouth, &MOUTH_CONSTRAINTS[..], "the mouth preset"),
        ] {
            apply_preset(&mut constraints, records, table, what)?;
        }
        apply_sliders(&mut constraints, values)?;
        scale_eyelids(&mut constraints);
        Ok(Self {
            joints: FACIAL_JOINTS.into_iter().zip(constraints).collect(),
        })
    }

    /// Each face joint's constraint by its joint number.
    pub const fn joints(&self) -> &BTreeMap<u8, FaceConstraint> {
        &self.joints
    }

    /// The face joint `joint`'s local transform `local` posed; `None` for a joint that is not a
    /// face joint, and for [`NECK_JOINT`].
    pub fn pose(&self, joint: u8, local: Mat4) -> Option<Mat4> {
        if joint == NECK_JOINT {
            return None;
        }
        self.joints
            .get(&joint)
            .map(|constraint| constraint.pose(local))
    }
}

/// Each face constraint at the normal face, from its record.
fn normal_face(normal: &[CFacialEditJointPreset]) -> Result<Vec<FaceConstraint>, Error> {
    (0..FACIAL_JOINTS.len())
        .map(|index| {
            let original = transform(record(normal, index, "the normal face's joint preset")?);
            Ok(FaceConstraint {
                original,
                preset: Transform {
                    translation: Vec3::ZERO,
                    rotation: Quat::IDENTITY,
                    scale: Vec3::ZERO,
                },
                edit: Transform {
                    translation: original.translation,
                    rotation: Quat::IDENTITY,
                    scale: Vec3::ONE,
                },
                eye_scale_y: 1.0,
            })
        })
        .collect()
}

/// A preset's difference from the normal face on the constraints its `table` names.
fn apply_preset(
    constraints: &mut [FaceConstraint],
    records: &[CFacialEditJointPreset],
    table: &[u8],
    what: &'static str,
) -> Result<(), Error> {
    for (index, cns) in table.iter().enumerate() {
        let preset = transform(record(records, index, what)?);
        if let Some(constraint) = constraint(constraints, *cns) {
            let original = constraint.original;
            constraint.preset = Transform {
                translation: preset.translation - original.translation,
                rotation: inverse(original.rotation) * preset.rotation,
                scale: preset.scale - original.scale,
            };
        }
    }
    Ok(())
}

/// The sliders' terms and turns.
fn apply_sliders(constraints: &mut [FaceConstraint], values: &EditValues) -> Result<(), Error> {
    for term in &terms::TERMS {
        let value = match term.input {
            Input::Value(name) => value(values, name)?,
            Input::BrowDepth => brow_depth(value(values, "mMabisasijyouge")?),
        };
        if let Some(constraint) = constraint(constraints, term.cns) {
            let member = match term.member {
                Member::Trans => &mut constraint.edit.translation,
                Member::Scale => &mut constraint.edit.scale,
            };
            *component(member, term.axis) += value * term.factor;
        }
    }
    for turn in &terms::TURNS {
        let angle = (value(values, turn.value)? * turn.degrees).to_radians();
        let rotation = match turn.axis {
            Axis::X => Quat::from_rotation_x(angle),
            Axis::Y => Quat::from_rotation_y(angle),
            Axis::Z => Quat::from_rotation_z(angle),
        };
        if let Some(constraint) = constraint(constraints, turn.cns) {
            constraint.edit.rotation *= rotation;
        }
    }
    Ok(())
}

/// Each eyelid's scale of its vertical motion.
fn scale_eyelids(constraints: &mut [FaceConstraint]) {
    for (upper, lower) in EYELIDS {
        let (Some(top), Some(bottom)) = (
            at(constraints, upper).copied(),
            at(constraints, lower).copied(),
        ) else {
            continue;
        };
        let normal = top.original.translation.y - bottom.original.translation.y;
        let scale = if normal <= f32::EPSILON {
            0.0
        } else {
            (top.edit.translation.y - bottom.edit.translation.y) / normal
        };
        for cns in [upper, lower] {
            if let Some(constraint) = constraint(constraints, cns) {
                constraint.eye_scale_y = scale;
            }
        }
    }
}

/// `mMabisasijyouge` as `calcMemoto` reads it.
fn brow_depth(value: f32) -> f32 {
    if value <= 0.0 { value * -0.5 } else { -value }
}

/// The slider `name`'s value.
fn value(values: &EditValues, name: &'static str) -> Result<f32, Error> {
    values
        .get(name)
        .map(|value| value.value.0)
        .ok_or(Error::Invalid {
            what: "a face slider",
            why: "the face edit's table names a member cEditParam does not have",
        })
}

/// Record `index` of a preset, refused by `what` where the preset is shorter.
fn record<'a>(
    records: &'a [CFacialEditJointPreset],
    index: usize,
    what: &'static str,
) -> Result<&'a CFacialEditJointPreset, Error> {
    records.get(index).ok_or(Error::Invalid {
        what,
        why: "it has fewer records than the face edit reads",
    })
}

/// A preset record's translation, rotation (`qz · qy · qx` of `mRot` in degrees) and scale.
fn transform(record: &CFacialEditJointPreset) -> Transform {
    let vector = |array: &crate::tbl2::types::Array<crate::tbl2::types::F32, 3>| {
        let [x, y, z] = array.0.map(|value| value.0);
        Vec3::new(x, y, z)
    };
    let rot = vector(&record.rot);
    Transform {
        translation: vector(&record.trans),
        rotation: Quat::from_euler(
            EulerRot::ZYX,
            rot.z.to_radians(),
            rot.y.to_radians(),
            rot.x.to_radians(),
        ),
        scale: vector(&record.scale),
    }
}

/// The inverse `uCnsEdit` takes: the conjugate over the squared length.
fn inverse(rotation: Quat) -> Quat {
    let length = rotation.length_squared();
    if length <= 0.0 {
        return rotation;
    }
    rotation.conjugate() * (1.0 / length)
}

/// Constraint `cns` of the face constraints.
fn constraint(constraints: &mut [FaceConstraint], cns: u8) -> Option<&mut FaceConstraint> {
    constraints.get_mut(usize::from(cns.checked_sub(FIRST_CONSTRAINT)?))
}

/// Constraint `cns` of the face constraints, read only.
fn at(constraints: &[FaceConstraint], cns: u8) -> Option<&FaceConstraint> {
    constraints.get(usize::from(cns.checked_sub(FIRST_CONSTRAINT)?))
}

/// A vector's component.
const fn component(vector: &mut Vec3, axis: Axis) -> &mut f32 {
    match axis {
        Axis::X => &mut vector.x,
        Axis::Y => &mut vector.y,
        Axis::Z => &mut vector.z,
    }
}
