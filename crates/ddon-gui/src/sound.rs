//! What the sound tab shows of a record and how it plays: a wave (`rSoundSourceMSADPCM`), a
//! stream (`rSoundSourceOggVorbis`), a bank's waves (`rSoundBank`), a sound request's banks
//! (`rSoundRequest`) or a stream request's streams (`rSoundStreamRequest`), each decoded to
//! 16-bit PCM through the library's decoders, with its waveform's overview; and the player,
//! which plays one of them through a [`Speaker`] the composition root opens on the audio device.

use crate::content::{Records, Selected};
use crate::state::LOOSE;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::ResourceKey;
use ddon_client::dti::class_of;
use ddon_client::index::Held;
use ddon_client::resolve::{Origin, Resolver};
use ddon_client::sound_bank::SoundBank;
use ddon_client::sound_request::SoundRequest;
use ddon_client::sound_source_ogg::OggVorbis;
use ddon_client::stream_request::SoundStreamRequest;
use ddon_client::wave::{Chunk, Wave};
use ddon_client::xfs::{SoundMotionSe, SoundSequenceSe};
use ddon_export::sound::{self as decode, Pcm};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The classes the sound tab plays.
pub const CLASSES: [&str; 7] = [
    WAVE,
    STREAM,
    BANK,
    REQUEST,
    STREAM_REQUEST,
    MOTION_SE,
    SEQUENCE_SE,
];
/// A wave's class.
const WAVE: &str = "rSoundSourceMSADPCM";
/// A stream's class.
const STREAM: &str = "rSoundSourceOggVorbis";
/// A bank's class.
const BANK: &str = "rSoundBank";
/// A sound request's class.
const REQUEST: &str = "rSoundRequest";
/// A stream request's class.
const STREAM_REQUEST: &str = "rSoundStreamRequest";
/// A motion sound-effect XFS class.
const MOTION_SE: &str = "rSoundMotionSe";
/// A sequence sound-effect XFS class.
const SEQUENCE_SE: &str = "rSoundSequenceSe";
/// `rSoundSourceOggVorbis`'s DTI id in `StreamInfo::mDTIID` (`rSoundStreamRequest.h`).
const OGG_VORBIS_DTI: u32 = 0x255d_51cd;
/// The columns of a waveform's overview.
pub const COLUMNS: usize = 512;

/// Whether the sound tab plays the class `class`.
pub fn plays(class: &str) -> bool {
    CLASSES.contains(&class)
}

/// One sound decoded: its samples, optional loop markers, and its waveform's overview.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    /// The samples, interleaved.
    pub pcm: Pcm,
    /// The waveform: per column, the lowest and the highest sample of every channel, from -1
    /// to 1.
    pub waveform: Vec<[f32; 2]>,
    /// Optional loop start/end frame range (`smpl` chunk or Vorbis loop tags).
    pub loop_range: Option<(usize, usize)>,
}

impl Sound {
    /// `pcm` with its overview of [`COLUMNS`] columns.
    pub fn of(pcm: Pcm) -> Self {
        let waveform = overview(&pcm, COLUMNS);
        Self {
            pcm,
            waveform,
            loop_range: None,
        }
    }

    /// `pcm` with explicit loop start and end frames.
    pub fn with_loop(pcm: Pcm, loop_range: Option<(usize, usize)>) -> Self {
        let mut sound = Self::of(pcm);
        let total = sound.frames();
        sound.loop_range = loop_range.and_then(|(start, end)| {
            let clamped_end = end.min(total);
            let clamped_start = start.min(clamped_end);
            (clamped_end > clamped_start).then_some((clamped_start, clamped_end))
        });
        sound
    }

