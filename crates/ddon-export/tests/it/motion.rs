//! `motion export` and `motion import` over synthetic motion lists: each list comes back byte
//! for byte from its document and sidecar, an edited track is encoded again in its codec or
//! laid out again, and an edit that cannot be written alone is reported `not-applied`.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::fixture::motion_gltf;
use ddon_client_test::fixture::motion_lists;

use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::motion_list::codec::{self, ParamEx, TrackType};
use ddon_client::motion_list::region::MotionBlock;
use ddon_client::motion_list::relayout::fit;
use ddon_client::motion_list::{MotionList, Motions};
use ddon_export::motion::{
    Container, ExportOptions, ImportSource, ListSource, ModelDocument, Outcome, RigSource,
    RootChoice, export, import,
};
use glam::{Mat4, Quat, Vec3};
use gltf::json::Node;
use gltf::json::animation::Property;
use motion_gltf::{edit_channel, edit_document, node_numbered, reordered, replace_channel, walk};
use motion_lists::{
    MotionSpec, On, TrackSpec, about_x, bobbing, constant, exported, imported, keyed, leg_document,
    limb, lmt, motion, travelling, turning,
};
use rstest::rstest;

#[rstest]
#[case::one_motion(vec![motion(vec![turning(), bobbing()])], vec![Some(0)], On::Leg, &["x_000"])]
#[case::many_motions(
    vec![motion(vec![turning()]), motion(vec![bobbing()]), motion(vec![turning(), bobbing()])],
    vec![Some(0), Some(1), Some(2)],
    On::Leg,
    &["x_000", "x_001", "x_002"]
)]
#[case::a_null_slot(
    vec![motion(vec![turning()]), motion(vec![bobbing()])],
    vec![Some(0), None, Some(1)],
    On::Leg,
    &["x_000", "x_002"]
)]
#[case::a_constant_track(
    vec![motion(vec![constant(0, 0, 15, about_x(0.2)), bobbing()])],
    vec![Some(0)],
    On::Leg,
    &["x_000"]
)]
#[case::a_chain_baked(vec![motion(limb())], vec![Some(0)], On::Leg, &["x_000"])]
#[case::a_joint_the_model_lacks(
    vec![motion(vec![turning(), keyed(TrackType::LinearKey, 1, 99, None, &[([1.0; 4], 0)])])],
    vec![Some(0)],
    On::Leg,
    &["x_000"]
)]
#[case::no_model(
    vec![motion(vec![turning(), bobbing()]), motion(limb())],
    vec![Some(0), Some(1)],
    On::NoModel,
    &["x_000", "x_001"]
)]
fn a_list_comes_back_byte_for_byte(
    #[case] specs: Vec<MotionSpec>,
    #[case] table: Vec<Option<usize>>,
    #[case] on: On,
    #[case] animations: &[&str],
) {
    let original = lmt(&specs, &table);
    for root in [RootChoice::Travel, RootChoice::InPlace] {
        let exported = exported(&[("x", &original)], on, root).expect("the list exports");
        let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document validates");
        let names: Vec<&str> = gltf.animations().filter_map(|a| a.name()).collect();
        assert_eq!(names, animations);
        let back = imported(&exported.document, &exported);
        assert_eq!(back.lists[0].bytes, original, "{root:?}");
        assert!(back.lists[0].identical);
        assert!(
            back.report.iter().all(|r| r.outcome == Outcome::Kept),
            "{:?}",
            back.report
        );
    }
}

#[rstest]
#[case::travel(RootChoice::Travel, 2)]
#[case::in_place(RootChoice::InPlace, 0)]
fn the_root_motion_node_carries_the_travel_or_nothing(
    #[case] root: RootChoice,
    #[case] channels: usize,
) {
    let original = lmt(
        &[motion([vec![bobbing()], travelling()].concat())],
        &[Some(0)],
    );
    let exported = exported(&[("x", &original)], On::Leg, root).expect("the list exports");
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document validates");
    let root_motion = gltf
        .nodes()
        .find(|node| node.name() == Some("root_motion"))
        .expect("a root_motion node");
    let animation = gltf.animations().next().expect("an animation");
    let on_root = animation
        .channels()
        .filter(|channel| channel.target().node().index() == root_motion.index())
        .count();
    assert_eq!(on_root, channels);
    let walked = walk(&exported.document, "x_000");
    assert_eq!(walked.rest[root_motion.index()], Mat4::IDENTITY);
    let forward = walked.frames[4][root_motion.index()].w_axis.z;
    let expected = if root == RootChoice::Travel {
        10.0
    } else {
        0.0
    };
    assert!((forward - expected).abs() < 1e-4, "{forward}");
    let back = imported(&exported.document, &exported);
    assert_eq!(back.lists[0].bytes, original);
}

