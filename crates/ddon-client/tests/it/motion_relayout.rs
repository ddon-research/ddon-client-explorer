//! A motion list written again with edited tracks: new keys rewritten compactly in the game's
//! layout without leaving unreferenced blocks, long gaps split, constants written in place, and
//! unedited tracks kept bit for bit.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use crate::motion_builder;

use ddon_client::core::Resource;
use ddon_client::motion_list::codec::{self, ParamEx, TrackType};
use ddon_client::motion_list::region::{MotionBlock, MotionInfo};
use ddon_client::motion_list::relayout::{
    Change, FrameValue, Placement, Relaid, RelaidTrack, TrackEdit, fit,
};
use ddon_client::motion_list::track::Track;
use ddon_client::motion_list::{MotionList, Motions};
use ddon_client::{Error, Layout};
use glam::Quat;
use motion_builder::{MotionSpec, TrackSpec, motions, one};
use rstest::rstest;

const ROTATION: u8 = 0;
const TRANSLATION: u8 = 1;
const ROOT_ROTATION: u8 = 3;

/// A keyed track of `kind` and `usage` with a key at each of `keys`' frames.
fn keyed(kind: TrackType, usage: u8, keys: &[(u32, [f32; 4])]) -> TrackSpec {
    let values: Vec<[f32; 4]> = keys.iter().map(|(_, value)| *value).collect();
    let ex = kind.has_ex().then(|| fit(&values));
    let mut bytes = Vec::new();
    for (at, (frame, value)) in keys.iter().enumerate() {
        let frames = keys.get(at + 1).map_or(0, |(next, _)| next - frame);
        bytes.extend(codec::encode(kind, *value, frames, ex.as_ref()).expect("encodes"));
    }
    let mut track = TrackSpec::keyed(kind.code(), bytes, ex);
    track.usage = usage;
    track
}

/// A constant track of `kind` and `usage` holding `value`.
fn constant(kind: TrackType, usage: u8, value: [f32; 4]) -> TrackSpec {
    let mut track = TrackSpec::keyed(kind.code(), Vec::new(), None);
    track.usage = usage;
    track.value = value;
    track
}

fn turn(degrees: f32) -> [f32; 4] {
    Quat::from_rotation_y(degrees.to_radians()).to_array()
}

/// A motion of 10 frames: a `T_QUATKEY_48` rotation keyed at 0, 4 and 9, a `T_LINEARKEY_8`
/// translation at 0 and 9, a constant translation and a constant rotation.
fn spec() -> MotionSpec {
    MotionSpec::of(
        10,
        vec![
            keyed(
                TrackType::QuatKey48,
                ROTATION,
                &[(0, turn(0.0)), (4, turn(20.0)), (9, turn(30.0))],
            ),
            keyed(
                TrackType::LinearKey8,
                TRANSLATION,
                &[(0, [0.0, 1.0, 2.0, 0.0]), (9, [1.0, 1.0, 0.0, 0.0])],
            ),
            constant(TrackType::Vector3Const, TRANSLATION, [0.5, 0.25, 0.0, 0.0]),
            constant(TrackType::Quaternion3Const, ROTATION, turn(5.0)),
            keyed(
                TrackType::QAxisX32,
                ROOT_ROTATION,
                &[
                    (0, [0.0, 0.0, 0.0, 1.0]),
                    (9, Quat::from_rotation_x(0.5).to_array()),
                ],
            ),
        ],
    )
}

fn list(motions: Motions) -> MotionList {
    MotionList::V67(motions)
}

fn v67(bytes: &[u8]) -> Motions {
    match MotionList::read(bytes, Layout::Pc).expect("the relaid list reads") {
        MotionList::V67(motions) => motions,
        MotionList::Unknown { .. } => Motions {
            motions: Vec::new(),
            blocks: Vec::new(),
        },
    }
}

fn keys(frames: &[(u32, [f32; 4])]) -> Change {
    Change::Keys(
        frames
            .iter()
            .map(|&(frame, value)| FrameValue { frame, value })
            .collect(),
    )
}

