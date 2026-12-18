//! Edits that need their track laid out again: keys added, moved or removed, values that change
//! between a track's keys, and constant tracks.
//!
//! A key's time must lie on the frame grid (`1 / FRAMES_PER_SECOND` seconds); one that does not
//! is refused, never rounded. A channel's keys become the track's keys at their frames; a
//! constant track whose channel holds one key takes its value. On a model, the document's value
//! of a track at every frame becomes the fewest keys whose interpolation gives each frame's
//! value within half a step of the track's codec.

use super::MotionError;
use ddon_client::motion_list::codec::{self, TrackType};
use ddon_client::motion_list::relayout::{Change, FrameValue, RelaidTrack, fit};
use ddon_client::motion_list::track::{Track, Usage};
use ddon_client::pose::FRAMES_PER_SECOND;

/// How far a key's time may lie from a frame, in frames, and still be on it.
const ON_GRID: f32 = 1e-3;

/// The refusal of a key off the frame grid.
pub(super) const OFF_GRID: &str = "a key time lies off the 1/30 s frame grid, which is not rounded";

/// The frame a key at `time` seconds lies on; `None` off the frame grid or before 0.
pub(super) fn frame_at(time: f32) -> Option<u32> {
    let frame = time * FRAMES_PER_SECOND;
    let whole = frame.round();
    if (frame - whole).abs() > ON_GRID || !(0.0..=16_777_216.0).contains(&whole) {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a whole number from 0 to 2^24, checked above"
    )]
    let frame = whole as u32;
    Some(frame)
}

/// Whether the track's values are rotations.
pub(super) const fn is_rotation(track: &Track<'_>) -> bool {
    matches!(track.usage, Usage::JointRotation | Usage::RootRotation) || track.kind.is_rotation()
}

/// Whether the track is constant.
fn is_constant(track: &Track<'_>) -> bool {
    track.kind.key_size().is_ok_and(|size| size == 0)
}

/// A channel's keys, `times` in seconds and `values`, as `track`'s new keys; a constant track
/// whose channel holds one key takes its value. A time off the frame grid is refused.
pub(super) fn channel_change(
    track: &Track<'_>,
    times: &[f32],
    values: &[[f32; 4]],
) -> Result<Change, MotionError> {
    let rotation = is_rotation(track);
    let mut keys = Vec::new();
    for (&time, &value) in times.iter().zip(values) {
        let frame = frame_at(time).ok_or(MotionError::OffFrameGrid)?;
        let value = if rotation {
            value
        } else {
            [value[0], value[1], value[2], track.value[3]]
        };
        keys.push(FrameValue { frame, value });
    }
    match keys.as_slice() {
        [only] if is_constant(track) => Ok(Change::Constant(only.value)),
        _ => Ok(Change::Keys(keys)),
    }
}

/// A track's values at every frame from 0 as its change: a constant track whose values all
/// stay within noise of the first takes it; otherwise the fewest keys whose interpolation gives
/// each frame within half a step of the track's codec (or the type a constant given keys
/// takes when it is alone in its usage).
pub(super) fn frames_change(track: &Track<'_>, values: &[[f32; 4]]) -> Change {
    let rotation = is_rotation(track);
    let first = values.first().copied().unwrap_or(track.value);
    if is_constant(track)
        && values
            .iter()
            .all(|value| !differs(first, *value, [0.0; 4], rotation))
    {
        return Change::Constant(first);
    }
    let kind = if is_constant(track) {
        if rotation {
            TrackType::QuatKey48
        } else {
            TrackType::LinearKey16
        }
    } else {
        track.kind
    };
    let ex = kind.has_ex().then(|| fit(values));
    let half = codec::steps(kind, ex.as_ref()).map_or([0.0; 4], |steps| {
        steps.map(|step| step.unwrap_or(0.0) / 2.0)
    });
    Change::Keys(simplified(values, half, rotation))
}

/// A track's values at every frame from 0 as its keys, one at each frame.
pub(super) fn every_frame(values: &[[f32; 4]]) -> Change {
    Change::Keys(
        values
            .iter()
            .enumerate()
            .map(|(frame, value)| key(frame, *value))
            .collect(),
    )
}