#[test]
fn a_baked_limb_s_end_reaches_its_target() {
    let original = lmt(&[motion(limb())], &[Some(0)]);
    let exported =
        exported(&[("x", &original)], On::Leg, RootChoice::InPlace).expect("the list exports");
    let walked = walk(&exported.document, "x_000");
    let foot = node_numbered(&exported.document, 16);
    let at = walked.frames[0][foot].w_axis.truncate();
    assert!(at.distance(Vec3::new(-9.0, 27.0, 5.0)) < 1e-3, "{at}");
    let chains = &exported.sidecar.lists[0].motions[0].chains;
    assert_eq!(chains.len(), 1);
    assert_eq!((chains[0].root_no, chains[0].end_no), (14, 16));
}

#[test]
fn a_joint_number_the_model_lacks_is_listed_and_its_track_kept() {
    let lacking = keyed(TrackType::LinearKey, 1, 99, None, &[([1.0; 4], 0)]);
    let original = lmt(&[motion(vec![turning(), lacking])], &[Some(0)]);
    let exported =
        exported(&[("x", &original)], On::Leg, RootChoice::Travel).expect("the list exports");
    assert_eq!(
        exported.lists[0]
            .unmatched
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [99]
    );
    assert_eq!(exported.sidecar.lists[0].motions[0].unmatched, [99]);
}

#[test]
fn a_node_whose_matrix_is_not_a_transform_is_refused() {
    let sheared = [
        1.0, 0.0, 0.0, 0.0, 0.5, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 100.0, 0.0, 1.0,
    ];
    let document = leg_document(Some(sheared));
    let original = lmt(&[motion(vec![turning()])], &[Some(0)]);
    let no_buffer = |uri: &str| {
        Err(ddon_export::gltf_builder::BufferError::Missing(format!(
            "no {uri}"
        )))
    };
    let rig = RigSource::Model(ModelDocument {
        document: &document,
        buffer: &no_buffer,
    });
    let source = ListSource {
        path: "x.lmt".to_owned(),
        name: "x".to_owned(),
        bytes: &original,
    };
    let options = ExportOptions {
        motions: None,
        root: RootChoice::Travel,
        layout: Layout::Pc,
        container: Container::Glb,
        name: "out".to_owned(),
        uri_prefix: String::new(),
    };
    let refused = export(&[source], &rig, &options).expect_err("the export is refused");
    assert_eq!(
        refused.to_string(),
        "joint_0: its matrix is not a rotation, translation and positive scale"
    );
}

/// How a test edits the hip's rotation channel.
#[derive(Clone, Copy, Debug)]
enum Edit {
    /// Every key turned 10 degrees about the joint's x.
    TurnEveryKey,
    /// Frame 2 alone, between the track's keys.
    BetweenKeys,
}

/// The hip's rotation keys of the list's motion 0, decoded.
fn hip_keys(bytes: &[u8]) -> (Vec<[f32; 4]>, ParamEx) {
    let motions = match MotionList::read(bytes, Layout::Pc).expect("reads") {
        MotionList::V67(motions) => Some(motions),
        MotionList::Unknown { .. } => None,
    }
    .expect("a version 67 list");
    let motion = motions.motion(0).expect("reads").expect("a motion");
    let tracks = motion.tracks().expect("tracks");
    let track = tracks
        .iter()
        .find(|track| track.kind == TrackType::QuatKey48)
        .expect("the hip's rotation");
    let keys = track.keys().expect("keys");
    (
        keys.iter().map(|key| key.value).collect(),
        track.ex.expect("a range"),
    )
}

