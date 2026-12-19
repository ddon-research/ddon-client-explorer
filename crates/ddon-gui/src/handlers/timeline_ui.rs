//! Egui timeline scrubber, track hierarchy, keyframe diamond canvas, cue ruler, and live
//! sampled readout panel for `rScheduler` (`.sdl`) files.

use super::event_3d::{Event3dPlayer, paint_event_3d_preview};
use super::timeline::{TimelineState, effective_max_of};
use crate::content::{Records, Selected};
use crate::sound::Player;
use crate::state::State;
use crate::tree::Tree;
use crate::ux::{ErrorBanner, Severity};
use ddon_client::pose::FRAMES_PER_SECOND;
use ddon_client::scheduler::TrackType;
use ddon_export::convo_graph::{
    KeyframeMode, TimelineCue, TimelineCueKind, TimelinePreview, TimelineSample, TimelineTrack,
};
use eframe::egui::accesskit::Role;
use eframe::egui::{
    self, Color32, Pos2, Rect, ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2, WidgetInfo,
};
use std::collections::BTreeMap;

const TRACK_ROW_HEIGHT: f32 = 22.0;
const LABEL_COL_WIDTH: f32 = 240.0;

/// Renders the `rScheduler` timeline inspector in `Pane::Inspector`.
pub fn tab(state: &mut State, tl: &mut TimelineState, ui: &mut Ui) {
    let mut player = Event3dPlayer::default();
    tab_with_3d(state, tl, &mut player, ui);
}

/// Renders the `rScheduler` timeline inspector with the persistent 3D cutscene preview player.
pub fn tab_with_3d(
    state: &mut State,
    tl: &mut TimelineState,
    event_3d: &mut Event3dPlayer,
    ui: &mut Ui,
) {
    let Some(selected) = state.selected.clone() else {
        ui.label("No record selected");
        return;
    };
    let layout = state.client_build().layout();
    tl.ensure(&selected, state.records.as_ref(), &state.tree, layout);

    let dt = ui.input(|input| input.stable_dt);
    tl.advance(
        dt,
        state.records.as_ref(),
        Some(&selected),
        &mut state.player,
    );
    if tl.playing {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
    }

    let preview = match &tl.parsed {
        None => return drop(ui.spinner()),
        Some(Err(why)) => {
            ErrorBanner::show(ui, Severity::Error, &format!("Timeline refused: {why}"));
            return;
        }
        Some(Ok(preview)) => preview.clone(),
    };

    draw_header(&selected, &preview, ui);
    draw_transport(
        tl,
        &preview,
        state.records.as_ref(),
        Some(&selected),
        &mut state.player,
        ui,
    );
    if let Some(status) = &tl.audio_status {
        ui.weak(status);
    }
    ui.separator();

    let avail = ui.available_size();
    let canvas_height = (avail.y * 0.45).clamp(160.0, 260.0);
    draw_timeline_tracks(
        tl,
        &preview,
        canvas_height,
        state.records.as_ref(),
        Some(&selected),
        &mut state.player,
        ui,
    );
    ui.separator();
    let sample = preview.sample(tl.frame);
    draw_sampled_readout(
        tl,
        &preview,
        &sample,
        state.records.as_ref(),
        Some(&selected),
        &state.tree,
        &mut state.player,
        ui,
    );
    ui.separator();
    paint_event_3d_preview(
        event_3d,
        tl,
        &preview,
        state.records.as_ref(),
        Some(&selected),
        &mut state.player,
        ui,
    );
}

fn draw_header(selected: &Selected, preview: &TimelinePreview, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("rScheduler Timeline: {}", selected.entry.name()));
        ui.separator();
        ui.label(format!(
            "frame_max={} ({:.2}s @ {} fps)",
            preview.frame_max,
            f64::from(preview.frame_max) / f64::from(FRAMES_PER_SECOND),
            FRAMES_PER_SECOND
        ));
        ui.separator();
        ui.label(format!("{} tracks", preview.tracks.len()));
        ui.separator();
        ui.label(format!("{} cues", preview.cues.len()));
        ui.separator();
        ui.weak(format!("crc 0x{:08x}", preview.crc));
    });
}

