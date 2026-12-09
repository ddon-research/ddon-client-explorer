//! A motion list written again with some of its tracks edited, laid out the way the game's own
//! files are.
//!
//! In a PC `.lmt`, each motion's `MOTION_PARAM` block follows the one before; its
//! `MOTION_PARAM_EX` records follow from the next multiple of 16, and its key blocks each from
//! the next multiple of 4. A keyed track's frames, all keys but the last, add up to
//! `frame_num − 1`, and its last key holds with 0 frames. A frame count past what a key's field
//! holds is split into keys at the values `nMotion::calcMotionKey` samples there.
//!
//! An edit changes only the tracks it names, and rewrites the list compactly with no
//! unreferenced blocks left behind:
//!
//! - a constant track's new value is written in place, the 16 bytes of `value` in its record;
//! - a keyed track's new keys (and its `MOTION_PARAM_EX`, for a type that has one) replace its
//!   old blocks when no other track shares them, or take new blocks when shared or newly keyed,
//!   and the list is compacted and written with every offset computed from the blocks;
//! - a constant track given keys takes the type most of the motion's keyed tracks of the same
//!   usage have, or `T_LINEARKEY_16` for a vector and `T_QUATKEY_48` for a rotation;
//! - a last key past `frame_num − 1` makes `frame_num` the frame after it, and a last key before
//!   it is held to it.
//!
//! An edited motion whose `MOTION_PARAM` block another motion's `param` also names gets its own
//! copy of the block, after the last block, and the other motions keep theirs. `info.duplicate`'s
//! `D_MOTION` bit marks a motion whose block a motion earlier in the table already names (every
//! game file follows that rule, and the load relocates a block's offsets only through the motion
//! without the bit); it is set again for the motions that named the copied block, and cleared for
//! the edited one. A motion with the bit whose block no other motion names is refused by name.
//!
//! A motion that shares its sequences or key frames (`D_SEQUENCE`, `D_KEYFRAME`) is refused by
//! name, as are keys that are not at rising frames from 0, a type with no key codec or with
//! one-frame keys, and values the codec does not hold within one step of each component.

use super::codec::{self, Key, ParamEx, RawKey, TrackType};
use super::param::{Track, Usage, sample};
use super::region::MotionBlock;
use super::{MotionList, Motions};
use crate::core::{Payload, Resource};
use crate::{Error, Layout};
use std::collections::BTreeMap;

/// One track's edit: the motion's index in the list, the track's index in the motion, and what
/// it becomes.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackEdit {
    pub motion: usize,
    pub track: usize,
    pub change: Change,
}

/// What an edited track becomes.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// A constant track's new value.
    Constant([f32; 4]),
    /// The track's keys: each at its frame from the motion's start, in rising order from 0.
    Keys(Vec<FrameValue>),
}

/// A key's frame from the motion's start, and its value (x, y, z, w; a vector's w is not
/// stored).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameValue {
    pub frame: u32,
    pub value: [f32; 4],
}

/// A list written with its edits, and what each edit moved.
#[derive(Clone, Debug, PartialEq)]
pub struct Relaid {
    /// The whole file in the PC layout.
    pub bytes: Vec<u8>,
    /// Each edit's outcome, in the order of the edits.
    pub tracks: Vec<RelaidTrack>,
}

/// What one edit moved.
#[derive(Clone, Debug, PartialEq)]
pub struct RelaidTrack {
    pub motion: usize,
    pub track: usize,
    /// Where the edit went.
    pub placement: Placement,
    /// The track's type after the edit.
    pub kind: TrackType,
    /// The type chosen for a constant track given keys.
    pub chosen: Option<TrackType>,
    /// The keys written, with those split from long gaps and the held last one.
    pub keys: usize,
    /// The keys added where a gap was past the field's largest frame count.
    pub split: usize,
    /// The motion's new `frame_num`, where the last key moved past the old one's last frame.
    pub frame_num: Option<u32>,
}

/// Where an edit's bytes went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// A constant track's `value`, in its record.
    InPlace,
    /// New keys (and range and bottom) after the file's end.
    Appended,
    /// New keys (and range and bottom) written in a compactly laid-out list.
    Rewritten,
}