#[rstest]
#[case::every_key_turned_on_the_model(On::Leg, 0, Edit::TurnEveryKey, Expect::ReEncoded)]
#[case::every_key_turned_with_no_model(On::NoModel, 0, Edit::TurnEveryKey, Expect::ReEncoded)]
#[case::a_d_motion_motion_with_no_motion_naming_its_block(
    On::Leg,
    1 << 24,
    Edit::TurnEveryKey,
    Expect::NotApplied("no other motion names its MOTION_PARAM block")
)]
#[case::between_its_keys(On::Leg, 0, Edit::BetweenKeys, Expect::Relaid("keys of QUATKEY_48"))]
fn an_edited_track_is_encoded_again_or_not_applied(
    #[case] on: On,
    #[case] info: u32,
    #[case] edit: Edit,
    #[case] expected: Expect,
) {
    let spec = MotionSpec {
        frame_num: 5,
        info,
        tracks: vec![turning(), bobbing()],
    };
    let original = lmt(&[spec], &[Some(0)]);
    let exported =
        exported(&[("x", &original)], on, RootChoice::InPlace).expect("the list exports");
    let hip = node_numbered(&exported.document, 0);
    let turn = Quat::from_rotation_x(10f32.to_radians());
    let document = edit_channel(
        &exported.document,
        "x_000",
        hip,
        Property::Rotation,
        |key, q| {
            if matches!(edit, Edit::TurnEveryKey) || key == 2 {
                let turned = Quat::from_slice(q) * turn;
                q.copy_from_slice(&turned.to_array());
            }
        },
    );
    let back = imported(&document, &exported);
    let outcome = &back.report[0].outcome;
    assert_eq!(back.report[1].outcome, Outcome::Kept);
    assert!(expected.matches(outcome), "{outcome:?}");
    if let Expect::Relaid(_) = expected {
        let (keys, _) = hip_keys(&back.lists[0].bytes);
        let turned = (Quat::from_slice(&hip_keys(&original).0[0])
            .slerp(Quat::from_slice(&hip_keys(&original).0[1]), 0.5)
            * turn)
            .to_array();
        assert!(keys.iter().any(|key| {
            (Quat::from_array(*key)
                .normalize()
                .dot(Quat::from_array(turned)))
            .abs()
                > 0.9999
        }));
    } else if let Expect::NotApplied(_) = expected {
        assert_eq!(back.lists[0].bytes, original);
    } else {
        let (keys, ex) = hip_keys(&back.lists[0].bytes);
        let steps = codec::steps(TrackType::QuatKey48, Some(&ex)).expect("steps");
        for (key, angle) in keys.iter().zip([0.0f32, 0.4]) {
            let wanted = (Quat::from_rotation_x(angle) * turn).to_array();
            for at in 0..4 {
                let step = steps[at].expect("stored");
                assert!(
                    (key[at] - wanted[at]).abs() <= step + 1e-6,
                    "{key:?} {wanted:?}"
                );
            }
        }
    }
}