fn draw_transport(
    tl: &mut TimelineState,
    preview: &TimelinePreview,
    records: Option<&Records>,
    selected: Option<&Selected>,
    player: &mut Player,
    ui: &mut Ui,
) {
    let max_frame = effective_max_of(preview);
    ui.horizontal_wrapped(|ui| {
        let play_label = if tl.playing { "Pause" } else { "Play" };
        if ui
            .button(play_label)
            .on_hover_text("Play or pause timeline playback")
            .clicked()
        {
            tl.toggle_play(records, selected, player);
        }
        if ui.button("Step Back").clicked() {
            tl.step_back(records, selected, player);
        }
        if ui.button("Step Forward").clicked() {
            tl.step_forward(records, selected, player);
        }
        if ui.button("Stop").clicked() {
            tl.stop(player);
        }
        ui.checkbox(&mut tl.looping, "Loop");

        let mut scrub = tl.frame.min(max_frame);
        let slider = ui.add(
            egui::Slider::new(&mut scrub, 0..=max_frame)
                .text("Frame")
                .integer(),
        );
        if slider.changed() {
            tl.playing = false;
            tl.jump_to_frame(scrub, records, selected, player);
        }
        ui.monospace(format!(
            "{} / {} ({})",
            tl.frame,
            preview.frame_max,
            format_frame_timestamp(tl.frame)
        ));
    });

    ui.horizontal_wrapped(|ui| {
        ui.label("Tracks");
        ui.add(TextEdit::singleline(&mut tl.track_filter).desired_width(180.0))
            .accessible_name("Filter tracks");
        if !tl.track_filter.is_empty() && ui.small_button("Clear").clicked() {
            tl.track_filter.clear();
        }
        if !tl.telop_gmds.is_empty() || tl.fallback_gmd.is_some() {
            ui.weak("Subtitles: .gmd linked");
        }
        if !tl.archive_audio.is_empty() {
            ui.weak(format!("Archive audio: {}", tl.archive_audio.len()));
        }
    });
}

fn draw_timeline_tracks(
    tl: &mut TimelineState,
    preview: &TimelinePreview,
    max_height: f32,
    records: Option<&Records>,
    selected: Option<&Selected>,
    player: &mut Player,
    ui: &mut Ui,
) {
    let max_frame = effective_max_of(preview);
    let cue_map = build_track_cue_map(&preview.cues);
    let visible = filtered_track_indices(preview, &tl.track_filter);
    let mut next_frame: Option<u32> = None;

    draw_cue_ruler(tl.frame, max_frame, &preview.cues, &mut next_frame, ui);

    ScrollArea::vertical()
        .id_salt("scheduler_tracks_scroll")
        .max_height(max_height)
        .auto_shrink([false, false])
        .show_rows(ui, TRACK_ROW_HEIGHT, visible.len(), |ui, range| {
            for &track_idx in &visible[range] {
                let Some(track) = preview.tracks.get(track_idx) else {
                    continue;
                };
                draw_track_row(
                    tl,
                    track,
                    max_frame,
                    cue_map.get(&track.index).map(Vec::as_slice),
                    &mut next_frame,
                    ui,
                );
            }
        });

    if let Some(frame) = next_frame {
        tl.playing = false;
        tl.jump_to_frame(frame, records, selected, player);
    }
}

fn draw_cue_ruler(
    current_frame: u32,
    max_frame: u32,
    cues: &[TimelineCue],
    next_frame: &mut Option<u32>,
    ui: &mut Ui,
) {
    ui.horizontal(|ui| {
        ui.allocate_ui(Vec2::new(LABEL_COL_WIDTH, TRACK_ROW_HEIGHT), |ui| {
            ui.strong("Cue Markers");
        });
        let lane_w = ui.available_width().max(120.0);
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(lane_w, TRACK_ROW_HEIGHT), Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(Role::Slider, true, "Cue Ruler"));
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 2.0, Color32::from_gray(26));

        for frac in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
            let x = rect.left() + rect.width() * frac;
            painter.line_segment(
                [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                Stroke::new(1.0, Color32::from_gray(48)),
            );
        }

        let mut hovered_cue: Option<&TimelineCue> = None;
        let pointer = ui.input(|i| i.pointer.hover_pos());
        for cue in cues {
            let x = frame_x(rect, cue.frame, max_frame);
            let center = Pos2::new(x, rect.center().y);
            draw_diamond(&painter, center, 5.5, cue_color(cue.kind), Color32::BLACK);
            if let Some(pos) = pointer
                && pos.distance(center) <= 7.0
            {
                hovered_cue = Some(cue);
            }
        }

        let head_x = frame_x(rect, current_frame, max_frame);
        painter.line_segment(
            [
                Pos2::new(head_x, rect.top()),
                Pos2::new(head_x, rect.bottom()),
            ],
            Stroke::new(2.0, Color32::from_rgb(255, 90, 90)),
        );

        let clicked = response.clicked();
        let dragged = response.dragged();
        let interact_pos = response.interact_pointer_pos();
        if let Some(cue) = hovered_cue {
            if clicked {
                *next_frame = Some(cue.frame);
            }
            response.on_hover_text(format!(
                "[{}] frame {}: {} ({})",
                cue_kind_label(cue.kind),
                cue.frame,
                cue.label,
                cue.unit_name
            ));
        } else if (clicked || dragged)
            && let Some(pos) = interact_pos
        {
            *next_frame = Some(x_to_frame(rect, pos.x, max_frame));
        }
    });
}

