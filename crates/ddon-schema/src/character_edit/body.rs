//! The body edit: the body joints' constraints as `cpCharacterEdit::calcBodyEdit` (0x45dd30)
//! sets them from an edit's body sliders and the body type's muscle table.
//!
//! `cpCharacterEdit::createConstraint` (0x45a980) gives each body joint `BodyJntNo[k]`
//! (0x24fc4d0) the constraint `mpCnsEdit[k]`, `k` from 0 to 36, adjusted by
//! `cpCharacterEdit::adjustCOG` (0x45b390) for joint 0, `cpCharacterEdit::adjustWeaponNull`
//! (0x45b4b0) for joint 152 and `cpCharacterEdit::adjustBody` (0x45bf70) for the rest; and the
//! finger joints 22 to 37 and 38 to 53 the constraints `mpCnsEdit[37]` to `[68]`, adjusted by
//! `adjustBody`. A constraint starts as `uCnsEdit::uCnsEdit` (0x8bdac0) leaves it: translation
//! zero, no component of it taken (`mTransFlag` 0), scale one.
//!
//! `calcBodyEdit` reads the height as a rate of 180 (`mHeight / 180`), and from it the arms',
//! legs', body's and head's scales by the rates over and under 180
//! (`mHeightScale{Arm,Leg,Body}Rate{P,M}`, `mHeadRate{P,M}`). It writes `mKoshiScale` and
//! `mThighScale` from `mKoshiSize` between their ranges. Each constraint's scale combines those
//! with the shape `getMuscle` gives ([`shape`]): `cpCharacterEdit::getMuscle` (0x461150) reads
//! record `i` of the muscle table (`rCharacterEditMuscle`, `rTbl2::getData` 0x1a7df10: none past
//! its last record) and gives the fat `v · mFatP + (1 − v)` over 0 and `(v + 1) − v · mFatM` at
//! or under it (`v` the edit's `mFat`), and the muscle `m · mMuscle + (1 − m)` (`m` its
//! `mMuscle`); a constraint takes `fat − 1 + muscle − 1`, per component, beside its own term.
//!
//! The edit's values are first those `cEditParam::copyConstValue` (0x98080) leaves: every
//! member's range from the body type's preset edit, and the values of [`CONSTANT_VALUES`] from
//! it ([`copy_constants`]).
//!
//! `adjustBody` and `adjustWeaponNull` also turn and move their joints by the fat adjust
//! (`mFatAdjust`, `mFatAdjustTrans`), which `cpCharacterEdit::updateFatAdjust` (0x460820) eases,
//! frame by frame, toward the values its `rFatAdjust` tables give the motion's frame. It starts
//! at zero, so a bind pose has none (inferred: nothing else writes them before a frame passes).
//!
//! The twelve scale-fix constraints `cpCharacterEdit::createConstraint` adds (`uCnsScaleFix`,
//! joints at 0x1bef010, constraints at 0x1bef040) each fix a joint's scale to its own body
//! constraint's, which `adjustBody` has given it already.

use super::{EditValues, VALUE_NAMES};
use crate::Error;
use crate::tbl2::CCharacterEditMuscle;
use glam::Vec3;
use std::collections::BTreeMap;

/// `BodyJntNo` (0x24fc4d0): the joint of each body constraint, from constraint 0.
const BODY_JOINTS: [u8; 37] = [
    0, 1, 2, 3, 4, 5, 54, 6, 7, 8, 56, 9, 55, 10, 11, 12, 57, 66, 67, 68, 69, 13, 14, 15, 16, 70,
    18, 19, 20, 71, 105, 106, 150, 151, 152, 153, 154,
];

/// The neck constraint `mpCnsEdit[31]`, which `adjustFacial` also reads for joint 106.
const NECK: usize = 31;

