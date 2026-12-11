//! The sound tab drawn: the record's sounds listed with their rate, channels and length, the
//! chosen one's play, pause and stop buttons and its position's slider, and its waveform's
//! overview with the position marked.

use crate::edit::IoNotice;
use crate::export_io::{self, SoundFormat};
use crate::sound::{self, Clip, Sound, Status};
use crate::state::{Asked, State};
use crate::ui::Request;
use crate::ux::{ErrorBanner, Severity};
use ddon_export::sound::Pcm;
use eframe::egui::accesskit::Role;
use eframe::egui::{self, Color32, Key, Pos2, Sense, Stroke, Ui, Vec2, WidgetInfo};
use std::sync::{Arc, Weak};

/// Channel-mix mode used when playing multi-channel (`channels > 2`) audio through a stereo
/// output device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AudioMixMode {
    /// Folds all channels into a balanced stereo mix with peak normalization.
    #[default]
    StereoDownmix,
    /// Plays channels 1 and 2 (`c0`, `c1`) directly as stereo.
    Pair1_2,
    /// Plays channels 3 and 4 (`c2`, `c3`) directly as stereo.
    Pair3_4,
    /// Plays channels 5 and 6 (`c4`, `c5`) directly as stereo.
    Pair5_6,
}

impl AudioMixMode {
    /// Human-readable label shown in the sound player's mix selector.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::StereoDownmix => "All / Downmix",
            Self::Pair1_2 => "Ch 1-2",
            Self::Pair3_4 => "Ch 3-4",
            Self::Pair5_6 => "Ch 5-6",
        }
    }

    /// Whether selecting this mode makes sense for an audio stream with `channels` channels.
    #[must_use]
    pub const fn available_for(self, channels: u16) -> bool {
        match self {
            Self::StereoDownmix | Self::Pair1_2 => true,
            Self::Pair3_4 => channels >= 4,
            Self::Pair5_6 => channels >= 6,
        }
    }
}

/// Converts interleaved `samples` of `channels` channels into 2-channel interleaved stereo
/// according to `mode`.
///
/// Streams with `channels <= 2` are returned unchanged. For 6-channel streams in
/// [`AudioMixMode::StereoDownmix`], samples are interpreted in WAVE 5.1 channel order
/// `[FL, FR, FC, LFE, RL, RR]` and folded down with ITU-R BS.775 coefficients
/// (`L = (FL + FC/sqrt(2) + RL/sqrt(2)) * norm`, `R = (FR + FC/sqrt(2) + RR/sqrt(2)) * norm`,
/// `norm = 1 / (1 + 2 / sqrt(2))`); for any other `channels > 2`, even channels fold into left
/// and odd channels fold into right. Any output exceeding `1.0` amplitude is peak-normalized
/// across the buffer to prevent clipping.
#[must_use]
pub fn downmix_to_stereo(channels: u16, samples: &[f32], mode: AudioMixMode) -> Vec<f32> {
    const CENTER_OR_SURROUND: f32 = std::f32::consts::FRAC_1_SQRT_2;
    const SURROUND_NORM: f32 = 1.0 / (1.0 + 2.0 * std::f32::consts::FRAC_1_SQRT_2);

    if channels == 0 {
        return Vec::new();
    }
    if channels <= 2 {
        return samples.to_vec();
    }
    let ch = usize::from(channels);
    let frames = samples.len() / ch;
    let mut out = Vec::with_capacity(frames * 2);
    let mut peak = 0.0_f32;

    for frame in samples.chunks_exact(ch) {
        let (left, right) = match mode {
            AudioMixMode::StereoDownmix if ch == 6 => (
                (frame[0] + CENTER_OR_SURROUND * frame[2] + CENTER_OR_SURROUND * frame[4])
                    * SURROUND_NORM,
                (frame[1] + CENTER_OR_SURROUND * frame[2] + CENTER_OR_SURROUND * frame[5])
                    * SURROUND_NORM,
            ),
            AudioMixMode::StereoDownmix => {
                let mut l = 0.0_f32;
                let mut r = 0.0_f32;
                for (index, &sample) in frame.iter().enumerate() {
                    if index % 2 == 0 {
                        l += sample;
                    } else {
                        r += sample;
                    }
                }
                (l, r)
            }
            AudioMixMode::Pair1_2 => (
                frame.first().copied().unwrap_or(0.0),
                frame.get(1).copied().unwrap_or(0.0),
            ),
            AudioMixMode::Pair3_4 => (
                frame.get(2).copied().unwrap_or(0.0),
                frame.get(3).copied().unwrap_or(0.0),
            ),
            AudioMixMode::Pair5_6 => (
                frame.get(4).copied().unwrap_or(0.0),
                frame.get(5).copied().unwrap_or(0.0),
            ),
        };
        peak = peak.max(left.abs()).max(right.abs());
        out.push(left);
        out.push(right);
    }

    if peak > 1.0 {
        let scale = 1.0 / peak;
        for sample in &mut out {
            *sample *= scale;
        }
    }
    out
}

