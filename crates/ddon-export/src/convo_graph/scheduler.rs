//! `rScheduler` (`.sdl`) timeline preview and frame sampler.

use super::ConvoGraphError;
use super::xfs_util::text_to_string;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::dti::name_of;
use ddon_client::scheduler::{Key, Name, Schedule, Scheduler, Track, TrackType, Value};
use serde::Serialize;
use std::collections::BTreeSet;

/// Track kind classification corresponding to `rScheduler::TRACK::TYPE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    /// Timeline root track (`TYPE_ROOT`).
    Root,
    /// Unit track (`TYPE_UNIT`), representing a scene/event actor, camera, sound, or telop.
    Unit,
    /// System track (`TYPE_SYSTEM`), representing a subsystem controller.
    System,
    /// Nested scheduler track (`TYPE_SCHEDULER`).
    Scheduler,
    /// Sub-object property group (`TYPE_OBJECT`).
    Object,
    /// Signed 32-bit integer property track (`TYPE_INT`).
    Int,
    /// Signed 64-bit integer property track (`TYPE_INT64`).
    Int64,
    /// Four-component float vector property track (`TYPE_VECTOR`).
    Vector,
    /// 32-bit float property track (`TYPE_FLOAT`).
    Float,
    /// 64-bit float property track (`TYPE_FLOAT64`).
    Float64,
    /// Boolean property track (`TYPE_BOOL`).
    Bool,
    /// Track reference index property (`TYPE_REF`).
    Ref,
    /// Resource reference property (`TYPE_RESOURCE`).
    Resource,
    /// String property track (`TYPE_STRING`).
    String,
    /// Event trigger word property (`TYPE_EVENT`).
    Event,
    /// 4x4 matrix property track (`TYPE_MATRIX`).
    Matrix,
    /// Unrecognized raw `track_type` byte.
    Other(u8),
}

impl TrackKind {
    /// Maps a `ddon_client::scheduler::TrackType` to [`TrackKind`].
    #[must_use]
    pub const fn from_track_type(kind: TrackType) -> Self {
        match kind {
            TrackType::Root => Self::Root,
            TrackType::Unit => Self::Unit,
            TrackType::System => Self::System,
            TrackType::Scheduler => Self::Scheduler,
            TrackType::Object => Self::Object,
            TrackType::Int => Self::Int,
            TrackType::Int64 => Self::Int64,
            TrackType::Vector => Self::Vector,
            TrackType::Float => Self::Float,
            TrackType::Float64 => Self::Float64,
            TrackType::Bool => Self::Bool,
            TrackType::Ref => Self::Ref,
            TrackType::Resource => Self::Resource,
            TrackType::String => Self::String,
            TrackType::Event => Self::Event,
            TrackType::Matrix => Self::Matrix,
            TrackType::Other(raw) => Self::Other(raw),
        }
    }
}

/// Keyframe curve interpolation mode (`rScheduler::KEY::MODE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyframeMode {
    /// Holds the keyframe's value until the next keyframe (`MODE_CONSTANT`).
    Constant,
    /// Adds whole/integer frame delta since the keyframe (`MODE_OFFSET`).
    Offset,
    /// Fires at the keyframe's frame and holds the value (`MODE_TRIGGER`).
    Trigger,
    /// Linearly interpolates numeric values toward the next keyframe (`MODE_LINEAR`).
    Linear,
    /// Adds floating-point frame delta since the keyframe (`MODE_OFFSET_F`).
    OffsetFloat,
    /// Cubic Catmull-Rom / Hermite interpolation across neighboring keys (`MODE_HERMITE`).
    Hermite,
    /// An unrecognized interpolation mode byte.
    Other(u8),
}

impl KeyframeMode {
    /// Maps an optional raw `KEY::mode` byte to [`KeyframeMode`].
    #[must_use]
    pub const fn from_raw(raw: Option<u8>) -> Self {
        match raw {
            None | Some(0) => Self::Constant,
            Some(1) => Self::Offset,
            Some(2) => Self::Trigger,
            Some(3) => Self::Linear,
            Some(4) => Self::OffsetFloat,
            Some(5) => Self::Hermite,
            Some(other) => Self::Other(other),
        }
    }
}

