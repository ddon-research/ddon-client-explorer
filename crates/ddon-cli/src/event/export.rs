//! `event export <EVENT> --out <DIR_OR_GLTF> [--client <dir>] [--archive <arc>]... [--stage] [--audio]`:
//! exports an event's timeline JSON sidecar, glTF/GLB cutscene (camera, actors, lights,
//! optional stage geometry), WebVTT subtitles, and audio cue manifest (with optional WAV decoding).

use super::resolve::write_completeness;
use crate::model::lookup::{self, StrictArgs};
use crate::{Context, Failure, inputs};
use clap::Args;
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::EFFECT_FILE;
use ddon_client::event::EventRequest;
use ddon_client::event_list::EventName;
use ddon_client::index::ByteSource;
use ddon_client::shader::{Effect, Shader};
use ddon_client_fs::ClientFolder;
use ddon_export::event::{self, AudioMode, ExportOptions, StageContext};
use ddon_export::model::Container;
use std::io::Write;
use std::path::{Path, PathBuf};

/// `event export`'s arguments.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// The event identifier (`stNNNNevMMM`) or its archive path, or omitted when `--timeline`
    /// names explicit `.sdl` paths.
    #[arg(value_name = "EVENT")]
    event: Option<String>,
    /// Output directory, `.gltf` path, or `.glb` path.
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// The client folder (its native folder or `rom`); without it, the one `DDON_CLIENT_DIR`
    /// names.
    #[arg(long, alias = "rom")]
    client: Option<PathBuf>,
    /// Additional archive under `rom` searched after the event's own archive; repeatable, in
    /// order.
    #[arg(long, alias = "loaded")]
    archive: Vec<String>,
    /// Explicit `.sdl` timeline path inside the event or client archives; repeatable.
    #[arg(long)]
    timeline: Vec<String>,
    /// Include the event stage's scenery and object geometry in the glTF scene.
    #[arg(long, alias = "include-stage")]
    stage: bool,
    /// Decode referenced `.sngw` / `.xsew` audio streams to 16-bit PCM WAV files.
    #[arg(long)]
    audio: bool,
    #[command(flatten)]
    strict: StrictArgs,
}

/// Output location and container format derived from `--out`.
struct OutputTarget {
    dir: PathBuf,
    stem_override: Option<String>,
    container: Container,
}

/// Runs `event export`.
pub(crate) fn run(
    args: &ExportArgs,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let request = build_request(args)?;
    let target = output_target(&args.out)?;
    let folder = match &args.client {
        Some(dir) => ClientFolder::resolve(Some(dir.clone().into_os_string()), context.is_dir),
        None => context.client_from_env.clone(),
    };
    let Some(client) = lookup::client(Some(folder))? else {
        return Err(Failure::Refused("no client folder".to_owned()));
    };
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    let effect = load_effect(&client.dirs.native);
    let options = ExportOptions {
        container: target.container,
        stage: if args.stage {
            StageContext::Include
        } else {
            StageContext::Skip
        },
        audio: if args.audio {
            AudioMode::DecodeWav
        } else {
            AudioMode::CueListOnly
        },
        name: target.stem_override.clone(),
    };
    let src = event::Source {
        index: &client.index,
        source: &client.source as &dyn ByteSource,
        cipher: &cipher,
        effect: effect.as_ref(),
        layout: Layout::Pc,
    };
    let exported =
        event::export(&src, &request, &options).map_err(|err| Failure::Refused(err.0))?;
    write_outputs(&target, &exported, out)?;
    write_completeness(&exported.resolution, out)?;
    match exported
        .resolution
        .completeness
        .counts
        .findings(args.strict.strictness())
    {
        0 => Ok(()),
        count => Err(Failure::Findings(count)),
    }
}

fn build_request(args: &ExportArgs) -> Result<EventRequest, Failure> {
    let event = match &args.event {
        Some(raw) => {
            let parsed = EventName::parse(raw)
                .or_else(|| EventName::of_archive(&raw.replace('\\', "/")))
                .ok_or_else(|| {
                    Failure::Refused(format!("{raw}: expected event identifier stNNNNevMMM"))
                })?;
            Some(parsed)
        }
        None => None,
    };
    if event.is_none() && args.timeline.is_empty() && args.archive.is_empty() {
        return Err(Failure::Refused(
            "event export needs an event identifier (stNNNNevMMM) or --timeline".to_owned(),
        ));
    }
    let (archive, loaded) = if event.is_some() {
        (None, args.archive.clone())
    } else if let Some((first, rest)) = args.archive.split_first() {
        (Some(first.clone()), rest.to_vec())
    } else {
        (None, Vec::new())
    };
    Ok(EventRequest {
        event,
        archive,
        timelines: args.timeline.clone(),
        loaded,
    })
}

