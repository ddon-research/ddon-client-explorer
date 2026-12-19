//! Timeline JSON sidecar: all `rScheduler` tracks, keys `(frame, mode, value)`, resolved
//! resource locations, and out-of-scope placeholders.

use ddon_client::deps::ResourceKey;
use ddon_client::dti::name_of;
use ddon_client::event::{
    EventCompleteness, EventRecordInfo, EventResolution, ResourceCategory, TimelineResolution,
};
use ddon_client::resolve::{Origin, Status};
use ddon_client::scheduler::{KeyframeMode, Schedule, Track, TrackType, Value};
use serde::{Serialize, Serializer};
use std::collections::BTreeMap;

/// Full timeline JSON sidecar written alongside an exported event.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TimelineDocument {
    /// Event identifier (`stNNNNevMMM`), when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    /// Event archive under `rom`, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_archive: Option<String>,
    /// Event register record from `base/event/event_list.evp`, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<EventRecordInfo>,
    /// Timeline frame rate in frames per second.
    pub frames_per_second: f32,
    /// All resolved `.sdl` timelines with every track and keyframe.
    pub timelines: Vec<TimelineEntry>,
    /// Completeness summary and out-of-scope placeholders.
    pub completeness: TimelineCompleteness,
}

/// One `rScheduler` timeline serialized into `timeline.json`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TimelineEntry {
    /// Timeline resource key.
    pub key: ResourceKey,
    /// Where the `.sdl` file was resolved.
    pub origin: Origin,
    /// Header CRC.
    pub crc: u32,
    /// Maximum frame count declared in the scheduler header.
    pub frame_max: u32,
    /// `floor_frame` header flag.
    pub floor_frame: bool,
    /// Base track index.
    pub base_track: u32,
    /// All tracks in table order.
    pub tracks: Vec<TrackEntry>,
}

/// A track's name in `timeline.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackName {
    /// Name resolved from the scheduler's `meta_data` block.
    Text(String),
    /// Raw word for unnamed track kinds.
    Word(u32),
}

/// One track of an `rScheduler` timeline.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TrackEntry {
    /// Zero-based track index in the scheduler track table.
    pub index: usize,
    /// Human-readable track kind name.
    pub track_type: String,
    /// Raw `track_type` byte.
    pub track_type_id: u8,
    /// Raw `prop_type` byte.
    pub prop_type: u8,
    /// Parent track index (or `move_line` bits).
    pub parent_index: u32,
    /// Track name.
    pub name: TrackName,
    /// Property index, or DTI class id for unit/system tracks.
    pub prop_index: u32,
    /// DTI class name for unit/system tracks, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// Unit group mask.
    pub unit_group: u64,
    /// Keys `(frame, mode, value)` in file order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<KeyEntry>,
}

/// One keyframe of a scheduler property track.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct KeyEntry {
    /// Frame number (`None` when the track has no `key_frame` table).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<u32>,
    /// Interpolation mode (`None` when the track has no `key_frame` table); serialized as its
    /// raw `KEY::mode` byte to keep `timeline.json` stable.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "serialize_key_mode"
    )]
    pub mode: Option<KeyframeMode>,
    /// Typed key value.
    pub value: TrackValue,
}

/// Resource key value with resolved client location details.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ResourceValue {
    /// Resource DTI class id.
    pub type_id: u32,
    /// Resource DTI class name, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// Resource path as stored in the scheduler.
    pub path: String,
    /// Normalized resource key used for resolution, when non-empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_key: Option<ResourceKey>,
    /// Resolution status from dependency analysis, when resolved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<Status>,
    /// Archive or loose file location where the resource was found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