/// What became of an edited track.
#[derive(Clone, Copy, Debug)]
enum Expect {
    ReEncoded,
    /// Laid out again, its report naming the text.
    Relaid(&'static str),
    /// Not written, its reason naming the text.
    NotApplied(&'static str),
}

impl Expect {
    fn matches(self, outcome: &Outcome) -> bool {
        match (self, outcome) {
            (Self::ReEncoded, Outcome::ReEncoded) => true,
            (Self::Relaid(text), Outcome::Relaid(what)) => what.contains(text),
            (Self::NotApplied(text), Outcome::NotApplied(why)) => why.contains(text),
            _ => false,
        }
    }
}

/// A keyed track of `kind`, its range and bottom fitted to its keys, `(value, frames)` each.
fn fitted(kind: TrackType, usage: u8, no: u8, keys: &[([f32; 4], u32)]) -> TrackSpec {
    let values: Vec<[f32; 4]> = keys.iter().map(|(value, _)| *value).collect();
    keyed(kind, usage, no, Some(fit(&values)), keys)
}

/// A motion of 5 frames: the hip turning and bobbing, joint 1's constant translation and
/// rotation, joint 2's 4-bit rotation and `u8`-framed translation.
fn laid_out(info: u32) -> MotionSpec {
    MotionSpec {
        frame_num: 5,
        info,
        tracks: vec![
            turning(),
            bobbing(),
            constant(1, 0, 1, [1.0, 2.0, 3.0, 0.0]),
            constant(0, 0, 1, about_x(0.1)),
            fitted(
                TrackType::Polar3Key32,
                0,
                2,
                &[(about_x(0.0), 4), (about_x(0.3), 0)],
            ),
            fitted(
                TrackType::LinearKey8,
                1,
                2,
                &[([0.0, 1.0, 0.0, 0.0], 4), ([2.0, 1.0, 0.0, 0.0], 0)],
            ),
        ],
    }
}

/// Each track of [`laid_out`]: its joint number and its channel's path.
const LAID_OUT: [(u8, Property); 6] = [
    (0, Property::Rotation),
    (0, Property::Translation),
    (1, Property::Translation),
    (1, Property::Rotation),
    (2, Property::Rotation),
    (2, Property::Translation),
];

const UP: [f32; 4] = [5.0, 6.0, 7.0, 0.0];

#[rstest]
#[case::a_key_added(0, 0, vec![(0.0, about_x(0.0)), (2.0, about_x(0.25)), (4.0, about_x(0.4))], Expect::Relaid("3 keys of QUATKEY_48 rewritten"))]
#[case::a_key_moved(0, 0, vec![(0.0, about_x(0.0)), (3.0, about_x(0.4))], Expect::Relaid("3 keys of QUATKEY_48 rewritten"))]
#[case::a_4_bit_gap_of_20(4, 0, vec![(0.0, about_x(0.0)), (20.0, about_x(0.3))], Expect::Relaid("1 keys split from long gaps; frame_num now 21"))]
#[case::a_u8_gap_of_300(5, 0, vec![(0.0, [0.0, 1.0, 0.0, 0.0]), (300.0, [2.0, 1.0, 0.0, 0.0])], Expect::Relaid("1 keys split from long gaps; frame_num now 301"))]
#[case::a_new_constant(2, 0, vec![(0.0, UP)], Expect::Relaid("its constant value written in place"))]
#[case::a_constant_rotation_keyed(3, 0, vec![(0.0, about_x(0.1)), (4.0, about_x(0.5))], Expect::Relaid("a constant made keyed takes"))]
#[case::a_d_motion_motion(0, 1 << 24, vec![(0.0, about_x(0.0)), (2.0, about_x(0.25)), (4.0, about_x(0.4))], Expect::NotApplied("D_MOTION"))]
#[case::a_key_off_the_frame_grid(0, 0, vec![(0.0, about_x(0.0)), (2.5, about_x(0.25)), (4.0, about_x(0.4))], Expect::NotApplied("off the 1/30 s frame grid"))]
fn a_channel_s_keys_lay_its_track_out_again(
    #[case] track: usize,
    #[case] info: u32,
    #[case] keys: Vec<(f32, [f32; 4])>,
    #[case] expected: Expect,
) {
    let original = lmt(&[laid_out(info)], &[Some(0)]);
    let exported =
        exported(&[("x", &original)], On::NoModel, RootChoice::InPlace).expect("the list exports");
    let (no, path) = LAID_OUT[track];
    let width = if path == Property::Rotation { 4 } else { 3 };
    let times: Vec<f32> = keys.iter().map(|(frame, _)| frame / 30.0).collect();
    let values: Vec<f32> = keys
        .iter()
        .flat_map(|(_, value)| value[..width].to_vec())
        .collect();
    let node = node_numbered(&exported.document, no);
    let document = replace_channel(&exported.document, "x_000", node, path, &times, &values);
    let back = imported(&document, &exported);
    for report in &back.report {
        if report.track == track {
            assert!(expected.matches(&report.outcome), "{:?}", report.outcome);
        } else {
            assert_eq!(report.outcome, Outcome::Kept, "track {}", report.track);
        }
    }
    let bytes = &back.lists[0].bytes;
    if let Expect::NotApplied(_) = expected {
        assert_eq!(*bytes, original);
        return;
    }
    let motions = match MotionList::read(bytes, Layout::Pc).expect("reads") {
        MotionList::V67(motions) => Some(motions),
        MotionList::Unknown { .. } => None,
    }
    .expect("a version 67 list");
    let motion = motions.motion(0).expect("reads").expect("motion 0");
    let edited = motion.tracks().expect("tracks")[track];
    let steps = codec::steps(edited.kind, edited.ex.as_ref()).unwrap_or([Some(0.0); 4]);
    for (frame, value) in &keys {
        let now = edited.sample(*frame).expect("samples");
        let flip = if now.iter().zip(value).map(|(a, b)| a * b).sum::<f32>() < 0.0 {
            -1.0
        } else {
            1.0
        };
        for at in 0..width {
            let step = steps[at].unwrap_or(0.0);
            assert!(
                (now[at] * flip - value[at]).abs() <= step + 1e-4,
                "{now:?} {value:?}"
            );
        }
    }
    assert_eq!(&bytes[..12], &original[..12]);
}

/// What an editor did to the document's nodes.
#[derive(Clone, Copy, Debug)]
enum Nodes {
    /// The nodes in another order: the node at `order[k]` is node `k`.
    Order([usize; 5]),
    /// A node the export drives none of, with no channel.
    ExtraStill,
    /// A node the export drives none of, with a channel of the animation on it.
    ExtraMoved,
    /// The thigh's node under another name.
    Renamed,
    /// A second node under the thigh's name.
    Twice,
}

/// The hip's rotation turned at every key, in `document`.
fn hip_turned(document: &[u8]) -> Vec<u8> {
    let turn = Quat::from_rotation_x(10f32.to_radians());
    let hip = node_numbered(document, 0);
    edit_channel(document, "x_000", hip, Property::Rotation, |_, q| {
        let turned = Quat::from_slice(q) * turn;
        q.copy_from_slice(&turned.to_array());
    })
}

#[rstest]
#[case::the_same_order(Nodes::Order([0, 1, 2, 3, 4]), None)]
#[case::reversed(Nodes::Order([4, 3, 2, 1, 0]), None)]
#[case::shuffled(Nodes::Order([2, 4, 0, 3, 1]), None)]
#[case::an_extra_node(Nodes::ExtraStill, None)]
#[case::an_extra_node_moved(
    Nodes::ExtraMoved,
    Some("moves `extra`, which the export has no joint for")
)]
#[case::a_missing_node(Nodes::Renamed, Some("no node named `joint_1`"))]
#[case::a_duplicate_name(Nodes::Twice, Some("2 nodes named `joint_1`"))]
fn a_document_s_nodes_are_found_by_name(#[case] nodes: Nodes, #[case] refused: Option<&str>) {
    let original = lmt(&[motion(vec![turning(), bobbing()])], &[Some(0)]);
    let exported =
        exported(&[("x", &original)], On::Leg, RootChoice::InPlace).expect("the list exports");
    let edited = hip_turned(&exported.document);
    let wanted = imported(&edited, &exported);
    assert_eq!(wanted.report[0].outcome, Outcome::ReEncoded);
    let extra = |root: &mut gltf::json::Root, name: &str| {
        root.push(Node {
            name: Some(name.to_owned()),
            ..Node::default()
        })
    };
    let still = |root: &mut gltf::json::Root| {
        extra(root, "extra");
    };
    let (untouched, document) = match nodes {
        Nodes::Order(order) => (
            reordered(&exported.document, &order),
            reordered(&edited, &order),
        ),
        Nodes::ExtraStill => (
            edit_document(&exported.document, still),
            edit_document(&edited, still),
        ),
        Nodes::ExtraMoved => {
            let moved = edit_document(&edited, |root| {
                let node = extra(root, "extra");
                let mut channel = root.animations[0].channels[0].clone();
                channel.target.node = node;
                root.animations[0].channels.push(channel);
            });
            (moved.clone(), moved)
        }
        Nodes::Renamed => {
            let renamed = edit_document(&edited, |root| {
                root.nodes[1].name = Some("thigh".to_owned());
            });
            (renamed.clone(), renamed)
        }
        Nodes::Twice => {
            let twice = edit_document(&edited, |root| {
                extra(root, "joint_1");
            });
            (twice.clone(), twice)
        }
    };
    let no_buffer = |uri: &str| {
        Err(ddon_export::gltf_builder::BufferError::Missing(format!(
            "no {uri}"
        )))
    };
    let source = |document| ImportSource {
        document,
        buffer: &no_buffer,
        sidecar: &exported.sidecar,
    };
    if let Some(text) = refused {
        let error = import(&source(&document)).expect_err("refused");
        assert!(error.to_string().contains(text), "{error}");
        return;
    }
    let same = imported(&untouched, &exported);
    assert!(same.lists[0].identical);
    assert!(
        same.report
            .iter()
            .all(|report| report.outcome == Outcome::Kept)
    );
    let back = imported(&document, &exported);
    assert_eq!(back.report, wanted.report);
    assert_eq!(back.lists[0].bytes, wanted.lists[0].bytes);
}

