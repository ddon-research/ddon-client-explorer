//! Event bundle export: timeline JSON sidecar, glTF 2.0 / GLB scene (animated camera,
//! actors with motions, `KHR_lights_punctual` lights, optional stage geometry), WebVTT
//! subtitles, and audio cue manifests with optional WAV decoding.

mod actors;
mod audio;
mod camera;
mod gltf_merge;
mod lights;
pub mod live;
mod stage_context;
mod subtitles;
mod timeline;

pub use audio::{AudioCue, AudioExport, AudioManifest, AudioMode, AudioStreamRef, DecodedAudio};
pub use subtitles::{SubtitleCue, Subtitles, format_timestamp_ms, format_vtt};
pub use timeline::{
    KeyEntry, PlaceholderEntry, PlaceholderKind, ResourceValue, TimelineCompleteness,
    TimelineDocument, TimelineEntry, TrackEntry, TrackName, TrackValue,
};

use crate::gltf_builder::Builder;
use crate::model::Container;
use actors::ActorContext;
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::event::{EventRequest, EventResolution, resolve_event_request};
use ddon_client::event_list::EventName;
use ddon_client::index::{ArchiveIndex, ByteSource};
use ddon_client::resolve::{ClientArchives, Resolver};
use ddon_client::scheduler::{Schedule, Scheduler};
use ddon_client::shader::Effect;
use stage_context::StageSource;
use std::collections::BTreeMap;
use timeline::ParsedTimeline;

/// Whether to include the event's stage geometry in the exported glTF scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StageContext {
    /// Do not export stage geometry.
    #[default]
    Skip,
    /// Export stage scenery and objects via [`crate::stage`].
    Include,
}

/// Options controlling event export output formats.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportOptions {
    /// glTF JSON + `.bin` or self-contained `.glb`.
    pub container: Container,
    /// Whether to include stage geometry in the glTF scene.
    pub stage: StageContext,
    /// Whether to decode audio streams into WAV files alongside `audio.json`.
    pub audio: AudioMode,
    /// Optional output base name override (used to name the `.bin` buffer URI in glTF).
    pub name: Option<String>,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            container: Container::Gltf,
            stage: StageContext::Skip,
            audio: AudioMode::CueListOnly,
            name: None,
        }
    }
}

/// Client archive and shader inputs for [`export`].
pub struct Source<'a> {
    /// Archive index of the client.
    pub index: &'a ArchiveIndex,
    /// Byte source holding archives and loose files.
    pub source: &'a dyn ByteSource,
    /// Archive cipher.
    pub cipher: &'a Cipher,
    /// Effect file used for model vertex layouts, when exporting models or stage geometry.
    pub effect: Option<&'a Effect>,
    /// File layout (PC or PS4).
    pub layout: Layout,
}

/// Why an event could not be exported.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct EventError(pub String);

/// Exported glTF / GLB scene for an event (present for cutscenes, lit scenes, or when stage
/// geometry is included).
#[derive(Clone, Debug)]
pub struct SceneExport {
    /// glTF JSON or GLB document bytes.
    pub document: Vec<u8>,
    /// External `.bin` buffer bytes when [`Container::Gltf`] is selected and non-empty.
    pub buffer: Option<Vec<u8>>,
    /// Relative PNG image files referenced by the glTF document (empty for [`Container::Glb`]).
    pub images: Vec<(String, Vec<u8>)>,
    /// Number of exported camera units (`uOfsMotionCamera`).
    pub cameras: usize,
    /// Number of exported actor units (`uDDOActorModel*`).
    pub actors: usize,
    /// Number of exported `KHR_lights_punctual` lights.
    pub lights: usize,
    /// Number of exported stage model parts (`StageContext::Include`).
    pub stage_parts: usize,
}

/// Complete exported bundle for an event.
#[derive(Clone, Debug)]
pub struct Exported {
    /// Output base name (e.g. `st0120ev045`).
    pub name: String,
    /// Dependency resolution summary from `ddon-client`.
    pub resolution: EventResolution,
    /// Full timeline JSON sidecar with all tracks, keys, resolved paths, and placeholders.
    pub timeline: TimelineDocument,
    /// glTF / GLB scene when cameras, actors, lights, or stage geometry exist.
    pub scene: Option<SceneExport>,
    /// WebVTT subtitles when `uGUITelop` cues resolve.
    pub subtitles: Option<Subtitles>,
    /// Audio cue manifest and optional decoded WAV files.
    pub audio: AudioExport,
}