    /// Returns a copy of this sound whose PCM samples are scaled by `gain` (`0.0..=1.0`).
    #[must_use]
    pub fn scaled(&self, gain: f32) -> Self {
        let clamped = gain.clamp(0.0, 1.0);
        let samples = self
            .pcm
            .samples
            .iter()
            .map(|&sample| {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "clamped within i16::MIN..=i16::MAX"
                )]
                let scaled = (f32::from(sample) * clamped)
                    .round()
                    .clamp(f32::from(i16::MIN), f32::from(i16::MAX))
                    as i16;
                scaled
            })
            .collect();
        Self {
            pcm: Pcm {
                samples,
                ..self.pcm.clone()
            },
            waveform: self.waveform.clone(),
            loop_range: self.loop_range,
        }
    }

    /// The frames: a sample of each channel.
    pub fn frames(&self) -> usize {
        self.pcm
            .samples
            .len()
            .checked_div(usize::from(self.pcm.channels))
            .unwrap_or(0)
    }

    /// The seconds the frame `frame` is from the start.
    pub fn seconds(&self, frame: usize) -> f64 {
        if self.pcm.sample_rate == 0 {
            return 0.0;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "a sound's frames are far below 2^52, which an f64 holds exactly"
        )]
        let frame = frame as f64;
        frame / f64::from(self.pcm.sample_rate)
    }

    /// The frame nearest `seconds` from the start, at most the end.
    pub fn frame_at(&self, seconds: f64) -> usize {
        let frame = (seconds.max(0.0) * f64::from(self.pcm.sample_rate)).round();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the frame is rounded and not negative; the cast saturates and the end \
                      bounds it"
        )]
        let frame = frame as usize;
        frame.min(self.frames())
    }

    /// The rate, channels and length as the tab lists them.
    pub fn summary(&self) -> String {
        let channels = match self.pcm.channels {
            1 => "1 channel".to_owned(),
            count => format!("{count} channels"),
        };
        format!(
            "{}, {} Hz, {channels}, {:.2} s",
            self.pcm.encoding,
            self.pcm.sample_rate,
            self.seconds(self.frames())
        )
    }
}

/// The waveform's overview of `pcm` in `columns` columns: the lowest and highest sample of
/// each column's frames over every channel, from -1 to 1; none for a sound without frames.
pub fn overview(pcm: &Pcm, columns: usize) -> Vec<[f32; 2]> {
    let channels = usize::from(pcm.channels).max(1);
    let frames = pcm.samples.len() / channels;
    if frames == 0 || columns == 0 {
        return Vec::new();
    }
    let columns = columns.min(frames);
    (0..columns)
        .map(|column| {
            let start = column * frames / columns;
            let end = ((column + 1) * frames / columns).max(start + 1);
            let samples = &pcm.samples[start * channels..end * channels];
            let low = samples.iter().copied().min().unwrap_or(0);
            let high = samples.iter().copied().max().unwrap_or(0);
            [level(low), level(high)]
        })
        .collect()
}

/// A sample from -1 to 1.
fn level(sample: i16) -> f32 {
    f32::from(sample) / 32768.0
}

/// One sound a record holds: its name and the sound, or why it does not decode.
#[derive(Debug, Clone)]
pub struct Clip {
    /// The sound's name: the record's, or a bank element's wave path.
    pub name: String,
    /// The sound decoded, or the library's refusal.
    pub sound: Result<Arc<Sound>, String>,
}

/// The sounds of the selected record: one for a wave or a stream, a bank's waves for a bank,
/// each bank's waves for a sound request, or each stream for a stream request; `None` for a
/// class the tab does not play.
///
/// # Errors
///
/// The library's refusal of the record, with its reason; a referenced bank, wave or stream that
/// does not resolve or decode is listed with its own.
pub fn of(selected: &Selected, records: &Records) -> Option<Result<Vec<Clip>, String>> {
    let class = selected.entry.class;
    if !plays(class) {
        return None;
    }
    let bytes = match &selected.bytes {
        Ok(bytes) => bytes.as_slice(),
        Err(why) => return Some(Err(why.clone())),
    };
    let name = selected.entry.name();
    let own = own_archive_of(selected);
    Some(decode_resource(class, &name, bytes, own, records))
}

/// Decodes `bytes` of sound resource `class` (with fallback clip `name` for single-stream
/// resources), resolving referenced banks/streams from `records` with `own` prioritized.
///
/// # Errors
///
/// Returns an explanation when `class` is unsupported or decoding fails.
pub fn decode_resource(
    class: &str,
    name: &str,
    bytes: &[u8],
    own: Option<&str>,
    records: &Records,
) -> Result<Vec<Clip>, String> {
    if !plays(class) {
        return Err(format!("{class} is not a playable sound class"));
    }
    match class {
        BANK => bank(bytes, own, records),
        REQUEST => sound_request(bytes, own, records),
        STREAM_REQUEST => stream_request(bytes, own, records),
        MOTION_SE | SEQUENCE_SE => sound_xfs(class, bytes, own, records),
        _ => decoded(class, bytes).map(|sound| {
            vec![Clip {
                name: name.to_owned(),
                sound: Ok(sound),
            }]
        }),
    }
}

