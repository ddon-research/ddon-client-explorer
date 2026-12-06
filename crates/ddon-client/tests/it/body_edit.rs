//! The body edit and a skeleton posed by it with the face edit: each body joint's constraint
//! from the edit's sliders and the muscle table, the head scale on the face joints, the neck
//! constraint on joint 106, and a neutral edit that leaves every joint as it was.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::character_edit::body::{BodyEdit, copy_constants};
use ddon_client::character_edit::face::{FaceEdit, FacePresets};
use ddon_client::character_edit::pose::{CharacterPose, SkeletonJoint};
use ddon_client::character_edit::{EditValue, EditValues, VALUE_NAMES};
use ddon_client::tbl2::types::{Array, F32};
use ddon_client::tbl2::{CCharacterEditMuscle, CFacialEditJointPreset};
use glam::{Mat4, Quat, Vec3};
use rstest::rstest;
use std::collections::BTreeMap;

/// The sliders of an edit that leaves every joint of [`skeleton`] as it is, each of `set` at its
/// value.
fn values(set: &[(&str, f32)]) -> EditValues {
    let mut values = EditValues(Box::new([EditValue::default(); 63]));
    let ones = [
        "mHeadSize",
        "mNeckScale",
        "mUpperBodyScaleX",
        "mUpperBodyScaleZ",
        "mBellySize",
        "mTeatScale",
        "mTekubiSize",
        "mArmScaleYZ",
    ];
    let rates = [
        "mHeightScaleArmRateP",
        "mHeightScaleArmRateM",
        "mHeightScaleLegRateP",
        "mHeightScaleLegRateM",
        "mHeightScaleBodyRateP",
        "mHeightScaleBodyRateM",
        "mHeadRateP",
        "mHeadRateM",
    ];
    let named = ones
        .iter()
        .map(|name| (*name, 1.0))
        .chain(rates.iter().map(|name| (*name, 0.5)))
        .chain([("mHeight", 180.0)])
        .chain(set.iter().copied());
    for (name, value) in named {
        let index = VALUE_NAMES
            .iter()
            .position(|member| *member == name)
            .expect("a slider");
        values.0[index].value = F32(value);
    }
    values
}

fn vector(value: Vec3) -> Array<F32, 3> {
    Array([F32(value.x), F32(value.y), F32(value.z)])
}

/// A muscle table of 22 records, each changing nothing, but record `changed` with its muscle.
fn muscle(changed: Option<(usize, Vec3)>) -> Vec<CCharacterEditMuscle> {
    (0..22)
        .map(|index| CCharacterEditMuscle {
            fat_p: vector(Vec3::new(1.0, 1.0, 1.0)),
            fat_m: vector(Vec3::new(0.5, 0.5, 0.5)),
            muscle: vector(match changed {
                Some((at, muscle)) if at == index => muscle,
                _ => Vec3::ONE,
            }),
        })
        .collect()
}

/// A face edit whose presets leave every face joint as it is.
fn face() -> FaceEdit {
    let record = CFacialEditJointPreset {
        jnt_no: 0,
        trans: vector(Vec3::ZERO),
        rot: vector(Vec3::ZERO),
        scale: vector(Vec3::ONE),
    };
    let preset = |count: usize| vec![record.clone(); count];
    let (normal, eye, nose, mouth) = (preset(65), preset(18), preset(7), preset(16));
    FaceEdit::new(
        &values(&[]),
        &FacePresets {
            normal: &normal,
            eye: &eye,
            nose: &nose,
            mouth: &mouth,
        },
    )
    .expect("the face edit")
}

/// A skeleton of the joints the rows read, each parent first, at the translations a neutral
/// body edit gives them; joint 3 turned about Y.
fn skeleton() -> Vec<SkeletonJoint> {
    let at = |no: u8, parent: Option<u8>, translation: Vec3| SkeletonJoint {
        no,
        parent,
        local: Mat4::from_translation(translation),
    };
    let mut joints = vec![
        at(0, None, Vec3::new(0.0, 111.0, 0.0)),
        at(1, Some(0), Vec3::ZERO),
        at(2, Some(1), Vec3::new(0.0, 15.0, 0.0)),
        SkeletonJoint {
            local: Mat4::from_rotation_translation(
                Quat::from_rotation_y(0.5),
                Vec3::new(0.0, 26.0, -2.0),
            ),
            ..at(3, Some(2), Vec3::ZERO)
        },
        at(4, Some(3), Vec3::new(0.0, 12.0, 2.0)),
        at(106, Some(4), Vec3::new(0.0, -5.0, 5.0)),
        at(201, Some(4), Vec3::new(0.0, 3.0, 4.0)),
        at(13, Some(0), Vec3::ZERO),
        at(14, Some(13), Vec3::new(-9.0, -13.0, 0.0)),
        at(18, Some(13), Vec3::new(9.0, -13.0, 0.0)),
        at(152, Some(2), Vec3::new(0.0, 1.0, 0.0)),
        at(8, Some(2), Vec3::new(20.0, 0.0, 0.0)),
        at(22, Some(8), Vec3::new(3.0, -2.0, 4.0)),
    ];
    joints.push(at(30, Some(22), Vec3::new(1.0, 0.0, 0.0)));
    joints
}

