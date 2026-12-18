//! Motion lists built again from a motion export's document and sidecar.
//!
//! Each list's PC image comes back from the sidecar's kept bytes and every track's keys as
//! stored. A track's keys stay as they are while the document's values at its key frames are
//! the ones the export wrote, each component within half its codec's step (`range / S`); the
//! values are compared, never the bytes. An edited track is encoded again in its own codec,
//! keys at the same frames, its range and bottom fitted to the new values, and its new keys
//! must give the document's values back within one step, as the game interpolates them (a
//! rotation at unit length). On a model, the values are taken back
//! from the baked frames: a joint's local rotation, translation or scale, a limb end's
//! transform in the model's space, the placement through the root values at frame 0.
//!
//! An edit the track's own keys cannot hold is written with the track laid out again
//! ([`MotionList::with_edits`], reported `relaid`): keys added, moved or removed, a change
//! between a track's keys, and a constant track's new value or new keys. A key time off the
//! frame grid is refused. An edit of a track whose records another motion or track shares
//! (`D_MOTION`, or keys or a range another track names) is laid out again the same way, at its
//! own key frames, so the track gets its own records and the others keep theirs. An edit of a
//! motion that shares its sequences or key frames (`D_SEQUENCE`, `D_KEYFRAME`) is not written:
//! its tracks keep their keys and are reported `not-applied`.
//!
//! The document's nodes are found by the names the export gave them ([`nodes`]), and a limb's
//! tracks are written together or not at all ([`limbs`]).

use super::asked::{self, Asked, OnModel, between_keys, differs, doc_frames};
use super::export::{ReadList, motions_of, stored_targets};
use super::frames::{self, Frame, Rig};
use super::gltf_io::{self, Channels, Keys, PathKey};
use super::limbs;
use super::nodes;
use super::relay::{self, OFF_GRID};
use super::sidecar::{ListMap, MotionMap, RigMap, Sidecar};
use super::{ImportSource, Imported, ImportedList, MotionError, Outcome, TrackReport};
use ddon_client::core::Resource;
use ddon_client::motion_list::MotionList;
use ddon_client::motion_list::codec::{self, Key, ParamEx};
use ddon_client::motion_list::relayout::{Change, FrameValue, TrackEdit, fit};
use ddon_client::motion_list::track::{Motion, Track, Usage};
use std::collections::BTreeMap;