#[derive(Clone)]
struct MixedSoundCache {
    source: Weak<Sound>,
    mode: AudioMixMode,
    mixed: Arc<Sound>,
}

fn downmix_sound(sound: &Sound, mode: AudioMixMode) -> Sound {
    let raw: Vec<f32> = sound
        .pcm
        .samples
        .iter()
        .map(|&sample| f32::from(sample) / 32768.0)
        .collect();
    let stereo = downmix_to_stereo(sound.pcm.channels, &raw, mode);
    let samples = stereo
        .into_iter()
        .map(|sample| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "clamped within i16::MIN..=i16::MAX"
            )]
            let quantized = (sample * 32768.0)
                .round()
                .clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16;
            quantized
        })
        .collect();
    Sound {
        pcm: Pcm {
            encoding: sound.pcm.encoding,
            channels: 2,
            sample_rate: sound.pcm.sample_rate,
            samples,
        },
        waveform: sound.waveform.clone(),
        loop_range: sound.loop_range,
    }
}

fn mixed_sound(sound: &Arc<Sound>, mode: AudioMixMode, ui: &Ui) -> Arc<Sound> {
    if sound.pcm.channels <= 2 {
        return Arc::clone(sound);
    }
    let cache_id = egui::Id::unique("viewsound_mixed_sound");
    let cached = ui
        .ctx()
        .data(|data| data.get_temp::<MixedSoundCache>(cache_id));
    if let Some(entry) = cached
        && entry.mode == mode
        && entry
            .source
            .upgrade()
            .is_some_and(|s| Arc::ptr_eq(&s, sound))
    {
        return entry.mixed;
    }
    let mixed = Arc::new(downmix_sound(sound, mode));
    ui.ctx().data_mut(|data| {
        data.insert_temp(
            cache_id,
            MixedSoundCache {
                source: Arc::downgrade(sound),
                mode,
                mixed: Arc::clone(&mixed),
            },
        );
    });
    mixed
}

/// The sound tab.
pub(crate) fn tab(state: &mut State, request: &mut Option<Request>, ui: &mut Ui) {
    let Some(selected) = &state.selected else {
        ui.label("No record selected");
        return;
    };
    let class = selected.entry.class;
    if !sound::plays(class) {
        ui.label(format!(
            "No sound of {class}: it plays {}",
            sound::CLASSES.join(", ")
        ));
        return;
    }
    state.want_sounds();
    let clips: Arc<Vec<Clip>> = match &state.sounds {
        Asked::No | Asked::Building | Asked::Built(None) => {
            ui.spinner();
            return;
        }
        Asked::Built(Some(Err(why))) => {
            ErrorBanner::show(ui, Severity::Error, &format!("Refused: {why}"));
            return;
        }
        Asked::Built(Some(Ok(clips))) => Arc::clone(clips),
    };
    if clips.is_empty() {
        ui.label("No waves");
        return;
    }
    list(state, &clips, ui);
    let Some(clip) = clips.get(state.player.clip) else {
        return;
    };
    ui.separator();
    export_controls(state, class, &clips, clip, request, ui);
    ui.strong(&clip.name);
    match &clip.sound {
        Err(why) => {
            ErrorBanner::show(ui, Severity::Error, &format!("Refused: {why}"));
        }
        Ok(sound) => player(state, sound, ui),
    }
}

