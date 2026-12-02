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
//! An edit is not written where it cannot be written alone: a motion that shares its records
//! with another (`D_MOTION`, `D_SEQUENCE`, `D_KEYFRAME`), keys or a range another track shares,
//! a constant track (its value lives in its record), and a change between a track's keys or in
//! its key count, which needs the motion laid out again. Each such track keeps its keys and is
//! reported `not-applied`.

use super::export::{ReadList, motions_of, stored_keys, stored_targets};
use super::frames::{self, Baked, Frame, Rig, Role};
use super::gltf_io::{self, Channels, Keys, PathKey};
use super::sidecar::{JointMap, ListMap, MotionMap, RigMap, RootChoice, Sidecar};
use super::{ImportSource, Imported, ImportedList, MotionError, Outcome, TrackReport};
use ddon_client::core::Resource;
use ddon_client::motion_list::MotionList;
use ddon_client::motion_list::codec::{self, Key, ParamEx};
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

/// A track's edit: its new keys and range and bottom.
struct Edit {
    track: usize,
    keys: Vec<u8>,
    ex: Option<ParamEx>,
}

/// Each track's outcome in `map`'s motion, its edits written into `image`.
fn motion_outcomes(
    sidecar: &Sidecar,
    list: &ListMap,
    map: &MotionMap,
    original: &ReadList,
    rig: Option<&Rig>,
    channels: &Channels,
    image: &mut [u8],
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
    let wanted = match (&sidecar.rig, rig) {
        (
            RigMap::Model {
                joints,
                root_motion,
            },
            Some(rig),
        ) => {
            let Ok(baked) = frames::bake(rig, &motion, sidecar.root) else {
                return Ok(outcomes);
            };
            let doc = doc_frames(&baked, joints, *root_motion, sidecar.root, animation);
            baked_values(rig, &baked, &doc, &tracks, sidecar.root, &mut outcomes)
        }
        (RigMap::Stored { nodes, root_motion }, _) => {
            let targets = stored_targets(&tracks, nodes, *root_motion);
            stored_values(&tracks, &targets, animation, &mut outcomes)
        }
        (RigMap::Model { .. }, None) => Vec::new(),
    };
    let mut edits = Vec::new();
    for (index, values) in wanted {
        let Some(track) = tracks.get(index) else {
            continue;
        };
        let refusal = refusal(list, map, track);
        let edit = refusal.map_or_else(|| reencode(track, &values), Err);
        match edit {
            Ok((keys, ex)) => edits.push(Edit {
                track: index,
                keys,
                ex,
            }),
            Err(why) => outcomes[index] = Outcome::NotApplied(why),
        }
    }
    for edit in &edits {
        if let Some(track) = tracks.get(edit.track) {
            write_edit(image, track, &edit.keys, edit.ex.as_ref());
            outcomes[edit.track] = Outcome::ReEncoded;
        }
    }
    if let (
        RigMap::Model {
            joints,
            root_motion,
        },
        Some(rig),
        false,
    ) = (&sidecar.rig, rig, edits.is_empty())
    {
        check_between(
            sidecar.root,
            joints,
            *root_motion,
            rig,
            (map.index, &motion),
            &tracks,
            &edits,
            animation,
            image,
            list,
        )?
        .into_iter()
        .for_each(|(index, why)| outcomes[index] = Outcome::NotApplied(why));
    }
    Ok(outcomes)
}