/// The leg's limb with the thigh's rotation keyed in `kind`: the thigh (14) naming joint type
/// 23, the foot's (16) target and rotation.
fn keyed_limb(kind: TrackType) -> Vec<TrackSpec> {
    let thigh = TrackSpec {
        jnt_type: 23,
        ..fitted(kind, 0, 14, &[(about_x(0.0), 4), (about_x(0.2), 0)])
    };
    let mut tracks = limb();
    tracks[0] = thigh;
    tracks
}

#[rstest]
#[case::the_parent_applied(TrackType::QuatKey48, Quat::from_rotation_x(0.1), None)]
#[case::the_parent_past_a_step_of_its_codec(
    TrackType::QAxisX32,
    Quat::from_rotation_z(0.1),
    Some("the limb of joints 14, 15 and 16 is written together, and its track 0 was not applied")
)]
fn a_limb_s_tracks_are_written_together(
    #[case] kind: TrackType,
    #[case] turn: Quat,
    #[case] held_back: Option<&str>,
) {
    let original = lmt(&[motion(keyed_limb(kind))], &[Some(0)]);
    let exported =
        exported(&[("x", &original)], On::Leg, RootChoice::InPlace).expect("the list exports");
    assert!(imported(&exported.document, &exported).lists[0].identical);
    let thigh = node_numbered(&exported.document, 14);
    let document = edit_channel(
        &exported.document,
        "x_000",
        thigh,
        Property::Rotation,
        |_, q| {
            let turned = Quat::from_slice(q) * turn;
            q.copy_from_slice(&turned.to_array());
        },
    );
    let back = imported(&document, &exported);
    let outcomes: Vec<&Outcome> = back.report.iter().map(|report| &report.outcome).collect();
    let Some(text) = held_back else {
        for outcome in &outcomes {
            assert!(
                matches!(outcome, Outcome::ReEncoded | Outcome::Relaid(_)),
                "{outcomes:?}"
            );
        }
        let again = exported_again(&back.lists[0].bytes);
        let thigh_of = |document: &[u8]| walk(document, "x_000");
        let (asked, given) = (thigh_of(&document), thigh_of(&again));
        assert_eq!(asked.frames.len(), given.frames.len());
        for (asked, given) in asked.frames.iter().zip(&given.frames) {
            for (a, g) in asked.iter().zip(given) {
                assert!(a.abs_diff_eq(*g, 0.05), "{a:?} {g:?}");
            }
        }
        return;
    };
    assert!(
        matches!(outcomes[0], Outcome::NotApplied(why) if why.contains("within one step")),
        "{outcomes:?}"
    );
    assert!(
        matches!(outcomes[1], Outcome::NotApplied(why) if why.contains(text)),
        "{outcomes:?}"
    );
    assert!(
        matches!(outcomes[2], Outcome::NotApplied(_)),
        "{outcomes:?}"
    );
    assert_eq!(back.lists[0].bytes, original);
}