fn export_controls(
    state: &mut State,
    class: &str,
    clips: &[Clip],
    clip: &Clip,
    request: &mut Option<Request>,
    ui: &mut Ui,
) {
    let mut export = None;
    let mut import = None;
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(clip.sound.is_ok(), egui::Button::new("Export WAV..."))
            .clicked()
        {
            export = Some(export_io::export_sound_clip(clip, SoundFormat::Wav));
        }
        if ui
            .add_enabled(clip.sound.is_ok(), egui::Button::new("Export FLAC..."))
            .clicked()
        {
            export = Some(export_io::export_sound_clip(clip, SoundFormat::Flac));
        }
        if clips.len() > 1 {
            if ui.button("Export All WAV...").clicked() {
                export = Some(export_io::export_sound_clips(clips, SoundFormat::Wav));
            }
            if ui.button("Export All FLAC...").clicked() {
                export = Some(export_io::export_sound_clips(clips, SoundFormat::Flac));
            }
        }
        if (class == "rSoundSourceMSADPCM" || class == "rSoundSourceOggVorbis")
            && ui.button("Import WAV / FLAC / OGG...").clicked()
        {
            import = Some(export_io::prepare_sound_import(state));
        }
    });
    if let Some(result) = export {
        match result {
            Ok(payload) => *request = Some(Request::Export(payload)),
            Err(message) => {
                state.edits.last_io_notice = Some(IoNotice {
                    is_error: true,
                    message,
                });
            }
        }
    }
    if let Some(result) = import {
        match result {
            Ok(req) => *request = Some(Request::Import(req)),
            Err(message) => {
                state.edits.last_io_notice = Some(IoNotice {
                    is_error: true,
                    message,
                });
            }
        }
    }
}

/// The clips, each a row to choose with its rate, channels and length, or its refusal.
fn list(state: &mut State, clips: &[Clip], ui: &mut Ui) {
    ui.label(match clips.len() {
        1 => "1 sound".to_owned(),
        count => format!("{count} sounds"),
    });
    egui::ScrollArea::vertical()
        .max_height(ui.available_height() / 3.0)
        .show(ui, |ui| {
            for (at, clip) in clips.iter().enumerate() {
                let line = match &clip.sound {
                    Ok(sound) => format!("{}: {}", clip.name, sound.summary()),
                    Err(why) => format!("{}: refused: {why}", clip.name),
                };
                if ui.selectable_label(state.player.clip == at, line).clicked()
                    && state.player.clip != at
                {
                    state.player.choose(at);
                }
            }
        });
}

/// The chosen sound's buttons, position and waveform.
fn player(state: &mut State, sound: &Arc<Sound>, ui: &mut Ui) {
    if sound.pcm.channels > 2 && !state.audio_mix_mode.available_for(sound.pcm.channels) {
        state.audio_mix_mode = AudioMixMode::StereoDownmix;
    }
    let mut playback = mixed_sound(sound, state.audio_mix_mode, ui);
    state.player.tick(&playback);
    if !ui.ctx().text_edit_focused()
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Space))
    {
        if state.player.status == Status::Playing {
            state.player.pause(&playback);
        } else {
            state.player.play(&playback);
        }
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button("Play").clicked() {
            state.player.play(&playback);
        }
        if ui.button("Pause").clicked() {
            state.player.pause(&playback);
        }
        if ui.button("Stop").clicked() {
            state.player.stop();
        }
        ui.checkbox(&mut state.player.looping, "Loop");
        volume_controls(state, ui);
        let length = playback.seconds(playback.frames());
        let mut seconds = playback.seconds(state.player.position(&playback));
        let slider = egui::Slider::new(&mut seconds, 0.0..=length)
            .suffix(" s")
            .fixed_decimals(2)
            .text("Position");
        let moved = ui.add(slider);
        if moved.changed() {
            state.player.seek(&playback, playback.frame_at(seconds));
        }
        ui.label(match state.player.status {
            Status::Stopped => "Stopped",
            Status::Playing => "Playing",
            Status::Paused => "Paused",
        });
    });
    if sound.pcm.channels > 2 {
        mix_controls(state, sound, &mut playback, ui);
    }
    if let Some((start, end)) = playback.loop_range {
        ui.weak(format!(
            "Loop markers: {:.2} s .. {:.2} s (frames {start}..{end})",
            playback.seconds(start),
            playback.seconds(end)
        ));
    }
    if let Some(why) = &state.player.refused {
        ErrorBanner::show(ui, Severity::Warning, &format!("Not played: {why}"));
    }
    if state.player.status == Status::Playing {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
    }
    let at = state.player.position(&playback);
    if let Some(frame) = waveform(&playback, at, ui) {
        state.player.seek(&playback, frame);
    }
}

