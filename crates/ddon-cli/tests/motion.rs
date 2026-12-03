//! `motion export` and `motion import` over synthetic motion lists: each list comes back byte
//! for byte from its document and sidecar, an edited track is encoded again in its codec or
//! laid out again, and an edit that cannot be written alone is reported `not-applied`.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod motion_gltf;

use ddon_cli::motion::{
    Container, ExportOptions, Exported, ImportSource, Imported, ListSource, ModelDocument, Outcome,
    RigSource, RootChoice, export, import,
};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::motion_list::MotionList;
use ddon_client::motion_list::codec::{self, ParamEx, TrackType};
use ddon_client::motion_list::relayout::fit;
use glam::{Mat4, Quat, Vec3};
use gltf::json::animation::Property;
use gltf::json::{Index, Node, Root, Scene, Skin};
use motion_gltf::{edit_channel, node_numbered, replace_channel, walk};
use rstest::rstest;

/// One track: its `MOTION_PARAM` header bytes, value, range and bottom, and keys.
#[derive(Clone, Debug)]
struct TrackSpec {
    kind: u8,
    usage: u8,
    jnt_type: u8,
    jnt_no: u8,
    value: [f32; 4],
    ex: Option<ParamEx>,
    keys: Vec<u8>,
}

/// One motion: its frame count, `info` (`attr:16 kf_num:5 seq_num:3 duplicate:3`) and tracks.
#[derive(Clone, Debug)]
struct MotionSpec {
    frame_num: u32,
    info: u32,
    tracks: Vec<TrackSpec>,
}

fn small(value: usize) -> u32 {
    u32::try_from(value).expect("a small value")
}

fn floats(values: [f32; 4]) -> impl Iterator<Item = u8> {
    values.into_iter().flat_map(f32::to_le_bytes)
}

/// A PC motion list whose table entry `k` is `table[k]`'s motion, `None` for a null entry:
/// each motion's `MOTION_INFO`, its `MOTION_PARAM`s, their `MOTION_PARAM_EX` records and their
/// keys one after another, every offset from the file's start.
fn lmt(specs: &[MotionSpec], table: &[Option<usize>]) -> Vec<u8> {
    let start = 8 + 4 * table.len();
    let mut data = Vec::new();
    let mut at = Vec::new();
    for spec in specs {
        at.push(data.len());
        let params = data.len() + 0x3c;
        let exes = params + 0x24 * spec.tracks.len();
        let with_ex = spec.tracks.iter().filter(|t| t.ex.is_some()).count();
        let mut keys = exes + 0x20 * with_ex;
        data.extend(small(start + params).to_le_bytes());
        data.extend(small(spec.tracks.len()).to_le_bytes());
        data.extend(spec.frame_num.to_le_bytes());
        data.extend((-1i32).to_le_bytes());
        data.extend(floats([0.0; 4]));
        data.extend(floats([0.0, 0.0, 0.0, 1.0]));
        data.extend(spec.info.to_le_bytes());
        data.extend([0; 8]);
        let mut ex_at = exes;
        for track in &spec.tracks {
            data.extend([track.kind, track.usage, track.jnt_type, track.jnt_no]);
            data.extend(1.0f32.to_le_bytes());
            data.extend(small(track.keys.len()).to_le_bytes());
            data.extend(small(start + keys).to_le_bytes());
            data.extend(floats(track.value));
            data.extend(track.ex.map_or(0, |_| small(start + ex_at)).to_le_bytes());
            ex_at += track.ex.map_or(0, |_| 0x20);
            keys += track.keys.len();
        }
        for ex in spec.tracks.iter().filter_map(|track| track.ex) {
            data.extend(floats(ex.range));
            data.extend(floats(ex.bottom));
        }
        for track in &spec.tracks {
            data.extend(&track.keys);
        }
    }
    let mut file = Vec::new();
    file.extend(*b"LMT\0");
    file.extend(67u16.to_le_bytes());
    file.extend(
        u16::try_from(table.len())
            .expect("a short table")
            .to_le_bytes(),
    );
    for entry in table {
        let offset = entry
            .and_then(|index| at.get(index).copied())
            .map_or(0, |at| small(start + at));
        file.extend(offset.to_le_bytes());
    }
    file.extend(data);
    file
}