/// The archive holding `selected`, or `None` when `selected` is a loose file.
#[must_use]
pub fn own_archive_of(selected: &Selected) -> Option<&str> {
    match selected.entry.held {
        Held::Record(_) if selected.archive != LOOSE => Some(selected.archive.as_str()),
        Held::Record(_) | Held::Loose(_) => None,
    }
}

/// A [`Resolver`] over `records` (native loose files first, then archives) with `own` prioritized.
fn resolver_for<'a>(records: &'a Records, own: Option<&'a str>) -> Resolver<'a> {
    let mut resolver = records.resolver();
    if let Some(archives) = &mut resolver.archives {
        archives.own = own;
    }
    resolver
}

/// The sound of a wave's or a stream's file `bytes`, including loop markers where present.
fn decoded(class: &str, bytes: &[u8]) -> Result<Arc<Sound>, String> {
    let (pcm, loop_range) = if class == STREAM {
        let stream = OggVorbis::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
        let loop_range = crate::handlers::ogg_loop_range(&stream.ogg());
        let pcm = decode::decode_stream(&stream).map_err(|error| error.to_string())?;
        (pcm, loop_range)
    } else {
        let wave = Wave::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
        let loop_range = wave.chunks.iter().find_map(|chunk| match chunk {
            Chunk::Sampler(s) => s.loops.first().and_then(|l| {
                let (a, b) = (usize::try_from(l.start).ok()?, usize::try_from(l.end).ok()?);
                (b > a).then_some((a, b))
            }),
            _ => None,
        });
        let pcm = decode::decode(&wave).map_err(|error| error.to_string())?;
        (pcm, loop_range)
    };
    Ok(Arc::new(Sound::with_loop(pcm, loop_range)))
}

/// A bank's waves, each path once in the bank's order, each resolved through [`Resolver`]
/// (loose native roots first, then `own`, then indexed archives) and decoded.
fn bank(bytes: &[u8], own: Option<&str>, records: &Records) -> Result<Vec<Clip>, String> {
    let mut seen = BTreeSet::new();
    bank_clips(bytes, own, records, &mut seen)
}

/// Collects decoded clips for one bank, skipping wave `(path, dti_id)` pairs already in `seen`.
fn bank_clips(
    bytes: &[u8],
    own: Option<&str>,
    records: &Records,
    seen: &mut BTreeSet<(String, u32)>,
) -> Result<Vec<Clip>, String> {
    let bank = match SoundBank::read(bytes, Layout::Pc).map_err(|error| error.to_string())? {
        SoundBank::V4(bank) => bank,
        SoundBank::Unknown { version, .. } => {
            return Err(format!("a bank of version {version}, which has no layout"));
        }
    };
    let mut clips = Vec::new();
    for element in &bank.elements {
        let path = String::from_utf8_lossy(element.path.as_bytes()).into_owned();
        if path.is_empty() || !seen.insert((path.clone(), element.dti_id)) {
            continue;
        }
        let sound = element_sound(&path, element.dti_id, own, records);
        clips.push(Clip { name: path, sound });
    }
    Ok(clips)
}

/// A sound request's referenced banks resolved through [`Resolver`], yielding each bank's waves.
fn sound_request(bytes: &[u8], own: Option<&str>, records: &Records) -> Result<Vec<Clip>, String> {
    let request = match SoundRequest::read(bytes, Layout::Pc).map_err(|error| error.to_string())? {
        SoundRequest::V3(request) => request,
        SoundRequest::Unknown { version, .. } => {
            return Err(format!(
                "a sound request of version {version}, which has no layout"
            ));
        }
    };
    let resolver = resolver_for(records, own);
    let mut seen_banks = BTreeSet::new();
    let mut seen_waves = BTreeSet::new();
    let mut clips = Vec::new();
    for path in &request.bank_paths {
        let path = String::from_utf8_lossy(path.as_bytes()).into_owned();
        if path.is_empty() || !seen_banks.insert(path.clone()) {
            continue;
        }
        let Some(key) = ResourceKey::of_class(BANK, &path) else {
            clips.push(Clip {
                name: path,
                sound: Err(format!("no class {BANK}")),
            });
            continue;
        };
        let lookup = resolver.lookup(&key);
        let bank_own = match &lookup.origin {
            Some(Origin::OwnArchive { archive, .. } | Origin::Indexed { archive, .. }) => {
                Some(archive.as_str())
            }
            _ => own,
        };
        let bank_bytes = match (&lookup.origin, lookup.bytes) {
            (_, Ok(bytes)) => bytes,
            (Some(Origin::Absent { .. }) | None, Err(_)) => {
                clips.push(Clip {
                    name: path,
                    sound: Err("the client holds no such bank".to_owned()),
                });
                continue;
            }
            (_, Err(why)) => {
                clips.push(Clip {
                    name: path,
                    sound: Err(why),
                });
                continue;
            }
        };
        match bank_clips(&bank_bytes, bank_own, records, &mut seen_waves) {
            Ok(more) => clips.extend(more),
            Err(why) => clips.push(Clip {
                name: path,
                sound: Err(why),
            }),
        }
    }
    Ok(clips)
}