fn output_target(out_path: &Path) -> Result<OutputTarget, Failure> {
    if inputs::has_extension(out_path, "glb") {
        return Ok(OutputTarget {
            dir: parent_dir(out_path),
            stem_override: file_stem(out_path)?,
            container: Container::Glb,
        });
    }
    if inputs::has_extension(out_path, "gltf") {
        return Ok(OutputTarget {
            dir: parent_dir(out_path),
            stem_override: file_stem(out_path)?,
            container: Container::Gltf,
        });
    }
    Ok(OutputTarget {
        dir: out_path.to_path_buf(),
        stem_override: None,
        container: Container::Gltf,
    })
}

fn parent_dir(path: &Path) -> PathBuf {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

fn file_stem(path: &Path) -> Result<Option<String>, Failure> {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| Failure::Refused(format!("{}: invalid output file name", path.display())))?;
    Ok(Some(stem.to_owned()))
}

fn load_effect(native: &Path) -> Option<Effect> {
    let bytes = std::fs::read(native.join(EFFECT_FILE)).ok()?;
    Shader::read(&bytes, Layout::Pc).ok()?.effect().cloned()
}

fn write_outputs(
    target: &OutputTarget,
    exported: &event::Exported,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let stem = target
        .stem_override
        .as_deref()
        .unwrap_or(exported.name.as_str());

    if let Some(scene) = &exported.scene {
        let ext = match target.container {
            Container::Gltf => "gltf",
            Container::Glb => "glb",
        };
        let scene_path = target.dir.join(format!("{stem}.{ext}"));
        inputs::write(&scene_path, &scene.document).map_err(Failure::Output)?;
        writeln!(out, "wrote\t{}", scene_path.display())?;
        if let Some(buffer) = &scene.buffer {
            let bin_path = target.dir.join(format!("{stem}.bin"));
            inputs::write(&bin_path, buffer).map_err(Failure::Output)?;
            writeln!(out, "wrote\t{}", bin_path.display())?;
        }
        for (rel, bytes) in &scene.images {
            let img_path = target.dir.join(rel);
            inputs::write(&img_path, bytes).map_err(Failure::Output)?;
        }
    }

    let timeline_path = target.dir.join(format!("{stem}.timeline.json"));
    let timeline_bytes = serde_json::to_vec_pretty(&exported.timeline)
        .map_err(|err| Failure::Refused(format!("timeline JSON: {err}")))?;
    inputs::write(&timeline_path, &timeline_bytes).map_err(Failure::Output)?;
    writeln!(out, "wrote\t{}", timeline_path.display())?;

    if let Some(subtitles) = &exported.subtitles {
        let vtt_path = target.dir.join(format!("{stem}.vtt"));
        inputs::write(&vtt_path, subtitles.vtt.as_bytes()).map_err(Failure::Output)?;
        writeln!(out, "wrote\t{}", vtt_path.display())?;
    }

    let audio_path = target.dir.join(format!("{stem}.audio.json"));
    let audio_bytes = serde_json::to_vec_pretty(&exported.audio.manifest)
        .map_err(|err| Failure::Refused(format!("audio JSON: {err}")))?;
    inputs::write(&audio_path, &audio_bytes).map_err(Failure::Output)?;
    writeln!(out, "wrote\t{}", audio_path.display())?;

    for wav in &exported.audio.decoded {
        let wav_path = target.dir.join(&wav.name);
        inputs::write(&wav_path, &wav.bytes).map_err(Failure::Output)?;
        writeln!(out, "wrote\t{}", wav_path.display())?;
    }

    let (cameras, actors, lights, stage_parts) =
        exported.scene.as_ref().map_or((0, 0, 0, 0), |s| {
            (s.cameras, s.actors, s.lights, s.stage_parts)
        });
    let subtitle_count = exported.subtitles.as_ref().map_or(0, |s| s.cues.len());
    writeln!(
        out,
        "summary\t{stem}\tcameras {cameras}\tactors {actors}\tlights {lights}\tstage \
         {stage_parts}\tsubtitles {subtitle_count}\taudio_cues {}\tplaceholders {}",
        exported.audio.manifest.cues.len(),
        exported.timeline.completeness.placeholders.len(),
    )?;
    Ok(())
}
