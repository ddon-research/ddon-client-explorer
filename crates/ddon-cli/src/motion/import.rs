//! Motion lists built again from a motion export's document and sidecar.
//!
//! Each list's PC image comes back from the sidecar's kept bytes and every track's keys as
//! stored. A track's keys stay as they are while the document's values at its key frames are
//! the ones the export wrote, each component within half its codec's step (`range / S`); the
//! values are compared, never the bytes. An edited track is encoded again in its own codec,
//! keys at the same frames, its range and bottom fitted to the new values, and its new keys
//! must give the document's values back within one step. On a model, the values are taken back
//! from the baked frames: a joint's local rotation, translation or scale, a limb end's
//! transform in the model's space, the placement through the root values at frame 0.
//!
//! An edit the track's own keys cannot hold is written with the track laid out again
//! ([`MotionList::with_edits`], reported `relaid`): keys added, moved or removed, a change
//! between a track's keys, and a constant track's new value or new keys. A key time off the
//! frame grid is refused. An edit is not written where it cannot be written alone: a motion
//! that shares its records with another (`D_MOTION`, `D_SEQUENCE`, `D_KEYFRAME`), and keys or a
//! range another track shares. Each such track keeps its keys and is reported `not-applied`.

use super::export::{ReadList, motions_of, stored_keys, stored_targets};
use super::frames::{self, Baked, Frame, Rig, Role};
use super::gltf_io::{self, Channels, Keys, PathKey};
use super::relay::{self, OFF_GRID};
use super::sidecar::{JointMap, ListMap, MotionMap, RigMap, RootChoice, Sidecar};
use super::{ImportSource, Imported, ImportedList, MotionError, Outcome, TrackReport};
use ddon_client::core::Resource;
use ddon_client::motion_list::MotionList;
use ddon_client::motion_list::codec::{self, Key, ParamEx};
use ddon_client::motion_list::relayout::{Change, TrackEdit, fit};
use ddon_client::motion_list::track::{Motion, Track, Usage};
use gltf::json::animation::Property;
use std::collections::BTreeMap;

/// How far a component the key does not store may move and still count as unchanged.
const UNSTORED: f32 = 1e-4;

/// The `f32` noise a value carries through the document, relative to its size.
fn float_noise(value: f32) -> f32 {
    1e-5 * value.abs().max(1.0)
}

pub(super) fn import(source: &ImportSource<'_>) -> Result<Imported, MotionError> {
    let sidecar = source.sidecar;
    if sidecar.format != super::sidecar::FORMAT {
        return Err(MotionError(format!(
            "the sidecar's format is {}, not {}",
            sidecar.format,
            super::sidecar::FORMAT
        )));
    }
    let channels = gltf_io::channels(source.document, source.buffer)?;
    let rig = match &sidecar.rig {
        RigMap::Model { joints, .. } => Some(Rig::new(joints).map_err(MotionError)?),
        RigMap::Stored { .. } => None,
    };
    let mut imported = Imported {
        lists: Vec::new(),
        report: Vec::new(),
    };
    for list in &sidecar.lists {
        let image = rebuild(list)?;
        let original = motions_of(image.clone(), &list.path)?;
        let mut patched = image;
        for map in &list.motions {
            let outcomes = motion_outcomes(
                sidecar,
                list,
                map,
                &original,
                rig.as_ref(),
                &channels,
                &mut patched,
            )?;
            for (track, outcome) in outcomes.into_iter().enumerate() {
                imported.report.push(TrackReport {
                    list: list.name.clone(),
                    motion: map.index,
                    track,
                    outcome,
                });
            }
        }
        let bytes = match MotionList::read(&patched, ddon_client::Layout::Pc) {
            Ok(list_file) => list_file
                .write(sidecar.layout)
                .map_err(|error| MotionError(format!("{}: {error}", list.path)))?,
            Err(error) => return Err(MotionError(format!("{}: {error}", list.path))),
        };
        imported.lists.push(ImportedList {
            path: list.path.clone(),
            name: list.name.clone(),
            identical: super::sha256(&bytes) == list.sha256,
            bytes,
        });
    }
    Ok(imported)
}

