//! Leo's motion lists written again with edited tracks: with no edit each is its own bytes; an
//! edit rewrites the list compactly in the game's layout with no unreferenced blocks, splits a
//! gap past its key's frame field, writes a constant in place, and keeps every unedited track; a
//! list whose motions share their records is split cleanly or refused by name; and an edit
//! through a document is laid out again on the frame grid and refused off it.

use crate::motion::LEO;
use ddon_client_test::fixture::motion_gltf::{edit_document, node_numbered, reordered, replace_channel};
use crate::support::rom;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::motion_list::codec::{self, TrackType};
use ddon_client::motion_list::relayout::{Change, FrameValue, Relaid, TrackEdit};
use ddon_client::motion_list::track::Track;
use ddon_client::motion_list::{MotionList, Motions};
use ddon_export::motion::{
    self, Container, ExportOptions, ImportSource, ListSource, Outcome, RigSource, RootChoice,
};
use gltf::json::animation::Property;
use std::collections::BTreeMap;

const CO: &str = "npc/npc_co_full/obj/np/np400000/motion/np400000_co/np400000_co.lmt";
const GOBLIN: &str = "EM/EM010100/obj/em/em010100/motion/em010100_co/em010100_co.lmt";

fn read(rom: &std::path::Path, path: &str) -> (Vec<u8>, MotionList) {
    let bytes = crate::support::read(rom.join(path)).expect("the list reads");
    let list = MotionList::read(&bytes, Layout::Pc).expect("the list parses");
    (bytes, list)
}

fn v67(bytes: &[u8]) -> Motions {
    match MotionList::read(bytes, Layout::Pc).expect("the relaid list reads") {
        MotionList::V67(motions) => Some(motions),
        MotionList::Unknown { .. } => None,
    }
    .expect("a version 67 list")
}

fn tracks(motions: &Motions, motion: usize) -> Vec<Track<'_>> {
    motions
        .motion(motion)
        .expect("reads")
        .expect("the motion")
        .tracks()
        .expect("its tracks")
}

/// A track's keys as frames from the motion's start and values.
fn frame_values(track: &Track<'_>) -> Vec<FrameValue> {
    let mut frame = 0;
    track
        .keys()
        .expect("keys")
        .iter()
        .map(|key| {
            let at = FrameValue {
                frame,
                value: key.value,
            };
            frame += key.frames;
            at
        })
        .collect()
}

/// The value the keys `wanted` give at `frame`, as the game samples them.
fn sampled(kind: TrackType, wanted: &[FrameValue], frame: u32) -> [f32; 4] {
    let keys: Vec<codec::Key> = wanted
        .iter()
        .enumerate()
        .map(|(at, key)| codec::Key {
            frames: wanted.get(at + 1).map_or(0, |next| next.frame - key.frame),
            value: key.value,
            raw: codec::RawKey::Float,
        })
        .collect();
    ddon_client::motion_list::param::sample(kind, &keys, as_f32(frame)).expect("samples")
}

fn as_f32(frame: u32) -> f32 {
    #[expect(clippy::cast_precision_loss, reason = "a frame number below 2^24")]
    let frame = frame as f32;
    frame
}

/// The largest distance, in steps of the edited track's codec, between what it samples and
/// what its keys ask for, over every frame; every unedited track of the motion samples bit for
/// bit as before, the rewritten list reads cleanly with no unreferenced blocks, and for an
/// in-place constant edit every byte outside `named` is kept.
fn checked(before: &[u8], relaid: &Relaid, edit: &TrackEdit, named: &[(usize, usize)]) -> f32 {
    if matches!(edit.change, Change::Constant(_)) {
        assert_eq!(relaid.bytes.len(), before.len());
        for (at, (old, new)) in before.iter().zip(&relaid.bytes).enumerate() {
            assert!(
                old == new || named.iter().any(|&(a, b)| (a..b).contains(&at)),
                "byte 0x{at:x} changed"
            );
        }
    }
    let (old, new) = (v67(before), v67(&relaid.bytes));
    assert_eq!(
        MotionList::V67(new.clone()).write(Layout::Pc),
        Ok(relaid.bytes.clone())
    );
    let frame_num = new
        .motion(edit.motion)
        .expect("reads")
        .expect("motion")
        .frame_num;
    let (was, now) = (tracks(&old, edit.motion), tracks(&new, edit.motion));
    let mut farthest = 0.0f32;
    for (index, (was, now)) in was.iter().zip(&now).enumerate() {
        for frame in 0..frame_num {
            let value = now.sample(as_f32(frame)).expect("samples");
            if index != edit.track {
                let before = was.sample(as_f32(frame)).expect("samples");
                assert_eq!(before.map(f32::to_bits), value.map(f32::to_bits));
                continue;
            }
            let want = match &edit.change {
                Change::Constant(value) => *value,
                Change::Keys(keys) => sampled(now.kind, keys, frame),
            };
            let steps = codec::steps(now.kind, now.ex.as_ref()).unwrap_or([Some(1.0); 4]);
            let flip = if want.iter().zip(value).map(|(a, b)| a * b).sum::<f32>() < 0.0 {
                -1.0
            } else {
                1.0
            };
            for at in 0..4 {
                let step = steps[at].unwrap_or(1.0).max(1e-6);
                farthest = farthest.max((value[at] * flip - want[at]).abs() / step);
            }
        }
    }
    farthest
}