/// Typed value stored in a [`TimelineKeyframe`] or returned by [`TimelinePreview::sample`].
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum SampledValue {
    /// Signed 32-bit integer value.
    Int(i32),
    /// Signed 64-bit integer value.
    Int64(i64),
    /// Four-component float vector.
    Vector([f32; 4]),
    /// 32-bit floating-point value.
    Float(f32),
    /// 64-bit floating-point value.
    Float64(f64),
    /// Boolean flag value.
    Bool(bool),
    /// Track reference index.
    Ref(u32),
    /// Non-null resource reference.
    Resource {
        /// Resource DTI class id.
        type_id: u32,
        /// Resource DTI class name, when known.
        class: Option<String>,
        /// Resource archive/loose path.
        path: String,
    },
    /// Null resource reference.
    EmptyResource,
    /// Optional string value.
    String(Option<String>),
    /// Event identifier word.
    Event(u32),
    /// Column-major 4x4 matrix.
    Matrix([f32; 16]),
}

/// One keyframe on a [`TimelineTrack`].
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TimelineKeyframe {
    /// Frame number (defaults to `0` when the track omits a `key_frame` table).
    pub frame: u32,
    /// Whether the source key carried an explicit frame number.
    pub has_frame: bool,
    /// Decoded interpolation mode.
    pub mode: KeyframeMode,
    /// Raw `KEY::mode` byte from the file, when present.
    pub raw_mode: Option<u8>,
    /// Typed value held by this keyframe.
    pub value: SampledValue,
    /// Human-readable summary of [`Self::value`].
    pub value_summary: String,
}

/// One track in a [`TimelinePreview`].
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TimelineTrack {
    /// Zero-based track index in the scheduler table.
    pub index: usize,
    /// Raw `parent_index` field from the track header.
    pub parent_index: u32,
    /// Tree depth computed from [`Self::parent_index`] (`0` for root/top-level tracks).
    pub depth: usize,
    /// Unit group bitmask.
    pub unit_group: u64,
    /// Raw `prop_type` byte.
    pub prop_type: u8,
    /// Decoded track type.
    pub track_type: TrackKind,
    /// Raw `track_type` byte.
    pub track_type_id: u8,
    /// Property index, or DTI class id for unit/system tracks.
    pub prop_index: u32,
    /// Track name or hex word label.
    pub name: String,
    /// DTI class name for unit/system tracks, when known.
    pub class_name: Option<String>,
    /// Keyframes sorted stably by frame position.
    pub keyframes: Vec<TimelineKeyframe>,
}

/// Classification of a cue marker extracted from a timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TimelineCueKind {
    /// Camera cut or camera list switch (`uOfsMotionCamera`).
    CameraCut,
    /// Sound stream or sound request trigger (`uSoundStream` / `rSound*`).
    Sound,
    /// Subtitle or telop display event (`uGUITelop` / `rGUIMessage`).
    Subtitle,
    /// General resource reference cue (`rModel`, `rMotionList`, `rMovie`, etc.).
    Resource,
    /// Explicit event word or trigger-mode keyframe.
    Event,
}

/// One timeline cue marker placed at a specific frame.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TimelineCue {
    /// Frame at which the cue triggers.
    pub frame: u32,
    /// Index of the property track holding the cue keyframe.
    pub track_index: usize,
    /// Owning unit/system track name, or the track's own name if unparented.
    pub unit_name: String,
    /// Owning unit/system DTI class name, when known.
    pub unit_class: Option<String>,
    /// Property track name.
    pub property_name: String,
    /// Cue category.
    pub kind: TimelineCueKind,
    /// Human-readable cue summary.
    pub label: String,
    /// Referenced resource path, when the cue comes from a resource key.
    pub resource_path: Option<String>,
    /// Referenced resource class name, when known.
    pub resource_class: Option<String>,
}

