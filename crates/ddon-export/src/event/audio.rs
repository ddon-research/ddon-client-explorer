//! Audio cue extraction and optional WAV decoding from `uSoundStream` units
//! (`mpStream` `.stqr` -> `.sngw` / `.xsew`).

use super::subtitles::format_timestamp_ms;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::ResourceKey;
use ddon_client::dti::class_id;
use ddon_client::pose::FRAMES_PER_SECOND;
use ddon_client::resolve::{LookupError, Resolver};
use ddon_client::scheduler::{Schedule, Track, Unit, Value};
use ddon_client::sound_source_ogg::OggVorbis;
use ddon_client::stream_request::{SoundStreamRequest, StreamRequest};
use serde::Serialize;
use std::collections::BTreeMap;
#[cfg(feature = "sound")]
use std::collections::BTreeSet;
use std::sync::Arc;

/// `rSoundSourceOggVorbis` DTI id (`StreamInfo::mDTIID`).
const OGG_VORBIS_DTI: u32 = 0x255d_51cd;

/// Whether event export decodes referenced audio streams into WAV files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AudioMode {
    /// Emit the `audio.json` cue manifest without decoding audio payloads.
    #[default]
    CueListOnly,
    /// Emit `audio.json` and decode referenced `.sngw` / `.xsew` streams to 16-bit PCM WAV.
    DecodeWav,
}

/// Extracted audio cue manifest (`<name>.audio.json`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AudioManifest {
    /// Event identifier (`stNNNNevMMM`), when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    /// Timeline frame rate in frames per second.
    pub frames_per_second: f32,
    /// Ordered audio stream cues across all event timelines.
    pub cues: Vec<AudioCue>,
}

/// One `uSoundStream` cue keyed on an event timeline.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AudioCue {
    /// Timeline key string.
    pub timeline: String,
    /// Scheduler unit name (`BGM`, `SE`, `DIALOG`, ...).
    pub unit_name: String,
    /// Timeline frame where the stream key triggers.
    pub frame: u32,
    /// Formatted timestamp `HH:MM:SS.mmm`.
    pub timestamp: String,
    /// Timestamp in seconds.
    pub time_seconds: f32,
    /// `mStreamId` at `frame`, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_id: Option<i32>,
    /// `mPrepareId` at `frame`, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prepare_id: Option<i32>,
    /// `mDemoStartFlag` at `frame`, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub demo_start_flag: Option<bool>,
    /// `mStreamCallFlag` at `frame`, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_call_flag: Option<bool>,
    /// `mStreamMode` at `frame`, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_mode: Option<i32>,
    /// Referenced `rSoundStreamRequest` (`.stqr`) path.
    pub request_path: String,
    /// Referenced `mpEndStream` (`.stqr`) path at `frame`, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_request_path: Option<String>,
    /// `mEndStreamId` at `frame`, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_stream_id: Option<i32>,
    /// Underlying streams named by the `.stqr` file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub streams: Vec<AudioStreamRef>,
}

/// One stream referenced by an `rSoundStreamRequest`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AudioStreamRef {
    /// Loose `.sngw` path or archive wave path.
    pub path: String,
    /// Sample rate in Hz.
    pub sample_rate: u32,
    /// Channel count.
    pub channels: u32,
    /// Total sample frames declared in the `.stqr` header.
    pub sample_num: u32,
    /// Compressed byte length declared in the `.stqr` header.
    pub stream_length: u32,
    /// Relative path to the decoded WAV file (`audio/<stem>.wav`), when decoded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wav_file: Option<String>,
    /// Error message when the `.stqr` or stream failed to read or decode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// One decoded 16-bit PCM WAV file produced when [`AudioMode::DecodeWav`] is enabled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedAudio {
    /// Relative file path (e.g. `audio/st0120_ev045_bgm.wav`).
    pub name: String,
    /// RIFF WAVE file bytes.
    pub bytes: Vec<u8>,
}