/// The members `cEditParam::copyConstValue` copies the value of from the preset edit.
pub const CONSTANT_VALUES: [&str; 17] = [
    "mHeightScaleArmRateP",
    "mHeightScaleArmRateM",
    "mHeightScaleLegRateP",
    "mHeightScaleLegRateM",
    "mHeightScaleBodyRateP",
    "mHeightScaleBodyRateM",
    "mHeadRateP",
    "mHeadRateM",
    "mUpperBodyScaleZ",
    "mTekubiOffset",
    "mArmScaleYZ",
    "mKoshiScale",
    "mThighScale",
    "mMuscleAlbedoBlendRate",
    "mMuscleDetailNormalPower",
    "mWrinkleAlbedoBlendRate",
    "mWrinkleDetailNormalPower",
];

/// `calcBodyEdit`'s constants, each from its constant pool by address.
/// The height `mHeight` is a rate of (0x1f1bdb0).
const HEIGHT: f32 = 180.0;
/// The hips' height joint 0 is scaled by, `(mKoshiOffset + 111) / 111` (0x1f1bdc4).
const HIPS: f32 = 111.0;
/// The arm length `mTekubiOffset` lengthens, `(mTekubiOffset + 53) / 53` (0x1f1bdc0).
const ARM: f32 = 53.0;
/// Joint 2's height, `15 − mKoshiOffset` (0x1f1bdc8).
const WAIST: f32 = 15.0;
/// Joint 3's height, `mNeckOffset + 26` (0x1f1bdcc).
const NECK_HEIGHT: f32 = 26.0;
/// The half a scale's difference from one counts for (0x1f1bdbc).
const HALF: f32 = 0.5;
/// The breast's X and Y share of `mTeatScale` (0x1f1bdd0).
const TEAT_XY: f32 = 0.85;
/// The breast's Z share of `mTeatScale` (0x1f1bdd4).
const TEAT_Z: f32 = 1.25;
/// Joint 14's distance from the middle (0x1f1bdd8).
const THIGH_RIGHT: f32 = -9.0;
/// Joint 18's distance from the middle (0x1f1bde4).
const THIGH_LEFT: f32 = 9.0;
/// The leg length `mKoshiOffset` and `mAnkleOffset` change (0x1f1bddc).
const LEG: f32 = 88.0;
/// The foot size `mAnkleOffset` changes, `(mAnkleOffset + 10) / 10` (0x1f1bde0).
const ANKLE: f32 = 10.0;
/// Joint 106's height by `mFat` `v` at or under 0, `−5 − v` (0x1f1bde8).
const NECK_THIN: f32 = -5.0;
/// Joint 106's height by `mFat` `v` over 0, `v · −6 − 6.5` (0x1f1bdec).
const NECK_FAT: f32 = -6.0;
/// The base of joint 106's height over 0 (0x1f1bdf0).
const NECK_FAT_BASE: f32 = -6.5;

/// How a constraint adjusts its joint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adjust {
    /// `adjustCOG`: the joint's translation times the constraint's, in the model's space.
    Cog,
    /// `adjustBody`: the joint's axes at the constraint's scale, and its translation with the
    /// components `mTransFlag` names taken from the constraint's.
    Body,
    /// `adjustWeaponNull`: the joint's axes at their directions, unscaled, and its position the
    /// parent's plus the parent's axes' directions times its local translation times the
    /// constraint's translation (the height scale, `mHeightScale`). The fat adjust it also
    /// reads (`mFatAdjust`, `mFatAdjustTrans`) is zero at the bind pose.
    WeaponNull,
}

/// One body constraint, `uCnsEdit`, as `calcBodyEdit` leaves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyConstraint {
    pub adjust: Adjust,
    /// `mTrans`.
    pub translation: Vec3,
    /// `mTransFlag`: bit 0, 1 and 2 take X, Y and Z of the translation from the constraint.
    pub flags: u32,
    /// `mScl`.
    pub scale: Vec3,
    /// The joint whose constraint `calcBodyEdit` sets this one from only where that joint is in
    /// the model; without it, this one stays as `uCnsEdit::uCnsEdit` leaves it.
    pub requires: Option<u8>,
}