fn edit(track: usize, change: Change) -> TrackEdit {
    TrackEdit {
        motion: 0,
        track,
        change,
    }
}

/// The value at `frame` of the keys an edit asked for, interpolated as the game samples.
fn wanted(kind: TrackType, frames: &[FrameValue], frame: f32) -> [f32; 4] {
    let keys: Vec<codec::Key> = frames
        .iter()
        .enumerate()
        .map(|(at, key)| codec::Key {
            frames: frames.get(at + 1).map_or(0, |next| next.frame - key.frame),
            value: key.value,
            raw: codec::RawKey::Float,
        })
        .collect();
    ddon_client::motion_list::param::sample(kind, &keys, frame).expect("samples")
}

/// Whether `a` and `b` lie within `steps` of each other, a rotation's sign aside.
fn within(a: [f32; 4], b: [f32; 4], steps: [Option<f32>; 4], slack: f32) -> bool {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let b = if dot < 0.0 { b.map(|v| -v) } else { b };
    (0..4).all(|at| (a[at] - b[at]).abs() <= steps[at].unwrap_or(0.0) + slack)
}

/// Checks `relaid` against `before` and the edits: the output parses cleanly with no
/// unreferenced blocks, every unedited track samples bit for bit as before at every frame, and
/// every edited one within one step of its keys.
fn check(before: &[u8], relaid: &Relaid, edits: &[TrackEdit], named: Option<&[(usize, usize)]>) {
    let after = &relaid.bytes;
    if let Some(named) = named {
        assert_eq!(after.len(), before.len());
        for (at, (old, new)) in before.iter().zip(after).enumerate() {
            if old != new {
                assert!(
                    named.iter().any(|&(start, end)| (start..end).contains(&at)),
                    "byte 0x{at:x} changed"
                );
            }
        }
    }
    let (old, new) = (v67(before), v67(after));
    assert!(
        new.blocks
            .iter()
            .all(|block| !matches!(block, MotionBlock::Unreferenced(_))),
        "relaid list must hold no unreferenced blocks"
    );
    let old_motion = old.motion(0).expect("reads").expect("motion 0");
    let new_motion = new.motion(0).expect("reads").expect("motion 0");
    let (old_tracks, new_tracks) = (
        old_motion.tracks().expect("tracks"),
        new_motion.tracks().expect("tracks"),
    );
    for (index, (was, now)) in old_tracks.iter().zip(&new_tracks).enumerate() {
        let change = edits
            .iter()
            .find(|edit| edit.track == index)
            .map(|edit| &edit.change);
        for frame in 0..new_motion.frame_num {
            check_frame(index, (was, now), change, frame);
        }
        if let Some(Change::Keys(_)) = change {
            let frames: u32 = now.keys().expect("keys").iter().map(|key| key.frames).sum();
            assert_eq!(frames, new_motion.frame_num - 1, "track {index}'s frames");
            assert_eq!(now.key_offset() % 4, 0);
            assert_eq!(now.ex_offset().map_or(0, |ex| ex % 16), 0);
        }
    }
}

/// Checks one frame of track `index` (before and after): unedited bit for bit, a new constant
/// exactly, new keys within one step.
fn check_frame(
    index: usize,
    (was, now): (&Track<'_>, &Track<'_>),
    change: Option<&Change>,
    frame: u32,
) {
    #[expect(clippy::cast_precision_loss, reason = "a small frame number")]
    let frame = frame as f32;
    let value = now.sample(frame).expect("samples");
    match change {
        None => assert_eq!(
            was.sample(frame).expect("samples").map(f32::to_bits),
            value.map(f32::to_bits),
            "track {index} frame {frame}"
        ),
        Some(Change::Constant(constant)) => assert_eq!(value, *constant),
        Some(Change::Keys(frames)) => {
            let steps = codec::steps(now.kind, now.ex.as_ref()).expect("steps");
            let want = wanted(now.kind, frames, frame);
            assert!(
                within(want, value, steps, 1e-3),
                "track {index} frame {frame}: {want:?} {value:?}"
            );
        }
    }
}

