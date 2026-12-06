//! A skeleton posed by a motion: the joints' locals from their tracks, the placement from the
//! root tracks, and the limbs solved toward their targets.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use crate::motion_builder;

use ddon_client::model::Joint;
use ddon_client::motion_list::Motions;
use ddon_client::motion_list::codec::{self, TrackType};
use ddon_client::motion_list::track::Motion;
use ddon_client::pose::{self, Error, Mirror, Pose, PoseOptions, Reach, RootMode, Skeleton, Trs};
use glam::{Quat, Vec3};
use motion_builder::{MotionSpec, TrackSpec, one};
use rstest::rstest;

/// A joint numbered `no` under the joint at index `parent` (255 for none), at `offset`.
fn joint(no: u8, parent: u8, offset: [f32; 3]) -> Joint {
    Joint {
        no,
        parent,
        symmetry: no,
        reserved: 0,
        radius: 1.0,
        length: 1.0,
        offset,
        local: [0.0; 16],
        inverse: [0.0; 16],
    }
}

/// A leg: the hip (0) at 100 above the origin, the thigh (14) 9 to the side and 13 down, the
/// knee (15) and the foot (16) each 44 below the one before.
fn leg() -> Vec<Joint> {
    vec![
        joint(0, 255, [0.0, 100.0, 0.0]),
        joint(14, 0, [-9.0, -13.0, 0.0]),
        joint(15, 1, [0.0, -44.0, 0.0]),
        joint(16, 2, [0.0, -44.0, 0.0]),
    ]
}

/// A constant track of `usage` on joint `no`, its joint type `jnt_type`.
fn constant(usage: u8, jnt_type: u8, no: u8, value: [f32; 4]) -> TrackSpec {
    let kind = if usage == 0 || usage == 3 {
        TrackType::Quaternion3Const
    } else {
        TrackType::Vector3Const
    };
    TrackSpec {
        usage,
        jnt_type,
        jnt_no: no,
        value,
        ..TrackSpec::keyed(kind.code(), Vec::new(), None)
    }
}

/// A keyed track of `kind` and `usage` on joint `no`, `(value, frames)` each key.
fn keyed(kind: TrackType, usage: u8, no: u8, keys: &[([f32; 4], u32)]) -> TrackSpec {
    let bytes = keys
        .iter()
        .flat_map(|&(value, frames)| codec::encode(kind, value, frames, None).expect("encodes"))
        .collect();
    TrackSpec {
        usage,
        jnt_no: no,
        ..TrackSpec::keyed(kind.code(), bytes, None)
    }
}

/// The leg's tracks: the thigh's rotation naming `jnt_type`, the foot's target and rotation.
fn leg_tracks(jnt_type: u8, target: [f32; 3]) -> Vec<TrackSpec> {
    vec![
        constant(0, jnt_type, 14, [0.0, 0.0, 0.0, 1.0]),
        constant(1, 0, 16, [target[0], target[1], target[2], 0.0]),
        constant(0, 0, 16, [0.0, 0.0, 0.0, 1.0]),
    ]
}

const IN_PLACE: PoseOptions = PoseOptions {
    root: RootMode::InPlace,
    start_frame: 0.0,
    mirror: Mirror::Off,
};

/// The motion a list of one holds.
fn first(motions: &Motions) -> Motion<'_> {
    motions.motion(0).expect("reads").expect("the motion")
}

/// The pose of `joints` at `frame` of the one motion `motions` holds.
fn posed(
    joints: &[Joint],
    motions: &Motions,
    frame: f32,
    options: PoseOptions,
) -> Result<Pose, Error> {
    let motion = first(motions);
    let skeleton = Skeleton::new(joints)?;
    pose::evaluate(&skeleton, &motion, frame, &options)
}

fn position(pose: &Pose, index: usize) -> Vec3 {
    pose.worlds[index].w_axis.truncate()
}

fn near(a: Vec3, b: Vec3) -> bool {
    a.distance(b) < 1e-3
}