/// A keyed track of `kind` and `usage` on joint `no`, `(value, frames)` each key, with `ex`.
fn keyed(
    kind: TrackType,
    usage: u8,
    no: u8,
    ex: Option<ParamEx>,
    keys: &[([f32; 4], u32)],
) -> TrackSpec {
    TrackSpec {
        kind: kind.code(),
        usage,
        jnt_type: 0,
        jnt_no: no,
        value: [0.0; 4],
        ex,
        keys: keys
            .iter()
            .flat_map(|&(value, frames)| {
                codec::encode(kind, value, frames, ex.as_ref()).expect("encodes")
            })
            .collect(),
    }
}

/// A constant track of `usage` on joint `no`.
fn constant(usage: u8, jnt_type: u8, no: u8, value: [f32; 4]) -> TrackSpec {
    let kind = if usage == 0 || usage == 3 {
        TrackType::Quaternion3Const
    } else {
        TrackType::Vector3Const
    };
    TrackSpec {
        kind: kind.code(),
        usage,
        jnt_type,
        jnt_no: no,
        value,
        ex: None,
        keys: Vec::new(),
    }
}

/// A rotation about x by `angle` radians.
fn about_x(angle: f32) -> [f32; 4] {
    Quat::from_rotation_x(angle).to_array()
}

/// The range and bottom of a `T_QUATKEY_48` track that turns about x up to 0.5 radians.
const TURN: ParamEx = ParamEx {
    range: [0.3, 0.0, 0.0, 0.05],
    bottom: [0.0, 0.0, 0.0, 0.95],
};

/// The hip (joint 0) turning about x over 5 frames, keyed at 0 and 4.
fn turning() -> TrackSpec {
    keyed(
        TrackType::QuatKey48,
        0,
        0,
        Some(TURN),
        &[(about_x(0.0), 4), (about_x(0.4), 0)],
    )
}

/// The hip's height over 5 frames.
fn bobbing() -> TrackSpec {
    keyed(
        TrackType::LinearKey,
        1,
        0,
        None,
        &[([0.0, 100.0, 0.0, 0.0], 4), ([0.0, 98.0, 0.0, 0.0], 0)],
    )
}

/// The root's travel: forward by 10 over 5 frames, and its rotation.
fn travelling() -> Vec<TrackSpec> {
    vec![
        keyed(
            TrackType::LinearKey,
            4,
            255,
            None,
            &[([0.0, 0.0, 0.0, 0.0], 4), ([0.0, 0.0, 10.0, 0.0], 0)],
        ),
        constant(3, 0, 255, [0.0, 0.0, 0.0, 1.0]),
    ]
}

/// The leg's limb: the thigh (14) naming joint type 23, the foot's (16) target and rotation.
fn limb() -> Vec<TrackSpec> {
    vec![
        constant(0, 23, 14, [0.0, 0.0, 0.0, 1.0]),
        keyed(
            TrackType::LinearKey,
            1,
            16,
            None,
            &[([-9.0, 27.0, 5.0, 0.0], 4), ([-9.0, 30.0, 8.0, 0.0], 0)],
        ),
        constant(0, 0, 16, [0.0, 0.0, 0.0, 1.0]),
    ]
}

fn motion(tracks: Vec<TrackSpec>) -> MotionSpec {
    MotionSpec {
        frame_num: 5,
        info: 0,
        tracks,
    }
}