/// The byte ranges an append names in motion `motion`'s track `track` record, and its
/// `frame_num`.
fn named(motions: &Motions, motion: usize, track: usize) -> Vec<(usize, usize)> {
    let record = motions
        .motion(motion)
        .expect("reads")
        .expect("motion")
        .param_offset() as usize
        + 0x24 * track;
    let info = motions
        .motion(motion)
        .expect("reads")
        .expect("motion")
        .info_offset() as usize;
    vec![
        (record, record + 1),
        (record + 8, record + 0x10),
        (record + 0x10, record + 0x20),
        (record + 0x20, record + 0x24),
        (info + 8, info + 12),
    ]
}

#[test]
fn every_leo_list_relaid_with_no_edit_is_its_own_bytes() {
    let Some(rom) = rom() else {
        return;
    };
    let same = LEO
        .iter()
        .filter(|path| {
            let (bytes, list) = read(&rom, path);
            list.with_edits(&[]).expect("relaid").bytes == bytes
        })
        .count();
    eprintln!(
        "conformance: motion relayout: {same} of {} Leo lists relaid with no edit byte for byte",
        LEO.len()
    );
    assert_eq!(same, LEO.len());
}

/// One row of the table: the motion, its track, and the change made of its keys.
fn row(
    motions: &Motions,
    motion: usize,
    track: usize,
    change: fn(Vec<FrameValue>) -> Change,
) -> TrackEdit {
    let keys = frame_values(&tracks(motions, motion)[track]);
    TrackEdit {
        motion,
        track,
        change: change(keys),
    }
}

#[test]
fn leo_s_edited_tracks_are_laid_out_again() {
    let Some(rom) = rom() else {
        return;
    };
    let (bytes, list) = read(&rom, CO);
    let motions = v67(&bytes);
    let original_ps4 = list.write(Layout::Ps4);
    for (name, edit) in rows(&motions) {
        let relaid = list.with_edits(std::slice::from_ref(&edit)).expect(name);
        let farthest = checked(
            &bytes,
            &relaid,
            &edit,
            &named(&motions, edit.motion, edit.track),
        );
        let report = &relaid.tracks[0];
        let delta = relaid.bytes.len().cast_signed() - bytes.len().cast_signed();
        eprintln!(
            "conformance: motion relayout: row {name}: {:?}, {} {} keys ({} split), type chosen {:?}, frame_num {:?}; at most {farthest:.3} steps from the edit; {delta:+} bytes",
            report.placement,
            report.keys,
            report.kind.name(),
            report.split,
            report.chosen.map(TrackType::name),
            report.frame_num,
        );
        assert!(farthest <= 1.5, "{name}: {farthest}");
        let relaid_list = MotionList::read(&relaid.bytes, Layout::Pc).expect("reads");
        match &original_ps4 {
            Ok(_) => {
                let ps4 = relaid_list
                    .write(Layout::Ps4)
                    .expect("crosses to the PS4 layout");
                let back = MotionList::read(&ps4, Layout::Ps4).expect("the PS4 file reads");
                assert_eq!(back.write(Layout::Pc).expect("writes"), relaid.bytes);
            }
            Err(error) => assert_eq!(relaid_list.write(Layout::Ps4).as_ref(), Err(error)),
        }
    }
    eprintln!(
        "conformance: motion relayout: np400000_co crosses to the PS4 layout: {}",
        original_ps4.map_or_else(|error| format!("refused ({error})"), |_| "yes".to_owned())
    );
}