/// The one track a relayout of one edit reports.
fn only(relaid: &Relaid) -> &RelaidTrack {
    assert_eq!(relaid.tracks.len(), 1);
    &relaid.tracks[0]
}

fn relaid(motions: Motions, edits: &[TrackEdit]) -> (Vec<u8>, Result<Relaid, Error>) {
    let list = list(motions);
    let before = list.write(Layout::Pc).expect("writes");
    (before, list.with_edits(edits))
}

#[rstest]
#[case::a_key_added(vec![(0, turn(0.0)), (2, turn(10.0)), (4, turn(20.0)), (9, turn(30.0))], 0)]
#[case::a_key_moved(vec![(0, turn(0.0)), (6, turn(20.0)), (9, turn(30.0))], 0)]
#[case::one_key_held_to_the_end(vec![(0, turn(15.0))], 0)]
#[case::many_keys(
    (0u8..10).map(|frame| (u32::from(frame), turn(3.0 * f32::from(frame)))).collect(),
    0
)]
fn new_keys_are_rewritten_compactly_and_the_rest_kept(
    #[case] frames: Vec<(u32, [f32; 4])>,
    #[case] split: usize,
) {
    let motions = one(spec());
    let edits = [edit(0, keys(&frames))];
    let (before, result) = relaid(motions, &edits);
    let relaid = result.expect("relaid");
    check(&before, &relaid, &edits, None);
    let track = only(&relaid);
    assert_eq!(track.placement, Placement::Rewritten);
    assert_eq!(
        (track.kind, track.chosen, track.split),
        (TrackType::QuatKey48, None, split)
    );
    assert_eq!(track.frame_num, None);
    assert_eq!(
        MotionList::read(&relaid.bytes, Layout::Pc)
            .expect("reads")
            .write(Layout::Pc),
        Ok(relaid.bytes.clone())
    );
}

/// A motion of `frame_num` frames with one track of `kind` keyed at 0 and `frame_num − 1`.
fn long(kind: TrackType, usage: u8, frame_num: u32, ends: [[f32; 4]; 2]) -> Motions {
    motions(
        &[MotionSpec::of(
            frame_num,
            vec![keyed(
                kind,
                usage,
                &[(0, ends[0]), (frame_num - 1, ends[1])],
            )],
        )],
        &[Some(0)],
    )
}

#[rstest]
#[case::four_bits_at_their_maximum(TrackType::QuatKey48, ROTATION, 15, 0)]
#[case::four_bits_one_past(TrackType::QuatKey48, ROTATION, 16, 1)]
#[case::four_bits_twenty(TrackType::Polar3Key32, ROTATION, 20, 1)]
#[case::four_bits_many_past(TrackType::QuatKey40, ROTATION, 46, 3)]
#[case::a_u8_at_its_maximum(TrackType::LinearKey8, TRANSLATION, 255, 0)]
#[case::a_u8_one_past(TrackType::LinearKey8, TRANSLATION, 256, 1)]
#[case::a_u8_at_300(TrackType::LinearKey8, TRANSLATION, 300, 1)]
#[case::a_u16_at_its_maximum(TrackType::LinearKey16, TRANSLATION, 65_535, 0)]
#[case::a_u16_one_past(TrackType::LinearKey16, TRANSLATION, 65_536, 1)]
fn a_gap_past_its_field_is_split(
    #[case] kind: TrackType,
    #[case] usage: u8,
    #[case] gap: u32,
    #[case] split: usize,
) {
    let ends = if kind.is_rotation() {
        [turn(0.0), turn(40.0)]
    } else {
        [[0.0, 0.0, 0.0, 0.0], [3.0, 1.0, -2.0, 0.0]]
    };
    let motions = long(kind, usage, 2, ends);
    let edits = [edit(0, keys(&[(0, ends[0]), (gap, ends[1])]))];
    let (before, result) = relaid(motions, &edits);
    let relaid = result.expect("relaid");
    let track = only(&relaid);
    assert_eq!((track.split, track.keys), (split, split + 2));
    assert_eq!(track.frame_num, Some(gap + 1));
    if gap < 1_000 {
        check(&before, &relaid, &edits, None);
    }
    let after = v67(&relaid.bytes);
    let motion = after.motion(0).expect("reads").expect("motion");
    let frames: Vec<u32> = motion.tracks().expect("tracks")[0]
        .keys()
        .expect("keys")
        .iter()
        .map(|key| key.frames)
        .collect();
    let limit = codec::frame_limit(kind).expect("a limit");
    assert!(frames.iter().all(|frames| *frames <= limit));
    assert_eq!(frames.iter().sum::<u32>(), gap);
}