/// Exports an event described by `request` from `src` according to `options`.
///
/// # Errors
///
/// Returns [`EventError`] if event resolution fails, a timeline `.sdl` cannot be read,
/// `StageContext::Include` cannot locate or assemble stage geometry, or glTF serialization fails.
pub fn export(
    src: &Source<'_>,
    request: &EventRequest,
    options: &ExportOptions,
) -> Result<Exported, EventError> {
    let archives = ClientArchives {
        index: src.index,
        source: src.source,
        cipher: src.cipher,
        own: None,
    };
    let resolution = resolve_event_request(archives, Some(src.source), src.effect, request)
        .map_err(EventError)?;

    let own_archive = resolution.own_archive.clone();
    let resolver = Resolver {
        native: Some(src.source),
        archives: Some(ClientArchives {
            index: src.index,
            source: src.source,
            cipher: src.cipher,
            own: own_archive.as_deref(),
        }),
        loaded: request.loaded.clone(),
        ..Resolver::default()
    };

    let schedules = read_schedules(&resolution, &resolver, src.layout)?;
    let schedule_refs: Vec<&Schedule> = schedules.iter().map(|(_, s)| s).collect();
    let schedule_pairs: Vec<(&str, &Schedule)> =
        schedules.iter().map(|(tl, s)| (tl.as_str(), s)).collect();

    let mut notes = Vec::new();
    let subtitles = subtitles::extract_subtitles(&schedule_refs, &resolver, src.layout, &mut notes);
    let audio = audio::extract_audio(
        resolution.event.as_deref(),
        &schedule_pairs,
        &resolver,
        src.layout,
        options.audio,
        &mut notes,
    );

    let name = options
        .name
        .clone()
        .unwrap_or_else(|| output_name(request, &resolution));
    let scene = build_scene(
        src,
        request,
        &resolution,
        &resolver,
        &schedule_refs,
        options,
        &name,
        &mut notes,
    )?;

    let parsed_timelines: Vec<ParsedTimeline<'_>> = resolution
        .timelines
        .iter()
        .zip(&schedules)
        .map(|(res, (_, sched))| ParsedTimeline {
            resolution: res,
            schedule: sched,
        })
        .collect();
    let timeline = timeline::build_timeline(&resolution, &parsed_timelines, notes);

    Ok(Exported {
        name,
        resolution,
        timeline,
        scene,
        subtitles,
        audio,
    })
}

fn read_schedules(
    resolution: &EventResolution,
    resolver: &Resolver<'_>,
    layout: Layout,
) -> Result<Vec<(String, Schedule)>, EventError> {
    let mut schedules = Vec::with_capacity(resolution.timelines.len());
    for timeline in &resolution.timelines {
        let bytes = resolver.lookup(&timeline.key).bytes.map_err(EventError)?;
        let schedule = match Scheduler::read(&bytes, layout) {
            Ok(Scheduler::V22(schedule)) => schedule,
            Ok(Scheduler::Unknown { version, .. }) => {
                return Err(EventError(format!(
                    "{}: unsupported rScheduler version {version}",
                    timeline.key
                )));
            }
            Err(error) => return Err(EventError(format!("{}: {error}", timeline.key))),
        };
        schedules.push((timeline.key.to_string(), schedule));
    }
    Ok(schedules)
}

#[expect(
    clippy::too_many_arguments,
    reason = "scene assembly coordinates camera, actors, lights, and optional stage context"
)]
fn build_scene(
    src: &Source<'_>,
    request: &EventRequest,
    resolution: &EventResolution,
    resolver: &Resolver<'_>,
    schedules: &[&Schedule],
    options: &ExportOptions,
    name: &str,
    notes: &mut Vec<String>,
) -> Result<Option<SceneExport>, EventError> {
    let mut builder = Builder::new();
    let mut images = BTreeMap::new();

    let cameras = camera::export_cameras(&mut builder, schedules, resolver, src.layout, notes);
    let actor_ctx = ActorContext {
        index: src.index,
        source: src.source,
        cipher: src.cipher,
        effect: src.effect,
        layout: src.layout,
        resolver,
        own_archive: resolution.own_archive.as_deref(),
    };
    let actors = actors::export_actors(&mut builder, schedules, &actor_ctx, &mut images, notes);
    let lights = lights::export_lights(&mut builder, schedules);

    let stage_parts = if options.stage == StageContext::Include {
        let stage_no = infer_stage_no(request, resolution).ok_or_else(|| {
            EventError("cannot determine stage number for --stage without event name".to_owned())
        })?;
        let effect = src.effect.ok_or_else(|| {
            EventError("stage geometry export requires an effect file".to_owned())
        })?;
        let stage_src = StageSource {
            index: src.index,
            source: src.source,
            cipher: src.cipher,
            effect,
            layout: src.layout,
        };
        stage_context::include_stage(&mut builder, &stage_src, stage_no, &mut images, notes)
            .map_err(EventError)?
    } else {
        0
    };

    if cameras.is_empty() && actors.is_empty() && lights.is_empty() && stage_parts == 0 {
        return Ok(None);
    }

    let images_out = if options.container == Container::Glb {
        gltf_merge::pack_images_into_glb(&mut builder, &images);
        Vec::new()
    } else {
        images.into_iter().collect()
    };

    let written = builder.write(options.container, name).map_err(EventError)?;

    Ok(Some(SceneExport {
        document: written.document,
        buffer: written.buffer,
        images: images_out,
        cameras: cameras.len(),
        actors: actors.len(),
        lights: lights.len(),
        stage_parts,
    }))
}

fn infer_stage_no(request: &EventRequest, resolution: &EventResolution) -> Option<u16> {
    if let Some(ev) = request.event {
        return Some(ev.stage);
    }
    if let Some(name) = resolution.event.as_deref().and_then(EventName::parse) {
        return Some(name.stage);
    }
    resolution
        .own_archive
        .as_deref()
        .and_then(EventName::of_archive)
        .map(|ev| ev.stage)
}

fn output_name(request: &EventRequest, resolution: &EventResolution) -> String {
    if let Some(name) = &resolution.event {
        return name.clone();
    }
    if let Some(ev) = request.event {
        return ev.to_string();
    }
    if let Some(first) = resolution.timelines.first()
        && let ddon_client::deps::ResourceKey::Path { path, .. } = &first.key
    {
        let stem = path.rsplit(['\\', '/']).next().unwrap_or(path);
        if !stem.is_empty() {
            return stem.to_owned();
        }
    }
    "event".to_owned()
}