/// Evaluated state of one active property track at a sampled frame.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SampledTrack {
    /// Track index in [`TimelinePreview::tracks`].
    pub track_index: usize,
    /// Raw `parent_index` from the track header.
    pub parent_index: u32,
    /// Unit group bitmask.
    pub unit_group: u64,
    /// Track name.
    pub name: String,
    /// Decoded track type.
    pub track_type: TrackKind,
    /// Index of the active base keyframe in [`TimelineTrack::keyframes`].
    pub key_index: usize,
    /// Interpolation mode of the active base keyframe.
    pub mode: KeyframeMode,
    /// `true` when interpolated between two distinct keyframes; `false` when held or offset.
    pub interpolated: bool,
    /// Evaluated value at the sampled frame.
    pub value: SampledValue,
    /// Human-readable summary of [`Self::value`].
    pub value_summary: String,
}

/// Timeline evaluation snapshot returned by [`TimelinePreview::sample`].
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TimelineSample {
    /// Requested frame passed to [`TimelinePreview::sample`].
    pub frame: u32,
    /// Frame clamped to `[0, frame_max]` when `frame_max > 0`.
    pub clamped_frame: u32,
    /// Whether `frame <= frame_max` (always `true` when `frame_max == 0`).
    pub in_bounds: bool,
    /// Indices of unit/system tracks active at this frame.
    pub active_units: Vec<usize>,
    /// Active property tracks with their evaluated values at this frame.
    pub active_tracks: Vec<SampledTrack>,
    /// Cues whose [`TimelineCue::frame`] equals [`Self::frame`].
    pub triggered_cues: Vec<TimelineCue>,
}

/// GUI-ready preview and frame sampler built from an `rScheduler` (`.sdl`) file.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TimelinePreview {
    /// Scheduler header CRC.
    pub crc: u32,
    /// Maximum frame count declared in the scheduler header.
    pub frame_max: u32,
    /// `floor_frame` header flag.
    pub floor_frame: bool,
    /// Base track index from the scheduler header.
    pub base_track: u32,
    /// All tracks in table order with hierarchy metadata and sorted keyframes.
    pub tracks: Vec<TimelineTrack>,
    /// All extracted cue markers sorted deterministically by frame and track index.
    pub cues: Vec<TimelineCue>,
}

impl TimelinePreview {
    /// Parses an `rScheduler` (`.sdl`) byte slice in `layout` into a [`TimelinePreview`].
    pub fn from_bytes(bytes: &[u8], layout: Layout) -> Result<Self, ConvoGraphError> {
        let scheduler = Scheduler::read(bytes, layout).map_err(|error| ConvoGraphError::Read {
            class: Scheduler::CLASS,
            error,
        })?;
        Self::from_scheduler(&scheduler)
    }

    /// Builds a [`TimelinePreview`] from a parsed [`Scheduler`].
    pub fn from_scheduler(scheduler: &Scheduler) -> Result<Self, ConvoGraphError> {
        match scheduler {
            Scheduler::V22(schedule) => Ok(Self::from_schedule(schedule)),
            Scheduler::Unknown { version, .. } => Err(ConvoGraphError::UnsupportedVersion {
                class: Scheduler::CLASS,
                version: u32::from(*version),
            }),
        }
    }

    /// Builds a [`TimelinePreview`] directly from a version-22 [`Schedule`].
    #[must_use]
    pub fn from_schedule(schedule: &Schedule) -> Self {
        let depths = compute_track_depths(&schedule.tracks);
        let tracks: Vec<TimelineTrack> = schedule
            .tracks
            .iter()
            .enumerate()
            .map(|(index, track)| build_track(index, track, depths[index]))
            .collect();
        let cues = extract_cues(&tracks);
        Self {
            crc: schedule.crc,
            frame_max: schedule.frame_max,
            floor_frame: schedule.floor_frame,
            base_track: schedule.base_track,
            tracks,
            cues,
        }
    }

    /// Samples the timeline at scrubbed `frame`, returning active units, evaluated track
    /// values, and cues triggered at `frame`.
    #[must_use]
    pub fn sample(&self, frame: u32) -> TimelineSample {
        super::scheduler_sample::sample_timeline(self, frame)
    }

    /// Returns every cue whose frame lies within `[start_frame, end_frame_inclusive]`.
    #[must_use]
    pub fn cues_in_range(&self, start_frame: u32, end_frame_inclusive: u32) -> Vec<TimelineCue> {
        if end_frame_inclusive < start_frame {
            return Vec::new();
        }
        self.cues
            .iter()
            .filter(|cue| cue.frame >= start_frame && cue.frame <= end_frame_inclusive)
            .cloned()
            .collect()
    }
}