/// A stream request's referenced streams resolved through [`Resolver`] (including loose native
/// roots) and decoded.
fn stream_request(bytes: &[u8], own: Option<&str>, records: &Records) -> Result<Vec<Clip>, String> {
    let request =
        match SoundStreamRequest::read(bytes, Layout::Pc).map_err(|error| error.to_string())? {
            SoundStreamRequest::V2(request) => request,
            SoundStreamRequest::Unknown { version, .. } => {
                return Err(format!(
                    "a stream request of version {version}, which has no layout"
                ));
            }
        };
    let mut seen = BTreeSet::new();
    let mut clips = Vec::new();
    for stream in &request.streams {
        let Some(path) = &stream.path else {
            continue;
        };
        let path = String::from_utf8_lossy(path.as_bytes()).into_owned();
        let type_id = if stream.format.dti_id != 0 {
            stream.format.dti_id
        } else {
            OGG_VORBIS_DTI
        };
        if path.is_empty() || !seen.insert((path.clone(), type_id)) {
            continue;
        }
        let sound = element_sound(&path, type_id, own, records);
        clips.push(Clip { name: path, sound });
    }
    Ok(clips)
}

/// Resolves banks, requests, or waves referenced by an `rSoundMotionSe` (`.mser`) or
/// `rSoundSequenceSe` (`.ssqr`) XFS graph.
fn sound_xfs(
    class: &str,
    bytes: &[u8],
    own: Option<&str>,
    records: &Records,
) -> Result<Vec<Clip>, String> {
    let val = if class == MOTION_SE {
        let parsed = SoundMotionSe::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
        serde_json::to_value(&parsed).map_err(|error| error.to_string())?
    } else {
        let parsed = SoundSequenceSe::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
        serde_json::to_value(&parsed).map_err(|error| error.to_string())?
    };
    let mut paths = BTreeSet::new();
    crate::handlers::collect_xfs_sound_paths(&val, &mut paths);
    let resolver = resolver_for(records, own);
    let mut seen_waves = BTreeSet::new();
    let mut clips = Vec::new();
    for raw in paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let stem = trimmed
            .rsplit_once('.')
            .map_or(trimmed, |(before, _)| before)
            .replace('/', "\\");
        if let Some(key) = ResourceKey::of_class(BANK, &stem) {
            let lookup = resolver.lookup(&key);
            if let Ok(bank_bytes) = lookup.bytes {
                let bank_own = match &lookup.origin {
                    Some(Origin::OwnArchive { archive, .. } | Origin::Indexed { archive, .. }) => {
                        Some(archive.as_str())
                    }
                    _ => own,
                };
                match bank_clips(&bank_bytes, bank_own, records, &mut seen_waves) {
                    Ok(more) => clips.extend(more),
                    Err(why) => clips.push(Clip {
                        name: stem,
                        sound: Err(why),
                    }),
                }
                continue;
            }
        }
        if let Some(key) = ResourceKey::of_class(REQUEST, &stem)
            && let Ok(req_bytes) = resolver.lookup(&key).bytes
        {
            if let Ok(more) = sound_request(&req_bytes, own, records) {
                clips.extend(more);
            }
            continue;
        }
        if let Some(key) = ResourceKey::of_class(WAVE, &stem)
            && let Ok(wave_bytes) = resolver.lookup(&key).bytes
            && seen_waves.insert((stem.clone(), 0))
        {
            clips.push(Clip {
                name: stem,
                sound: decoded(WAVE, &wave_bytes),
            });
        }
    }
    Ok(clips)
}
/// resolved through [`Resolver`] (loose native roots first, then `own`, then indexed archives).
fn element_sound(
    path: &str,
    type_id: u32,
    own: Option<&str>,
    records: &Records,
) -> Result<Arc<Sound>, String> {
    let (class, key) = if type_id == OGG_VORBIS_DTI {
        (
            STREAM,
            ResourceKey::File(format!(
                "{}.{}",
                path.replace('\\', "/"),
                OggVorbis::EXTENSION
            )),
        )
    } else {
        let class = class_of(type_id)
            .map(|class| class.name)
            .ok_or_else(|| format!("no class of type id {type_id:#010x}"))?;
        if class != WAVE && class != STREAM {
            return Err(format!("{class} is not a class the sound tab plays"));
        }
        (
            class,
            ResourceKey::Path {
                type_id,
                path: path.to_owned(),
            },
        )
    };
    let resolver = resolver_for(records, own);
    let lookup = resolver.lookup(&key);
    let bytes = match (&lookup.origin, lookup.bytes) {
        (_, Ok(bytes)) => bytes,
        (Some(Origin::Absent { .. }) | None, Err(_)) => {
            let noun = if class == STREAM { "stream" } else { "wave" };
            return Err(format!("the client holds no such {noun}"));
        }
        (_, Err(why)) => return Err(why),
    };
    decoded(class, &bytes)
}

