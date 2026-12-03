//! What a document asks of a motion's tracks: the tracks whose values it changed, each with its
//! new values at the track's own key frames or, where the keys as they lie cannot hold them, as
//! a change that lays the track out again.
//!
//! A value counts as changed past half a step of the track's codec. On a model, the values come
//! from the document's frames: the baked rig's rests with the document's channels over them.
//! With no model, each track's channel holds its keys as stored.

use super::export::stored_keys;
use super::frames::{self, Baked, Frame, Rig, Role};
use super::gltf_io::{self, Keys, PathKey};
use super::relay;
use super::sidecar::{JointMap, RootChoice};
use ddon_client::motion_list::codec;
use ddon_client::motion_list::relayout::Change;
use ddon_client::motion_list::track::{Track, Usage};
use gltf::json::animation::Property;
use std::collections::BTreeMap;

/// How far a component the key does not store may move and still count as unchanged.
const UNSTORED: f32 = 1e-4;

/// The `f32` noise a value carries through the document, relative to its size.
pub(super) fn float_noise(value: f32) -> f32 {
    1e-5 * value.abs().max(1.0)
}

/// What the document asks of a motion's tracks.
#[derive(Default)]
pub(super) struct Asked {
    /// New values at a keyed track's own key frames, which its keys may hold as they lie.
    pub(super) at_keys: Vec<(usize, Vec<[f32; 4]>)>,
    /// Changes that lay a track out again, or why one cannot be read from the document.
    pub(super) relays: Vec<(usize, Result<Change, String>)>,
}

/// The model a motion is baked on: its rig, its joints' nodes, the root node and the root
/// choice.
#[derive(Clone, Copy)]
pub(super) struct OnModel<'a> {
    pub(super) rig: &'a Rig,
    pub(super) joints: &'a [JointMap],
    pub(super) root_motion: usize,
    pub(super) root: RootChoice,
}

/// A keyed track's document values at every frame as its change; none is `not-applied`.
pub(super) fn between_keys(track: &Track<'_>, values: &[[f32; 4]]) -> Result<Change, String> {
    if values.is_empty() {
        return Err("the document gives the track no value at some frame".to_owned());
    }
    Ok(relay::frames_change(track, values))
}

/// The document's frames: the baked rig's rests and the document's channels for the joints the
/// motion moves, the placement from `root_motion`; a channel the document lacks keeps the
/// export's values.
pub(super) fn doc_frames(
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
pub(super) fn track_steps(track: &Track<'_>) -> [Option<f32>; 4] {
    codec::steps(track.kind, track.ex.as_ref()).unwrap_or([Some(0.0); 4])
}

/// Whether `a` and `b` differ past `factor` of each component's step.
pub(super) fn differs(
    a: [f32; 4],
    b: [f32; 4],
    steps: [Option<f32>; 4],
    factor: f32,
    rotation: bool,
) -> bool {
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
pub(super) fn baked_values(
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
pub(super) fn stored_values(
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