/// Typed value carried by a [`KeyEntry`].
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum TrackValue {
    /// Signed 32-bit integer.
    Int(i32),
    /// Signed 64-bit integer.
    Int64(i64),
    /// Four-component float vector.
    Vector([f32; 4]),
    /// 32-bit float.
    Float(f32),
    /// 64-bit float.
    Float64(f64),
    /// Boolean flag.
    Bool(bool),
    /// Track reference index.
    Ref(u32),
    /// Resource reference (or null).
    Resource(Option<ResourceValue>),
    /// String value (or null).
    String(Option<String>),
    /// Event id word.
    Event(u32),
    /// Column-major 4x4 matrix.
    Matrix([f32; 16]),
}

/// Category of an out-of-scope timeline unit or resource placeholder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaceholderKind {
    /// Particle effects (`.efl`, `.ean`, `.epv`, `.grw`, `uEffect*`).
    ParticleEffect,
    /// Screen / post-process filters (`uImagePlaneFilter`, `uDOFFilter`, `uMotionBlurFilter`, ...).
    Filter,
    /// Cloth and soft-body reset units (`uResetFlag`, ...).
    ClothReset,
    /// Pad / camera vibration (`sVibrationExt`, `.vib`).
    Vibration,
    /// Weather state controllers (`sWeatherManager`, ...).
    Weather,
    /// Pre-rendered movie playback (`uMovie`, `.wmv`).
    Movie,
    /// Other recognized units outside scene/subtitle/audio export.
    Other,
}

/// One out-of-scope unit or resource recorded in [`TimelineCompleteness::placeholders`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PlaceholderEntry {
    /// Timeline key string.
    pub timeline: String,
    /// Track index of the unit in that timeline.
    pub unit_index: usize,
    /// Unit track name.
    pub unit_name: String,
    /// Unit DTI class name, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_class: Option<String>,
    /// Out-of-scope placeholder category.
    pub kind: PlaceholderKind,
    /// Resource paths or keys referenced by this unit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resources: Vec<String>,
}

/// Completeness summary plus out-of-scope placeholders and export notes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TimelineCompleteness {
    /// Dependency resolution completeness report.
    pub resolution: EventCompleteness,
    /// Out-of-scope timeline units and resources (effects, filters, cloth resets, vibration,
    /// weather, movies).
    pub placeholders: Vec<PlaceholderEntry>,
    /// Additional diagnostic notes produced while exporting scene, subtitles, or audio.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// A parsed scheduler timeline paired with its dependency resolution metadata.
pub(crate) struct ParsedTimeline<'a> {
    pub(crate) resolution: &'a TimelineResolution,
    pub(crate) schedule: &'a Schedule,
}