fn compute_track_depths(tracks: &[Track]) -> Vec<usize> {
    let count = tracks.len();
    let mut depths = vec![0usize; count];
    for (idx, depth_slot) in depths.iter_mut().enumerate() {
        let mut depth = 0usize;
        let mut cur = idx;
        let mut seen = BTreeSet::new();
        while cur > 0 && seen.insert(cur) {
            let Ok(parent) = usize::try_from(tracks[cur].parent_index) else {
                break;
            };
            if parent >= count || parent == cur {
                break;
            }
            depth += 1;
            if parent == 0 {
                break;
            }
            cur = parent;
        }
        *depth_slot = depth;
    }
    depths
}

fn build_track(index: usize, track: &Track, depth: usize) -> TimelineTrack {
    let track_type = TrackKind::from_track_type(track.kind());
    let name = match &track.name {
        Name::Meta(meta) => text_to_string(&meta.text),
        Name::Word(word) => format!("0x{word:08x}"),
    };
    let class_name = matches!(track_type, TrackKind::Unit | TrackKind::System)
        .then(|| name_of(track.prop_index).map(str::to_owned))
        .flatten();
    let mut keyframes: Vec<TimelineKeyframe> = track.keys.iter().map(build_keyframe).collect();
    keyframes.sort_by_key(|key| key.frame);
    TimelineTrack {
        index,
        parent_index: track.parent_index,
        depth,
        unit_group: track.unit_group,
        prop_type: track.prop_type,
        track_type,
        track_type_id: track.track_type,
        prop_index: track.prop_index,
        name,
        class_name,
        keyframes,
    }
}

fn build_keyframe(key: &Key) -> TimelineKeyframe {
    let value = convert_value(&key.value);
    let value_summary = summarize_value(&value);
    TimelineKeyframe {
        frame: key.frame.unwrap_or(0),
        has_frame: key.frame.is_some(),
        mode: KeyframeMode::from_raw(key.mode),
        raw_mode: key.mode,
        value,
        value_summary,
    }
}

fn convert_value(value: &Value) -> SampledValue {
    match value {
        Value::Int(v) => SampledValue::Int(*v),
        Value::Int64(v) => SampledValue::Int64(*v),
        Value::Vector(v) => SampledValue::Vector(*v),
        Value::Float(v) => SampledValue::Float(*v),
        Value::Float64(v) => SampledValue::Float64(*v),
        Value::Bool(v) => SampledValue::Bool(*v),
        Value::Ref(v) => SampledValue::Ref(*v),
        Value::Resource(None) => SampledValue::EmptyResource,
        Value::Resource(Some(res)) => SampledValue::Resource {
            type_id: res.type_id,
            class: res.class.clone(),
            path: text_to_string(&res.path),
        },
        Value::String(None) => SampledValue::String(None),
        Value::String(Some(meta)) => SampledValue::String(Some(text_to_string(&meta.text))),
        Value::Event(v) => SampledValue::Event(*v),
        Value::Matrix(v) => SampledValue::Matrix(*v),
    }
}