pub(super) fn import(source: &ImportSource<'_>) -> Result<Imported, MotionError> {
    let sidecar = source.sidecar;
    if sidecar.format != super::sidecar::FORMAT {
        return Err(MotionError::SidecarFormat {
            found: sidecar.format.clone(),
            expected: super::sidecar::FORMAT,
        });
    }
    let channels = nodes::by_export_node(sidecar, gltf_io::read(source.document, source.buffer)?)?;
    let rig = match &sidecar.rig {
        RigMap::Model { joints, .. } => Some(Rig::new(joints)?),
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
        let importing = Importing {
            sidecar,
            list,
            original: &original,
            rig: rig.as_ref(),
            channels: &channels,
        };
        for map in &list.motions {
            let outcomes = limbs_together(&importing, map, &mut patched)?;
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
            Ok(list_file) => {
                list_file
                    .write(sidecar.layout)
                    .map_err(|source| MotionError::ListSchema {
                        path: list.path.clone(),
                        source,
                    })?
            }
            Err(source) => {
                return Err(MotionError::ListSchema {
                    path: list.path.clone(),
                    source,
                });
            }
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
    for span in &list.kept {
        put(&mut image, span.offset, &span.bytes).ok_or_else(|| {
            MotionError::SidecarKeptOutOfRange {
                path: list.path.clone(),
            }
        })?;
    }
    for track in list.motions.iter().flat_map(|motion| &motion.tracks) {
        if super::sha256(&track.keys) != track.sha256 {
            return Err(MotionError::SidecarTrackHashMismatch {
                path: list.path.clone(),
            });
        }
        let offset = usize::try_from(track.key_offset).map_err(|_| {
            MotionError::SidecarKeyOffsetOverflow {
                path: list.path.clone(),
            }
        })?;
        put(&mut image, offset, &track.keys).ok_or_else(|| {
            MotionError::SidecarTrackKeysOutOfRange {
                path: list.path.clone(),
            }
        })?;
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

/// What a list's motions are imported from: the sidecar, the list's entry in it, the list as
/// exported, the model's rig and the document's channels.
struct Importing<'a> {
    sidecar: &'a Sidecar,
    list: &'a ListMap,
    original: &'a ReadList,
    rig: Option<&'a Rig>,
    channels: &'a Channels,
}

/// The tracks whose edits are not written, each with why.
type Held = BTreeMap<usize, String>;

/// Each track's outcome in `map`'s motion, its edits written into `image`, a limb's edits all
/// or none: where one is not applied, the motion is written again from `image` as it was with
/// the limb's other edits held back.
fn limbs_together(
    importing: &Importing<'_>,
    map: &MotionMap,
    image: &mut Vec<u8>,
) -> Result<Vec<Outcome>, MotionError> {
    let before = (!map.chains.is_empty()).then(|| image.clone());
    let mut held = Held::new();
    loop {
        let outcomes = motion_outcomes(importing, map, &held, image)?;
        let more = limbs::held_back(map, &outcomes);
        let Some(before) = before.as_ref().filter(|_| !more.is_empty()) else {
            return Ok(outcomes);
        };
        held.extend(more);
        image.clone_from(before);
    }
}

/// The model the motions are baked on, where the export had one.
fn on_model<'a>(sidecar: &'a Sidecar, rig: Option<&'a Rig>) -> Option<OnModel<'a>> {
    match (&sidecar.rig, rig) {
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
    }
}

/// What the document's `animation` asks of `motion`'s `tracks`. `None` where nothing is
/// written: the motion does not bake on the model, or a key lies off the frame grid, which
/// makes each changed track `not-applied` in `outcomes`.
fn asked_of(
    importing: &Importing<'_>,
    motion: &Motion<'_>,
    tracks: &[Track<'_>],
    animation: &BTreeMap<(usize, PathKey), Keys>,
    outcomes: &mut [Outcome],
) -> Option<Asked> {
    let mut asked = Asked::default();
    let on = on_model(importing.sidecar, importing.rig);
    match (&importing.sidecar.rig, on) {
        (RigMap::Model { .. }, Some(on)) => {
            let baked = frames::bake(on.rig, motion, on.root).ok()?;
            let doc = doc_frames(&baked, on.joints, on.root_motion, on.root, animation);
            asked::baked_values(on, &baked, &doc, tracks, &mut asked);
            if off_grid(animation) {
                let changed = asked.at_keys.iter().map(|(index, _)| *index);
                for index in changed.chain(asked.relays.iter().map(|(index, _)| *index)) {
                    outcomes[index] = Outcome::NotApplied(OFF_GRID.to_owned());
                }
                return None;
            }
        }
        (RigMap::Stored { nodes, root_motion }, _) => {
            let targets = stored_targets(tracks, nodes, *root_motion);
            asked::stored_values(tracks, &targets, animation, &mut asked);
        }
        (RigMap::Model { .. }, None) => {}
    }
    Some(asked)
}

/// Each track's outcome in `map`'s motion, its edits written into `image` but those of `held`,
/// which are `not-applied`.
fn motion_outcomes(
    importing: &Importing<'_>,
    map: &MotionMap,
    held: &Held,
    image: &mut Vec<u8>,
) -> Result<Vec<Outcome>, MotionError> {
    let Importing {
        sidecar,
        list,
        original,
        rig,
        channels,
    } = *importing;
    let failed = |source: ddon_client::Error| MotionError::ListSchema {
        path: list.path.clone(),
        source,
    };
    let Some(motion) = original.motions.motion(map.index).map_err(failed)? else {
        return Ok(Vec::new());
    };
    let tracks = motion.tracks().map_err(failed)?;
    let mut outcomes = vec![Outcome::Kept; tracks.len()];
    let name = format!("{}_{:03}", list.name, map.index);
    let (Some(_), Some(animation)) = (map.animation, channels.get(&name)) else {
        return Ok(outcomes);
    };
    let on = on_model(sidecar, rig);
    let Some(mut asked) = asked_of(importing, &motion, &tracks, animation, &mut outcomes) else {
        return Ok(outcomes);
    };
    asked.at_keys.retain(|(index, _)| !held.contains_key(index));
    asked.relays.retain(|(index, _)| !held.contains_key(index));
    let current = motions_of(image.clone(), &list.path)?;
    let current_tracks = current
        .motions
        .motion(map.index)
        .map_err(failed)?
        .map(|motion| motion.tracks())
        .transpose()
        .map_err(failed)?
        .unwrap_or_default();
    let edits = in_place(
        Shared { list, map },
        &tracks,
        &current_tracks,
        &asked.at_keys,
        image,
        &mut asked.relays,
        &mut outcomes,
    );
    let motion_at = (map.index, &motion);
    if let (Some(on), false) = (on, edits.is_empty()) {
        for Unheld {
            track: index,
            values,
        } in unheld(on, motion_at, &edits, animation, image, list)?
        {
            if let (Some(track), Some(target)) = (tracks.get(index), current_tracks.get(index)) {
                let original = track.key_bytes().map(<[u8]>::to_vec).unwrap_or_default();
                write_edit(image, target, &original, track.ex.as_ref());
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
    for (index, why) in held {
        if let Some(outcome) = outcomes.get_mut(*index) {
            *outcome = Outcome::NotApplied(why.clone());
        }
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

/// The changes that lay a track out again, or why one cannot be read from the document.
type Relays = Vec<(usize, Result<Change, MotionError>)>;

/// What tells whether a track's records are shared: the list and the motion's map.
#[derive(Clone, Copy)]
struct Shared<'a> {
    list: &'a ListMap,
    map: &'a MotionMap,
}

/// The tracks whose keys take the document's values at their own frames, written into `image`;
/// an edit of a track whose records are shared is added to `relays` at its key frames, and one
/// that is not written is `not-applied`.
fn in_place(
    shared: Shared<'_>,
    tracks: &[Track<'_>],
    current_tracks: &[Track<'_>],
    at_keys: &[(usize, Vec<[f32; 4]>)],
    image: &mut [u8],
    relays: &mut Relays,
    outcomes: &mut [Outcome],
) -> Vec<usize> {
    let mut edits = Vec::new();
    for (index, values) in at_keys {
        let (Some(track), Some(target)) = (tracks.get(*index), current_tracks.get(*index)) else {
            continue;
        };
        match written(shared, track) {
            Written::InPlace => match reencode(track, values) {
                Ok((keys, ex)) => {
                    write_edit(image, target, &keys, ex.as_ref());
                    outcomes[*index] = Outcome::ReEncoded;
                    edits.push(*index);
                }
                Err(why) => outcomes[*index] = Outcome::NotApplied(why.to_string()),
            },
            Written::LaidOut => relays.push((*index, at_key_frames(track, values))),
            Written::Not(why) => outcomes[*index] = Outcome::NotApplied(why),
        }
    }
    edits
}

/// How an edit of a track's keys at their own frames is written.
enum Written {
    /// Over the track's keys.
    InPlace,
    /// Laid out again, the track given its own records.
    LaidOut,
    /// Not written, with why.
    Not(String),
}

/// `values`, one per key of `track`, as keys at the track's own key frames.
fn at_key_frames(track: &Track<'_>, values: &[[f32; 4]]) -> Result<Change, MotionError> {
    let keys: Vec<Key> = track.keys()?;
    if keys.len() != values.len() {
        return Err(MotionError::KeyCountMismatch);
    }
    let mut frame = 0u32;
    let mut at = Vec::new();
    for (key, value) in keys.iter().zip(values) {
        at.push(FrameValue {
            frame,
            value: *value,
        });
        frame = frame.saturating_add(key.frames);
    }
    Ok(Change::Keys(at))
}

/// The changes to lay out again; those the document cannot give are `not-applied`. A motion
/// that shares its records is refused by the layout, by name.
fn refused_relays(
    relays: Vec<(usize, Result<Change, MotionError>)>,
    outcomes: &mut [Outcome],
) -> Vec<(usize, Change)> {
    let mut kept = Vec::new();
    for (index, change) in relays {
        match change {
            Err(why) => outcomes[index] = Outcome::NotApplied(why.to_string()),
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
                let what = written
                    .tracks
                    .first()
                    .map(relay::described)
                    .unwrap_or_default();
                *image = written.bytes;
                outcomes[*index] = Outcome::Relaid(what);
                relaid.push(*index);
            }
            Err(error) => outcomes[*index] = Outcome::NotApplied(error.to_string()),
        }
    }
    relaid
}

/// How `track`'s edit is written: in place, laid out again where another motion or track
/// shares its records, or not where the motion shares its sequences or key frames.
fn written(Shared { list, map }: Shared<'_>, track: &Track<'_>) -> Written {
    if map.duplicate & !1 != 0 {
        return Written::Not(format!(
            "the motion shares its sequences or key frames with another (duplicate {}); an edit \
             is not written alone",
            map.duplicate
        ));
    }
    if map.duplicate != 0 {
        return Written::LaidOut;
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
    if shared_keys > 1 || shared_ex > 1 {
        Written::LaidOut
    } else {
        Written::InPlace
    }
}

/// `values` encoded as `track`'s keys, at the same frames, its range and bottom fitted to them;
/// refused where the codec does not give them back within one step.
fn reencode(
    track: &Track<'_>,
    values: &[[f32; 4]],
) -> Result<(Vec<u8>, Option<ParamEx>), MotionError> {
    let keys: Vec<Key> = track.keys()?;
    if keys.len() != values.len() {
        return Err(MotionError::KeyCountMismatch);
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
        bytes.extend(codec::encode(track.kind, *value, key.frames, ex.as_ref())?);
    }
    let steps = codec::steps(track.kind, ex.as_ref())?;
    let size = track.kind.key_size()?;
    for (stored, value) in bytes.chunks_exact(size.max(1)).zip(&values) {
        let back = codec::decode(track.kind, stored, ex.as_ref())?;
        if differs(*value, back.value, steps, 1.0, rotation) {
            return Err(MotionError::CodecStepExceeded);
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
/// where the document gives no value at some frame). A track's value in a frame is the posed
/// joint's, but for the rotation of a limb's first or middle joint: the pose solves those to
/// the end's target, whose own tracks are checked on the pose, so the track is held by what
/// its keys give as `nMotion::calcMotionKey` interpolates them, a rotation at unit length.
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
    let tracks = motion.tracks()?;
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
            Some(Ok(_)) if frames::solved(on.rig, &before, track) => {
                doc.iter().zip(0u32..).all(|(d, frame)| {
                    match (now.sample(frames::frame_value(frame)), value(d)) {
                        (Ok(own), Some(d)) => !differs(d, own, steps, 1.0, rotation),
                        (Err(_), _) => false,
                        (Ok(_), None) => true,
                    }
                })
            }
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