/// Builds the full [`TimelineDocument`] from resolved and parsed timelines.
pub(crate) fn build_timeline(
    event: &EventResolution,
    parsed: &[ParsedTimeline<'_>],
    notes: Vec<String>,
) -> TimelineDocument {
    let locations = resolved_locations(&event.completeness);
    let mut timelines = Vec::with_capacity(parsed.len());
    let mut placeholders = Vec::new();
    for item in parsed {
        timelines.push(build_entry(item.resolution, item.schedule, &locations));
        collect_placeholders(item.resolution, &mut placeholders);
    }
    TimelineDocument {
        event: event.event.clone(),
        own_archive: event.own_archive.clone(),
        record: event.record.clone(),
        frames_per_second: ddon_client::pose::FRAMES_PER_SECOND,
        timelines,
        completeness: TimelineCompleteness {
            resolution: event.completeness.clone(),
            placeholders,
            notes,
        },
    }
}

type LocationMap = BTreeMap<ResourceKey, (Status, String)>;

fn resolved_locations(completeness: &EventCompleteness) -> LocationMap {
    let mut map = LocationMap::new();
    for entry in &completeness.resolved {
        map.insert(
            entry.key.clone(),
            (Status::Resolved, entry.location.clone()),
        );
    }
    for entry in &completeness.missing {
        map.insert(entry.key.clone(), (entry.status, entry.reason.clone()));
    }
    for entry in &completeness.not_applied {
        map.insert(
            entry.key.clone(),
            (Status::NotApplied, entry.location.clone()),
        );
    }
    map
}

fn build_entry(
    resolution: &TimelineResolution,
    schedule: &Schedule,
    locations: &LocationMap,
) -> TimelineEntry {
    let tracks = schedule
        .tracks
        .iter()
        .enumerate()
        .map(|(index, track)| build_track(index, track, locations))
        .collect();
    TimelineEntry {
        key: resolution.key.clone(),
        origin: resolution.origin.clone(),
        crc: schedule.crc,
        frame_max: schedule.frame_max,
        floor_frame: schedule.floor_frame,
        base_track: schedule.base_track,
        tracks,
    }
}

fn build_track(index: usize, track: &Track, locations: &LocationMap) -> TrackEntry {
    let kind = track.kind();
    let name = match &track.name {
        ddon_client::scheduler::Name::Meta(meta) => {
            TrackName::Text(String::from_utf8_lossy(meta.text.as_bytes()).into_owned())
        }
        ddon_client::scheduler::Name::Word(word) => TrackName::Word(*word),
    };
    let class = matches!(kind, TrackType::Unit | TrackType::System)
        .then(|| name_of(track.prop_index).map(str::to_owned))
        .flatten();
    let keys = track
        .keys
        .iter()
        .map(|key| KeyEntry {
            frame: key.frame,
            mode: key.mode_kind(),
            value: convert_value(&key.value, locations),
        })
        .collect();
    TrackEntry {
        index,
        track_type: track_type_name(kind),
        track_type_id: track.track_type,
        prop_type: track.prop_type,
        parent_index: track.parent_index,
        name,
        prop_index: track.prop_index,
        class,
        unit_group: track.unit_group,
        keys,
    }
}

#[expect(
    clippy::ref_option,
    clippy::trivially_copy_pass_by_ref,
    reason = "serde serialize_with requires a shared reference to the field"
)]
fn serialize_key_mode<S: Serializer>(
    mode: &Option<KeyframeMode>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match mode {
        Some(mode) => serializer.serialize_some(&mode.to_raw()),
        None => serializer.serialize_none(),
    }
}

fn convert_value(value: &Value, locations: &LocationMap) -> TrackValue {
    match value {
        Value::Int(v) => TrackValue::Int(*v),
        Value::Int64(v) => TrackValue::Int64(*v),
        Value::Vector(v) => TrackValue::Vector(*v),
        Value::Float(v) => TrackValue::Float(*v),
        Value::Float64(v) => TrackValue::Float64(*v),
        Value::Bool(v) => TrackValue::Bool(*v),
        Value::Ref(v) => TrackValue::Ref(*v),
        Value::Resource(None) => TrackValue::Resource(None),
        Value::Resource(Some(res)) => {
            let path = String::from_utf8_lossy(res.path.as_bytes()).into_owned();
            let resolved_key = if path.is_empty() {
                None
            } else if res.class.as_deref() == Some("rMovieOnDisk") {
                let normalized = path.replace('\\', "/");
                let file = if normalized.to_ascii_lowercase().ends_with(".wmv") {
                    normalized
                } else {
                    format!("{normalized}.wmv")
                };
                Some(ResourceKey::File(file))
            } else {
                Some(ResourceKey::Path {
                    type_id: res.type_id,
                    path: path.clone(),
                })
            };
            let (status, location) = resolved_key
                .as_ref()
                .and_then(|key| locations.get(key))
                .map_or((None, None), |(s, loc)| (Some(*s), Some(loc.clone())));
            TrackValue::Resource(Some(ResourceValue {
                type_id: res.type_id,
                class: res.class.clone(),
                path,
                resolved_key,
                status,
                location,
            }))
        }
        Value::String(None) => TrackValue::String(None),
        Value::String(Some(text)) => TrackValue::String(Some(
            String::from_utf8_lossy(text.text.as_bytes()).into_owned(),
        )),
        Value::Event(v) => TrackValue::Event(*v),
        Value::Matrix(v) => TrackValue::Matrix(*v),
    }
}