const NOT_V67: Error = Error::Invalid {
    what: "a motion list's edits",
    why: "the list's version has no layout here",
};
const NO_MOTION: Error = Error::Invalid {
    what: "an edit's motion",
    why: "the list has no motion at that index",
};
const NO_TRACK: Error = Error::Invalid {
    what: "an edit's track",
    why: "the motion has no track at that index",
};
const TWICE: Error = Error::Invalid {
    what: "an edit's track",
    why: "it is edited twice",
};
const NO_PARAMS: Error = Error::Invalid {
    what: "an edit's motion",
    why: "its param names no block",
};
const D_MOTION_ALONE: Error = Error::Invalid {
    what: "an edit's motion",
    why: "its D_MOTION bit is set while no other motion names its MOTION_PARAM block",
};
const D_OTHER: Error = Error::Invalid {
    what: "an edit's motion",
    why: "it shares its sequences or key frames with another motion (D_SEQUENCE, D_KEYFRAME)",
};
const KEYED_TO_CONSTANT: Error = Error::Invalid {
    what: "an edit's constant",
    why: "the track is keyed; a keyed track made constant is not written",
};
const NO_KEYS: Error = Error::Invalid {
    what: "an edit's keys",
    why: "there are none",
};
const NOT_FROM_ZERO: Error = Error::Invalid {
    what: "an edit's keys",
    why: "the first is not at frame 0",
};
const NOT_RISING: Error = Error::Invalid {
    what: "an edit's keys",
    why: "their frames do not rise",
};
const ONE_FRAME_TYPE: Error = Error::Invalid {
    what: "an edit's track",
    why: "T_VECTOR3 and T_QUATERNION4 keys last one frame each, so their last key cannot hold",
};
const NOT_HELD: Error = Error::Invalid {
    what: "an edit's keys",
    why: "the track's codec does not hold the edited values within one step",
};
const TOO_LONG: Error = Error::Overflow {
    what: "the motion list",
};

/// How far a component the key does not store may lie from the value it decodes to.
const UNSTORED: f32 = 1e-4;

impl MotionList {
    /// The list's PC file with `edits` written in the game's layout (the module's text); an edit
    /// it cannot write is refused by name.
    pub fn with_edits(&self, edits: &[TrackEdit]) -> Result<Relaid, Error> {
        let Self::V67(motions) = self else {
            return Err(NOT_V67);
        };
        if edits.is_empty() {
            return Ok(Relaid {
                bytes: Self::V67(motions.clone()).write(Layout::Pc)?,
                tracks: Vec::new(),
            });
        }
        let mut owned = motions.clone();
        for edit in edits {
            own_params(&mut owned, edit.motion)?;
        }
        let mut seen = Vec::new();
        let mut tracks = Vec::new();
        for edit in edits {
            if seen.contains(&(edit.motion, edit.track)) {
                return Err(TWICE);
            }
            seen.push((edit.motion, edit.track));
            let info_idx = owned
                .motions
                .get(edit.motion)
                .copied()
                .flatten()
                .ok_or(NO_MOTION)?;
            let (param_idx, frame_num, kind) = {
                let motion = owned.motion(edit.motion)?.ok_or(NO_MOTION)?;
                if motion.duplicate & !D_MOTION_BIT != 0 {
                    return Err(D_OTHER);
                }
                let all = motion.tracks()?;
                let track = all.get(edit.track).ok_or(NO_TRACK)?;
                let param_idx = info_ref(&owned, info_idx)
                    .and_then(|info| info.param)
                    .ok_or(NO_PARAMS)?;
                (param_idx, motion.frame_num, track.kind)
            };
            let outcome = match &edit.change {
                Change::Constant(value) => {
                    if kind.key_size()? != 0 {
                        return Err(KEYED_TO_CONSTANT);
                    }
                    let param = param_mut(&mut owned, param_idx, edit.track)?;
                    param.value = *value;
                    RelaidTrack {
                        motion: edit.motion,
                        track: edit.track,
                        placement: Placement::InPlace,
                        kind,
                        chosen: None,
                        keys: 0,
                        split: 0,
                        frame_num: None,
                    }
                }
                Change::Keys(keys) => {
                    let (chosen_kind, chosen) = if kind.key_size()? == 0 {
                        let motion = owned.motion(edit.motion)?.ok_or(NO_MOTION)?;
                        let all = motion.tracks()?;
                        let track = all.get(edit.track).ok_or(NO_TRACK)?;
                        let kind = chosen_type(track, &all);
                        (kind, Some(kind))
                    } else {
                        (kind, None)
                    };
                    let laid = lay_out(chosen_kind, keys, frame_num)?;
                    rewrite_track(&mut owned, info_idx, param_idx, edit.track, &laid)?;
                    RelaidTrack {
                        motion: edit.motion,
                        track: edit.track,
                        placement: Placement::Rewritten,
                        kind: chosen_kind,
                        chosen,
                        keys: laid.count,
                        split: laid.split,
                        frame_num: laid.frame_num,
                    }
                }
            };
            tracks.push(outcome);
        }
        compact(&mut owned)?;
        let bytes = Self::V67(owned).write(Layout::Pc)?;
        Ok(Relaid { bytes, tracks })
    }
}