/// The list `bytes` exported on the leg, its document.
fn exported_again(bytes: &[u8]) -> Vec<u8> {
    exported(&[("x", bytes)], On::Leg, RootChoice::InPlace)
        .expect("the list exports again")
        .document
}

/// The fields of a PC motion list.
fn fields(bytes: &[u8]) -> Motions {
    let motions = match MotionList::read(bytes, Layout::Pc).expect("the list reads") {
        MotionList::V67(motions) => Some(motions),
        MotionList::Unknown { .. } => None,
    };
    motions.expect("a version 67 list")
}

/// The `param` and `duplicate` of each motion of a list.
fn params(motions: &Motions) -> Vec<(Option<u32>, u8)> {
    motions
        .motions
        .iter()
        .flatten()
        .filter_map(|&number| match motions.blocks.get(number as usize) {
            Some(MotionBlock::Motion(info)) => Some((info.param, info.duplicate)),
            _ => None,
        })
        .collect()
}

/// Each track's key bytes in the motion at `entry`.
fn key_bytes(motions: &Motions, entry: usize) -> Vec<Vec<u8>> {
    let motion = motions.motion(entry).expect("reads").expect("a motion");
    let tracks = motion.tracks().expect("the tracks read");
    tracks
        .iter()
        .map(|track| track.key_bytes().expect("keys").to_vec())
        .collect()
}