#[test]
fn a_new_constant_is_written_in_place() {
    let motions = one(spec());
    let motion = motions.motion(0).expect("reads").expect("motion 0");
    let record = motion.param_offset() as usize + 0x24 * 2;
    let value = [4.0, -1.0, 0.5, 0.0];
    let edits = [edit(2, Change::Constant(value))];
    let (before, result) = relaid(motions, &edits);
    let relaid = result.expect("relaid");
    assert_eq!(relaid.bytes.len(), before.len());
    check(
        &before,
        &relaid,
        &edits,
        Some(&[(record + 0x10, record + 0x20)]),
    );
    assert_eq!(relaid.tracks[0].placement, Placement::InPlace);
}

#[rstest]
#[case::a_rotation_takes_its_usage_s_type(3, TrackType::QuatKey48, vec![(0, turn(5.0)), (9, turn(45.0))])]
#[case::a_translation_takes_its_usage_s_type(2, TrackType::LinearKey8, vec![(0, [0.0; 4]), (9, [1.0, 2.0, 3.0, 0.0])])]
fn a_constant_given_keys_takes_a_keyed_type(
    #[case] track: usize,
    #[case] kind: TrackType,
    #[case] frames: Vec<(u32, [f32; 4])>,
) {
    let motions = one(spec());
    let edits = [edit(track, keys(&frames))];
    let (before, result) = relaid(motions, &edits);
    let relaid = result.expect("relaid");
    check(&before, &relaid, &edits, None);
    assert_eq!(
        (relaid.tracks[0].kind, relaid.tracks[0].chosen),
        (kind, Some(kind))
    );
}

#[rstest]
#[case::a_rotation(TrackType::Quaternion3Const, ROTATION, TrackType::QuatKey48)]
#[case::a_vector(TrackType::Vector3Const, TRANSLATION, TrackType::LinearKey16)]
fn a_constant_alone_in_its_usage_takes_the_default_type(
    #[case] kind: TrackType,
    #[case] usage: u8,
    #[case] chosen: TrackType,
) {
    let value = if kind.is_rotation() {
        turn(0.0)
    } else {
        [0.0; 4]
    };
    let motions = motions(
        &[MotionSpec::of(4, vec![constant(kind, usage, value)])],
        &[Some(0)],
    );
    let other = if kind.is_rotation() {
        turn(60.0)
    } else {
        [1.0, 1.0, 1.0, 0.0]
    };
    let edits = [edit(0, keys(&[(0, value), (3, other)]))];
    let (before, result) = relaid(motions, &edits);
    let relaid = result.expect("relaid");
    check(&before, &relaid, &edits, None);
    let RelaidTrack {
        kind, chosen: by, ..
    } = &relaid.tracks[0];
    assert_eq!((*kind, *by), (chosen, Some(chosen)));
}

/// The refusal's text of `error`.
fn why(error: &Error) -> String {
    error.to_string()
}

