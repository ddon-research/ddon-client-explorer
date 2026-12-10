//! Frame sampling and keyframe curve evaluation for [`TimelinePreview`].

use super::scheduler::{
    KeyframeMode, SampledTrack, SampledValue, TimelineKeyframe, TimelinePreview, TimelineSample,
    TimelineTrack, TrackKind, summarize_value,
};
use std::collections::BTreeSet;

/// Evaluates `preview` at `frame` and returns active units, sampled tracks, and triggered cues.
pub(crate) fn sample_timeline(preview: &TimelinePreview, frame: u32) -> TimelineSample {
    let in_bounds = preview.frame_max == 0 || frame <= preview.frame_max;
    let clamped_frame = if preview.frame_max > 0 {
        frame.min(preview.frame_max)
    } else {
        frame
    };

    let mut active_tracks = Vec::new();
    for track in &preview.tracks {
        if let Some(sampled) = sample_track(track, clamped_frame) {
            active_tracks.push(sampled);
        }
    }

    let active_units = collect_active_units(&preview.tracks, &active_tracks, in_bounds);
    let triggered_cues = preview
        .cues
        .iter()
        .filter(|cue| cue.frame == frame)
        .cloned()
        .collect();

    TimelineSample {
        frame,
        clamped_frame,
        in_bounds,
        active_units,
        active_tracks,
        triggered_cues,
    }
}

fn find_owning_unit(tracks: &[TimelineTrack], start_idx: usize) -> Option<&TimelineTrack> {
    let mut cur = start_idx;
    let mut seen = BTreeSet::new();
    while seen.insert(cur) {
        let track = tracks.get(cur)?;
        if matches!(track.track_type, TrackKind::Unit | TrackKind::System) {
            return Some(track);
        }
        if cur == 0 {
            return None;
        }
        let parent = usize::try_from(track.parent_index).ok()?;
        if parent >= tracks.len() || parent == cur {
            return None;
        }
        cur = parent;
    }
    None
}

fn sample_track(track: &TimelineTrack, frame: u32) -> Option<SampledTrack> {
    let key_index = track.keyframes.iter().rposition(|key| key.frame <= frame)?;
    let cur = &track.keyframes[key_index];
    let (value, interpolated) = evaluate_keyframe(&track.keyframes, key_index, frame);
    let value_summary = summarize_value(&value);
    Some(SampledTrack {
        track_index: track.index,
        parent_index: track.parent_index,
        unit_group: track.unit_group,
        name: track.name.clone(),
        track_type: track.track_type,
        key_index,
        mode: cur.mode,
        interpolated,
        value,
        value_summary,
    })
}

fn evaluate_keyframe(
    keyframes: &[TimelineKeyframe],
    idx: usize,
    frame: u32,
) -> (SampledValue, bool) {
    let cur = &keyframes[idx];
    let since = frame.saturating_sub(cur.frame);
    match cur.mode {
        KeyframeMode::Offset | KeyframeMode::OffsetFloat => {
            (offset_value(&cur.value, since), false)
        }
        KeyframeMode::Linear | KeyframeMode::Hermite => {
            let Some(next) = keyframes.get(idx + 1) else {
                return (cur.value.clone(), false);
            };
            if next.frame <= cur.frame || frame == cur.frame {
                return (cur.value.clone(), false);
            }
            let span = f64::from(next.frame - cur.frame);
            let weight = f64::from(since) / span;
            if cur.mode == KeyframeMode::Hermite {
                let before = &keyframes[idx.saturating_sub(1)].value;
                let after = keyframes.get(idx + 2).map_or(&next.value, |key| &key.value);
                hermite_value(before, &cur.value, &next.value, after, weight)
            } else {
                lerp_value(&cur.value, &next.value, weight)
            }
        }
        KeyframeMode::Constant | KeyframeMode::Trigger | KeyframeMode::Other(_) => {
            (cur.value.clone(), false)
        }
    }
}