/// The audio output a [`Player`] plays through: the composition root's device, a fake in a
/// test.
pub trait Speaker {
    /// Plays `sound` from the frame `from`, in place of what it played.
    ///
    /// # Errors
    ///
    /// Why the output does not take the sound.
    fn play(&mut self, sound: &Sound, from: usize) -> Result<(), String>;
    /// Pauses what plays.
    fn pause(&mut self);
    /// Plays on from where it paused.
    fn resume(&mut self);
    /// Stops what plays.
    fn stop(&mut self);
    /// The frames played since the last [`Speaker::play`], pauses left out.
    fn played(&self) -> usize;
    /// Whether the output played what it was given to its end (a device may report its
    /// position a buffer short of it).
    fn ended(&self) -> bool;
    /// Sets playback volume (`0.0` = silent, `1.0` = unity). Devices that do not support live
    /// gain adjustment keep the default no-op while [`Player`] scales samples as needed.
    fn set_volume(&mut self, _volume: f32) {}
}

/// Whether there is an audio output to play through.
pub enum Audio {
    /// The output.
    Device(Box<dyn Speaker>),
    /// None, and why.
    Unavailable(String),
}

impl Default for Audio {
    fn default() -> Self {
        Self::Unavailable("the window opened no audio device".to_owned())
    }
}

/// Where the player stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    /// Nothing plays.
    #[default]
    Stopped,
    /// The sound plays.
    Playing,
    /// The sound is paused.
    Paused,
}

/// The sound tab's player: which clip, where in it, volume/mute/loop settings, and whether it
/// plays.
pub struct Player {
    audio: Audio,
    /// The clip chosen, by its place in the record's clips.
    pub clip: usize,
    /// Whether it plays.
    pub status: Status,
    /// The frame the output started at, while it plays.
    from: usize,
    /// The frame it stands at, while it does not play.
    at: usize,
    /// Playback gain in `0.0..=1.0`.
    pub volume: f32,
    /// Whether playback is muted.
    pub muted: bool,
    /// Whether playback loops (between loop markers when present, or over the full clip).
    pub looping: bool,
    /// Why the last play did not play: no output, or the output's refusal.
    pub refused: Option<String>,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            audio: Audio::default(),
            clip: 0,
            status: Status::Stopped,
            from: 0,
            at: 0,
            volume: 1.0,
            muted: false,
            looping: false,
            refused: None,
        }
    }
}