fn volume_controls(state: &mut State, ui: &mut Ui) {
    let mute_label = if state.player.muted { "Unmute" } else { "Mute" };
    if ui.button(mute_label).clicked() {
        let next = !state.player.muted;
        state.player.set_muted(next);
    }
    let mut vol_pct = state.player.volume * 100.0;
    if ui
        .add(
            egui::Slider::new(&mut vol_pct, 0.0..=100.0)
                .suffix("%")
                .max_decimals(0)
                .text("Volume"),
        )
        .changed()
    {
        state.player.set_volume(vol_pct / 100.0);
    }
}

fn mix_controls(state: &mut State, sound: &Arc<Sound>, playback: &mut Arc<Sound>, ui: &mut Ui) {
    let mut next_mode = state.audio_mix_mode;
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("Mix ({} ch):", sound.pcm.channels));
        for mode in [
            AudioMixMode::StereoDownmix,
            AudioMixMode::Pair1_2,
            AudioMixMode::Pair3_4,
            AudioMixMode::Pair5_6,
        ] {
            if mode.available_for(sound.pcm.channels) {
                ui.selectable_value(&mut next_mode, mode, mode.label());
            }
        }
    });
    if next_mode != state.audio_mix_mode {
        let pos = state.player.position(playback);
        let status = state.player.status;
        state.audio_mix_mode = next_mode;
        *playback = mixed_sound(sound, next_mode, ui);
        match status {
            Status::Playing => state.player.seek(playback, pos),
            Status::Paused => {
                state.player.stop();
                state.player.seek(playback, pos);
            }
            Status::Stopped => {}
        }
    }
}

/// The waveform's overview across the tab, the position `at` as a line; the frame a click
/// asks to move to.
fn waveform(sound: &Sound, at: usize, ui: &mut Ui) -> Option<usize> {
    let size = Vec2::new(
        ui.available_width(),
        ui.available_height().clamp(48.0, 160.0),
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, "Waveform"));
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::from_gray(24));
    let columns = sound.waveform.len();
    if columns == 0 || !rect.is_positive() {
        return None;
    }
    let middle = rect.center().y;
    let half = rect.height() / 2.0;
    let stroke = Stroke::new(1.0, Color32::from_rgb(110, 190, 250));
    for (column, [low, high]) in sound.waveform.iter().enumerate() {
        let x = rect.left() + rect.width() * (count(column) + 0.5) / count(columns);
        painter.line_segment(
            [
                Pos2::new(x, middle - high * half),
                Pos2::new(x, middle - low * half),
            ],
            stroke,
        );
    }
    let length = sound.seconds(sound.frames());
    if let Some((loop_start, loop_end)) = sound.loop_range {
        let sx = rect.left() + rect.width() * fraction(sound.seconds(loop_start), length);
        let ex = rect.left() + rect.width() * fraction(sound.seconds(loop_end), length);
        let span =
            egui::Rect::from_min_max(Pos2::new(sx, rect.top()), Pos2::new(ex, rect.bottom()));
        painter.rect_filled(span, 0.0, Color32::from_rgba_unmultiplied(60, 200, 120, 32));
        painter.line_segment(
            [Pos2::new(sx, rect.top()), Pos2::new(sx, rect.bottom())],
            Stroke::new(1.5, Color32::from_rgb(70, 220, 120)),
        );
        painter.line_segment(
            [Pos2::new(ex, rect.top()), Pos2::new(ex, rect.bottom())],
            Stroke::new(1.5, Color32::from_rgb(245, 185, 65)),
        );
    }
    let x = rect.left() + rect.width() * fraction(sound.seconds(at), length);
    painter.line_segment(
        [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
        Stroke::new(1.5, Color32::WHITE),
    );
    let pointer = response
        .interact_pointer_pos()
        .filter(|_| response.clicked())?;
    let along = f64::from((pointer.x - rect.left()) / rect.width());
    Some(sound.frame_at(along.clamp(0.0, 1.0) * length))
}

/// `part` of `whole`, from 0 to 1; 0 for an empty whole.
fn fraction(part: f64, whole: f64) -> f32 {
    if whole <= 0.0 {
        return 0.0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a fraction from 0 to 1, which an f32 holds near enough to draw"
    )]
    let fraction = (part / whole).clamp(0.0, 1.0) as f32;
    fraction
}

/// A waveform's column count or place as a float: at most [`sound::COLUMNS`], which 16 bits
/// hold.
fn count(value: usize) -> f32 {
    f32::from(u16::try_from(value).unwrap_or(u16::MAX))
}
