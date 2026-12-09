//! The sound tab drawn: the record's sounds listed with their rate, channels and length, the
//! chosen one's play, pause and stop buttons and its position's slider, and its waveform's
//! overview with the position marked.

use crate::edit::IoNotice;
use crate::export_io::{self, SoundFormat};
use crate::sound::{self, Clip, Sound, Status};
use crate::state::{Asked, State};
use crate::ui::Request;
use crate::ux::{ErrorBanner, Severity};
use eframe::egui::accesskit::Role;
use eframe::egui::{self, Color32, Key, Pos2, Sense, Stroke, Ui, Vec2, WidgetInfo};
use std::sync::Arc;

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
fn player(state: &mut State, sound: &Sound, ui: &mut Ui) {
    let player = &mut state.player;
    player.tick(sound);
    if !ui.ctx().text_edit_focused()
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Space))
    {
        if player.status == Status::Playing {
            player.pause(sound);
        } else {
            player.play(sound);
        }
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button("Play").clicked() {
            player.play(sound);
        }
        if ui.button("Pause").clicked() {
            player.pause(sound);
        }
        if ui.button("Stop").clicked() {
            player.stop();
        }
        ui.checkbox(&mut player.looping, "Loop");
        let mute_label = if player.muted { "Unmute" } else { "Mute" };
        if ui.button(mute_label).clicked() {
            let next = !player.muted;
            player.set_muted(next);
            if player.status == Status::Playing {
                let pos = player.position(sound);
                player.seek(sound, pos);
            }
        }
        let mut vol_pct = player.volume * 100.0;
        if ui
            .add(
                egui::Slider::new(&mut vol_pct, 0.0..=100.0)
                    .suffix("%")
                    .max_decimals(0)
                    .text("Volume"),
            )
            .changed()
        {
            player.set_volume(vol_pct / 100.0);
            if player.status == Status::Playing {
                let pos = player.position(sound);
                player.seek(sound, pos);
            }
        }
        let length = sound.seconds(sound.frames());
        let mut seconds = sound.seconds(player.position(sound));
        let slider = egui::Slider::new(&mut seconds, 0.0..=length)
            .suffix(" s")
            .fixed_decimals(2)
            .text("Position");
        let moved = ui.add(slider);
        if moved.changed() {
            player.seek(sound, sound.frame_at(seconds));
        }
        ui.label(match player.status {
            Status::Stopped => "Stopped",
            Status::Playing => "Playing",
            Status::Paused => "Paused",
        });
    });
    if let Some((start, end)) = sound.loop_range {
        ui.weak(format!(
            "Loop markers: {:.2} s .. {:.2} s (frames {start}..{end})",
            sound.seconds(start),
            sound.seconds(end)
        ));
    }
    if let Some(why) = &player.refused {
        ErrorBanner::show(ui, Severity::Warning, &format!("Not played: {why}"));
    }
    if player.status == Status::Playing {
        ui.ctx().request_repaint();
    }
    let at = player.position(sound);
    if let Some(frame) = waveform(sound, at, ui) {
        player.seek(sound, frame);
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