/// `info.duplicate`'s `D_MOTION` bit.
const D_MOTION_BIT: u8 = 1;

/// The `MOTION_INFO` of block `number`.
fn info_ref(motions: &Motions, number: u32) -> Option<&super::region::MotionInfo> {
    match motions.blocks.get(usize::try_from(number).ok()?) {
        Some(MotionBlock::Motion(info)) => Some(info),
        _ => None,
    }
}

/// The `MOTION_INFO` of block `number`.
fn info_mut(motions: &mut Motions, number: u32) -> Option<&mut super::region::MotionInfo> {
    match motions.blocks.get_mut(usize::try_from(number).ok()?) {
        Some(MotionBlock::Motion(info)) => Some(info),
        _ => None,
    }
}

/// The `MOTION_PARAM` at `track` of block `param_idx`.
fn param_mut(
    motions: &mut Motions,
    param_idx: u32,
    track: usize,
) -> Result<&mut super::region::MotionParam, Error> {
    match motions
        .blocks
        .get_mut(usize::try_from(param_idx).map_err(|_| TOO_LONG)?)
    {
        Some(MotionBlock::Params(params)) => params.get_mut(track).ok_or(NO_TRACK),
        _ => Err(NO_PARAMS),
    }
}

/// How many `MOTION_PARAM` tracks in `motions` reference `block` as keys or `ParamEx`.
fn track_refs(motions: &Motions, block: u32) -> usize {
    motions
        .blocks
        .iter()
        .filter_map(|entry| match entry {
            MotionBlock::Params(params) => Some(params.as_slice()),
            _ => None,
        })
        .flatten()
        .filter(|param| param.keys == Some(block) || param.ex == Some(block))
        .count()
}

/// Replaces or allocates the `Keys` and `ParamEx` blocks of `track` in `param_idx`, updating
/// `info_idx`'s `frame_num` when extended.
fn rewrite_track(
    motions: &mut Motions,
    info_idx: u32,
    param_idx: u32,
    track: usize,
    laid: &Laid,
) -> Result<(), Error> {
    let (old_keys, old_ex) = {
        let param = param_mut(motions, param_idx, track)?;
        (param.keys, param.ex)
    };
    let keys_block = match old_keys {
        Some(idx) if track_refs(motions, idx) == 1 => {
            let slot = usize::try_from(idx).map_err(|_| TOO_LONG)?;
            if let Some(entry) = motions.blocks.get_mut(slot) {
                *entry = MotionBlock::Keys(Payload(laid.keys.clone()));
            }
            idx
        }
        _ => {
            let idx = u32::try_from(motions.blocks.len()).map_err(|_| TOO_LONG)?;
            motions
                .blocks
                .push(MotionBlock::Keys(Payload(laid.keys.clone())));
            idx
        }
    };
    let ex_block = match laid.ex {
        Some(ex) => Some(match old_ex {
            Some(idx) if track_refs(motions, idx) == 1 => {
                let slot = usize::try_from(idx).map_err(|_| TOO_LONG)?;
                if let Some(entry) = motions.blocks.get_mut(slot) {
                    *entry = MotionBlock::ParamEx(ex);
                }
                idx
            }
            _ => {
                let idx = u32::try_from(motions.blocks.len()).map_err(|_| TOO_LONG)?;
                motions.blocks.push(MotionBlock::ParamEx(ex));
                idx
            }
        }),
        None => None,
    };
    let param = param_mut(motions, param_idx, track)?;
    param.kind = laid.kind.code();
    param.keys = Some(keys_block);
    param.ex = ex_block;
    if let Some(frame_num) = laid.frame_num
        && let Some(info) = info_mut(motions, info_idx)
    {
        info.frame_num = frame_num;
    }
    Ok(())
}