fn draw_track_row(
    tl: &mut TimelineState,
    track: &TimelineTrack,
    max_frame: u32,
    cues: Option<&[TimelineCue]>,
    next_frame: &mut Option<u32>,
    ui: &mut Ui,
) {
    let is_selected = tl.selected_track == Some(track.index);
    ui.horizontal(|ui| {
        ui.allocate_ui(Vec2::new(LABEL_COL_WIDTH, TRACK_ROW_HEIGHT), |ui| {
            let indent = f32::from(u16::try_from(track.depth.min(8)).unwrap_or(8)) * 12.0;
            ui.add_space(indent);
            let tag = track_kind_tag(track.track_type);
            let label = match &track.class_name {
                Some(cls) => format!("[{tag}] {} ({cls})", track.name),
                None => format!("[{tag}] {}", track.name),
            };
            if ui.selectable_label(is_selected, label).clicked() {
                tl.selected_track = Some(track.index);
            }
        });

        let lane_w = ui.available_width().max(120.0);
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(lane_w, TRACK_ROW_HEIGHT), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        let bg = if is_selected {
            Color32::from_rgb(38, 46, 62)
        } else if track.index.is_multiple_of(2) {
            Color32::from_gray(22)
        } else {
            Color32::from_gray(28)
        };
        painter.rect_filled(rect, 0.0, bg);

        for kf in &track.keyframes {
            let x = frame_x(rect, kf.frame, max_frame);
            let center = Pos2::new(x, rect.center().y);
            let cue_kind = cues
                .and_then(|list| list.iter().find(|c| c.frame == kf.frame))
                .map(|c| c.kind);
            let fill = cue_kind.map_or_else(|| keyframe_color(kf.mode), cue_color);
            draw_diamond(&painter, center, 4.5, fill, Color32::from_gray(16));
        }

        let head_x = frame_x(rect, tl.frame, max_frame);
        painter.line_segment(
            [
                Pos2::new(head_x, rect.top()),
                Pos2::new(head_x, rect.bottom()),
            ],
            Stroke::new(1.5, Color32::from_rgb(255, 90, 90)),
        );

        if (response.clicked() || response.dragged())
            && let Some(pos) = response.interact_pointer_pos()
        {
            tl.selected_track = Some(track.index);
            *next_frame = Some(x_to_frame(rect, pos.x, max_frame));
        }
    });
}

#[expect(
    clippy::too_many_arguments,
    reason = "sampled readout coordinates timeline state, preview, tree, and audio player"
)]
fn draw_sampled_readout(
    tl: &mut TimelineState,
    preview: &TimelinePreview,
    sample: &TimelineSample,
    records: Option<&Records>,
    selected: Option<&Selected>,
    tree: &Tree,
    player: &mut Player,
    ui: &mut Ui,
) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("Sampled Frame {}", sample.frame));
        if !sample.in_bounds {
            ui.colored_label(
                Color32::from_rgb(240, 180, 70),
                format!("(clamped to {})", sample.clamped_frame),
            );
        }
        ui.separator();
        ui.label(format!("{} active units", sample.active_units.len()));
        ui.separator();
        ui.label(format!("{} active tracks", sample.active_tracks.len()));
    });

    if let Some(sub) = tl.resolve_subtitle(preview, sample) {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("Subtitle ({}):", sub.unit_name));
                ui.label(&sub.display);
            });
        });
    }

    draw_cues_panel(tl, preview, sample, records, selected, tree, player, ui);
    draw_active_tracks_panel(tl, sample, ui);
}