/// The table's rows on np400000_co.
fn rows(motions: &Motions) -> [(&'static str, TrackEdit); 5] {
    [
        (
            "1: a key added to motion 6's QUATKEY_40 track 3",
            row(motions, 6, 3, |mut keys| {
                let between = FrameValue {
                    frame: 5,
                    value: keys[4].value,
                };
                keys.insert(5, between);
                Change::Keys(keys)
            }),
        ),
        (
            "2: motion 6's 4-bit track 9, its last key moved to make a 20-frame gap",
            row(motions, 6, 9, |mut keys| {
                if let Some(last) = keys.last_mut() {
                    last.frame = 47;
                }
                Change::Keys(keys)
            }),
        ),
        (
            "3: motion 27's u8 track 30, its 255-frame gap made 300",
            row(motions, 27, 30, |keys| {
                Change::Keys(vec![
                    keys[0],
                    FrameValue {
                        frame: 300,
                        ..keys[1]
                    },
                    FrameValue {
                        frame: 305,
                        ..keys[2]
                    },
                ])
            }),
        ),
        (
            "4a: motion 6's constant translation track 6, a new value",
            TrackEdit {
                motion: 6,
                track: 6,
                change: Change::Constant([1.5, -2.0, 0.25, 0.0]),
            },
        ),
        (
            "4b: motion 6's constant rotation track 0 given two keys",
            TrackEdit {
                motion: 6,
                track: 0,
                change: Change::Keys(vec![
                    FrameValue {
                        frame: 0,
                        value: tracks(motions, 6)[0].value,
                    },
                    FrameValue {
                        frame: 30,
                        value: glam::Quat::from_rotation_x(0.5).to_array(),
                    },
                ]),
            },
        ),
    ]
}

/// The `MOTION_INFO` file offset of each motion of `motions`, by table entry.
fn info_offsets(motions: &Motions) -> Vec<Option<u32>> {
    (0..motions.motions.len())
        .map(|entry| {
            motions
                .motion(entry)
                .expect("reads")
                .map(|motion| motion.info_offset())
        })
        .collect()
}

#[test]
fn an_edited_goblin_motion_that_shares_its_tracks_gets_its_own() {
    let Some(rom) = rom() else {
        return;
    };
    let (bytes, list) = read(&rom, GOBLIN);
    assert_eq!(
        list.with_edits(&[]).map(|relaid| relaid.bytes),
        Ok(bytes.clone())
    );
    let before = v67(&bytes);
    let sharers: Vec<usize> = (0..before.motions.len())
        .filter(|&entry| {
            before
                .motion(entry)
                .expect("reads")
                .is_some_and(|motion| motion.duplicate & 1 != 0)
        })
        .collect();
    assert_eq!(sharers, [5, 6, 24, 36, 37, 38]);
    let edited = sharers[0];
    let track = tracks(&before, edited)
        .iter()
        .position(|track| track.kind.is_rotation() && !track.keys().expect("keys").is_empty())
        .expect("a keyed rotation");
    let turned: Vec<FrameValue> = frame_values(&tracks(&before, edited)[track])
        .into_iter()
        .map(|key| FrameValue {
            frame: key.frame,
            value: (glam::Quat::from_array(key.value) * glam::Quat::from_rotation_x(0.2))
                .to_array(),
        })
        .collect();
    let relaid = list
        .with_edits(&[TrackEdit {
            motion: edited,
            track,
            change: Change::Keys(turned),
        }])
        .expect("the sharer's edit is written");
    let after = v67(&relaid.bytes);
    for entry in (0..before.motions.len()).filter(|&entry| entry != edited) {
        let (old, new) = (
            before.motion(entry).expect("reads"),
            after.motion(entry).expect("reads"),
        );
        let Some((old, new)) = old.zip(new) else {
            continue;
        };
        assert_eq!(
            (old.duplicate, old.param_offset(), old.info_offset()),
            (new.duplicate, new.param_offset(), new.info_offset()),
            "motion {entry}"
        );
        let keys = |motions: &Motions| -> Vec<Vec<u8>> {
            tracks(motions, entry)
                .iter()
                .map(|track| track.key_bytes().expect("keys").to_vec())
                .collect()
        };
        assert_eq!(keys(&before), keys(&after), "motion {entry}");
    }
    let info = info_offsets(&before)[edited].expect("the sharer") as usize;
    let differing: Vec<usize> = bytes
        .iter()
        .zip(&relaid.bytes)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(at, _)| at)
        .collect();
    assert!(
        differing
            .iter()
            .all(|&at| (info..info + 0x3c).contains(&at)),
        "bytes before the old end outside the sharer's MOTION_INFO: {:?}",
        &differing[..differing.len().min(8)]
    );
    let motion = after.motion(edited).expect("reads").expect("the sharer");
    eprintln!(
        "conformance: motion relayout: em010100_co motion {edited} track {track}: {} bytes \
         appended, its MOTION_PARAMs at 0x{:x}, duplicate {}, {} other motions unchanged",
        relaid.bytes.len() - bytes.len(),
        motion.param_offset(),
        motion.duplicate,
        info_offsets(&before).iter().flatten().count() - 1
    );
    assert_eq!(motion.duplicate & 1, 0);
}