pub(super) fn summarize_value(value: &SampledValue) -> String {
    match value {
        SampledValue::Int(v) => v.to_string(),
        SampledValue::Int64(v) => v.to_string(),
        SampledValue::Vector([x, y, z, w]) => format!("[{x:.3}, {y:.3}, {z:.3}, {w:.3}]"),
        SampledValue::Float(v) => format!("{v:.3}"),
        SampledValue::Float64(v) => format!("{v:.3}"),
        SampledValue::Bool(v) => v.to_string(),
        SampledValue::Ref(v) => format!("ref({v})"),
        SampledValue::Resource { class, path, .. } => match class {
            Some(cls) => format!("{cls}: {path}"),
            None => path.clone(),
        },
        SampledValue::EmptyResource | SampledValue::String(None) => String::from("null"),
        SampledValue::String(Some(s)) => format!("\"{s}\""),
        SampledValue::Event(v) => format!("event(0x{v:08x})"),
        SampledValue::Matrix(m) => format!(
            "mat4([{:.2}, {:.2}, {:.2}, {:.2}, ...])",
            m[0], m[1], m[2], m[3]
        ),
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

fn extract_cues(tracks: &[TimelineTrack]) -> Vec<TimelineCue> {
    let mut cues = Vec::new();
    for track in tracks {
        let unit = find_owning_unit(tracks, track.index);
        let unit_name = unit.map_or_else(|| track.name.clone(), |u| u.name.clone());
        let unit_class = unit.and_then(|u| u.class_name.clone());
        for key in &track.keyframes {
            if let Some(cue) = classify_cue(track, key, &unit_name, unit_class.as_deref()) {
                cues.push(cue);
            }
        }
    }
    cues.sort_by(|a, b| {
        a.frame
            .cmp(&b.frame)
            .then_with(|| a.track_index.cmp(&b.track_index))
            .then_with(|| a.property_name.cmp(&b.property_name))
    });
    cues
}

fn classify_cue(
    track: &TimelineTrack,
    key: &TimelineKeyframe,
    unit_name: &str,
    unit_class: Option<&str>,
) -> Option<TimelineCue> {
    match &key.value {
        SampledValue::Int(slot)
            if unit_class == Some("uOfsMotionCamera") && track.name == "mCut" =>
        {
            Some(make_cue(
                track,
                key.frame,
                unit_name,
                unit_class,
                TimelineCueKind::CameraCut,
                format!("camera cut slot {slot}"),
                None,
                None,
            ))
        }
        SampledValue::Int(msg_idx)
            if unit_class == Some("uGUITelop") && track.name == "MessageIndex" =>
        {
            Some(make_cue(
                track,
                key.frame,
                unit_name,
                unit_class,
                TimelineCueKind::Subtitle,
                format!("subtitle message #{msg_idx}"),
                None,
                None,
            ))
        }
        SampledValue::Resource { class, path, .. } if !path.is_empty() => {
            let kind = resource_cue_kind(unit_class, class.as_deref());
            let label = match class {
                Some(cls) => format!("{cls}: {path}"),
                None => path.clone(),
            };
            Some(make_cue(
                track,
                key.frame,
                unit_name,
                unit_class,
                kind,
                label,
                Some(path.clone()),
                class.clone(),
            ))
        }
        SampledValue::Event(id) => Some(make_cue(
            track,
            key.frame,
            unit_name,
            unit_class,
            TimelineCueKind::Event,
            format!("event 0x{id:08x}"),
            None,
            None,
        )),
        _ if key.mode == KeyframeMode::Trigger
            && !matches!(key.value, SampledValue::EmptyResource) =>
        {
            Some(make_cue(
                track,
                key.frame,
                unit_name,
                unit_class,
                TimelineCueKind::Event,
                format!("{}: {}", track.name, key.value_summary),
                None,
                None,
            ))
        }
        _ => None,
    }
}

fn resource_cue_kind(unit_class: Option<&str>, res_class: Option<&str>) -> TimelineCueKind {
    if unit_class == Some("uSoundStream") || res_class.is_some_and(|c| c.starts_with("rSound")) {
        TimelineCueKind::Sound
    } else if unit_class == Some("uGUITelop") || res_class == Some("rGUIMessage") {
        TimelineCueKind::Subtitle
    } else if unit_class == Some("uOfsMotionCamera") || res_class == Some("rCameraList") {
        TimelineCueKind::CameraCut
    } else {
        TimelineCueKind::Resource
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "cue constructor groups track metadata and optional resource fields directly"
)]
fn make_cue(
    track: &TimelineTrack,
    frame: u32,
    unit_name: &str,
    unit_class: Option<&str>,
    kind: TimelineCueKind,
    label: String,
    resource_path: Option<String>,
    resource_class: Option<String>,
) -> TimelineCue {
    TimelineCue {
        frame,
        track_index: track.index,
        unit_name: unit_name.to_owned(),
        unit_class: unit_class.map(str::to_owned),
        property_name: track.name.clone(),
        kind,
        label,
        resource_path,
        resource_class,
    }
}
