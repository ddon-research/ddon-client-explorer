//! The face edit: the face joints' constraints from the normal face's joint preset, the eye,
//! nose and mouth presets and the face sliders, and each joint's pose.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::character_edit::face::{FaceEdit, FacePresets, NECK_JOINT};
use ddon_client::character_edit::{EditValue, EditValues, VALUE_NAMES};
use ddon_client::tbl2::CFacialEditJointPreset;
use ddon_client::tbl2::types::{Array, F32};
use glam::{Mat4, Quat, Vec3};
use rstest::rstest;

/// The face joints, one per record of the normal face.
const FACE_JOINTS: [u8; 65] = [
    80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 101, 102,
    103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120, 200,
    201, 202, 203, 204, 205, 206, 207, 208, 209, 210, 211, 212, 213, 214, 215, 216, 217, 218, 219,
    220, 221, 222, 223,
];
/// The joint of each record of an eye, a nose and a mouth preset.
const EYE: [u8; 18] = [
    87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 206, 207, 208, 209,
];
const NOSE: [u8; 7] = [101, 102, 211, 212, 213, 214, 215];
const MOUTH: [u8; 16] = [
    107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120, 222, 223,
];

fn vector(value: Vec3) -> Array<F32, 3> {
    Array([F32(value.x), F32(value.y), F32(value.z)])
}

/// The normal face's record of `joint`: each joint at its own place, lower the further it is
/// in the list, unturned and unscaled.
fn normal_record(joint: u8) -> CFacialEditJointPreset {
    let index = FACE_JOINTS
        .iter()
        .position(|face| *face == joint)
        .expect("a face joint");
    let place = f32::from(u8::try_from(index).expect("65 joints"));
    CFacialEditJointPreset {
        jnt_no: i32::from(joint),
        trans: vector(Vec3::new(place, 100.0 - place, 2.0 * place)),
        rot: vector(Vec3::ZERO),
        scale: vector(Vec3::ONE),
    }
}

/// A preset of `joints` at the normal face, with the one of `changed` moved by its function.
fn preset(joints: &[u8], changed: Option<(u8, Change)>) -> Vec<CFacialEditJointPreset> {
    joints
        .iter()
        .map(|joint| {
            let mut record = normal_record(*joint);
            if let Some((at, change)) = changed
                && at == *joint
            {
                change(&mut record);
            }
            record
        })
        .collect()
}

/// A change to one preset record.
type Change = fn(&mut CFacialEditJointPreset);

/// The sliders, each 0 but `set`.
fn values(set: &[(&str, f32)]) -> EditValues {
    let mut values = EditValues(Box::new([EditValue::default(); 63]));
    for (name, value) in set {
        let index = VALUE_NAMES
            .iter()
            .position(|member| member == name)
            .expect("a slider");
        values.0[index].value = F32(*value);
    }
    values
}

/// Which preset a row changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Eye,
    Nose,
    Mouth,
}

/// One preset's record changed: the preset, the record's joint and the change.
#[derive(Clone, Copy)]
struct Edited {
    part: Part,
    joint: u8,
    change: Change,
}

/// How far a joint's pose lies from its bind pose: translation, scale, and the rotation that
/// takes the bind's to the pose's.
#[derive(Clone, Copy, Debug)]
struct Moved {
    joint: u8,
    translation: Vec3,
    scale: Vec3,
    turn: Quat,
}

const fn m(joint: u8, translation: Vec3, scale: Vec3, turn: Quat) -> Moved {
    Moved {
        joint,
        translation,
        scale,
        turn,
    }
}

/// `got` against `expected`: the same joints, translations and scales, and turns within 1e-3.
fn same(got: &[Moved], expected: &[Moved]) {
    assert_eq!(got.len(), expected.len(), "{got:?}");
    for (got, want) in got.iter().zip(expected) {
        assert_eq!(
            (got.joint, got.translation, got.scale),
            (want.joint, want.translation, want.scale),
            "{got:?}"
        );
        assert!(
            got.turn.angle_between(want.turn) < 1e-3,
            "{got:?} against {want:?}"
        );
    }
}