impl BodyConstraint {
    /// A constraint as `uCnsEdit::uCnsEdit` leaves it, adjusted by `adjustBody`.
    pub const UNSET: Self = Self {
        adjust: Adjust::Body,
        translation: Vec3::ZERO,
        flags: 0,
        scale: Vec3::ONE,
        requires: None,
    };

    /// The joint's local translation `local` with the components `flags` names taken from the
    /// constraint.
    pub fn translation_of(&self, local: Vec3) -> Vec3 {
        let pick = |bit: u32, own: f32, constraint: f32| {
            if self.flags & bit == 0 {
                own
            } else {
                constraint
            }
        };
        Vec3::new(
            pick(1, local.x, self.translation.x),
            pick(2, local.y, self.translation.y),
            pick(4, local.z, self.translation.z),
        )
    }
}

/// The body edit: each body joint's constraint by its joint number, the head scale and the
/// neck constraint.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyEdit {
    joints: BTreeMap<u8, BodyConstraint>,
    head_scale: f32,
    neck: BodyConstraint,
}

impl BodyEdit {
    /// The constraints `values` (as [`copy_constants`] leaves them) and the body type's
    /// `muscle` table give.
    pub fn new(values: &EditValues, muscle: &[CCharacterEditMuscle]) -> Result<Self, Error> {
        let cns = constraints(&Sliders::new(values)?, muscle);
        let mut joints: BTreeMap<u8, BodyConstraint> =
            BODY_JOINTS.into_iter().zip(cns.body).collect();
        for joint in 22..=53 {
            joints.insert(joint, cns.fingers);
        }
        Ok(Self {
            joints,
            head_scale: cns.head_scale,
            neck: cns.body[NECK],
        })
    }

    /// Each body joint's constraint by its joint number.
    pub const fn joints(&self) -> &BTreeMap<u8, BodyConstraint> {
        &self.joints
    }

    /// `mHeadScale`, which `adjustFacial` multiplies each face joint's scale by.
    pub const fn head_scale(&self) -> f32 {
        self.head_scale
    }

    /// The neck constraint `mpCnsEdit[31]`, which `adjustFacial` reads for joint 106.
    pub const fn neck(&self) -> &BodyConstraint {
        &self.neck
    }
}

/// `values` as `cEditParam::copyConstValue` leaves them: each member's range and step count
/// from `preset`, and the values of [`CONSTANT_VALUES`] from it.
pub fn copy_constants(values: &EditValues, preset: &EditValues) -> EditValues {
    let mut copied = values.clone();
    for ((name, value), from) in VALUE_NAMES
        .iter()
        .zip(copied.0.iter_mut())
        .zip(preset.0.iter())
    {
        value.min = from.min;
        value.max = from.max;
        value.div = from.div;
        if CONSTANT_VALUES.contains(name) {
            value.value = from.value;
        }
    }
    copied
}

/// The sliders `calcBodyEdit` reads, and what it derives from them before the constraints.
struct Sliders {
    /// `mHeightScale`: `mHeight / 180`.
    height: f32,
    /// The arms', legs' and body's scales by the height.
    arms: f32,
    legs: f32,
    body: f32,
    /// `mHeadScale`.
    head: f32,
    belly_x: f32,
    belly_z: f32,
    upper_x: f32,
    upper_z: f32,
    neck_offset: f32,
    neck_scale: f32,
    teat: f32,
    /// The wrists' and fingers' scale: the height times `mTekubiSize`.
    wrist: f32,
    /// The upper and lower arms' length: `(mTekubiOffset + 53) / 53`.
    arm_length: f32,
    arm_yz: f32,
    hips: f32,
    /// `mKoshiScale` and `mThighScale` as `calcBodyEdit` writes them.
    hip_scale: f32,
    thigh_scale: f32,
    ankle: f32,
    fat: f32,
    muscle: f32,
}