impl Player {
    /// Effective playback gain (`0.0` when muted, otherwise `volume` clamped to `0.0..=1.0`).
    #[must_use]
    pub fn effective_volume(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            self.volume.clamp(0.0, 1.0)
        }
    }

    /// Sets playback volume in `0.0..=1.0` and notifies the audio device.
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        let gain = self.effective_volume();
        if let Audio::Device(speaker) = &mut self.audio {
            speaker.set_volume(gain);
        }
    }

    /// Sets mute state and notifies the audio device.
    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        let gain = self.effective_volume();
        if let Audio::Device(speaker) = &mut self.audio {
            speaker.set_volume(gain);
        }
    }

    /// Plays through `audio` from now on, what played stopped.
    pub fn set_audio(&mut self, audio: Audio) {
        self.stop();
        self.audio = audio;
    }

    /// Chooses the clip `clip`, stopped at its start.
    pub fn choose(&mut self, clip: usize) {
        self.stop();
        self.clip = clip;
        self.refused = None;
    }

    /// Plays `sound` from where the player stands; a paused sound plays on.
    pub fn play(&mut self, sound: &Sound) {
        let gain = self.effective_volume();
        let speaker = match &mut self.audio {
            Audio::Device(speaker) => speaker,
            Audio::Unavailable(why) => {
                self.refused = Some(why.clone());
                return;
            }
        };
        speaker.set_volume(gain);
        match self.status {
            Status::Playing => return,
            Status::Paused => speaker.resume(),
            Status::Stopped => {
                let from = if self.at >= sound.frames() {
                    0
                } else {
                    self.at
                };
                let play_res = if (gain - 1.0).abs() > 1.0e-3 {
                    let scaled = sound.scaled(gain);
                    speaker.play(&scaled, from)
                } else {
                    speaker.play(sound, from)
                };
                if let Err(why) = play_res {
                    self.refused = Some(why);
                    return;
                }
                self.from = from;
            }
        }
        self.refused = None;
        self.status = Status::Playing;
    }

    /// Pauses `sound` where it plays.
    pub fn pause(&mut self, sound: &Sound) {
        if self.status != Status::Playing {
            return;
        }
        self.at = self.position(sound);
        if let Audio::Device(speaker) = &mut self.audio {
            speaker.pause();
        }
        self.status = Status::Paused;
    }

    /// Stops, back at the start.
    pub fn stop(&mut self) {
        if self.status != Status::Stopped
            && let Audio::Device(speaker) = &mut self.audio
        {
            speaker.stop();
        }
        self.status = Status::Stopped;
        self.from = 0;
        self.at = 0;
    }

    /// Moves to the frame `frame` of `sound`, at most its end; a playing sound plays on from
    /// there, and one moved to its end stops there.
    pub fn seek(&mut self, sound: &Sound, frame: usize) {
        let frame = frame.min(sound.frames());
        if self.status != Status::Playing {
            self.at = frame;
            return;
        }
        if frame >= sound.frames() {
            self.stop();
            self.at = frame;
            return;
        }
        let gain = self.effective_volume();
        if let Audio::Device(speaker) = &mut self.audio {
            speaker.set_volume(gain);
            let play_res = if (gain - 1.0).abs() > 1.0e-3 {
                let scaled = sound.scaled(gain);
                speaker.play(&scaled, frame)
            } else {
                speaker.play(sound, frame)
            };
            match play_res {
                Ok(()) => self.from = frame,
                Err(why) => {
                    self.refused = Some(why);
                    self.stop();
                    self.at = frame;
                }
            }
        }
    }

    /// The frame of `sound` the player stands at.
    pub fn position(&self, sound: &Sound) -> usize {
        match (&self.status, &self.audio) {
            (Status::Playing, Audio::Device(speaker)) => self
                .from
                .saturating_add(speaker.played())
                .min(sound.frames()),
            (Status::Playing | Status::Paused | Status::Stopped, _) => self.at,
        }
    }

    /// Takes in where the output stands: loops between loop markers (or full clip) when
    /// [`Self::looping`] is enabled, otherwise stops at the end.
    pub fn tick(&mut self, sound: &Sound) {
        let ended = match &self.audio {
            Audio::Device(speaker) => speaker.ended(),
            Audio::Unavailable(_) => false,
        };
        if self.status != Status::Playing {
            return;
        }
        let pos = self.position(sound);
        if self.looping {
            let (loop_start, loop_end) = sound.loop_range.unwrap_or((0, sound.frames()));
            if loop_end > loop_start && (ended || pos >= loop_end) {
                self.seek(sound, loop_start);
                return;
            }
        }
        if ended || pos >= sound.frames() {
            self.stop();
            self.at = sound.frames();
        }
    }
}