#[rstest]
#[case::bent(23, [-9.0, 27.0, 0.0], Reach::Reached)]
#[case::at_full_reach(23, [-9.0, -1.0, 0.0], Reach::OutOfReach)]
#[case::out_of_reach(23, [-9.0, -50.0, 0.0], Reach::OutOfReach)]
#[case::bent_type_24(24, [-9.0, 27.0, 0.0], Reach::Reached)]
fn a_limb_reaches_its_target_or_points_at_it_straight(
    #[case] jnt_type: u8,
    #[case] target: [f32; 3],
    #[case] reach: Reach,
) {
    let joints = leg();
    let pose = posed(
        &joints,
        &one(MotionSpec::of(2, leg_tracks(jnt_type, target))),
        0.0,
        IN_PLACE,
    )
    .expect("the pose");
    assert_eq!(pose.chains.len(), 1, "{:?}", pose.chains);
    let chain = pose.chains[0];
    assert_eq!(
        (chain.root_no, chain.joint_type, chain.reached),
        (14, jnt_type, reach)
    );
    assert_eq!(chain.target, Vec3::from_array(target));
    let p0 = Vec3::new(-9.0, 87.0, 0.0);
    let (mid, end) = (position(&pose, 2), position(&pose, 3));
    assert!(near(position(&pose, 1), p0));
    assert!((mid.distance(p0) - 44.0).abs() < 1e-3 && (end.distance(mid) - 44.0).abs() < 1e-3);
    let target = Vec3::from_array(target);
    match reach {
        Reach::Reached => {
            assert!(near(end, target), "{end}");
            // The type's axis: the hinge is up × the knee's direction, so 23 bends the knee
            // toward +z and 24 toward −z.
            let side = if jnt_type == 23 { 1.0 } else { -1.0 };
            assert!(mid.z * side > 1.0, "{mid}");
            assert_eq!(chain.hinge, Vec3::X * side);
        }
        Reach::OutOfReach => {
            let toward = (target - p0).normalize();
            assert!(near(mid, p0 + toward * 44.0), "{mid}");
            assert!(near(end, p0 + toward * 88.0), "{end}");
        }
    }
}

/// What a leg adds to the plain one.
#[derive(Clone, Copy, Debug)]
enum Variation {
    Plain,
    /// A joint numbered 70 under the thigh, before the knee in index order.
    AnotherChildFirst,
    /// A translation track on the thigh, which the solve passes over.
    RootTranslationTrack,
}

#[rstest]
#[case::numbers_in_index_order(Variation::Plain)]
#[case::another_child_first(Variation::AnotherChildFirst)]
#[case::a_root_translation_track(Variation::RootTranslationTrack)]
fn a_limb_is_its_joint_numbers_and_its_root_s_offset(#[case] variation: Variation) {
    let mut joints = leg();
    let mut tracks = leg_tracks(23, [-9.0, 27.0, 0.0]);
    match variation {
        Variation::Plain => {}
        Variation::AnotherChildFirst => {
            joints.insert(2, joint(70, 1, [5.0, -10.0, 0.0]));
            // The foot's parent, the knee, moves to index 3.
            joints[4].parent = 3;
        }
        Variation::RootTranslationTrack => tracks.push(constant(1, 0, 14, [50.0, 50.0, 50.0, 0.0])),
    }
    let pose = posed(&joints, &one(MotionSpec::of(2, tracks)), 0.0, IN_PLACE).expect("the pose");
    let skeleton = Skeleton::new(&joints).expect("whole");
    let index = |no: u8| skeleton.index(no).expect("joint");
    assert!(near(position(&pose, index(14)), Vec3::new(-9.0, 87.0, 0.0)));
    assert_eq!(
        pose.locals[index(14)].translation,
        Vec3::new(-9.0, -13.0, 0.0)
    );
    assert!(near(position(&pose, index(16)), Vec3::new(-9.0, 27.0, 0.0)));
    assert!((position(&pose, index(15)).distance(position(&pose, index(14))) - 44.0).abs() < 1e-3);
}

#[rstest]
#[case::no_track(None, Vec3::new(0.0, -44.0, 0.0))]
#[case::a_translation_track(Some([1.0, 2.0, 3.0]), Vec3::new(1.0, 2.0, 3.0))]
fn a_joint_s_translation_is_its_track_or_its_offset(
    #[case] track: Option<[f32; 3]>,
    #[case] translation: Vec3,
) {
    let joints = &leg()[..3];
    let turn = Quat::from_rotation_y(0.5);
    let mut tracks = vec![constant(0, 0, 15, turn.to_array())];
    if let Some([x, y, z]) = track {
        tracks.push(constant(1, 0, 15, [x, y, z, 0.0]));
    }
    let pose = posed(joints, &one(MotionSpec::of(2, tracks)), 0.0, IN_PLACE).expect("the pose");
    assert_eq!(pose.locals[2].translation, translation);
    assert!(pose.locals[2].rotation.angle_between(turn) < 1e-6);
    assert_eq!(pose.locals[1].rotation, Quat::IDENTITY);
    assert_eq!(
        pose.locals[0],
        Trs {
            translation: Vec3::new(0.0, 100.0, 0.0),
            ..Trs::IDENTITY
        }
    );
    assert!(pose.chains.is_empty() && pose.unmatched.is_empty());
}

/// The root tracks: the translation from 0 to (10, 2, 3) over 10 frames, the rotation a turn
/// of 0.1 radian about y per frame.
fn travelling() -> Motions {
    let turns: Vec<([f32; 4], u32)> = (0u8..=10)
        .map(|frame| (Quat::from_rotation_y(0.1 * f32::from(frame)).to_array(), 1))
        .collect();
    one(MotionSpec::of(
        11,
        vec![
            keyed(
                TrackType::LinearKey,
                4,
                255,
                &[([0.0; 4], 10), ([10.0, 2.0, 3.0, 0.0], 1)],
            ),
            keyed(TrackType::Quaternion4, 3, 255, &turns),
        ],
    ))
}