impl Sliders {
    fn new(values: &EditValues) -> Result<Self, Error> {
        let value = |name: &'static str| slider(values, name).map(|slider| slider.0);
        let height = value("mHeight")? / HEIGHT;
        let over = height - 1.0;
        let rate = |over_name, under_name| -> Result<f32, Error> {
            let rate = if height <= 1.0 {
                value(under_name)?
            } else {
                value(over_name)?
            };
            Ok(over * rate + 1.0)
        };
        let head_rate = if height > 1.0 {
            value("mHeadRateP")?
        } else {
            value("mHeadRateM")?
        };
        let belly = value("mBellySize")?;
        let upper_x = value("mUpperBodyScaleX")?;
        let upper_z = value("mUpperBodyScaleZ")?;
        let size = value("mKoshiSize")?;
        let between = |name: &'static str| -> Result<f32, Error> {
            let (_, min, max) = slider(values, name)?;
            Ok(if size <= 0.0 {
                (size + 1.0) - size * min
            } else {
                (1.0 - size) + size * max
            })
        };
        Ok(Self {
            height,
            arms: rate("mHeightScaleArmRateP", "mHeightScaleArmRateM")?,
            legs: rate("mHeightScaleLegRateP", "mHeightScaleLegRateM")?,
            body: rate("mHeightScaleBodyRateP", "mHeightScaleBodyRateM")?,
            head: ((value("mHeadSize")? + 1.0) - 1.0) + over * head_rate,
            belly_x: (belly + (upper_x - 1.0) * HALF) - 1.0,
            belly_z: (belly + (upper_z - 1.0) * HALF) - 1.0,
            upper_x,
            upper_z,
            neck_offset: value("mNeckOffset")?,
            neck_scale: value("mNeckScale")?,
            teat: value("mTeatScale")?,
            wrist: height * value("mTekubiSize")?,
            arm_length: (value("mTekubiOffset")? + ARM) / ARM,
            arm_yz: value("mArmScaleYZ")?,
            hips: value("mKoshiOffset")?,
            hip_scale: between("mKoshiScale")?,
            thigh_scale: between("mThighScale")?,
            ankle: value("mAnkleOffset")?,
            fat: value("mFat")?,
            muscle: value("mMuscle")?,
        })
    }

    /// The legs' height scale: `(mKoshiOffset + 88 − mAnkleOffset) / 88`.
    fn leg_length(&self) -> f32 {
        ((self.hips + LEG) - self.ankle) / LEG
    }

    /// A trunk joint's scale: the body's width by `mUpperBodyScaleX` and `Z`, the height.
    fn torso(&self, shape: Vec3) -> Vec3 {
        Vec3::new(
            self.body * (shape.x + self.upper_x),
            self.height * (shape.y + 1.0),
            self.body * (shape.z + self.upper_z),
        )
    }

    /// An arm joint's scale: its length by the height and `mTekubiOffset`, its thickness by
    /// the arms' scale and `mArmScaleYZ`.
    fn upper_arm(&self, shape: Vec3) -> Vec3 {
        Vec3::new(
            self.height * (shape.x + self.arm_length),
            self.arms * (shape.y + self.arm_yz),
            self.arms * (shape.z + self.arm_yz),
        )
    }

    /// A shoulder joint's scale: as an arm's, its length by the height alone.
    fn shoulder(&self, shape: Vec3) -> Vec3 {
        Vec3::new(
            self.height * (shape.x + 1.0),
            self.arms * (shape.y + self.arm_yz),
            self.arms * (shape.z + self.arm_yz),
        )
    }

    /// A thigh joint's scale by the legs' scale and `mThighScale`.
    fn thigh(&self, shape: Vec3) -> Vec3 {
        Vec3::new(
            self.legs * (shape.x + self.thigh_scale),
            self.height * (shape.y + 1.0),
            self.legs * (shape.z + ((self.thigh_scale - 1.0) * HALF + 1.0)),
        )
    }

    /// The feet's scale: the height times `(mAnkleOffset + 10) / 10`.
    fn foot(&self) -> f32 {
        self.height * ((self.ankle + ANKLE) / ANKLE)
    }
}