/// A list's PC image from its kept bytes and its tracks' keys.
fn rebuild(list: &ListMap) -> Result<Vec<u8>, MotionError> {
    let mut image = vec![0; list.length];
    let refused = |why: &str| MotionError(format!("{}: the sidecar's {why}", list.path));
    for span in &list.kept {
        put(&mut image, span.offset, &span.bytes)
            .ok_or_else(|| refused("kept bytes lie past the list"))?;
    }
    for track in list.motions.iter().flat_map(|motion| &motion.tracks) {
        if super::sha256(&track.keys) != track.sha256 {
            return Err(refused("keys of a track do not match their hash"));
        }
        let offset = usize::try_from(track.key_offset).map_err(|_| refused("key offset"))?;
        put(&mut image, offset, &track.keys).ok_or_else(|| refused("keys lie past the list"))?;
    }
    Ok(image)
}

/// `bytes` written into `image` at `offset`; `None` past its end.
fn put(image: &mut [u8], offset: usize, bytes: &[u8]) -> Option<()> {
    image
        .get_mut(offset..offset.checked_add(bytes.len())?)?
        .copy_from_slice(bytes);
    Some(())
}

/// What the document asks of a motion's tracks.
#[derive(Default)]
struct Asked {
    /// New values at a keyed track's own key frames, which its keys may hold as they lie.
    at_keys: Vec<(usize, Vec<[f32; 4]>)>,
    /// Changes that lay a track out again, or why one cannot be read from the document.
    relays: Vec<(usize, Result<Change, String>)>,
}

/// The model a motion is baked on: its rig, its joints' nodes, the root node and the root
/// choice.
#[derive(Clone, Copy)]
struct OnModel<'a> {
    rig: &'a Rig,
    joints: &'a [JointMap],
    root_motion: usize,
    root: RootChoice,
}

/// Each track's outcome in `map`'s motion, its edits written into `image`.
fn motion_outcomes(
    sidecar: &Sidecar,
    list: &ListMap,
    map: &MotionMap,
    original: &ReadList,
    rig: Option<&Rig>,
    channels: &Channels,
    image: &mut Vec<u8>,
) -> Result<Vec<Outcome>, MotionError> {
    let failed = |error: ddon_client::Error| MotionError(format!("{}: {error}", list.path));
    let Some(motion) = original.motions.motion(map.index).map_err(failed)? else {
        return Ok(Vec::new());
    };
    let tracks = motion.tracks().map_err(failed)?;
    let mut outcomes = vec![Outcome::Kept; tracks.len()];
    let name = format!("{}_{:03}", list.name, map.index);
    let (Some(_), Some(animation)) = (map.animation, channels.get(&name)) else {
        return Ok(outcomes);
    };
    let on = match (&sidecar.rig, rig) {
        (
            RigMap::Model {
                joints,
                root_motion,
            },
            Some(rig),
        ) => Some(OnModel {
            rig,
            joints,
            root_motion: *root_motion,
            root: sidecar.root,
        }),
        _ => None,
    };
    let mut asked = Asked::default();
    match (&sidecar.rig, on) {
        (RigMap::Model { .. }, Some(on)) => {
            let Ok(baked) = frames::bake(on.rig, &motion, on.root) else {
                return Ok(outcomes);
            };
            let doc = doc_frames(&baked, on.joints, on.root_motion, on.root, animation);
            baked_values(on, &baked, &doc, &tracks, &mut asked);
            if off_grid(animation) {
                for index in asked.at_keys.iter().map(|(index, _)| *index) {
                    outcomes[index] = Outcome::NotApplied(OFF_GRID.to_owned());
                }
                for (index, _) in &asked.relays {
                    outcomes[*index] = Outcome::NotApplied(OFF_GRID.to_owned());
                }
                return Ok(outcomes);
            }
        }
        (RigMap::Stored { nodes, root_motion }, _) => {
            let targets = stored_targets(&tracks, nodes, *root_motion);
            stored_values(&tracks, &targets, animation, &mut asked);
        }
        (RigMap::Model { .. }, None) => {}
    }
    let edits = in_place(list, map, &tracks, &asked.at_keys, image, &mut outcomes);
    let motion_at = (map.index, &motion);
    if let (Some(on), false) = (on, edits.is_empty()) {
        for Unheld {
            track: index,
            values,
        } in unheld(on, motion_at, &edits, animation, image, list)?
        {
            if let Some(track) = tracks.get(index) {
                let original = track.key_bytes().map_or_default(<[u8]>::to_vec);
                write_edit(image, track, &original, track.ex.as_ref());
                outcomes[index] = Outcome::Kept;
                asked.relays.push((index, between_keys(track, &values)));
            }
        }
    }
    let relays = refused_relays(asked.relays, &mut outcomes);
    if let Some(on) = on {
        let checking = Checking {
            on,
            motion_at,
            animation,
            list,
        };
        relay_checked(&checking, relays, image, &mut outcomes)?;
    } else {
        relay(map.index, &relays, image, &mut outcomes);
    }
    Ok(outcomes)
}