#[rstest]
#[case::no_keys(edit(0, keys(&[])), "there are none")]
#[case::not_from_zero(edit(0, keys(&[(1, turn(0.0)), (9, turn(1.0))])), "not at frame 0")]
#[case::not_rising(edit(0, keys(&[(0, turn(0.0)), (5, turn(1.0)), (5, turn(2.0))])), "do not rise")]
#[case::a_keyed_track_made_constant(edit(0, Change::Constant(turn(0.0))), "made constant")]
#[case::no_such_track(edit(9, Change::Constant([0.0; 4])), "no track at that index")]
#[case::no_such_motion(
    TrackEdit { motion: 3, track: 0, change: Change::Constant([0.0; 4]) },
    "no motion at that index"
)]
#[case::outside_the_codec(
    edit(4, keys(&[(0, [0.0, 0.0, 0.0, 1.0]), (9, turn(30.0))])),
    "within one step"
)]
fn an_edit_it_cannot_write_is_refused_by_name(#[case] edit: TrackEdit, #[case] text: &str) {
    let (_, result) = relaid(one(spec()), &[edit]);
    let error = result.expect_err("refused");
    assert!(why(&error).contains(text), "{error}");
}

#[test]
fn a_track_edited_twice_is_refused() {
    let edits = [
        edit(2, Change::Constant([0.0; 4])),
        edit(2, Change::Constant([1.0; 4])),
    ];
    let (_, result) = relaid(one(spec()), &edits);
    assert!(why(&result.expect_err("refused")).contains("edited twice"));
}

/// A list of three motions, the second and the third naming the first's `MOTION_PARAM` block
/// with `duplicate` set as the game sets it: `D_MOTION` on each but the first in the table.
fn sharing(duplicate: u8) -> Motions {
    let sharer = MotionSpec {
        param: Some(0),
        ..MotionSpec::of(10, Vec::new())
    };
    let mut list = motions(
        &[spec(), sharer.clone(), sharer],
        &[Some(0), Some(1), Some(2)],
    );
    let owner = info(&list, 0).param;
    for entry in [1, 2] {
        let number = list.motions[entry].expect("a motion");
        if let Some(MotionBlock::Motion(motion)) = list.blocks.get_mut(number as usize) {
            motion.param = owner;
            motion.duplicate = duplicate;
        }
    }
    list
}

/// The `MOTION_INFO` of table entry `entry`.
fn info(list: &Motions, entry: usize) -> MotionInfo {
    let number = list.motions[entry].expect("a motion");
    let info = match list.blocks.get(number as usize) {
        Some(MotionBlock::Motion(info)) => Some(*info),
        _ => None,
    };
    info.expect("the entry names a MOTION_INFO")
}

/// Each track of the motion at `entry`: its type, value and key bytes.
fn track_bytes(list: &Motions, entry: usize) -> Vec<(TrackType, [f32; 4], Vec<u8>)> {
    let motion = list.motion(entry).expect("reads").expect("a motion");
    let tracks = motion.tracks().expect("the tracks read");
    tracks
        .iter()
        .map(|track| {
            let keys = track.key_bytes().expect("keys").to_vec();
            (track.kind, track.value, keys)
        })
        .collect()
}