/// The member `name`'s value, minimum and maximum.
fn slider(values: &EditValues, name: &'static str) -> Result<(f32, f32, f32), Error> {
    values
        .get(name)
        .map(|value| (value.value.0, value.min.0, value.max.0))
        .ok_or(Error::Invalid {
            what: "a body slider",
            why: "the body edit names a member cEditParam does not have",
        })
}

/// `getMuscle(index)`'s fat and muscle, as each constraint adds them: `fat − 1 + muscle − 1`.
fn shape(muscle: &[CCharacterEditMuscle], index: usize, sliders: &Sliders) -> Vec3 {
    let Some(record) = muscle.get(index) else {
        return Vec3::ZERO;
    };
    let vector = |array: &crate::tbl2::types::Array<crate::tbl2::types::F32, 3>| {
        let [x, y, z] = array.0.map(|value| value.0);
        Vec3::new(x, y, z)
    };
    let fat = sliders.fat;
    let fat = if fat <= 0.0 {
        Vec3::splat(fat + 1.0) - fat * vector(&record.fat_m)
    } else {
        fat * vector(&record.fat_p) + Vec3::splat(1.0 - fat)
    };
    let strength = sliders.muscle;
    let muscle = strength * vector(&record.muscle) + Vec3::splat(1.0 - strength);
    ((fat - 1.0) + muscle) - 1.0
}

/// The constraints `calcBodyEdit` sets: the 37 body constraints, the fingers' and the head
/// scale.
struct Constraints {
    body: [BodyConstraint; 37],
    fingers: BodyConstraint,
    head_scale: f32,
}

/// A constraint of `scale` alone.
const fn scaled(scale: Vec3) -> BodyConstraint {
    BodyConstraint {
        scale,
        ..BodyConstraint::UNSET
    }
}

/// A constraint of `scale` that takes the `flags` components of `translation`.
const fn moved(translation: Vec3, flags: u32, scale: Vec3) -> BodyConstraint {
    BodyConstraint {
        adjust: Adjust::Body,
        translation,
        flags,
        scale,
        requires: None,
    }
}

/// Each constraint `calcBodyEdit` (0x45dd30) sets.
fn constraints(sliders: &Sliders, muscle: &[CCharacterEditMuscle]) -> Constraints {
    let shapes = |index: usize| shape(muscle, index, sliders);
    let mut body = [BodyConstraint::UNSET; 37];
    trunk(sliders, &shapes, &mut body);
    arms(sliders, &shapes, &mut body);
    legs(sliders, &shapes, &mut body);
    Constraints {
        body,
        fingers: scaled(Vec3::splat(sliders.wrist)),
        head_scale: sliders.head,
    }
}

/// The trunk's, head's, breasts' and neck's constraints, and joint 152's.
fn trunk(sliders: &Sliders, shapes: &dyn Fn(usize) -> Vec3, body: &mut [BodyConstraint; 37]) {
    let (height, width) = (sliders.height, sliders.body);
    body[0] = BodyConstraint {
        adjust: Adjust::Cog,
        translation: Vec3::splat(height * (sliders.hips + HIPS) / HIPS),
        flags: 8,
        scale: Vec3::new(width, height, width),
        requires: None,
    };
    let shape = shapes(0);
    body[1] = scaled(Vec3::new(
        width * (shape.x + 1.0 + sliders.belly_x),
        height * (shape.y + 1.0),
        width * (shape.z + 1.0 + sliders.belly_z),
    ));
    body[2] = moved(
        Vec3::new(0.0, WAIST - sliders.hips, 0.0),
        2,
        sliders.torso(shapes(1)),
    );
    let shape = shapes(2);
    let neck = (sliders.neck_scale - 1.0) * HALF;
    body[3] = moved(
        Vec3::new(0.0, sliders.neck_offset + NECK_HEIGHT, 0.0),
        2,
        Vec3::new(
            width * (shape.x + 1.0 + neck),
            height * (shape.y + 1.0),
            width * (shape.z + 1.0 + neck),
        ),
    );
    body[4] = scaled(Vec3::splat(sliders.head));
    let shape = shapes(17);
    let teat = sliders.teat - 1.0;
    let breast = (teat * TEAT_XY + 1.0) * sliders.upper_x;
    body[17] = scaled(Vec3::new(
        width * (shape.x + breast),
        width * (shape.y + breast),
        width * (shape.z + (teat * TEAT_Z + 1.0) * sliders.upper_z),
    ));
    body[18] = scaled(Vec3::new(width, height, width));
    body[19] = BodyConstraint {
        requires: Some(BODY_JOINTS[17]),
        ..body[17]
    };
    body[20] = scaled(Vec3::new(width, height, width));
    body[30] = scaled(Vec3::splat(sliders.head));
    let fat = sliders.fat;
    let neck_y = if fat <= 0.0 {
        NECK_THIN - fat
    } else {
        fat * NECK_FAT + NECK_FAT_BASE
    };
    body[NECK] = moved(Vec3::new(0.0, neck_y, 0.0), 2, shapes(21) + 1.0);
    body[34] = BodyConstraint {
        adjust: Adjust::WeaponNull,
        translation: Vec3::splat(height),
        ..scaled(Vec3::splat(height))
    };
}