/// The fewest keys, from frame 0 to the last, whose interpolation gives each of `values` within
/// `tolerance`; the frames where a component is least or greatest are always keys, so that the
/// keys' range is the values'.
fn simplified(values: &[[f32; 4]], tolerance: [f32; 4], rotation: bool) -> Vec<FrameValue> {
    let mut keys = Vec::new();
    let Some(last) = values.len().checked_sub(1) else {
        return keys;
    };
    let mut extremes = std::collections::BTreeSet::new();
    for at in 0..4 {
        let by = |a: &&[f32; 4], b: &&[f32; 4]| a[at].total_cmp(&b[at]);
        let position = |found: Option<&[f32; 4]>| {
            found.and_then(|found| values.iter().position(|value| std::ptr::eq(value, found)))
        };
        extremes.extend(position(values.iter().min_by(by)));
        extremes.extend(position(values.iter().max_by(by)));
    }
    let mut start = 0;
    keys.push(key(start, values[start]));
    while start < last {
        let mut end = start + 1;
        while end < last
            && !extremes.contains(&end)
            && spans(values, start, end + 1, tolerance, rotation)
        {
            end += 1;
        }
        keys.push(key(end, values[end]));
        start = end;
    }
    keys
}

fn key(frame: usize, value: [f32; 4]) -> FrameValue {
    FrameValue {
        frame: u32::try_from(frame).unwrap_or(u32::MAX),
        value,
    }
}

/// Whether the frames between `start` and `end` are given within `tolerance` by interpolating
/// the two.
fn spans(
    values: &[[f32; 4]],
    start: usize,
    end: usize,
    tolerance: [f32; 4],
    rotation: bool,
) -> bool {
    let (from, to) = (values[start], values[end]);
    #[expect(
        clippy::cast_precision_loss,
        reason = "frame numbers far below 2^24, which f32 holds exactly"
    )]
    let length = (end - start) as f32;
    (start + 1..end).all(|at| {
        #[expect(clippy::cast_precision_loss, reason = "as above")]
        let t = (at - start) as f32 / length;
        !differs(
            values[at],
            between(from, to, t, rotation),
            tolerance,
            rotation,
        )
    })
}

/// The value `t` of the way from `from` to `to`, as `nMotion::calcMotionKey` interpolates.
fn between(from: [f32; 4], to: [f32; 4], t: f32, rotation: bool) -> [f32; 4] {
    if rotation {
        let (a, b) = (glam::Quat::from_array(from), glam::Quat::from_array(to));
        let b = if a.dot(b) < 0.0 { -b } else { b };
        a.normalize().lerp(b.normalize(), t).normalize().to_array()
    } else {
        [0, 1, 2, 3].map(|at| (1.0 - t) * from[at] + t * to[at])
    }
}

/// Whether `a` and `b` differ past `tolerance` (or `f32` noise) in a component; a rotation's
/// sign does not count.
fn differs(a: [f32; 4], b: [f32; 4], tolerance: [f32; 4], rotation: bool) -> bool {
    let b = if rotation && a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() < 0.0 {
        b.map(|v| -v)
    } else {
        b
    };
    let width = if rotation { 4 } else { 3 };
    (0..width).any(|at| (a[at] - b[at]).abs() > tolerance[at].max(1e-5 * a[at].abs().max(1.0)))
}

/// What a relaid track's report says moved.
pub(super) fn described(relaid: &RelaidTrack) -> String {
    use ddon_client::motion_list::relayout::Placement;
    let mut parts = vec![match relaid.placement {
        Placement::InPlace => "its constant value written in place".to_owned(),
        Placement::Appended => format!("{} keys of {} appended", relaid.keys, relaid.kind.name()),
        Placement::Rewritten => format!("{} keys of {} rewritten", relaid.keys, relaid.kind.name()),
    }];
    if let Some(kind) = relaid.chosen {
        parts.push(format!("a constant made keyed takes {}", kind.name()));
    }
    if relaid.split > 0 {
        parts.push(format!("{} keys split from long gaps", relaid.split));
    }
    if let Some(frame_num) = relaid.frame_num {
        parts.push(format!("frame_num now {frame_num}"));
    }
    parts.join("; ")
}