#[rstest]
#[case::the_owner(0, [0, 0])]
#[case::the_sharer(1, [0, 0])]
fn an_edited_motion_that_shares_its_tracks_imports_with_its_own(
    #[case] edited: usize,
    #[case] duplicate: [u8; 2],
) {
    let spec = MotionSpec {
        frame_num: 5,
        info: 0,
        tracks: vec![turning(), bobbing()],
    };
    let sharer_spec = MotionSpec {
        frame_num: spec.frame_num,
        info: 0,
        tracks: Vec::new(),
    };
    let mut list = fields(&lmt(&[spec, sharer_spec], &[Some(0), Some(1)]));
    let owner = params(&list)[0].0;
    let sharer = list.motions[1].expect("a motion");
    if let Some(MotionBlock::Motion(info)) = list.blocks.get_mut(sharer as usize) {
        info.param = owner;
        info.duplicate = 1;
    }
    list.blocks.truncate(sharer as usize + 1);
    let original = MotionList::V67(list.clone())
        .write(Layout::Pc)
        .expect("the shared list writes");
    let exported =
        exported(&[("x", &original)], On::NoModel, RootChoice::InPlace).expect("the list exports");
    let hip = node_numbered(&exported.document, 0);
    let turn = Quat::from_rotation_x(10f32.to_radians());
    let document = edit_channel(
        &exported.document,
        &format!("x_{edited:03}"),
        hip,
        Property::Rotation,
        |_, q| {
            let turned = Quat::from_slice(q) * turn;
            q.copy_from_slice(&turned.to_array());
        },
    );
    let back = imported(&document, &exported);
    let edited_track = back
        .report
        .iter()
        .find(|report| report.motion == edited && report.track == 0)
        .expect("the edited track's line");
    assert!(
        Expect::Relaid("keys of QUATKEY_48").matches(&edited_track.outcome),
        "{:?}",
        edited_track.outcome
    );
    let relaid = fields(&back.lists[0].bytes);
    let other = 1 - edited;
    assert_eq!(key_bytes(&relaid, other), key_bytes(&list, other));
    assert_ne!(key_bytes(&relaid, edited)[0], key_bytes(&list, edited)[0]);
    let found = params(&relaid);
    assert_ne!(found[0].0, found[1].0);
    assert_eq!([found[0].1, found[1].1], duplicate);
}

#[test]
fn compact_relayout_of_motion_zero_keeps_in_place_reencode_of_motion_one_valid() {
    let original = lmt(&[laid_out(0), laid_out(0)], &[Some(0), Some(1)]);
    let exported =
        exported(&[("x", &original)], On::NoModel, RootChoice::InPlace).expect("the list exports");
    let hip = node_numbered(&exported.document, 0);
    // Add a key to motion 0 (forces compact relayout, shifting motion 1's offsets) and tweak
    // motion 1's existing key values in place.
    let times = [0.0_f32, 2.0 / 30.0, 4.0 / 30.0];
    let values: Vec<f32> = [about_x(0.0), about_x(0.25), about_x(0.4)]
        .into_iter()
        .flatten()
        .collect();
    let doc = replace_channel(
        &exported.document,
        "x_000",
        hip,
        Property::Rotation,
        &times,
        &values,
    );
    let turn = Quat::from_rotation_x(12f32.to_radians());
    let doc = edit_channel(&doc, "x_001", hip, Property::Rotation, |_, q| {
        let turned = Quat::from_slice(q) * turn;
        q.copy_from_slice(&turned.to_array());
    });
    let back = imported(&doc, &exported);
    let m0_t0 = back
        .report
        .iter()
        .find(|report| report.motion == 0 && report.track == 0)
        .expect("motion 0 track 0");
    let m1_t0 = back
        .report
        .iter()
        .find(|report| report.motion == 1 && report.track == 0)
        .expect("motion 1 track 0");
    assert!(
        Expect::Relaid("3 keys of QUATKEY_48 rewritten").matches(&m0_t0.outcome),
        "{:?}",
        m0_t0.outcome
    );
    assert_eq!(m1_t0.outcome, Outcome::ReEncoded);
    let parsed = MotionList::read(&back.lists[0].bytes, Layout::Pc).expect("reads compactly");
    assert_eq!(parsed.write(Layout::Pc), Ok(back.lists[0].bytes.clone()));
}