/// The face edit of `values` with one preset's record changed.
fn face(values: &EditValues, changed: Option<Edited>) -> FaceEdit {
    let pick = |part: Part| {
        changed
            .filter(|edited| edited.part == part)
            .map(|edited| (edited.joint, edited.change))
    };
    let normal = preset(&FACE_JOINTS, None);
    let eye = preset(&EYE, pick(Part::Eye));
    let nose = preset(&NOSE, pick(Part::Nose));
    let mouth = preset(&MOUTH, pick(Part::Mouth));
    FaceEdit::new(
        values,
        &FacePresets {
            normal: &normal,
            eye: &eye,
            nose: &nose,
            mouth: &mouth,
        },
    )
    .expect("the face edit")
}

/// A bind pose of each face joint: away from the normal face, turned and scaled.
fn bind(joint: u8) -> Mat4 {
    let at = f32::from(joint);
    Mat4::from_scale_rotation_translation(
        Vec3::new(1.0, 1.5, 2.0),
        Quat::from_rotation_y(at.to_radians()),
        Vec3::new(at, -at, 0.5 * at),
    )
}

/// How far each face joint's pose lies from its bind pose: translation, scale and rotation (the
/// rotation that takes the bind's to the pose's), for each joint that moved.
fn moved(face: &FaceEdit) -> Vec<Moved> {
    FACE_JOINTS
        .iter()
        .filter_map(|joint| {
            let local = bind(*joint);
            let posed = face.pose(*joint, local)?;
            let (scale, rotation, translation) = local.to_scale_rotation_translation();
            let (posed_scale, posed_rotation, posed_translation) =
                posed.to_scale_rotation_translation();
            let turn = posed_rotation * rotation.inverse();
            let change = m(
                *joint,
                round(posed_translation - translation),
                round(posed_scale - scale),
                turn,
            );
            (change.translation != Vec3::ZERO
                || change.scale != Vec3::ZERO
                || turn.angle_between(Quat::IDENTITY) > 1e-3)
                .then_some(change)
        })
        .collect()
}

/// `value` to thousandths.
fn round(value: Vec3) -> Vec3 {
    (value * 1000.0).round() / 1000.0
}

const NONE: Quat = Quat::IDENTITY;

#[rstest]
#[case::the_normal_face_leaves_every_joint(&[], vec![])]
#[case::the_forehead_moves_its_joint_along_z(&[("mHitai", 1.0)], vec![m(201, Vec3::new(0.0, 0.0, 2.172), Vec3::ZERO, NONE)])]
#[case::the_head_width_scales_two_joints(&[("mSokutoubu", 0.5)], vec![
    m(200, Vec3::ZERO, Vec3::new(0.2, 0.0, 0.0), NONE),
    m(201, Vec3::ZERO, Vec3::new(0.1, 0.0, 0.0), NONE),
])]
#[case::a_slider_on_two_terms_of_one_joint(&[("mHitai", 1.0), ("mSokutoubu", 0.5)], vec![
    m(200, Vec3::ZERO, Vec3::new(0.2, 0.0, 0.0), NONE),
    m(201, Vec3::new(0.0, 0.0, 2.172), Vec3::new(0.1, 0.0, 0.0), NONE),
])]
#[case::the_brow_depth_below_zero_halves_it(&[("mMabisasijyouge", -1.0)], brow(-1.0, 0.5))]
#[case::the_brow_depth_above_zero_negates_it(&[("mMabisasijyouge", 1.0)], brow(1.0, -1.0))]
#[case::the_nose_angle_turns_its_joints_about_x(&[("mHanakakudo", 1.0)], vec![
    m(101, Vec3::new(0.0, -0.03, 0.0), Vec3::ZERO, Quat::from_rotation_x((-15.12f32).to_radians())),
    m(102, Vec3::new(0.0, -0.03, 0.0), Vec3::ZERO, Quat::from_rotation_x((-15.12f32).to_radians())),
    m(211, Vec3::ZERO, Vec3::ZERO, Quat::from_rotation_x((-7.7f32).to_radians())),
    m(212, Vec3::new(0.0, 0.75, 0.0), Vec3::ZERO, Quat::from_rotation_x((-18.83f32).to_radians())),
    m(213, Vec3::ZERO, Vec3::ZERO, Quat::from_rotation_x((-20.15f32).to_radians())),
])]
fn a_slider_moves_the_joints_its_terms_name_by_their_factors(
    #[case] set: &[(&str, f32)],
    #[case] expected: Vec<Moved>,
) {
    same(&moved(&face(&values(set), None)), &expected);
}