#[expect(
    clippy::too_many_arguments,
    reason = "cue panel triggers frame jumps and audio playback"
)]
fn draw_cues_panel(
    tl: &mut TimelineState,
    preview: &TimelinePreview,
    sample: &TimelineSample,
    records: Option<&Records>,
    selected: Option<&Selected>,
    tree: &Tree,
    player: &mut Player,
    ui: &mut Ui,
) {
    let mut jump_to: Option<u32> = None;
    let mut play_cue_target: Option<TimelineCue> = None;
    let mut play_archive_target: Option<super::timeline::ArchiveAudioRef> = None;

    if !sample.triggered_cues.is_empty() {
        ui.strong("Triggered Cues at Frame:");
        for cue in &sample.triggered_cues {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    cue_color(cue.kind),
                    format!("[{}]", cue_kind_label(cue.kind)),
                );
                ui.label(format!(
                    "{}.{}: {}",
                    cue.unit_name, cue.property_name, cue.label
                ));
                if cue.kind == TimelineCueKind::Sound
                    && cue.resource_path.is_some()
                    && ui.small_button("Play Cue").clicked()
                {
                    play_cue_target = Some(cue.clone());
                }
            });
        }
    }

    if !preview.cues.is_empty() {
        egui::CollapsingHeader::new(format!("All Timeline Cues ({})", preview.cues.len()))
            .id_salt("timeline_all_cues")
            .default_open(true)
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("timeline_cues_scroll")
                    .max_height(110.0)
                    .show(ui, |ui| {
                        for cue in &preview.cues {
                            ui.horizontal_wrapped(|ui| {
                                if ui.small_button(format!("f{}", cue.frame)).clicked() {
                                    jump_to = Some(cue.frame);
                                }
                                ui.colored_label(
                                    cue_color(cue.kind),
                                    format!("[{}]", cue_kind_label(cue.kind)),
                                );
                                ui.label(format!("{}: {}", cue.unit_name, cue.label));
                                if cue.kind == TimelineCueKind::Sound
                                    && cue.resource_path.is_some()
                                    && ui.small_button("Play Cue").clicked()
                                {
                                    play_cue_target = Some(cue.clone());
                                }
                            });
                        }
                    });
            });
    }

    if !tl.archive_audio.is_empty() {
        egui::CollapsingHeader::new(format!("Event Archive Audio ({})", tl.archive_audio.len()))
            .id_salt("timeline_archive_audio")
            .show(ui, |ui| {
                for item in &tl.archive_audio {
                    ui.horizontal_wrapped(|ui| {
                        ui.monospace(format!("[{}] {}", item.class, item.path));
                        if ui.small_button("Play Audio").clicked() {
                            play_archive_target = Some(item.clone());
                        }
                    });
                }
            });
    }

    if let Some(frame) = jump_to {
        tl.playing = false;
        tl.jump_to_frame(frame, records, selected, player);
    }
    if let Some(cue) = play_cue_target {
        tl.play_cue(&cue, records, selected, player);
    }
    if let Some(item) = play_archive_target {
        tl.play_archive_audio(&item, records, selected, tree, player);
    }
}

fn draw_active_tracks_panel(tl: &TimelineState, sample: &TimelineSample, ui: &mut Ui) {
    ui.strong("Active Sampled Tracks");
    ScrollArea::vertical()
        .id_salt("timeline_sampled_tracks")
        .show(ui, |ui| {
            for track in &sample.active_tracks {
                let is_sel = tl.selected_track == Some(track.track_index);
                let state_tag = if track.interpolated { "interp" } else { "held" };
                let line = format!(
                    "#{} {} ({:?} / {:?}, {state_tag}) = {}",
                    track.track_index,
                    track.name,
                    track.track_type,
                    track.mode,
                    track.value_summary
                );
                if is_sel {
                    ui.colored_label(Color32::from_rgb(255, 220, 120), line);
                } else {
                    ui.monospace(line);
                }
            }
        });
}