/// What checks a motion's tracks laid out again on its model: the model, the motion before its
/// edits, the document's channels and the list.
struct Checking<'a> {
    on: OnModel<'a>,
    motion_at: (usize, &'a Motion<'a>),
    animation: &'a BTreeMap<(usize, PathKey), Keys>,
    list: &'a ListMap,
}

/// `relays` written into `image` and checked against the document on every frame: a track
/// whose fewest keys do not give its values within one step is laid out again with a key at
/// every frame, and one that still does not is `not-applied`.
fn relay_checked(
    checking: &Checking<'_>,
    mut relays: Vec<(usize, Change)>,
    image: &mut Vec<u8>,
    outcomes: &mut [Outcome],
) -> Result<(), MotionError> {
    let Checking {
        on,
        motion_at,
        animation,
        list,
    } = *checking;
    let before = image.clone();
    let relaid = relay(motion_at.0, &relays, image, outcomes);
    let wrong = unheld(on, motion_at, &relaid, animation, image, list)?;
    if wrong.is_empty() {
        return Ok(());
    }
    let mut retried = Vec::new();
    for Unheld { track, values } in wrong {
        if let Some(slot) = relays.iter_mut().find(|(index, _)| *index == track) {
            slot.1 = relay::every_frame(&values);
        }
        retried.push(track);
    }
    *image = before.clone();
    relay(motion_at.0, &relays, image, outcomes);
    let wrong: Vec<usize> = unheld(on, motion_at, &retried, animation, image, list)?
        .into_iter()
        .map(|unheld| unheld.track)
        .collect();
    if !wrong.is_empty() {
        *image = before;
        relay_again(motion_at.0, relays, &wrong, image, outcomes);
    }
    Ok(())
}

/// `relays` written again into `image` but those of `wrong`, which are `not-applied`: their
/// tracks laid out again did not give the document's values.
fn relay_again(
    motion: usize,
    relays: Vec<(usize, Change)>,
    wrong: &[usize],
    image: &mut Vec<u8>,
    outcomes: &mut [Outcome],
) {
    let kept: Vec<(usize, Change)> = relays
        .into_iter()
        .filter(|(index, _)| !wrong.contains(index))
        .collect();
    relay(motion, &kept, image, outcomes);
    for &index in wrong {
        outcomes[index] = Outcome::NotApplied(
            "the track laid out again does not give the document's values within one step"
                .to_owned(),
        );
    }
}

/// Whether a key time of `animation` lies off the frame grid.
fn off_grid(animation: &BTreeMap<(usize, PathKey), Keys>) -> bool {
    animation.values().any(|keys| {
        keys.times
            .iter()
            .any(|&time| relay::frame_at(time).is_none())
    })
}