/// An edit of one motion that shares its block gives it its own copy: the other two keep the
/// first block and their tracks, `D_MOTION` stays on each but the first that names a block, and
/// the list crosses to the PS4 layout and back.
#[rstest]
#[case::the_owner(0, [0, 0, 1])]
#[case::the_first_sharer(1, [0, 0, 1])]
#[case::the_second_sharer(2, [0, 1, 0])]
fn an_edited_motion_that_shares_its_tracks_gets_its_own(
    #[case] edited: usize,
    #[case] duplicate: [u8; 3],
) {
    let list = sharing(1);
    let edits = [
        TrackEdit {
            motion: edited,
            track: 2,
            change: Change::Constant([0.25, 0.5, 0.75, 0.0]),
        },
        TrackEdit {
            motion: edited,
            track: 0,
            change: keys(&[(0, turn(0.0)), (9, turn(40.0))]),
        },
    ];
    let (_, result) = relaid(list.clone(), &edits);
    let relaid = result.expect("relaid");
    let back = v67(&relaid.bytes);
    let params: Vec<Option<u32>> = (0..3).map(|entry| info(&back, entry).param).collect();
    let others: Vec<usize> = (0..3).filter(|&entry| entry != edited).collect();
    assert_eq!(params[others[0]], params[others[1]]);
    assert_ne!(params[edited], params[others[0]]);
    for &entry in &others {
        assert_eq!(
            track_bytes(&back, entry),
            track_bytes(&list, entry),
            "motion {entry}"
        );
    }
    let tracks = track_bytes(&back, edited);
    assert_eq!(tracks[2].1, [0.25, 0.5, 0.75, 0.0]);
    assert_ne!(tracks[0], track_bytes(&list, edited)[0]);
    assert_eq!(tracks[1..2], track_bytes(&list, edited)[1..2]);
    let found: Vec<u8> = (0..3).map(|entry| info(&back, entry).duplicate).collect();
    assert_eq!(found, duplicate);
    let ps4 = list_of(back)
        .write(Layout::Ps4)
        .expect("crosses to the PS4 layout");
    let pc = MotionList::read(&ps4, Layout::Ps4).expect("the PS4 file reads");
    assert_eq!(pc.write(Layout::Pc), Ok(relaid.bytes));
}

fn list_of(motions: Motions) -> MotionList {
    MotionList::V67(motions)
}

#[test]
fn a_list_whose_motions_share_their_tracks_with_no_edits_is_its_own_bytes() {
    let list = list(sharing(1));
    let bytes = list.write(Layout::Pc).expect("writes");
    assert_eq!(list.with_edits(&[]).map(|relaid| relaid.bytes), Ok(bytes));
}

/// A motion alone marked `D_MOTION`.
fn marked_alone() -> Motions {
    one(MotionSpec {
        info: 1 << 24,
        ..spec()
    })
}

#[rstest]
#[case::sharing_its_sequences(sharing(2), 1, "D_SEQUENCE")]
#[case::marked_d_motion_with_no_motion_naming_its_block(
    marked_alone(),
    0,
    "no other motion names its MOTION_PARAM block"
)]
fn a_motion_an_edit_cannot_own_is_refused_by_name(
    #[case] list: Motions,
    #[case] motion: usize,
    #[case] text: &str,
) {
    let (_, result) = relaid(
        list,
        &[TrackEdit {
            motion,
            track: 2,
            change: Change::Constant([0.0; 4]),
        }],
    );
    let error = result.expect_err("refused");
    assert!(why(&error).contains(text), "{error}");
}

#[test]
fn a_list_with_no_edits_is_its_own_bytes() {
    let list = list(motions(&[spec(), spec()], &[Some(0), None, Some(1)]));
    let bytes = list.write(Layout::Pc).expect("writes");
    let relaid = list.with_edits(&[]).expect("relaid");
    assert_eq!(relaid.bytes, bytes);
    assert_eq!(relaid.tracks.len(), 0);
}

/// A relaid list crosses with its appended keys to the PS4 layout and back to the same bytes,
/// whatever the length of its table: the writer places each `MOTION_INFO` at a multiple of 16.
#[rstest]
#[case::two_entries(&[Some(0), None])]
#[case::one_entry(&[Some(0)])]
fn a_relaid_list_crosses_to_the_ps4_layout_and_back(#[case] table: &[Option<usize>]) {
    let motions = motions(&[spec()], table);
    let edits = [
        edit(0, keys(&[(0, turn(0.0)), (2, turn(10.0)), (9, turn(30.0))])),
        edit(3, keys(&[(0, turn(0.0)), (20, turn(50.0))])),
    ];
    let (before, result) = relaid(motions, &edits);
    let relaid = result.expect("relaid");
    let original = MotionList::read(&before, Layout::Pc).expect("reads");
    let pc = MotionList::read(&relaid.bytes, Layout::Pc).expect("reads");
    original.write(Layout::Ps4).expect("the original crosses");
    let ps4 = pc.write(Layout::Ps4).expect("crosses to the PS4 layout");
    let back = MotionList::read(&ps4, Layout::Ps4).expect("the PS4 file reads");
    assert_eq!(back.write(Layout::Pc), Ok(relaid.bytes));
}