/// np400000_co's motion 6 exported with no model, its track 3's channel keyed again at
/// `frames`, the document's nodes as `nodes` leaves them, and imported.
fn through_a_document(
    rom: &std::path::Path,
    frames: &[f32],
    nodes: impl Fn(&[u8]) -> Vec<u8>,
) -> Vec<Outcome> {
    let (bytes, _) = read(rom, CO);
    let motions = v67(&bytes);
    let track = &tracks(&motions, 6)[3];
    let source = ListSource {
        path: CO.to_owned(),
        name: "np400000_co".to_owned(),
        bytes: &bytes,
    };
    let options = ExportOptions {
        motions: Some(vec![6]),
        root: RootChoice::Travel,
        layout: Layout::Pc,
        container: Container::Glb,
        name: "motion".to_owned(),
        uri_prefix: String::new(),
    };
    let exported = motion::export(&[source], &RigSource::None, &options).expect("exports");
    let node = node_numbered(&exported.document, track.jnt_no);
    let values: Vec<f32> = frames
        .iter()
        .flat_map(|frame| {
            let q = glam::Quat::from_array(track.sample(*frame).expect("samples")).normalize();
            (q * glam::Quat::from_rotation_x(0.2)).to_array()
        })
        .collect();
    let times: Vec<f32> = frames.iter().map(|frame| frame / 30.0).collect();
    let document = replace_channel(
        &exported.document,
        "np400000_co_006",
        node,
        Property::Rotation,
        &times,
        &values,
    );
    let document = nodes(&document);
    let no_buffer = |uri: &str| {
        Err(ddon_export::gltf_builder::BufferError::Missing(format!(
            "no {uri}"
        )))
    };
    let back = motion::import(&ImportSource {
        document: &document,
        buffer: &no_buffer,
        sidecar: &exported.sidecar,
    })
    .expect("imports");
    back.report
        .into_iter()
        .filter(|report| report.motion == 6)
        .map(|report| report.outcome)
        .collect()
}

#[test]
fn leo_s_keys_moved_through_a_document_are_laid_out_on_the_frame_grid() {
    let Some(rom) = rom() else {
        return;
    };
    for (name, frames) in [
        ("on the grid", [0.0, 3.0, 9.0, 17.0, 30.0]),
        ("one off it", [0.0, 3.0, 9.5, 17.0, 30.0]),
    ] {
        let outcomes = through_a_document(&rom, &frames, <[u8]>::to_vec);
        let counts = per_cause(&outcomes);
        eprintln!("conformance: motion relayout: row 6, key times {name}: {counts:?}");
        let (word, why) = outcomes[3].label();
        if name == "on the grid" {
            assert_eq!(word, "relaid", "{why}");
        } else {
            assert!(why.contains("off the 1/30 s frame grid"), "{word} {why}");
        }
        assert_eq!(
            outcomes.iter().filter(|o| **o == Outcome::Kept).count(),
            outcomes.len() - 1
        );
    }
}

/// How many tracks came to each outcome, by its word and its detail.
fn per_cause(outcomes: &[Outcome]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for outcome in outcomes {
        let (word, why) = outcome.label();
        *counts.entry(format!("{word} {why}")).or_default() += 1;
    }
    counts
}

/// `document` with its nodes in the reverse order, as an editor may write them back.
fn reversed(document: &[u8]) -> Vec<u8> {
    let count = gltf::Gltf::from_slice(document)
        .expect("the document reads")
        .nodes()
        .count();
    let order: Vec<usize> = (0..count).rev().collect();
    reordered(document, &order)
}

/// `document` with its nodes reversed and each named as the node the export had at its index:
/// what reading the reversed document's channels by node index comes to.
fn reversed_by_index(document: &[u8]) -> Vec<u8> {
    let names: Vec<Option<String>> = gltf::Gltf::from_slice(document)
        .expect("the document reads")
        .nodes()
        .map(|node| node.name().map(str::to_owned))
        .collect();
    edit_document(&reversed(document), |root| {
        for (node, name) in root.nodes.iter_mut().zip(names) {
            node.name = name;
        }
    })
}

#[test]
fn leo_s_document_with_its_nodes_reordered_imports_by_node_name() {
    let Some(rom) = rom() else {
        return;
    };
    let frames = [0.0, 3.0, 9.0, 17.0, 30.0];
    let in_order = through_a_document(&rom, &frames, <[u8]>::to_vec);
    let by_index = through_a_document(&rom, &frames, reversed_by_index);
    let by_name = through_a_document(&rom, &frames, reversed);
    eprintln!(
        "conformance: motion relayout: nodes reversed, read by index (before): {:?}",
        per_cause(&by_index)
    );
    eprintln!(
        "conformance: motion relayout: nodes reversed, found by name (after): {:?}",
        per_cause(&by_name)
    );
    assert_eq!(by_name, in_order);
    assert_ne!(by_index, in_order);
}