fn track_type_name(kind: TrackType) -> String {
    match kind {
        TrackType::Root => "root".to_owned(),
        TrackType::Unit => "unit".to_owned(),
        TrackType::System => "system".to_owned(),
        TrackType::Scheduler => "scheduler".to_owned(),
        TrackType::Object => "object".to_owned(),
        TrackType::Int => "int".to_owned(),
        TrackType::Int64 => "int64".to_owned(),
        TrackType::Vector => "vector".to_owned(),
        TrackType::Float => "float".to_owned(),
        TrackType::Float64 => "float64".to_owned(),
        TrackType::Bool => "bool".to_owned(),
        TrackType::Ref => "ref".to_owned(),
        TrackType::Resource => "resource".to_owned(),
        TrackType::String => "string".to_owned(),
        TrackType::Event => "event".to_owned(),
        TrackType::Matrix => "matrix".to_owned(),
        TrackType::Other(raw) => format!("other({raw})"),
    }
}

fn collect_placeholders(resolution: &TimelineResolution, out: &mut Vec<PlaceholderEntry>) {
    let timeline = resolution.key.to_string();
    for unit in &resolution.units {
        let Some(kind) = classify_placeholder(unit.class.as_deref(), &unit.resources) else {
            continue;
        };
        let mut resources = Vec::new();
        for res in &unit.resources {
            resources.push(res.key.to_string());
            for dep in &res.transitive {
                resources.push(dep.key.to_string());
            }
        }
        resources.sort();
        resources.dedup();
        out.push(PlaceholderEntry {
            timeline: timeline.clone(),
            unit_index: unit.track_index,
            unit_name: unit.name.clone(),
            unit_class: unit.class.clone(),
            kind,
            resources,
        });
    }
}

fn classify_placeholder(
    class: Option<&str>,
    resources: &[ddon_client::event::UnitResource],
) -> Option<PlaceholderKind> {
    let name = class?;
    if is_exported_unit(name) {
        return None;
    }
    let kind = match name {
        "uEffectExt" | "uCameraEffect" | "uEffectEmitter" | "uEffect2DExt" | "uEffect"
        | "uEffect2D" => PlaceholderKind::ParticleEffect,
        "uResetFlag" => PlaceholderKind::ClothReset,
        "sVibrationExt" => PlaceholderKind::Vibration,
        "sWeatherManager" => PlaceholderKind::Weather,
        "uMovie" => PlaceholderKind::Movie,
        _ if name.ends_with("Filter") => PlaceholderKind::Filter,
        _ => classify_from_resources(resources),
    };
    Some(kind)
}

fn classify_from_resources(resources: &[ddon_client::event::UnitResource]) -> PlaceholderKind {
    for res in resources {
        match res.category {
            ResourceCategory::Effect => return PlaceholderKind::ParticleEffect,
            ResourceCategory::Vibration => return PlaceholderKind::Vibration,
            ResourceCategory::Movie => return PlaceholderKind::Movie,
            _ => {}
        }
    }
    PlaceholderKind::Other
}

fn is_exported_unit(class: &str) -> bool {
    matches!(
        class,
        "uOfsMotionCamera"
            | "uDDOActorModelPl"
            | "uDDOActorModel"
            | "uDDOActorModelEm"
            | "uGUITelop"
            | "uSoundStream"
            | "uPointLight"
            | "uPointLightExt"
            | "uBlinkPointLight"
            | "uDayNightPointLight"
            | "uSynchroPointLight"
            | "uLanternLight"
            | "uSpotLight"
            | "uSpotLightExt"
            | "uBlinkSpotLight"
            | "uDayNightSpotLight"
            | "uSynchroSpotLight"
            | "uSkySpotLight"
            | "uInfiniteLight"
            | "uInfiniteLightExt"
            | "uDayNightInfiniteLight"
            | "uSkyInfiniteLight"
            | "uHemiSphereLight"
            | "uHemiSphereLightExt"
            | "uDayNightHemiSphereLight"
            | "uSkyHemiSphereLight"
    )
}