fn offset_value(value: &SampledValue, since: u32) -> SampledValue {
    #[expect(
        clippy::cast_precision_loss,
        reason = "timeline frame offsets fit within f32 precision"
    )]
    let delta_f32 = since as f32;
    let delta_f64 = f64::from(since);
    match value {
        SampledValue::Int(val) => {
            SampledValue::Int(val.saturating_add(i32::try_from(since).unwrap_or(i32::MAX)))
        }
        SampledValue::Int64(val) => SampledValue::Int64(val.saturating_add(i64::from(since))),
        SampledValue::Float(val) => SampledValue::Float(val + delta_f32),
        SampledValue::Float64(val) => SampledValue::Float64(val + delta_f64),
        SampledValue::Vector([x, y, z, w]) => {
            SampledValue::Vector([x + delta_f32, y + delta_f32, z + delta_f32, w + delta_f32])
        }
        _ => value.clone(),
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "interpolated scalar values preserve source f32/integer types"
)]
fn lerp_value(from: &SampledValue, to: &SampledValue, weight: f64) -> (SampledValue, bool) {
    match (from, to) {
        (SampledValue::Float(start), SampledValue::Float(end)) => {
            let val = f64::from(*start) + (f64::from(*end) - f64::from(*start)) * weight;
            (SampledValue::Float(val as f32), true)
        }
        (SampledValue::Float64(start), SampledValue::Float64(end)) => {
            (SampledValue::Float64(start + (end - start) * weight), true)
        }
        (SampledValue::Int(start), SampledValue::Int(end)) => {
            let val = (f64::from(*start) + (f64::from(*end) - f64::from(*start)) * weight).round();
            (SampledValue::Int(val as i32), true)
        }
        (SampledValue::Int64(start), SampledValue::Int64(end)) => {
            #[expect(
                clippy::cast_precision_loss,
                reason = "i64 keyframe interpolation uses f64 approximation"
            )]
            let val = ((*start as f64) + ((*end as f64) - (*start as f64)) * weight).round();
            (SampledValue::Int64(val as i64), true)
        }
        (SampledValue::Vector(start), SampledValue::Vector(end)) => {
            let mut out = [0.0f32; 4];
            for idx in 0..4 {
                out[idx] = (f64::from(start[idx])
                    + (f64::from(end[idx]) - f64::from(start[idx])) * weight)
                    as f32;
            }
            (SampledValue::Vector(out), true)
        }
        (SampledValue::Matrix(start), SampledValue::Matrix(end)) => {
            let mut out = [0.0f32; 16];
            for idx in 0..16 {
                out[idx] = (f64::from(start[idx])
                    + (f64::from(end[idx]) - f64::from(start[idx])) * weight)
                    as f32;
            }
            (SampledValue::Matrix(out), true)
        }
        _ => (from.clone(), false),
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "Hermite interpolation preserves source f32 lane width"
)]
fn hermite_value(
    before: &SampledValue,
    from: &SampledValue,
    to: &SampledValue,
    after: &SampledValue,
    weight: f64,
) -> (SampledValue, bool) {
    match (before, from, to, after) {
        (
            SampledValue::Float(prev),
            SampledValue::Float(start),
            SampledValue::Float(end),
            SampledValue::Float(next),
        ) => {
            let interp = hermite_scalar(
                f64::from(*prev),
                f64::from(*start),
                f64::from(*end),
                f64::from(*next),
                weight,
            );
            (SampledValue::Float(interp as f32), true)
        }
        (
            SampledValue::Float64(prev),
            SampledValue::Float64(start),
            SampledValue::Float64(end),
            SampledValue::Float64(next),
        ) => (
            SampledValue::Float64(hermite_scalar(*prev, *start, *end, *next, weight)),
            true,
        ),
        (
            SampledValue::Vector(prev),
            SampledValue::Vector(start),
            SampledValue::Vector(end),
            SampledValue::Vector(next),
        ) => {
            let mut out = [0.0f32; 4];
            for idx in 0..4 {
                out[idx] = hermite_scalar(
                    f64::from(prev[idx]),
                    f64::from(start[idx]),
                    f64::from(end[idx]),
                    f64::from(next[idx]),
                    weight,
                ) as f32;
            }
            (SampledValue::Vector(out), true)
        }
        (
            SampledValue::Matrix(prev),
            SampledValue::Matrix(start),
            SampledValue::Matrix(end),
            SampledValue::Matrix(next),
        ) => {
            let mut out = [0.0f32; 16];
            for idx in 0..16 {
                out[idx] = hermite_scalar(
                    f64::from(prev[idx]),
                    f64::from(start[idx]),
                    f64::from(end[idx]),
                    f64::from(next[idx]),
                    weight,
                ) as f32;
            }
            (SampledValue::Matrix(out), true)
        }
        _ => lerp_value(from, to, weight),
    }
}

fn hermite_scalar(before: f64, from: f64, to: f64, after: f64, weight: f64) -> f64 {
    let start_tangent = (to - before) * 0.5;
    let end_tangent = (after - from) * 0.5;
    let w2 = weight * weight;
    let w3 = weight * w2;
    let cubic = 2.0 * (from - to) + start_tangent + end_tangent;
    let quadratic = -3.0 * from + 3.0 * to - 2.0 * start_tangent - end_tangent;
    from + start_tangent * weight + quadratic * w2 + cubic * w3
}

fn collect_active_units(
    tracks: &[TimelineTrack],
    sampled: &[SampledTrack],
    in_bounds: bool,
) -> Vec<usize> {
    let mut unit_has_active_prop = BTreeSet::new();
    let mut draw_disabled_units = BTreeSet::new();
    for item in sampled {
        if let Some(unit) = find_owning_unit(tracks, item.track_index) {
            unit_has_active_prop.insert(unit.index);
            if item.name == "Draw" && matches!(item.value, SampledValue::Bool(false)) {
                draw_disabled_units.insert(unit.index);
            }
        }
    }
    let mut active = Vec::new();
    for track in tracks {
        if !matches!(track.track_type, TrackKind::Unit | TrackKind::System) {
            continue;
        }
        if draw_disabled_units.contains(&track.index) {
            continue;
        }
        let has_children = tracks.iter().any(|child| {
            child.index != track.index
                && usize::try_from(child.parent_index).ok() == Some(track.index)
        });
        if unit_has_active_prop.contains(&track.index) || (!has_children && in_bounds) {
            active.push(track.index);
        }
    }
    active
}