/// Why `track`'s edit is not written alone, where it is not.
fn refusal(list: &ListMap, map: &MotionMap, track: &Track<'_>) -> Option<String> {
    if map.duplicate != 0 {
        return Some(format!(
            "the motion shares its records with another (duplicate {}); an edit is not written alone",
            map.duplicate
        ));
    }
    if track.kind.key_size().is_ok_and(|size| size == 0) {
        return Some(
            "a constant track's value lives in its record, which is not rewritten".to_owned(),
        );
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

/// The tracks whose values the document changed at their key frames, with the new values; the
/// tracks it changed only between them are `not-applied`.
fn baked_values(
    rig: &Rig,
    baked: &Baked,
    doc: &[Frame],
    tracks: &[Track<'_>],
    root: RootChoice,
    outcomes: &mut [Outcome],
) -> Vec<(usize, Vec<[f32; 4]>)> {
    let mut wanted = Vec::new();
    for (index, track) in tracks.iter().enumerate() {
        let role = frames::role(rig, baked, track, root);
        if role == Role::Unheld {
            continue;
        }
        let rotation = matches!(track.usage, Usage::JointRotation | Usage::RootRotation);
        let steps = track_steps(track);
        let value = |frame: &Frame| frames::value(rig, frame, &baked.seed, role, track.usage);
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
        if !starts
            .iter()
            .any(|&start| pairs.get(at_key(start)).is_some_and(changed))
        {
            outcomes[index] = Outcome::NotApplied(
                "the document changes the track between its keys: new keys need the motion laid out again"
                    .to_owned(),
            );
            continue;
        }
        let values: Vec<[f32; 4]> = starts
            .iter()
            .filter_map(|&start| pairs.get(at_key(start)).and_then(|pair| pair.1))
            .collect();
        wanted.push((index, values));
    }
    wanted
}

/// The stored tracks whose channel's values the document changed, with the new values; a
/// channel whose keys moved or changed in number is `not-applied`.
fn stored_values(
    tracks: &[Track<'_>],
    targets: &[Option<(usize, Property)>],
    animation: &BTreeMap<(usize, PathKey), Keys>,
    outcomes: &mut [Outcome],
) -> Vec<(usize, Vec<[f32; 4]>)> {
    let mut wanted = Vec::new();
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
            outcomes[index] = Outcome::NotApplied(
                "the channel's keys are not the track's: a key added, removed or moved needs the motion laid out again"
                    .to_owned(),
            );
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
        wanted.push((index, values));
    }
    wanted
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
    let ex = track.ex.map(|_| fitted(&values));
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

/// A range and bottom per component fitted to `values`: the least value and the span.
fn fitted(values: &[[f32; 4]]) -> ParamEx {
    let mut bottom = [f32::INFINITY; 4];
    let mut top = [f32::NEG_INFINITY; 4];
    for value in values {
        for at in 0..4 {
            bottom[at] = bottom[at].min(value[at]);
            top[at] = top[at].max(value[at]);
        }
    }
    let bottom = bottom.map(|v| if v.is_finite() { v } else { 0.0 });
    let mut range = [0.0; 4];
    for at in 0..4 {
        range[at] = if top[at].is_finite() {
            top[at] - bottom[at]
        } else {
            0.0
        };
    }
    ParamEx { range, bottom }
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

/// The re-encoded tracks whose new keys do not give the document's values on every frame,
/// within one step; each is put back as it was and listed with why.
#[expect(
    clippy::too_many_arguments,
    reason = "the motion before and after its edits, its rig and the document's values"
)]
fn check_between(
    root: RootChoice,
    joints: &[JointMap],
    root_motion: usize,
    rig: &Rig,
    (index, motion): (usize, &Motion<'_>),
    tracks: &[Track<'_>],
    edits: &[Edit],
    animation: &BTreeMap<(usize, PathKey), Keys>,
    image: &mut [u8],
    list: &ListMap,
) -> Result<Vec<(usize, String)>, MotionError> {
    let Ok(before) = frames::bake(rig, motion, root) else {
        return Ok(Vec::new());
    };
    let doc = doc_frames(&before, joints, root_motion, root, animation);
    let patched = motions_of(image.to_vec(), &list.path)?;
    let after_motion = patched.motions.motion(index).ok().flatten();
    let after = after_motion.map(|motion| frames::bake(rig, &motion, root));
    let mut refused = Vec::new();
    for edit in edits {
        let Some(track) = tracks.get(edit.track) else {
            continue;
        };
        let rotation = matches!(track.usage, Usage::JointRotation | Usage::RootRotation);
        let steps = codec::steps(track.kind, edit.ex.as_ref()).unwrap_or([Some(0.0); 4]);
        let holds = match &after {
            Some(Ok(after)) => {
                let role = frames::role(rig, &before, track, root);
                after.frames.iter().zip(&doc).all(|(a, d)| {
                    match (
                        frames::value(rig, a, &before.seed, role, track.usage),
                        frames::value(rig, d, &before.seed, role, track.usage),
                    ) {
                        (Some(a), Some(d)) => !differs(d, a, steps, 1.0, rotation),
                        _ => true,
                    }
                })
            }
            _ => false,
        };
        if !holds {
            let original = track.key_bytes().map_or_default(<[u8]>::to_vec);
            write_edit(image, track, &original, track.ex.as_ref());
            refused.push((
                edit.track,
                "the track's keys at their frames do not give the document's values between them: new keys need the motion laid out again"
                    .to_owned(),
            ));
        }
    }
    Ok(refused)
}