/// Extracted audio cue list and any decoded WAV files.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioExport {
    /// Structured manifest serialized to `<name>.audio.json`.
    pub manifest: AudioManifest,
    /// Decoded WAV files (empty when [`AudioMode::CueListOnly`] is selected).
    pub decoded: Vec<DecodedAudio>,
}

#[derive(Clone, Debug, thiserror::Error)]
enum AudioDecodeError {
    #[error("{0}")]
    Lookup(#[from] Arc<LookupError>),
    #[cfg(feature = "sound")]
    #[error("{0}")]
    Schema(#[from] Arc<ddon_client::Error>),
    #[cfg(feature = "sound")]
    #[error("{0}")]
    Decode(#[from] Arc<crate::sound::DecodeError>),
    #[cfg(feature = "sound")]
    #[error("{0}")]
    Encode(#[from] Arc<crate::sound::EncodeError>),
    #[cfg(not(feature = "sound"))]
    #[error("audio decoding requires the `sound` feature on ddon-export")]
    SoundFeatureRequired,
}

struct AudioDecodeState<'a> {
    resolver: &'a Resolver<'a>,
    layout: Layout,
    mode: AudioMode,
    decoded_by_key: BTreeMap<ResourceKey, Result<String, AudioDecodeError>>,
    #[cfg(feature = "sound")]
    used_names: BTreeSet<String>,
    decoded_files: Vec<DecodedAudio>,
}

/// Extracts audio cues and optional decoded WAV files from all `uSoundStream` units.
pub(crate) fn extract_audio(
    event: Option<&str>,
    schedules: &[(&str, &Schedule)],
    resolver: &Resolver<'_>,
    layout: Layout,
    mode: AudioMode,
    notes: &mut Vec<String>,
) -> AudioExport {
    let sound_dti = class_id("uSoundStream");
    let mut state = AudioDecodeState {
        resolver,
        layout,
        mode,
        decoded_by_key: BTreeMap::new(),
        #[cfg(feature = "sound")]
        used_names: BTreeSet::new(),
        decoded_files: Vec::new(),
    };
    let mut cues = Vec::new();
    for &(timeline, schedule) in schedules {
        for unit in schedule
            .units()
            .into_iter()
            .filter(|unit| unit.dti_id == sound_dti)
        {
            collect_sound_unit(timeline, &unit, &mut state, &mut cues, notes);
        }
    }
    cues.sort_by(|a, b| {
        (a.frame, &a.timeline, &a.unit_name).cmp(&(b.frame, &b.timeline, &b.unit_name))
    });
    AudioExport {
        manifest: AudioManifest {
            event: event.map(str::to_owned),
            frames_per_second: FRAMES_PER_SECOND,
            cues,
        },
        decoded: state.decoded_files,
    }
}

fn collect_sound_unit(
    timeline: &str,
    unit: &Unit<'_>,
    state: &mut AudioDecodeState<'_>,
    cues: &mut Vec<AudioCue>,
    notes: &mut Vec<String>,
) {
    let unit_name = unit.track.track.name_text().map_or_else(String::new, |t| {
        String::from_utf8_lossy(t.as_bytes()).into_owned()
    });
    let Some(mp_stream) = unit.property("mpStream") else {
        return;
    };
    let end_keys = resource_keys(unit.property("mpEndStream"));
    for key in &mp_stream.keys {
        let Value::Resource(Some(res)) = &key.value else {
            continue;
        };
        let path = String::from_utf8_lossy(res.path.as_bytes()).into_owned();
        if path.is_empty() {
            continue;
        }
        let frame = key.frame.unwrap_or(0);
        let req_key = ResourceKey::Path {
            type_id: res.type_id,
            path: path.clone(),
        };
        let streams = resolve_stqr(&req_key, state, notes);
        let end_request_path = resource_at(&end_keys, frame);
        cues.push(AudioCue {
            timeline: timeline.to_owned(),
            unit_name: unit_name.clone(),
            frame,
            timestamp: format_timestamp_ms(frame),
            time_seconds: frame_seconds(frame),
            stream_id: int_at(unit.property("mStreamId"), frame),
            prepare_id: int_at(unit.property("mPrepareId"), frame),
            demo_start_flag: bool_at(unit.property("mDemoStartFlag"), frame),
            stream_call_flag: bool_at(unit.property("mStreamCallFlag"), frame),
            stream_mode: int_at(unit.property("mStreamMode"), frame),
            request_path: path,
            end_request_path,
            end_stream_id: int_at(unit.property("mEndStreamId"), frame),
            streams,
        });
    }
}

fn resolve_stqr(
    req_key: &ResourceKey,
    state: &mut AudioDecodeState<'_>,
    notes: &mut Vec<String>,
) -> Vec<AudioStreamRef> {
    let bytes = match state.resolver.lookup(req_key).bytes {
        Ok(bytes) => bytes,
        Err(why) => {
            notes.push(format!("audio request {req_key}: {why}"));
            return vec![AudioStreamRef {
                path: req_key.to_string(),
                sample_rate: 0,
                channels: 0,
                sample_num: 0,
                stream_length: 0,
                wav_file: None,
                error: Some(why.to_string()),
            }];
        }
    };
    let request = match SoundStreamRequest::read(&bytes, state.layout) {
        Ok(SoundStreamRequest::V2(request)) => request,
        Ok(SoundStreamRequest::Unknown { version, .. }) => {
            let msg = format!("unsupported rSoundStreamRequest version {version}");
            notes.push(format!("audio request {req_key}: {msg}"));
            return vec![AudioStreamRef {
                path: req_key.to_string(),
                sample_rate: 0,
                channels: 0,
                sample_num: 0,
                stream_length: 0,
                wav_file: None,
                error: Some(msg),
            }];
        }
        Err(error) => {
            let msg = error.to_string();
            notes.push(format!("audio request {req_key}: {msg}"));
            return vec![AudioStreamRef {
                path: req_key.to_string(),
                sample_rate: 0,
                channels: 0,
                sample_num: 0,
                stream_length: 0,
                wav_file: None,
                error: Some(msg),
            }];
        }
    };
    build_stream_refs(&request, state)
}

fn build_stream_refs(
    request: &StreamRequest,
    state: &mut AudioDecodeState<'_>,
) -> Vec<AudioStreamRef> {
    let mut out = Vec::new();
    for stream in &request.streams {
        let Some(raw_path) = &stream.path else {
            continue;
        };
        let path_str = String::from_utf8_lossy(raw_path.as_bytes()).into_owned();
        if path_str.is_empty() {
            continue;
        }
        let is_ogg = stream.format.dti_id == 0 || stream.format.dti_id == OGG_VORBIS_DTI;
        let stream_key = if is_ogg {
            ResourceKey::File(format!(
                "{}.{}",
                path_str.replace('\\', "/"),
                OggVorbis::EXTENSION
            ))
        } else {
            ResourceKey::Path {
                type_id: stream.format.dti_id,
                path: path_str.clone(),
            }
        };
        let display_path = stream_key.to_string();
        let (wav_file, error) = match state.mode {
            AudioMode::CueListOnly => (None, None),
            AudioMode::DecodeWav => match decode_stream_cached(&stream_key, is_ogg, state) {
                Ok(wav) => (Some(wav), None),
                Err(why) => (None, Some(why.to_string())),
            },
        };
        out.push(AudioStreamRef {
            path: display_path,
            sample_rate: stream.format.sample_rate,
            channels: stream.format.channel_num,
            sample_num: stream.format.sample_num,
            stream_length: stream.format.stream_length,
            wav_file,
            error,
        });
    }
    out
}

fn decode_stream_cached(
    key: &ResourceKey,
    is_ogg: bool,
    state: &mut AudioDecodeState<'_>,
) -> Result<String, AudioDecodeError> {
    if let Some(cached) = state.decoded_by_key.get(key) {
        return cached.clone();
    }
    let result = decode_stream_uncached(key, is_ogg, state);
    state.decoded_by_key.insert(key.clone(), result.clone());
    result
}

#[cfg(feature = "sound")]
fn decode_stream_uncached(
    key: &ResourceKey,
    is_ogg: bool,
    state: &mut AudioDecodeState<'_>,
) -> Result<String, AudioDecodeError> {
    let bytes = state.resolver.lookup(key).bytes.map_err(Arc::new)?;
    let pcm = if is_ogg {
        let ogg = OggVorbis::read(&bytes, state.layout).map_err(Arc::new)?;
        crate::sound::decode_stream(&ogg).map_err(Arc::new)?
    } else {
        let wave = ddon_client::wave::Wave::read(&bytes, state.layout).map_err(Arc::new)?;
        crate::sound::decode(&wave).map_err(Arc::new)?
    };
    let wav_bytes = crate::sound::encode_wav(&pcm).map_err(Arc::new)?;
    let name = unique_wav_name(key, &mut state.used_names);
    state.decoded_files.push(DecodedAudio {
        name: name.clone(),
        bytes: wav_bytes,
    });
    Ok(name)
}

#[cfg(not(feature = "sound"))]
fn decode_stream_uncached(
    _key: &ResourceKey,
    _is_ogg: bool,
    _state: &mut AudioDecodeState<'_>,
) -> Result<String, AudioDecodeError> {
    Err(AudioDecodeError::SoundFeatureRequired)
}

#[cfg(feature = "sound")]
fn unique_wav_name(key: &ResourceKey, used: &mut BTreeSet<String>) -> String {
    let raw = key.to_string().replace('\\', "/");
    let file = raw.rsplit('/').next().unwrap_or("stream");
    let stem = file
        .rsplit_once('.')
        .map_or(file, |(s, _)| s)
        .to_ascii_lowercase();
    let candidate = format!("audio/{stem}.wav");
    if used.insert(candidate.clone()) {
        return candidate;
    }
    let mut n = 2u32;
    loop {
        let next = format!("audio/{stem}-{n}.wav");
        if used.insert(next.clone()) {
            return next;
        }
        n = n.saturating_add(1);
    }
}

fn frame_seconds(frame: u32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "timeline frame counts fit well within f32 precision"
    )]
    let f = frame as f32;
    f / FRAMES_PER_SECOND
}

fn resource_keys(track: Option<&Track>) -> Vec<(u32, String)> {
    let Some(track) = track else {
        return Vec::new();
    };
    track
        .keys
        .iter()
        .filter_map(|key| match &key.value {
            Value::Resource(Some(res)) => {
                let path = String::from_utf8_lossy(res.path.as_bytes()).into_owned();
                (!path.is_empty()).then_some((key.frame.unwrap_or(0), path))
            }
            _ => None,
        })
        .collect()
}

fn resource_at(keys: &[(u32, String)], frame: u32) -> Option<String> {
    keys.iter()
        .rev()
        .find(|&&(f, _)| f <= frame)
        .map(|(_, p)| p.clone())
}

fn int_at(track: Option<&Track>, frame: u32) -> Option<i32> {
    let track = track?;
    track
        .keys
        .iter()
        .rev()
        .find(|key| key.frame.unwrap_or(0) <= frame)
        .and_then(|key| match key.value {
            Value::Int(v) => Some(v),
            _ => None,
        })
}

fn bool_at(track: Option<&Track>, frame: u32) -> Option<bool> {
    let track = track?;
    track
        .keys
        .iter()
        .rev()
        .find(|key| key.frame.unwrap_or(0) <= frame)
        .and_then(|key| match key.value {
            Value::Bool(v) => Some(v),
            _ => None,
        })
}