fn filtered_track_indices(preview: &TimelinePreview, query: &str) -> Vec<usize> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return (0..preview.tracks.len()).collect();
    }
    preview
        .tracks
        .iter()
        .enumerate()
        .filter(|(_, track)| {
            track.name.to_ascii_lowercase().contains(&q)
                || track
                    .class_name
                    .as_deref()
                    .is_some_and(|c| c.to_ascii_lowercase().contains(&q))
        })
        .map(|(idx, _)| idx)
        .collect()
}

fn build_track_cue_map(cues: &[TimelineCue]) -> BTreeMap<usize, Vec<TimelineCue>> {
    let mut map: BTreeMap<usize, Vec<TimelineCue>> = BTreeMap::new();
    for cue in cues {
        map.entry(cue.track_index).or_default().push(cue.clone());
    }
    map
}

fn frame_x(rect: Rect, frame: u32, max_frame: u32) -> f32 {
    let pad = 6.0;
    let usable = (rect.width() - pad * 2.0).max(1.0);
    #[expect(clippy::cast_precision_loss, reason = "timeline frames fit in f32")]
    let frac = if max_frame == 0 {
        0.0
    } else {
        (frame.min(max_frame) as f32) / (max_frame as f32)
    };
    rect.left() + pad + usable * frac
}

fn x_to_frame(rect: Rect, x: f32, max_frame: u32) -> u32 {
    let pad = 6.0;
    let usable = (rect.width() - pad * 2.0).max(1.0);
    let frac = ((x - (rect.left() + pad)) / usable).clamp(0.0, 1.0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "clamped normalized fraction times u32 frame_max fits in u32"
    )]
    {
        (frac * (max_frame as f32)).round() as u32
    }
}

fn draw_diamond(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    fill: Color32,
    stroke_color: Color32,
) {
    let pts = vec![
        Pos2::new(center.x, center.y - radius),
        Pos2::new(center.x + radius, center.y),
        Pos2::new(center.x, center.y + radius),
        Pos2::new(center.x - radius, center.y),
    ];
    painter.add(egui::Shape::convex_polygon(
        pts,
        fill,
        Stroke::new(1.0, stroke_color),
    ));
}

fn cue_color(kind: TimelineCueKind) -> Color32 {
    match kind {
        TimelineCueKind::CameraCut => Color32::from_rgb(245, 165, 65),
        TimelineCueKind::Sound => Color32::from_rgb(80, 215, 145),
        TimelineCueKind::Subtitle => Color32::from_rgb(95, 195, 255),
        TimelineCueKind::Resource => Color32::from_rgb(180, 190, 215),
        TimelineCueKind::Event => Color32::from_rgb(220, 120, 245),
    }
}

fn keyframe_color(mode: KeyframeMode) -> Color32 {
    match mode {
        KeyframeMode::Linear | KeyframeMode::Hermite => Color32::from_rgb(240, 210, 90),
        KeyframeMode::Trigger => Color32::from_rgb(220, 120, 245),
        KeyframeMode::Offset | KeyframeMode::OffsetFloat => Color32::from_rgb(130, 210, 220),
        KeyframeMode::Constant | KeyframeMode::Other(_) => Color32::from_rgb(165, 185, 215),
    }
}

const fn cue_kind_label(kind: TimelineCueKind) -> &'static str {
    match kind {
        TimelineCueKind::CameraCut => "Camera",
        TimelineCueKind::Sound => "Sound",
        TimelineCueKind::Subtitle => "Subtitle",
        TimelineCueKind::Resource => "Resource",
        TimelineCueKind::Event => "Event",
    }
}

const fn track_kind_tag(kind: TrackType) -> &'static str {
    match kind {
        TrackType::Root => "Root",
        TrackType::Unit => "Unit",
        TrackType::System => "Sys",
        TrackType::Scheduler => "Sdl",
        TrackType::Object => "Obj",
        TrackType::Int | TrackType::Int64 => "Int",
        TrackType::Vector => "Vec",
        TrackType::Float | TrackType::Float64 => "Flt",
        TrackType::Bool => "Bool",
        TrackType::Ref => "Ref",
        TrackType::Resource => "Res",
        TrackType::String => "Str",
        TrackType::Event => "Evt",
        TrackType::Matrix => "Mat",
        TrackType::Other(_) => "Prop",
    }
}

fn format_frame_timestamp(frame: u32) -> String {
    ddon_export::event::format_timestamp_ms(frame)
}