/// A leg's model document as `model export` writes it: the hip (0) at 100 above the origin,
/// the thigh (14), the knee (15) and the foot (16), each node's matrix its offset, one skin.
fn leg_document(hip_matrix: Option<[f32; 16]>) -> Vec<u8> {
    let joints: [(u8, Option<u32>, [f32; 3]); 4] = [
        (0, None, [0.0, 100.0, 0.0]),
        (14, Some(0), [-9.0, -13.0, 0.0]),
        (15, Some(1), [0.0, -44.0, 0.0]),
        (16, Some(2), [0.0, -44.0, 0.0]),
    ];
    let mut root = Root::default();
    for (index, (no, parent, offset)) in joints.iter().enumerate() {
        let mut matrix = [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, offset[0], offset[1],
            offset[2], 1.0,
        ];
        if index == 0
            && let Some(hip) = hip_matrix
        {
            matrix = hip;
        }
        let extras = serde_json::json!({
            "no": no, "parent": parent.unwrap_or(255), "symmetry": no,
            "radius": 1.0, "length": 1.0, "offset": offset,
        });
        root.push(Node {
            matrix: Some(matrix),
            name: Some(format!("joint_{index}")),
            extras: Some(
                serde_json::value::RawValue::from_string(extras.to_string()).expect("JSON"),
            ),
            ..Node::default()
        });
    }
    for (index, (_, parent, _)) in joints.iter().enumerate() {
        if let Some(parent) = parent {
            let child = Index::new(u32::try_from(index).expect("small"));
            root.nodes[usize::try_from(*parent).expect("small")]
                .children
                .get_or_insert_with(Vec::new)
                .push(child);
        }
    }
    root.push(Skin {
        extensions: None,
        extras: None,
        inverse_bind_matrices: None,
        joints: (0..4).map(Index::new).collect(),
        name: None,
        skeleton: None,
    });
    let scene = root.push(Scene {
        extensions: None,
        extras: None,
        name: None,
        nodes: vec![Index::new(0)],
    });
    root.scene = Some(scene);
    root.to_vec().expect("the document writes")
}

/// The rig a test exports on.
#[derive(Clone, Copy, Debug)]
enum On {
    Leg,
    NoModel,
}

/// `lists` exported on `on`, `root` as the root choice, as a GLB file.
fn exported(lists: &[(&str, &[u8])], on: On, root: RootChoice) -> Result<Exported, String> {
    let document = leg_document(None);
    let no_buffer = |uri: &str| Err(format!("no {uri}"));
    let rig = match on {
        On::Leg => RigSource::Model(ModelDocument {
            document: &document,
            buffer: &no_buffer,
        }),
        On::NoModel => RigSource::None,
    };
    let sources: Vec<ListSource<'_>> = lists
        .iter()
        .map(|(name, bytes)| ListSource {
            path: format!("{name}.lmt"),
            name: (*name).to_owned(),
            bytes,
        })
        .collect();
    let options = ExportOptions {
        motions: None,
        root,
        layout: Layout::Pc,
        container: Container::Glb,
        name: "out".to_owned(),
        uri_prefix: String::new(),
    };
    export(&sources, &rig, &options).map_err(|error| error.0)
}

/// The lists of `document` and `exported`'s sidecar.
fn imported(document: &[u8], exported: &Exported) -> Imported {
    let no_buffer = |uri: &str| Err(format!("no {uri}"));
    import(&ImportSource {
        document,
        buffer: &no_buffer,
        sidecar: &exported.sidecar,
    })
    .expect("the lists import")
}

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
    let no_buffer = |uri: &str| Err(format!("no {uri}"));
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
        refused.0,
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
#[case::a_d_motion_motion(
    On::Leg,
    1 << 24,
    Edit::TurnEveryKey,
    Expect::NotApplied("shares its records")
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
#[case::a_key_added(0, 0, vec![(0.0, about_x(0.0)), (2.0, about_x(0.25)), (4.0, about_x(0.4))], Expect::Relaid("3 keys of QUATKEY_48 appended"))]
#[case::a_key_moved(0, 0, vec![(0.0, about_x(0.0)), (3.0, about_x(0.4))], Expect::Relaid("3 keys of QUATKEY_48 appended"))]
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