/// Each joint's world matrix under its posed parents.
fn worlds(joints: &[SkeletonJoint], locals: &[Mat4]) -> BTreeMap<u8, Mat4> {
    let mut worlds = BTreeMap::new();
    for (joint, local) in joints.iter().zip(locals) {
        let parent = joint
            .parent
            .and_then(|parent| worlds.get(&parent))
            .copied()
            .unwrap_or(Mat4::IDENTITY);
        worlds.insert(joint.no, parent * *local);
    }
    worlds
}

/// The skeleton's world matrices posed by `set` and `muscle`'s changed record.
fn posed(set: &[(&str, f32)], changed: Option<(usize, Vec3)>) -> BTreeMap<u8, Mat4> {
    let body = BodyEdit::new(&values(set), &muscle(changed)).expect("the body edit");
    let face = face();
    let joints = skeleton();
    let locals = CharacterPose {
        body: &body,
        face: &face,
    }
    .pose(&joints);
    worlds(&joints, &locals)
}

/// Where a joint's world matrix puts it and how it scales it.
#[derive(Clone, Copy, Debug)]
struct Placed {
    joint: u8,
    position: Vec3,
    scale: Vec3,
}

const fn placed(joint: u8, position: Vec3, scale: Vec3) -> Placed {
    Placed {
        joint,
        position,
        scale,
    }
}

fn near(got: Vec3, want: Vec3) -> bool {
    (got - want).abs().max_element() < 1e-3
}

#[rstest]
#[case::the_height_moves_the_hips_by_its_rate_of_180(&[("mHeight", 198.0)], None,
    placed(0, Vec3::new(0.0, 122.1, 0.0), Vec3::ONE))]
#[case::the_hip_offset_raises_the_hips_and_lowers_the_waist(&[("mKoshiOffset", 1.0)], None,
    placed(2, Vec3::new(0.0, 112.0 + 14.0, 0.0), Vec3::ONE))]
#[case::the_head_size_scales_the_head(&[("mHeadSize", 1.2)], None,
    placed(4, Vec3::new(2.0 * 0.5f32.sin(), 164.0, -2.0 + 2.0 * 0.5f32.cos()), Vec3::splat(1.2)))]
#[case::the_wrist_size_scales_a_finger(&[("mTekubiSize", 1.1)], None,
    placed(22, Vec3::new(23.3, 123.8, 4.4), Vec3::splat(1.1)))]
#[case::a_muscle_record_scales_its_joint(&[("mMuscle", 1.0)], Some((0, Vec3::new(1.2, 1.0, 1.0))),
    placed(1, Vec3::new(0.0, 111.0, 0.0), Vec3::new(1.2, 1.0, 1.0)))]
#[case::the_fat_below_zero_thins_by_the_fat_record(&[("mFat", -1.0)], None,
    placed(13, Vec3::new(0.0, 111.0, 0.0), Vec3::splat(0.5)))]
fn a_body_slider_moves_its_joints_by_its_factor(
    #[case] set: &[(&str, f32)],
    #[case] changed: Option<(usize, Vec3)>,
    #[case] expected: Placed,
) {
    let worlds = posed(set, changed);
    let world = worlds.get(&expected.joint).expect("the joint");
    let (scale, _, position) = world.to_scale_rotation_translation();
    assert!(
        near(position, expected.position),
        "{position} against {expected:?}"
    );
    assert!(near(scale, expected.scale), "{scale} against {expected:?}");
}

#[rstest]
#[case::at_one(1.0, 1.0)]
#[case::past_one(1.2, 1.2)]
#[case::below_one(0.9, 0.9)]
fn the_head_scale_scales_each_face_joint(#[case] head_size: f32, #[case] scale: f32) {
    let worlds = posed(&[("mHeadSize", head_size)], None);
    let (got, ..) = worlds
        .get(&201)
        .expect("the face joint")
        .to_scale_rotation_translation();
    assert!(near(got, Vec3::splat(scale)), "{got}");
}

#[rstest]
#[case::no_fat(0.0, -5.0)]
#[case::thin(-1.0, -4.0)]
#[case::fat(1.0, -12.5)]
fn the_neck_constraint_sets_joint_106s_height(#[case] fat: f32, #[case] height: f32) {
    let worlds = posed(&[("mFat", fat)], None);
    let head = worlds.get(&4).expect("the head");
    let neck = worlds.get(&106).expect("the neck");
    let local = head.inverse() * *neck;
    let (_, _, translation) = local.to_scale_rotation_translation();
    assert!(
        near(translation, Vec3::new(0.0, height, 5.0)),
        "{translation}"
    );
}

#[test]
fn a_neutral_edit_leaves_every_joint_as_it_was() {
    let joints = skeleton();
    let bind = worlds(
        &joints,
        &joints.iter().map(|joint| joint.local).collect::<Vec<_>>(),
    );
    let worlds = posed(&[], None);
    for (joint, world) in &bind {
        let got = worlds.get(joint).expect("the joint");
        assert!(
            got.abs_diff_eq(*world, 1e-4),
            "joint {joint}: {got} against {world}"
        );
    }
}

#[rstest]
#[case::a_constant_value("mArmScaleYZ", 0.8, 0.8)]
#[case::a_value_the_edit_keeps("mHeight", 190.0, 180.0)]
fn the_preset_s_constant_values_replace_the_edit_s(
    #[case] name: &str,
    #[case] preset: f32,
    #[case] expected: f32,
) {
    let copied = copy_constants(&values(&[]), &values(&[(name, preset)]));
    let got = copied.get(name).expect("the slider").value.0;
    assert!((got - expected).abs() < 1e-6, "{got}");
}