#[rstest]
#[case::in_place(RootMode::InPlace, 4.0, Mirror::Off)]
#[case::travel_from_0(RootMode::Travel, 0.0, Mirror::Off)]
#[case::travel_from_4(RootMode::Travel, 4.0, Mirror::Off)]
#[case::mirrored(RootMode::Travel, 4.0, Mirror::On)]
fn the_root_tracks_place_the_model_as_the_caller_chooses(
    #[case] root: RootMode,
    #[case] start_frame: f32,
    #[case] mirror: Mirror,
) {
    let joints = &leg()[..1];
    let options = PoseOptions {
        root,
        start_frame,
        mirror,
    };
    let pose = posed(joints, &travelling(), 10.0, options).expect("the pose");
    let side = if mirror == Mirror::On { -1.0 } else { 1.0 };
    let (translation, rotation) = match root {
        RootMode::InPlace => (Vec3::ZERO, Quat::IDENTITY),
        RootMode::Travel => {
            let at = |frame: f32| Vec3::new(side * frame, 0.2 * frame, 0.3 * frame);
            let turn = |frame: f32| Quat::from_rotation_y(side * 0.1 * frame);
            let back = turn(start_frame).inverse();
            (back * (at(10.0) - at(start_frame)), back * turn(10.0))
        }
    };
    assert!(
        near(pose.placement.translation, translation),
        "{}",
        pose.placement.translation
    );
    assert!(pose.placement.rotation.angle_between(rotation) < 1e-5);
    assert!(near(
        position(&pose, 0),
        translation + rotation * Vec3::new(0.0, 100.0, 0.0)
    ));
}

#[rstest]
#[case::calc_ik2(29, Error::UnsupportedJointType(29))]
#[case::a_foot_type(3, Error::UnsupportedJointType(3))]
#[case::past_the_axes(35, Error::UnsupportedJointType(35))]
fn a_joint_type_with_no_solve_here_is_refused(#[case] jnt_type: u8, #[case] error: Error) {
    let motions = one(MotionSpec::of(2, leg_tracks(jnt_type, [-9.0, 27.0, 0.0])));
    assert_eq!(posed(&leg(), &motions, 0.0, IN_PLACE), Err(error));
}

#[rstest]
#[case::no_knee(&[0, 1, 3], Error::IncompleteChain { root_no: 14, missing: 15 })]
#[case::no_foot(&[0, 1, 2], Error::IncompleteChain { root_no: 14, missing: 16 })]
fn a_limb_without_its_joints_is_refused(#[case] kept: &[usize], #[case] error: Error) {
    let joints: Vec<Joint> = kept
        .iter()
        .map(|&index| leg()[index])
        .map(|mut joint| {
            joint.parent = 255;
            joint
        })
        .collect();
    let motions = one(MotionSpec::of(2, leg_tracks(23, [-9.0, 27.0, 0.0])));
    assert_eq!(posed(&joints, &motions, 0.0, IN_PLACE), Err(error));
}

#[test]
fn a_track_for_a_joint_the_skeleton_lacks_is_listed_and_skipped() {
    let mut tracks = leg_tracks(23, [-9.0, 27.0, 0.0]);
    tracks.push(constant(0, 0, 99, [0.0, 1.0, 0.0, 0.0]));
    tracks.push(constant(1, 0, 42, [1.0, 1.0, 1.0, 0.0]));
    let pose = posed(&leg(), &one(MotionSpec::of(2, tracks)), 0.0, IN_PLACE).expect("the pose");
    assert_eq!(pose.unmatched, vec![42, 99]);
    assert!(near(position(&pose, 3), Vec3::new(-9.0, 27.0, 0.0)));
}

#[rstest]
#[case::one_joint(vec![joint(0, 255, [0.0; 3])], None)]
#[case::the_leg(leg(), None)]
#[case::a_number_twice(
    vec![joint(0, 255, [0.0; 3]), joint(0, 0, [0.0; 3])],
    Some(Error::DuplicateJoint { no: 0, first: 0, second: 1 })
)]
#[case::its_own_parent(vec![joint(0, 0, [0.0; 3])], Some(Error::ParentCycle { index: 0 }))]
#[case::a_cycle_of_two(
    vec![joint(0, 255, [0.0; 3]), joint(1, 2, [0.0; 3]), joint(2, 1, [0.0; 3])],
    Some(Error::ParentCycle { index: 1 })
)]
fn a_skeleton_has_one_joint_per_number_and_no_cycle(
    #[case] joints: Vec<Joint>,
    #[case] error: Option<Error>,
) {
    let skeleton = Skeleton::new(&joints);
    assert_eq!(skeleton.as_ref().err(), error.as_ref());
    if let Ok(skeleton) = skeleton {
        assert_eq!(skeleton.len(), joints.len());
        assert_eq!(skeleton.index(joints[0].no), Some(0));
    }
}