#[test]
fn an_unknown_version_is_refused() {
    let list = MotionList::Unknown {
        version: 66,
        bytes: ddon_client::core::Rest(Vec::new()),
    };
    assert!(why(&list.with_edits(&[]).expect_err("refused")).contains("version"));
}

#[test]
fn the_fitted_range_spans_the_values() {
    assert_eq!(
        fit(&[[1.0, 2.0, 0.0, 0.0], [3.0, -2.0, 0.0, 0.0]]),
        ParamEx {
            range: [2.0, 4.0, 0.0, 0.0],
            bottom: [1.0, -2.0, 0.0, 0.0]
        }
    );
    assert_eq!(
        fit(&[]),
        ParamEx {
            range: [0.0; 4],
            bottom: [0.0; 4]
        }
    );
}

#[test]
fn relayout_compacts_repeated_and_shrinking_edits_without_dead_bytes() {
    // Three-key QuatKey48 track shortened to two keys shrinks the list, and repeated edits do
    // not accumulate dead blocks.
    let initial = one(spec());
    let before = list(initial.clone()).write(Layout::Pc).expect("writes");
    let first_edit = [edit(0, keys(&[(0, turn(0.0)), (9, turn(30.0))]))];
    let shrunk = list(initial).with_edits(&first_edit).expect("shrinks");
    assert!(
        shrunk.bytes.len() < before.len(),
        "expected compact rewrite to shrink ({} vs {})",
        shrunk.bytes.len(),
        before.len()
    );
    let parsed_first = MotionList::read(&shrunk.bytes, Layout::Pc).expect("reads compactly");
    let second_edit = [edit(0, keys(&[(0, turn(5.0)), (9, turn(45.0))]))];
    let again = parsed_first.with_edits(&second_edit).expect("rewrites");
    assert_eq!(again.bytes.len(), shrunk.bytes.len());
    let parsed_again = MotionList::read(&again.bytes, Layout::Pc).expect("reads compactly");
    assert_eq!(parsed_again.write(Layout::Pc), Ok(again.bytes));
}

#[test]
fn editing_a_track_sharing_keys_and_ex_preserves_the_other_track() {
    // Build a one-track motion and duplicate its param record so tracks 0 and 1 share the same
    // Keys and ParamEx blocks cleanly.
    let mut motions = one(MotionSpec::of(
        10,
        vec![keyed(
            TrackType::QuatKey48,
            ROTATION,
            &[(0, turn(0.0)), (4, turn(20.0)), (9, turn(30.0))],
        )],
    ));
    if let Some(MotionBlock::Params(params)) = motions.blocks.get_mut(1) {
        let shared = params[0];
        params.push(shared);
    }
    let before = list(motions.clone()).write(Layout::Pc).expect("writes");
    let before_v67 = v67(&before);
    let before_t1_keys = track_bytes(&before_v67, 0)[1].2.clone();
    let edited = list(motions)
        .with_edits(&[edit(0, keys(&[(0, turn(10.0)), (9, turn(50.0))]))])
        .expect("relaid");
    let after_v67 = v67(&edited.bytes);
    let after_tracks = track_bytes(&after_v67, 0);
    assert_eq!(after_tracks[1].2, before_t1_keys);
    assert_ne!(after_tracks[0].2, before_t1_keys);
    assert_eq!(
        MotionList::read(&edited.bytes, Layout::Pc)
            .expect("reads")
            .write(Layout::Pc),
        Ok(edited.bytes)
    );
}