/// The shoulders', arms', wrists' and weapon joints' constraints.
fn arms(sliders: &Sliders, shapes: &dyn Fn(usize) -> Vec3, body: &mut [BodyConstraint; 37]) {
    let wrist = scaled(Vec3::splat(sliders.wrist));
    body[5] = scaled(sliders.torso(shapes(3)));
    body[7] = scaled(sliders.upper_arm(shapes(4)));
    body[8] = scaled(sliders.upper_arm(shapes(5)));
    body[9] = wrist;
    body[6] = scaled(sliders.shoulder(shapes(13)));
    body[10] = scaled(sliders.shoulder(shapes(15)));
    body[11] = scaled(sliders.torso(shapes(6)));
    body[13] = scaled(sliders.upper_arm(shapes(7)));
    body[14] = scaled(sliders.upper_arm(shapes(8)));
    body[15] = wrist;
    body[12] = scaled(sliders.shoulder(shapes(14)));
    body[16] = scaled(sliders.shoulder(shapes(16)));
    body[32] = wrist;
    body[33] = wrist;
}

/// The hips', thighs', legs' and feet's constraints.
fn legs(sliders: &Sliders, shapes: &dyn Fn(usize) -> Vec3, body: &mut [BodyConstraint; 37]) {
    let (height, width, legs) = (sliders.height, sliders.body, sliders.legs);
    let hip = sliders.hip_scale;
    let shape = shapes(9);
    body[21] = scaled(Vec3::new(
        width * (shape.x + hip),
        height * (shape.y + 1.0),
        width * ((shape.z + 1.0) + (hip - 1.0) * HALF),
    ));
    let hip_x = |side: f32| hip * (side / ((shape.x + hip) - 1.0 + 1.0));
    let thigh = sliders.thigh_scale;
    let length = sliders.leg_length();
    let upper = shapes(10);
    body[22] = moved(
        Vec3::new(hip_x(THIGH_RIGHT), 0.0, 0.0),
        1,
        Vec3::new(
            legs * (upper.x + thigh),
            height * (upper.y + length),
            legs * (upper.z + ((thigh - 1.0) * HALF + 1.0)),
        ),
    );
    body[23] = scaled(Vec3::new(legs, height * (shapes(11).y + length), legs));
    body[24] = scaled(Vec3::splat(sliders.foot()));
    body[25] = scaled(sliders.thigh(shapes(19)));
    body[26] = BodyConstraint {
        translation: Vec3::new(hip_x(THIGH_LEFT), 0.0, 0.0),
        flags: 1,
        requires: Some(BODY_JOINTS[22]),
        ..body[22]
    };
    body[27] = body[23];
    body[28] = scaled(Vec3::splat(sliders.foot()));
    body[29] = scaled(sliders.thigh(shapes(20)));
}
