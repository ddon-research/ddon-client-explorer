//! What the sound tab shows of a record and how it plays: a wave (rSoundSourceMSADPCM), a
//! stream (rSoundSourceOggVorbis) or a bank's waves (rSoundBank), each decoded to 16-bit PCM
//! through the library's decoders, with its waveform's overview; and the player, which plays
//! one of them through a [`Speaker`] the composition root opens on the audio device.

use crate::content::{Records, Selected};
use crate::state::LOOSE;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::index::Held;
use ddon_client::sound_bank::SoundBank;
use ddon_client::sound_source_ogg::OggVorbis;
use ddon_client::wave::Wave;
use ddon_export::sound::{self as decode, Pcm};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The classes the sound tab plays.
pub const CLASSES: [&str; 3] = [WAVE, STREAM, BANK];
/// A wave's class.
const WAVE: &str = "rSoundSourceMSADPCM";
/// A stream's class.
const STREAM: &str = "rSoundSourceOggVorbis";
/// A bank's class.
const BANK: &str = "rSoundBank";
/// The columns of a waveform's overview.
pub const COLUMNS: usize = 512;

/// Whether the sound tab plays the class `class`.
pub fn plays(class: &str) -> bool {
    CLASSES.contains(&class)
}

/// One sound decoded: its samples and its waveform's overview.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    /// The samples, interleaved.
    pub pcm: Pcm,
    /// The waveform: per column, the lowest and the highest sample of every channel, from -1
    /// to 1.
    pub waveform: Vec<[f32; 2]>,
}

impl Sound {
    /// `pcm` with its overview of [`COLUMNS`] columns.
    pub fn of(pcm: Pcm) -> Self {
        let waveform = overview(&pcm, COLUMNS);
        Self { pcm, waveform }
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

/// The sounds of the selected record: one for a wave or a stream, a bank's waves for a bank;
/// `None` for a class the tab does not play.
///
/// # Errors
///
/// The library's refusal of the record, with its reason; a bank's wave that does not decode
/// is listed with its own.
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
    Some(match class {
        BANK => bank(bytes, selected, records),
        _ => decoded(class, bytes).map(|sound| {
            vec![Clip {
                name,
                sound: Ok(sound),
            }]
        }),
    })
}

/// The sound of a wave's or a stream's file `bytes`.
fn decoded(class: &str, bytes: &[u8]) -> Result<Arc<Sound>, String> {
    let pcm = if class == STREAM {
        let stream = OggVorbis::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
        decode::decode_stream(&stream)
    } else {
        let wave = Wave::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
        decode::decode(&wave)
    }
    .map_err(|error| error.to_string())?;
    Ok(Arc::new(Sound::of(pcm)))
}

/// A bank's waves, each path once in the bank's order, each read where the index finds it
/// (in the bank's own archive first) and decoded.
fn bank(bytes: &[u8], selected: &Selected, records: &Records) -> Result<Vec<Clip>, String> {
    let bank = match SoundBank::read(bytes, Layout::Pc).map_err(|error| error.to_string())? {
        SoundBank::V4(bank) => bank,
        SoundBank::Unknown { version, .. } => {
            return Err(format!("a bank of version {version}, which has no layout"));
        }
    };
    let own = match selected.entry.held {
        Held::Record(_) if selected.archive != LOOSE => Some(selected.archive.as_str()),
        Held::Record(_) | Held::Loose(_) => None,
    };
    let mut seen = BTreeSet::new();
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

/// The sound of a bank element's wave at `path`, of the class `type_id`.
fn element_sound(
    path: &str,
    type_id: u32,
    own: Option<&str>,
    records: &Records,
) -> Result<Arc<Sound>, String> {
    let class = ddon_client::catalog::by_extension(&ddon_client::dti::extension_of(type_id))
        .map(|class| class.class)
        .ok_or_else(|| format!("no class of type id {type_id:#010x}"))?;
    if class != WAVE {
        return Err(format!("{class} is not a class the sound tab plays"));
    }
    let holder = records
        .index
        .resolve(path, type_id, own)
        .ok_or_else(|| "the client holds no such wave".to_owned())?;
    let bytes = records.read(holder)?;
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

/// The sound tab's player: which clip, where in it, and whether it plays.
#[derive(Default)]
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
    /// Why the last play did not play: no output, or the output's refusal.
    pub refused: Option<String>,
}

impl Player {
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
        let speaker = match &mut self.audio {
            Audio::Device(speaker) => speaker,
            Audio::Unavailable(why) => {
                self.refused = Some(why.clone());
                return;
            }
        };
        match self.status {
            Status::Playing => return,
            Status::Paused => speaker.resume(),
            Status::Stopped => {
                let from = if self.at >= sound.frames() {
                    0
                } else {
                    self.at
                };
                if let Err(why) = speaker.play(sound, from) {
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
        if let Audio::Device(speaker) = &mut self.audio {
            match speaker.play(sound, frame) {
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

    /// Takes in where the output stands: a sound played to its end stops there.
    pub fn tick(&mut self, sound: &Sound) {
        let ended = match &self.audio {
            Audio::Device(speaker) => speaker.ended(),
            Audio::Unavailable(_) => false,
        };
        if self.status == Status::Playing && (ended || self.position(sound) >= sound.frames()) {
            self.stop();
            self.at = sound.frames();
        }
    }
}