/// Which blocks of `motions` are reachable from `motions.motions`.
fn reachable_blocks(motions: &Motions) -> Vec<bool> {
    let mut reachable = vec![false; motions.blocks.len()];
    let mut mark = |idx: Option<u32>| -> Option<usize> {
        let slot = usize::try_from(idx?).ok()?;
        *reachable.get_mut(slot)? = true;
        Some(slot)
    };
    for &entry in &motions.motions {
        let Some(motion_slot) = mark(entry) else {
            continue;
        };
        let Some(MotionBlock::Motion(info)) = motions.blocks.get(motion_slot) else {
            continue;
        };
        let info = *info;
        if let Some(param_slot) = mark(info.param)
            && let Some(MotionBlock::Params(params)) = motions.blocks.get(param_slot)
        {
            for param in params {
                let _ = mark(param.keys);
                let _ = mark(param.ex);
            }
        }
        if let Some(seq_slot) = mark(info.seq_info)
            && let Some(MotionBlock::Sequences(sequences)) = motions.blocks.get(seq_slot)
        {
            for sequence in sequences {
                let _ = mark(sequence.seq);
            }
        }
        if let Some(kf_slot) = mark(info.kf_info)
            && let Some(MotionBlock::Keyframes(keyframes)) = motions.blocks.get(kf_slot)
        {
            for keyframe in keyframes {
                let _ = mark(keyframe.key);
            }
        }
    }
    reachable
}

/// Remaps a single block index through `remap`.
fn remap_index(idx: &mut Option<u32>, remap: &[Option<u32>]) {
    *idx = (*idx)
        .and_then(|old| usize::try_from(old).ok())
        .and_then(|old| remap.get(old).copied().flatten());
}

/// Remaps every block reference inside `block` through `remap`.
fn remap_block(block: &mut MotionBlock, remap: &[Option<u32>]) {
    match block {
        MotionBlock::Motion(info) => {
            remap_index(&mut info.param, remap);
            remap_index(&mut info.seq_info, remap);
            remap_index(&mut info.kf_info, remap);
        }
        MotionBlock::Params(params) => {
            for param in params {
                remap_index(&mut param.keys, remap);
                remap_index(&mut param.ex, remap);
            }
        }
        MotionBlock::Sequences(sequences) => {
            for sequence in sequences {
                remap_index(&mut sequence.seq, remap);
            }
        }
        MotionBlock::Keyframes(keyframes) => {
            for keyframe in keyframes {
                remap_index(&mut keyframe.key, remap);
            }
        }
        MotionBlock::ParamEx(_)
        | MotionBlock::Keys(_)
        | MotionBlock::Sequence(_)
        | MotionBlock::KeyframeKeys(_)
        | MotionBlock::Unreferenced(_) => {}
    }
}

/// Drops any block unreachable from `motions.motions` and remaps all block indices compactly.
fn compact(motions: &mut Motions) -> Result<(), Error> {
    let reachable = reachable_blocks(motions);
    if reachable.iter().all(|&kept| kept) {
        return Ok(());
    }
    let mut remap: Vec<Option<u32>> = vec![None; motions.blocks.len()];
    let mut kept_blocks = Vec::with_capacity(motions.blocks.len());
    for (old, (block, keep)) in motions.blocks.drain(..).zip(reachable).enumerate() {
        if keep {
            remap[old] = Some(u32::try_from(kept_blocks.len()).map_err(|_| TOO_LONG)?);
            kept_blocks.push(block);
        }
    }
    for entry in &mut motions.motions {
        remap_index(entry, &remap);
    }
    for block in &mut kept_blocks {
        remap_block(block, &remap);
    }
    motions.blocks = kept_blocks;
    Ok(())
}

