//! WebVTT subtitle generation from `uGUITelop` `(frame, MessageIndex)` tracks and `.gmd`
//! (`rGUIMessage`) message packages.

use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::ResourceKey;
use ddon_client::dti::class_id;
use ddon_client::gui_message::GuiMessage;
use ddon_client::pose::FRAMES_PER_SECOND;
use ddon_client::resolve::Resolver;
use ddon_client::scheduler::{Schedule, Track, Unit, Value};
use std::fmt::Write as _;

/// Default minimum subtitle duration in frames when a cue has no closing frame.
const DEFAULT_CUE_FRAMES: u32 = 90;

/// One subtitle cue resolved from a `uGUITelop` unit and its `.gmd` message package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubtitleCue {
    /// Timeline start frame (inclusive).
    pub start_frame: u32,
    /// Timeline end frame (exclusive).
    pub end_frame: u32,
    /// Formatted WebVTT start timestamp (`HH:MM:SS.mmm`).
    pub start_time: String,
    /// Formatted WebVTT end timestamp (`HH:MM:SS.mmm`).
    pub end_time: String,
    /// Index into `rGUIMessage::messages`.
    pub message_index: usize,
    /// Subtitle text normalized for WebVTT.
    pub text: String,
}

/// Extracted WebVTT subtitles for an event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subtitles {
    /// Ordered subtitle cues.
    pub cues: Vec<SubtitleCue>,
    /// Full WebVTT document text.
    pub vtt: String,
}

/// Converts a timeline `frame` at [`FRAMES_PER_SECOND`] to a WebVTT timestamp `HH:MM:SS.mmm`.
#[must_use]
pub fn format_timestamp_ms(frame: u32) -> String {
    let millis_f = (f64::from(frame) * 1000.0 / f64::from(FRAMES_PER_SECOND)).round();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "frame is non-negative and scaled milliseconds fit comfortably in u64"
    )]
    let total_ms = if millis_f.is_sign_negative() {
        0u64
    } else {
        millis_f as u64
    };
    let ms = total_ms % 1000;
    let total_seconds = total_ms / 1000;
    let seconds = total_seconds % 60;
    let minutes = (total_seconds / 60) % 60;
    let hours = total_seconds / 3600;
    format!("{hours:02}:{minutes:02}:{seconds:02}.{ms:03}")
}

/// Formats `cues` into a WebVTT document string.
#[must_use]
pub fn format_vtt(cues: &[SubtitleCue]) -> String {
    let mut out = String::from("WEBVTT\n");
    for (idx, cue) in cues.iter().enumerate() {
        let _ = writeln!(
            out,
            "\n{}\n{} --> {}\n{}",
            idx + 1,
            cue.start_time,
            cue.end_time,
            cue.text
        );
    }
    out
}

/// Extracts WebVTT subtitles across all `schedules` from `uGUITelop` units.
pub(crate) fn extract_subtitles(
    schedules: &[&Schedule],
    resolver: &Resolver<'_>,
    layout: Layout,
    notes: &mut Vec<String>,
) -> Option<Subtitles> {
    let telop_dti = class_id("uGUITelop");
    let mut cues = Vec::new();
    for schedule in schedules {
        for unit in schedule
            .units()
            .into_iter()
            .filter(|unit| unit.dti_id == telop_dti)
        {
            collect_telop_unit(
                &unit,
                schedule.frame_max,
                resolver,
                layout,
                &mut cues,
                notes,
            );
        }
    }
    cues.sort_by_key(|cue| (cue.start_frame, cue.end_frame, cue.message_index));
    if cues.is_empty() {
        return None;
    }
    let vtt = format_vtt(&cues);
    Some(Subtitles { cues, vtt })
}

fn collect_telop_unit(
    unit: &Unit<'_>,
    frame_max: u32,
    resolver: &Resolver<'_>,
    layout: Layout,
    cues: &mut Vec<SubtitleCue>,
    notes: &mut Vec<String>,
) {
    let Some(msg_key) = message_resource_key(unit) else {
        notes.push("uGUITelop unit has no MessageResource".to_owned());
        return;
    };
    let messages = match load_messages(&msg_key, resolver, layout) {
        Ok(messages) => messages,
        Err(why) => {
            notes.push(format!("subtitles skipped ({msg_key}): {why}"));
            return;
        }
    };
    let indices = message_indices(unit.property("MessageIndex"));
    if indices.is_empty() {
        return;
    }
    let spans = match unit.property("Draw") {
        Some(draw) if !draw.keys.is_empty() => spans_with_draw(draw, &indices, frame_max),
        _ => spans_without_draw(&indices, frame_max),
    };
    for (start_frame, end_frame, msg_idx) in spans {
        let Ok(index) = usize::try_from(msg_idx) else {
            notes.push(format!(
                "uGUITelop frame {start_frame}: negative message index {msg_idx}"
            ));
            continue;
        };
        let Some(raw) = messages.get(index) else {
            notes.push(format!(
                "uGUITelop frame {start_frame}: message index {index} out of bounds ({} messages)",
                messages.len()
            ));
            continue;
        };
        let text = normalize_vtt_text(raw);
        if text.is_empty() {
            continue;
        }
        cues.push(SubtitleCue {
            start_frame,
            end_frame,
            start_time: format_timestamp_ms(start_frame),
            end_time: format_timestamp_ms(end_frame),
            message_index: index,
            text,
        });
    }
}