/// A keyed track's document values at every frame as its change; none is `not-applied`.
fn between_keys(track: &Track<'_>, values: &[[f32; 4]]) -> Result<Change, String> {
    if values.is_empty() {
        return Err("the document gives the track no value at some frame".to_owned());
    }
    Ok(relay::frames_change(track, values))
}

/// The tracks whose keys take the document's values at their own frames, written into `image`;
/// each edit the track cannot hold alone is `not-applied`.
fn in_place(
    list: &ListMap,
    map: &MotionMap,
    tracks: &[Track<'_>],
    at_keys: &[(usize, Vec<[f32; 4]>)],
    image: &mut [u8],
    outcomes: &mut [Outcome],
) -> Vec<usize> {
    let mut edits = Vec::new();
    for (index, values) in at_keys {
        let Some(track) = tracks.get(*index) else {
            continue;
        };
        let refusal = refusal(list, map, track);
        match refusal.map_or_else(|| reencode(track, values), Err) {
            Ok((keys, ex)) => {
                write_edit(image, track, &keys, ex.as_ref());
                outcomes[*index] = Outcome::ReEncoded;
                edits.push(*index);
            }
            Err(why) => outcomes[*index] = Outcome::NotApplied(why),
        }
    }
    edits
}

/// The changes to lay out again; those the document cannot give are `not-applied`. A motion
/// that shares its records is refused by the layout, by name.
fn refused_relays(
    relays: Vec<(usize, Result<Change, String>)>,
    outcomes: &mut [Outcome],
) -> Vec<(usize, Change)> {
    let mut kept = Vec::new();
    for (index, change) in relays {
        match change {
            Err(why) => outcomes[index] = Outcome::NotApplied(why),
            Ok(change) => kept.push((index, change)),
        }
    }
    kept
}

/// Each change of motion `motion` written into `image` with its track laid out again; a change
/// the layout refuses is `not-applied` with why. The tracks relaid.
fn relay(
    motion: usize,
    relays: &[(usize, Change)],
    image: &mut Vec<u8>,
    outcomes: &mut [Outcome],
) -> Vec<usize> {
    let mut relaid = Vec::new();
    for (index, change) in relays {
        let edit = TrackEdit {
            motion,
            track: *index,
            change: change.clone(),
        };
        let written = MotionList::read(image, ddon_client::Layout::Pc)
            .and_then(|list| list.with_edits(std::slice::from_ref(&edit)));
        match written {
            Ok(written) => {
                let what = written.tracks.first().map_or_default(relay::described);
                *image = written.bytes;
                outcomes[*index] = Outcome::Relaid(what);
                relaid.push(*index);
            }
            Err(error) => outcomes[*index] = Outcome::NotApplied(error.to_string()),
        }
    }
    relaid
}

/// Why `track`'s edit is not written alone, where it is not.
fn refusal(list: &ListMap, map: &MotionMap, track: &Track<'_>) -> Option<String> {
    if map.duplicate != 0 {
        return Some(format!(
            "the motion shares its records with another (duplicate {}); an edit is not written alone",
            map.duplicate
        ));
    }
    let tracks = list.motions.iter().flat_map(|motion| &motion.tracks);
    let shared_keys = tracks
        .clone()
        .filter(|other| !other.keys.is_empty() && other.key_offset == track.key_offset())
        .count();
    let shared_ex = track.ex_offset().map_or(0, |offset| {
        tracks
            .filter(|other| other.ex.is_some_and(|ex| ex.offset == offset))
            .count()
    });
    (shared_keys > 1 || shared_ex > 1).then(|| {
        "its keys or range are shared with another track; an edit is not written alone".to_owned()
    })
}

/// The document's frames: the baked rig's rests and the document's channels for the joints the
/// motion moves, the placement from `root_motion`; a channel the document lacks keeps the
/// export's values.
fn doc_frames(
    baked: &Baked,
    joints: &[JointMap],
    root_motion: usize,
    root: RootChoice,
    animation: &BTreeMap<(usize, PathKey), Keys>,
) -> Vec<Frame> {
    let channel = |node: usize, path: PathKey| animation.get(&(node, path));
    baked
        .frames
        .iter()
        .zip(0u32..)
        .map(|(expected, frame)| {
            let time = gltf_io::seconds(frame);
            let mut doc = expected.clone();
            for &joint in &baked.animated {
                let (Some(map), Some(local)) = (joints.get(joint), doc.locals.get_mut(joint))
                else {
                    continue;
                };
                if let Some([x, y, z, _]) =
                    channel(map.node, PathKey::Translation).and_then(|k| k.at(time, false))
                {
                    local.translation = glam::Vec3::new(x, y, z);
                }
                if let Some(q) = channel(map.node, PathKey::Rotation).and_then(|k| k.at(time, true))
                {
                    local.rotation = glam::Quat::from_array(q);
                }
                if let Some([x, y, z, _]) =
                    channel(map.node, PathKey::Scale).and_then(|k| k.at(time, false))
                {
                    local.scale = glam::Vec3::new(x, y, z);
                }
            }
            if root == RootChoice::Travel {
                if let Some([x, y, z, _]) =
                    channel(root_motion, PathKey::Translation).and_then(|k| k.at(time, false))
                {
                    doc.placement.translation = glam::Vec3::new(x, y, z);
                }
                if let Some(q) =
                    channel(root_motion, PathKey::Rotation).and_then(|k| k.at(time, true))
                {
                    doc.placement.rotation = glam::Quat::from_array(q);
                }
            }
            doc
        })
        .collect()
}

/// The frame each key of `track` starts at; a constant track's 0.
fn key_frames(track: &Track<'_>) -> Vec<u32> {
    let Ok(keys) = track.keys() else {
        return vec![0];
    };
    if keys.is_empty() {
        return vec![0];
    }
    let mut at = 0u32;
    keys.iter()
        .map(|key| {
            let start = at;
            at = at.saturating_add(key.frames);
            start
        })
        .collect()
}

/// The steps of a track's components; a constant track's are 0.
fn track_steps(track: &Track<'_>) -> [Option<f32>; 4] {
    codec::steps(track.kind, track.ex.as_ref()).unwrap_or([Some(0.0); 4])
}

/// Whether `a` and `b` differ past `factor` of each component's step.
fn differs(a: [f32; 4], b: [f32; 4], steps: [Option<f32>; 4], factor: f32, rotation: bool) -> bool {
    let b = if rotation && a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() < 0.0 {
        b.map(|v| -v)
    } else {
        b
    };
    let width = if rotation { 4 } else { 3 };
    (0..width).any(|at| {
        let tolerance = steps[at]
            .map_or(UNSTORED, |step| step * factor)
            .max(float_noise(a[at]));
        (a[at] - b[at]).abs() > tolerance
    })
}

/// A track's value in a frame of the export and in the document's.
type Pair = (Option<[f32; 4]>, Option<[f32; 4]>);

/// The tracks whose values the document changed: at their key frames, the new values there;
/// only between them, or on a constant track, the values at every frame.
fn baked_values(
    on: OnModel<'_>,
    baked: &Baked,
    doc: &[Frame],
    tracks: &[Track<'_>],
    asked: &mut Asked,
) {
    for (index, track) in tracks.iter().enumerate() {
        let role = frames::role(on.rig, baked, track, on.root);
        if role == Role::Unheld {
            continue;
        }
        let rotation = matches!(track.usage, Usage::JointRotation | Usage::RootRotation);
        let steps = track_steps(track);
        let value = |frame: &Frame| frames::value(on.rig, frame, &baked.seed, role, track.usage);
        let pairs: Vec<Pair> = baked
            .frames
            .iter()
            .zip(doc)
            .map(|(e, d)| (value(e), value(d)))
            .collect();
        let changed = |pair: &Pair| match pair {
            (Some(e), Some(d)) => differs(*e, *d, steps, 0.5, rotation),
            _ => false,
        };
        if !pairs.iter().any(changed) {
            continue;
        }
        let starts = key_frames(track);
        let last = pairs.len().saturating_sub(1);
        let at_key = |start: u32| usize::try_from(start).map_or(last, |at| at.min(last));
        let constant = track.kind.key_size().is_ok_and(|size| size == 0);
        if constant
            || !starts
                .iter()
                .any(|&start| pairs.get(at_key(start)).is_some_and(changed))
        {
            let every: Option<Vec<[f32; 4]>> = pairs.iter().map(|pair| pair.1).collect();
            asked
                .relays
                .push((index, between_keys(track, &every.unwrap_or_default())));
            continue;
        }
        let values: Vec<[f32; 4]> = starts
            .iter()
            .filter_map(|&start| pairs.get(at_key(start)).and_then(|pair| pair.1))
            .collect();
        asked.at_keys.push((index, values));
    }
}

/// The stored tracks whose channel's values the document changed, with the new values; a
/// channel whose keys moved or changed in number, or a constant track's, as the track's new
/// keys.
fn stored_values(
    tracks: &[Track<'_>],
    targets: &[Option<(usize, Property)>],
    animation: &BTreeMap<(usize, PathKey), Keys>,
    asked: &mut Asked,
) {
    for (index, (track, target)) in tracks.iter().zip(targets).enumerate() {
        let Some((node, path)) = *target else {
            continue;
        };
        let Some(doc) = PathKey::of(path).and_then(|path| animation.get(&(node, path))) else {
            continue;
        };
        let Ok(expected) = stored_keys(track) else {
            continue;
        };
        let rotation = path == Property::Rotation;
        let moved = doc.times.len() != expected.len()
            || doc
                .times
                .iter()
                .zip(&expected)
                .any(|(time, (frame, _))| (time - gltf_io::seconds(*frame)).abs() > 1e-4);
        if moved {
            let change = relay::channel_change(track, &doc.times, &doc.values);
            asked.relays.push((index, change));
            continue;
        }
        let steps = track_steps(track);
        let changed = expected
            .iter()
            .zip(&doc.values)
            .any(|((_, e), d)| differs(*e, *d, steps, 0.5, rotation));
        if !changed {
            continue;
        }
        if track.kind.key_size().is_ok_and(|size| size == 0) {
            let change = relay::channel_change(track, &doc.times, &doc.values);
            asked.relays.push((index, change));
            continue;
        }
        let Ok(keys) = track.keys() else { continue };
        let values = keys
            .iter()
            .enumerate()
            .map(|(at, key)| match doc.values.get(at) {
                Some(&[x, y, z, w]) if rotation => [x, y, z, w],
                Some(&[x, y, z, _]) => [x, y, z, key.value[3]],
                None => key.value,
            })
            .collect();
        asked.at_keys.push((index, values));
    }
}

/// `values` encoded as `track`'s keys, at the same frames, its range and bottom fitted to them;
/// refused where the codec does not give them back within one step.
fn reencode(track: &Track<'_>, values: &[[f32; 4]]) -> Result<(Vec<u8>, Option<ParamEx>), String> {
    let keys: Vec<Key> = track.keys().map_err(|error| error.to_string())?;
    if keys.len() != values.len() {
        return Err("the document's values are not one per key".to_owned());
    }
    let rotation = track.kind.is_rotation();
    let values: Vec<[f32; 4]> = keys
        .iter()
        .zip(values)
        .map(|(key, value)| {
            let dot: f32 = key.value.iter().zip(value).map(|(a, b)| a * b).sum();
            if rotation && dot < 0.0 {
                value.map(|v| -v)
            } else {
                *value
            }
        })
        .collect();
    let ex = track.ex.map(|_| fit(&values));
    let mut bytes = Vec::new();
    for (key, value) in keys.iter().zip(&values) {
        bytes.extend(
            codec::encode(track.kind, *value, key.frames, ex.as_ref())
                .map_err(|error| error.to_string())?,
        );
    }
    let steps = codec::steps(track.kind, ex.as_ref()).map_err(|error| error.to_string())?;
    let size = track.kind.key_size().map_err(|error| error.to_string())?;
    for (stored, value) in bytes.chunks_exact(size.max(1)).zip(&values) {
        let back =
            codec::decode(track.kind, stored, ex.as_ref()).map_err(|error| error.to_string())?;
        if differs(*value, back.value, steps, 1.0, rotation) {
            return Err("its codec does not hold the edited values within one step".to_owned());
        }
    }
    Ok((bytes, ex))
}

/// `keys` and `ex` written at `track`'s offsets in `image`.
fn write_edit(image: &mut [u8], track: &Track<'_>, keys: &[u8], ex: Option<&ParamEx>) {
    if let Ok(offset) = usize::try_from(track.key_offset()) {
        put(image, offset, keys);
    }
    if let (Some(ex), Some(offset)) = (
        ex,
        track.ex_offset().and_then(|at| usize::try_from(at).ok()),
    ) {
        let bytes: Vec<u8> = ex
            .range
            .iter()
            .chain(&ex.bottom)
            .flat_map(|value| value.to_le_bytes())
            .collect();
        put(image, offset, &bytes);
    }
}

/// A track whose keys do not give the document's values, and the document's value of it at
/// every frame (none where the document gives no value at some frame).
struct Unheld {
    track: usize,
    values: Vec<[f32; 4]>,
}

/// The tracks of `checked` whose keys in `image` do not give the document's values on every
/// frame within one step of their codec, each with the document's value at every frame (none
/// where the document gives no value at some frame).
fn unheld(
    on: OnModel<'_>,
    (index, motion): (usize, &Motion<'_>),
    checked: &[usize],
    animation: &BTreeMap<(usize, PathKey), Keys>,
    image: &[u8],
    list: &ListMap,
) -> Result<Vec<Unheld>, MotionError> {
    let Ok(before) = frames::bake(on.rig, motion, on.root) else {
        return Ok(Vec::new());
    };
    let doc = doc_frames(&before, on.joints, on.root_motion, on.root, animation);
    let tracks = motion
        .tracks()
        .map_err(|error| MotionError(error.to_string()))?;
    let patched = motions_of(image.to_vec(), &list.path)?;
    let after_motion = patched.motions.motion(index).ok().flatten();
    let after_tracks = after_motion
        .as_ref()
        .and_then(|motion| motion.tracks().ok())
        .unwrap_or_default();
    let after = after_motion.map(|motion| frames::bake(on.rig, &motion, on.root));
    let mut unheld = Vec::new();
    for &at in checked {
        let (Some(track), Some(now)) = (tracks.get(at), after_tracks.get(at)) else {
            continue;
        };
        let rotation = matches!(track.usage, Usage::JointRotation | Usage::RootRotation);
        let steps = codec::steps(now.kind, now.ex.as_ref()).unwrap_or([Some(0.0); 4]);
        let role = frames::role(on.rig, &before, track, on.root);
        let value = |frame: &Frame| frames::value(on.rig, frame, &before.seed, role, track.usage);
        let holds = match &after {
            Some(Ok(after)) => {
                after
                    .frames
                    .iter()
                    .zip(&doc)
                    .all(|(a, d)| match (value(a), value(d)) {
                        (Some(a), Some(d)) => !differs(d, a, steps, 1.0, rotation),
                        _ => true,
                    })
            }
            _ => false,
        };
        if !holds {
            let every: Option<Vec<[f32; 4]>> = doc.iter().map(value).collect();
            unheld.push(Unheld {
                track: at,
                values: every.unwrap_or_default(),
            });
        }
    }
    Ok(unheld)
}