/// The motion at table entry `index` given its own copy of its `MOTION_PARAM` block, after the
/// last block, where another motion's `param` names the block too; the `D_MOTION` bits of the
/// motions naming the block set again by the rule in the module's text. A null entry or one past
/// the table is refused by name.
fn own_params(motions: &mut Motions, index: usize) -> Result<(), Error> {
    let number = motions
        .motions
        .get(index)
        .copied()
        .flatten()
        .ok_or(NO_MOTION)?;
    let Some(param) = info_mut(motions, number).ok_or(NO_MOTION)?.param else {
        return Ok(());
    };
    let mut sharers = Vec::new();
    for entry in motions.motions.iter().copied().flatten() {
        let names = matches!(
            motions.blocks.get(usize::try_from(entry).map_err(|_| TOO_LONG)?),
            Some(MotionBlock::Motion(info)) if info.param == Some(param)
        );
        if names && entry != number && !sharers.contains(&entry) {
            sharers.push(entry);
        }
    }
    let marked = info_mut(motions, number).is_some_and(|info| info.duplicate & D_MOTION_BIT != 0);
    match (sharers.is_empty(), marked) {
        (true, true) => return Err(D_MOTION_ALONE),
        (true, false) => return Ok(()),
        _ => {}
    }
    let block = usize::try_from(param)
        .ok()
        .and_then(|at| motions.blocks.get(at))
        .cloned()
        .ok_or(NO_PARAMS)?;
    let copy = u32::try_from(motions.blocks.len()).map_err(|_| TOO_LONG)?;
    motions.blocks.push(block);
    if let Some(info) = info_mut(motions, number) {
        info.param = Some(copy);
        info.duplicate &= !D_MOTION_BIT;
    }
    for (at, sharer) in sharers.into_iter().enumerate() {
        if let Some(info) = info_mut(motions, sharer) {
            if at == 0 {
                info.duplicate &= !D_MOTION_BIT;
            } else {
                info.duplicate |= D_MOTION_BIT;
            }
        }
    }
    Ok(())
}

/// The type for a constant track given keys: the one most of the motion's keyed tracks of the
/// same usage have (the lowest code on a tie), or `T_QUATKEY_48` for a rotation and
/// `T_LINEARKEY_16` for a vector.
fn chosen_type(track: &Track<'_>, all: &[Track<'_>]) -> TrackType {
    let mut counts: BTreeMap<u8, usize> = BTreeMap::new();
    for other in all {
        let keyed = other.kind.key_size().is_ok_and(|size| size != 0);
        if keyed
            && other.usage == track.usage
            && other.kind.is_rotation() == track.kind.is_rotation()
        {
            *counts.entry(other.kind.code()).or_default() += 1;
        }
    }
    let most = counts
        .iter()
        .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
        .map(|(code, _)| TrackType::from_code(*code));
    most.unwrap_or(
        if track.kind.is_rotation() || is_rotation_usage(track.usage) {
            TrackType::QuatKey48
        } else {
            TrackType::LinearKey16
        },
    )
}

const fn is_rotation_usage(usage: Usage) -> bool {
    matches!(usage, Usage::JointRotation | Usage::RootRotation)
}

/// A track's keys laid out: their bytes, its range and bottom, and what moved.
struct Laid {
    kind: TrackType,
    keys: Vec<u8>,
    ex: Option<ParamEx>,
    count: usize,
    split: usize,
    frame_num: Option<u32>,
}