fn message_resource_key(unit: &Unit<'_>) -> Option<ResourceKey> {
    let track = unit.property("MessageResource")?;
    for key in &track.keys {
        if let Value::Resource(Some(res)) = &key.value {
            let path = String::from_utf8_lossy(res.path.as_bytes()).into_owned();
            if !path.is_empty() {
                return Some(ResourceKey::Path {
                    type_id: res.type_id,
                    path,
                });
            }
        }
    }
    None
}

fn load_messages(
    key: &ResourceKey,
    resolver: &Resolver<'_>,
    layout: Layout,
) -> Result<Vec<String>, String> {
    let bytes = resolver.lookup(key).bytes?;
    match GuiMessage::read(&bytes, layout) {
        Ok(GuiMessage::V10302(pkg)) => Ok(pkg
            .messages
            .iter()
            .map(|text| String::from_utf8_lossy(text.as_bytes()).into_owned())
            .collect()),
        Ok(GuiMessage::Unknown { version, .. }) => {
            Err(format!("unsupported rGUIMessage version {version}"))
        }
        Err(error) => Err(error.to_string()),
    }
}

fn message_indices(track: Option<&Track>) -> Vec<(u32, i32)> {
    let Some(track) = track else {
        return Vec::new();
    };
    let mut keys: Vec<(u32, i32)> = track
        .keys
        .iter()
        .filter_map(|key| match key.value {
            Value::Int(index) => Some((key.frame.unwrap_or(0), index)),
            _ => None,
        })
        .collect();
    keys.sort_by_key(|(frame, _)| *frame);
    keys
}

fn spans_with_draw(draw: &Track, indices: &[(u32, i32)], frame_max: u32) -> Vec<(u32, u32, i32)> {
    let mut draw_keys: Vec<(u32, bool)> = draw
        .keys
        .iter()
        .filter_map(|key| match key.value {
            Value::Bool(active) => Some((key.frame.unwrap_or(0), active)),
            _ => None,
        })
        .collect();
    draw_keys.sort_by_key(|(frame, _)| *frame);
    let mut intervals = Vec::new();
    let mut active_start: Option<u32> = None;
    for (frame, active) in draw_keys {
        match (active_start, active) {
            (None, true) => active_start = Some(frame),
            (Some(start), false) => {
                if frame > start {
                    intervals.push((start, frame));
                }
                active_start = None;
            }
            _ => {}
        }
    }
    if let Some(start) = active_start {
        let end = frame_max.max(start + DEFAULT_CUE_FRAMES);
        intervals.push((start, end));
    }
    split_intervals_by_indices(&intervals, indices)
}

fn split_intervals_by_indices(
    intervals: &[(u32, u32)],
    indices: &[(u32, i32)],
) -> Vec<(u32, u32, i32)> {
    let mut spans = Vec::new();
    for &(start, end) in intervals {
        let mut cursor = start;
        let mut current = index_at(indices, start);
        for &(frame, next_idx) in indices {
            if frame > cursor && frame < end {
                if let Some(idx) = current {
                    spans.push((cursor, frame, idx));
                }
                cursor = frame;
                current = Some(next_idx);
            }
        }
        if cursor < end
            && let Some(idx) = current
        {
            spans.push((cursor, end, idx));
        }
    }
    spans
}

fn spans_without_draw(indices: &[(u32, i32)], frame_max: u32) -> Vec<(u32, u32, i32)> {
    let mut spans = Vec::with_capacity(indices.len());
    for (at, &(start, idx)) in indices.iter().enumerate() {
        let end = indices.get(at + 1).map_or_else(
            || frame_max.max(start + DEFAULT_CUE_FRAMES),
            |&(next, _)| next,
        );
        let end = end.max(start + 1);
        spans.push((start, end, idx));
    }
    spans
}

fn index_at(indices: &[(u32, i32)], frame: u32) -> Option<i32> {
    indices
        .iter()
        .rev()
        .find(|&&(f, _)| f <= frame)
        .map(|&(_, idx)| idx)
}

fn normalize_vtt_text(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    normalized
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}