/// `mMabisasijyouge` at `value`, read as `depth` for the Z terms of `cpCharacterEdit::calcMemoto`.
fn brow(value: f32, depth: f32) -> Vec<Moved> {
    let rows: [(u8, f32, f32); 9] = [
        (80, 1.1, 1.45),
        (81, 1.25, 1.2),
        (82, 1.0, 0.0),
        (83, 0.8, 0.0),
        (84, 1.25, 1.2),
        (85, 1.0, 0.0),
        (86, 0.8, 0.0),
        (201, 0.8, 1.2),
        (210, 0.4, 1.5),
    ];
    let mut rows: Vec<_> = rows
        .into_iter()
        .map(|(joint, y, z)| {
            m(
                joint,
                round(Vec3::new(0.0, value * y, depth * z)),
                Vec3::ZERO,
                NONE,
            )
        })
        .collect();
    rows.push(m(
        211,
        round(Vec3::new(0.0, 0.0, depth * 0.6)),
        Vec3::ZERO,
        NONE,
    ));
    rows.sort_by_key(|row| row.joint);
    rows
}

#[rstest]
#[case::an_eye_record_moved(Part::Eye, 87, |record: &mut CFacialEditJointPreset| record.trans.0[0].0 += 1.0, m(87, Vec3::new(1.0, 0.0, 0.0), Vec3::ZERO, NONE))]
#[case::a_nose_record_scaled(Part::Nose, 211, |record: &mut CFacialEditJointPreset| record.scale.0[1].0 += 0.5, m(211, Vec3::ZERO, Vec3::new(0.0, 0.5, 0.0), NONE))]
#[case::a_mouth_record_turned(Part::Mouth, 107, |record: &mut CFacialEditJointPreset| record.rot.0[2].0 = 10.0, m(107, Vec3::ZERO, Vec3::ZERO, Quat::from_rotation_z(10f32.to_radians())))]
fn a_preset_moves_its_joint_by_its_difference_from_the_normal_face(
    #[case] part: Part,
    #[case] joint: u8,
    #[case] change: fn(&mut CFacialEditJointPreset),
    #[case] expected: Moved,
) {
    let edited = Edited {
        part,
        joint,
        change,
    };
    same(&moved(&face(&values(&[]), Some(edited))), &[expected]);
}

#[rstest]
#[case::the_neck_joint(NECK_JOINT, false)]
#[case::a_face_joint(201, true)]
#[case::a_body_joint(13, false)]
fn only_the_face_joints_but_the_neck_are_posed(#[case] joint: u8, #[case] posed: bool) {
    let face = face(&values(&[("mHitai", 1.0)]), None);
    assert_eq!(face.pose(joint, bind(joint)).is_some(), posed);
}

#[rstest]
#[case::a_short_normal_face(64, 18, "the normal face's joint preset")]
#[case::a_short_eye_preset(65, 17, "the eye preset")]
fn a_preset_shorter_than_its_table_is_refused_by_name(
    #[case] normal: usize,
    #[case] eye: usize,
    #[case] named: &str,
) {
    let normal = preset(&FACE_JOINTS[..normal], None);
    let eye = preset(&EYE[..eye], None);
    let nose = preset(&NOSE, None);
    let mouth = preset(&MOUTH, None);
    let presets = FacePresets {
        normal: &normal,
        eye: &eye,
        nose: &nose,
        mouth: &mouth,
    };
    let refused = FaceEdit::new(&values(&[]), &presets).expect_err("refused");
    assert!(refused.to_string().contains(named), "{refused}");
}