/// `keys` as keys of `kind` in a motion of `frame_num` frames.
fn lay_out(kind: TrackType, keys: &[FrameValue], frame_num: u32) -> Result<Laid, Error> {
    let limit = codec::frame_limit(kind)?;
    if limit == 1 {
        return Err(ONE_FRAME_TYPE);
    }
    let first = keys.first().ok_or(NO_KEYS)?;
    if first.frame != 0 {
        return Err(NOT_FROM_ZERO);
    }
    if keys.windows(2).any(|pair| pair[0].frame >= pair[1].frame) {
        return Err(NOT_RISING);
    }
    let mut keys = keys.to_vec();
    let last = keys.last().map_or(0, |key| key.frame);
    let end = frame_num.saturating_sub(1);
    let new_frame_num = if last > end {
        Some(last.checked_add(1).ok_or(TOO_LONG)?)
    } else {
        if last < end {
            let held = keys.last().map_or([0.0; 4], |key| key.value);
            keys.push(FrameValue {
                frame: end,
                value: held,
            });
        }
        None
    };
    let rotation = kind.is_rotation();
    let mut values: Vec<(u32, [f32; 4])> = Vec::new();
    let mut split = 0;
    for (key, next) in keys.iter().zip(keys.iter().skip(1)) {
        values.push((key.frame, key.value));
        let gap = next.frame - key.frame;
        let span = [as_key(gap, key.value), as_key(0, next.value)];
        let mut at = limit;
        while at < gap {
            #[expect(
                clippy::cast_precision_loss,
                reason = "a frame count within a motion, which f32 holds exactly below 2^24"
            )]
            let value = sample(kind, &span, at as f32)?;
            values.push((key.frame + at, value));
            split += 1;
            at = at.saturating_add(limit);
        }
    }
    if let Some(last) = keys.last() {
        values.push((last.frame, last.value));
    }
    if rotation {
        for at in 1..values.len() {
            let previous = values[at - 1].1;
            let value = &mut values[at].1;
            if previous
                .iter()
                .zip(value.iter())
                .map(|(a, b)| a * b)
                .sum::<f32>()
                < 0.0
            {
                *value = value.map(|v| -v);
            }
        }
    }
    let plain: Vec<[f32; 4]> = values.iter().map(|(_, value)| *value).collect();
    let ex = kind.has_ex().then(|| fit(&plain));
    let steps = codec::steps(kind, ex.as_ref())?;
    let mut bytes = Vec::new();
    for (at, (frame, value)) in values.iter().enumerate() {
        let frames = values.get(at + 1).map_or(0, |(next, _)| next - frame);
        let key = codec::encode(kind, *value, frames, ex.as_ref())?;
        let back = codec::decode(kind, &key, ex.as_ref())?;
        if differs(*value, back.value, steps, rotation) {
            return Err(NOT_HELD);
        }
        bytes.extend(key);
    }
    Ok(Laid {
        kind,
        keys: bytes,
        ex,
        count: values.len(),
        split,
        frame_num: new_frame_num,
    })
}

const fn as_key(frames: u32, value: [f32; 4]) -> Key {
    Key {
        frames,
        value,
        raw: RawKey::Float,
    }
}

/// Whether `back` lies past one step of `value` in any component the type stores, or past
/// [`UNSTORED`] in one it does not; a rotation's sign does not count.
fn differs(value: [f32; 4], back: [f32; 4], steps: [Option<f32>; 4], rotation: bool) -> bool {
    let back = if rotation && value.iter().zip(back).map(|(a, b)| a * b).sum::<f32>() < 0.0 {
        back.map(|v| -v)
    } else {
        back
    };
    let width = if rotation { 4 } else { 3 };
    (0..width).any(|at| {
        let noise = 1e-5 * value[at].abs().max(1.0);
        let tolerance = steps[at].unwrap_or(UNSTORED).max(noise);
        (value[at] - back[at]).abs() > tolerance
    })
}

/// A range and bottom per component fitted to `values`: the least value and the span to the
/// greatest; a component with no value takes 0 for both.
pub fn fit(values: &[[f32; 4]]) -> ParamEx {
    let mut bottom = [f32::INFINITY; 4];
    let mut top = [f32::NEG_INFINITY; 4];
    for value in values {
        for at in 0..4 {
            bottom[at] = bottom[at].min(value[at]);
            top[at] = top[at].max(value[at]);
        }
    }
    let mut range = [0.0; 4];
    for at in 0..4 {
        if bottom[at].is_finite() && top[at].is_finite() {
            range[at] = top[at] - bottom[at];
        } else {
            bottom[at] = 0.0;
        }
    }
    ParamEx { range, bottom }
}
