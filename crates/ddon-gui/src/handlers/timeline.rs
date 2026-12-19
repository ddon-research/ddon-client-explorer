//! State, frame playback, subtitle resolution, and audio cue playback for the
//! `rScheduler` (`.sdl`) timeline scrubber in `Pane::Inspector`.

use super::SelectionKey;
use crate::content::{Records, Selected};
use crate::sound::{self, Clip, Player, Sound};
use crate::tree::Tree;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::ResourceKey;
use ddon_client::dti::type_id_of_class;
use ddon_client::event_list::EventName;
use ddon_client::gui_message::GuiMessage;
use ddon_client::pose::FRAMES_PER_SECOND;
use ddon_client::scheduler::TrackType;
use ddon_export::convo_graph::{
    GmdLookup, SampledValue, TimelineCue, TimelineCueKind, TimelinePreview, TimelineSample,
    TimelineTrack,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Resolved subtitle line at a sampled timeline frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSubtitle {
    /// Owning `uGUITelop` unit track name.
    pub unit_name: String,
    /// `MessageIndex` value on the telop track.
    pub message_index: i32,
    /// Resolved localized string from `.gmd`, or `None` when no matching `.gmd` entry exists.
    pub text: Option<String>,
    /// Display string (`text` when resolved, else `[msg #N]`).
    pub display: String,
}

/// An audio resource discovered in the same archive as the selected `.sdl` timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveAudioRef {
    /// Display path of the audio resource.
    pub path: String,
    /// Resource class (`rSoundStreamRequest`, `rSoundBank`, `rSoundRequest`, ...).
    pub class: &'static str,
    /// Tree entry index.
    pub entry: usize,
}

/// Interactive state for the `rScheduler` timeline scrubber.
#[derive(Default)]
pub struct TimelineState {
    key: Option<SelectionKey>,
    /// Parsed timeline preview or parse error.
    pub parsed: Option<Result<TimelinePreview, String>>,
    /// Current scrubber frame (`0..=max_frame`).
    pub frame: u32,
    frame_accum: f32,
    /// Whether frame playback is advancing.
    pub playing: bool,
    /// Whether playback wraps to frame `0` after `max_frame`.
    pub looping: bool,
    /// Case-insensitive substring filter applied to the track hierarchy.
    pub track_filter: String,
    /// Currently highlighted track index in the hierarchy/canvas.
    pub selected_track: Option<usize>,
    /// Per-`uGUITelop` unit resolved `.gmd` lookup tables.
    pub telop_gmds: BTreeMap<usize, GmdLookup>,
    /// Fallback event `.gmd` lookup resolved from the client when `uGUITelop` omits one.
    pub fallback_gmd: Option<GmdLookup>,
    /// Cached decoded sound clips keyed by normalized cue resource key.
    pub sound_cues: BTreeMap<String, Result<Vec<Clip>, String>>,
    /// Audio resources (`.stqr`, `.sbkr`, `.srqr`) located in the same archive.
    pub archive_audio: Vec<ArchiveAudioRef>,
    /// Active sound currently feeding `state.player`.
    active_sound: Option<Arc<Sound>>,
    /// Last `(frame, cue_key)` triggered to prevent duplicate triggers on the same frame.
    last_audio_trigger: Option<(u32, String)>,
    /// Short status note describing the last triggered audio cue or refusal.
    pub audio_status: Option<String>,
}

impl TimelineState {
    /// Ensures the cached [`TimelinePreview`] and linked subtitle/audio metadata match `selected`.
    pub fn ensure(
        &mut self,
        selected: &Selected,
        records: Option<&Records>,
        tree: &Tree,
        layout: Layout,
    ) {
        let key = SelectionKey::of(selected);
        if self.key.as_ref() == Some(&key) && self.parsed.is_some() {
            return;
        }
        let parsed = match &selected.bytes {
            Err(why) => Err(why.clone()),
            Ok(bytes) => TimelinePreview::from_bytes(bytes, layout).map_err(|err| err.to_string()),
        };
        self.reset_for_selection(key, parsed);
        if let Some(Ok(preview)) = &self.parsed {
            let own = sound::own_archive_of(selected);
            if let Some(records) = records {
                self.telop_gmds = resolve_telop_gmds(preview, records, own, layout);
                self.fallback_gmd = resolve_event_gmd(selected, records, tree, layout);
            }
            self.archive_audio = collect_archive_audio(selected, tree);
        }
    }

    fn reset_for_selection(&mut self, key: SelectionKey, parsed: Result<TimelinePreview, String>) {
        self.key = Some(key);
        self.parsed = Some(parsed);
        self.frame = 0;
        self.frame_accum = 0.0;
        self.playing = false;
        self.selected_track = None;
        self.telop_gmds.clear();
        self.fallback_gmd = None;
        self.sound_cues.clear();
        self.archive_audio.clear();
        self.active_sound = None;
        self.last_audio_trigger = None;
        self.audio_status = None;
    }

    /// Effective upper frame bound (`frame_max` or highest keyframe frame, at least `1`).
    #[must_use]
    pub fn effective_frame_max(&self) -> u32 {
        let Some(Ok(preview)) = &self.parsed else {
            return 1;
        };
        effective_max_of(preview)
    }

    /// Toggles playback between playing and paused, updating `player` accordingly.
    pub fn toggle_play(
        &mut self,
        records: Option<&Records>,
        selected: Option<&Selected>,
        player: &mut Player,
    ) {
        let max_frame = self.effective_frame_max();
        if self.playing {
            self.playing = false;
            if let Some(sound) = &self.active_sound {
                player.pause(sound);
            }
            return;
        }
        if self.frame >= max_frame && max_frame > 0 {
            self.frame = 0;
            self.frame_accum = 0.0;
            self.last_audio_trigger = None;
        }
        self.playing = true;
        self.trigger_cues_in_range(self.frame, self.frame, records, selected, player);
    }

    /// Steps one frame backward and pauses playback.
    pub fn step_back(
        &mut self,
        records: Option<&Records>,
        selected: Option<&Selected>,
        player: &mut Player,
    ) {
        self.pause_playback(player);
        let next = self.frame.saturating_sub(1);
        self.jump_to_frame(next, records, selected, player);
    }

    /// Steps one frame forward and pauses playback.
    pub fn step_forward(
        &mut self,
        records: Option<&Records>,
        selected: Option<&Selected>,
        player: &mut Player,
    ) {
        self.pause_playback(player);
        let max_frame = self.effective_frame_max();
        let next = self.frame.saturating_add(1).min(max_frame);
        self.jump_to_frame(next, records, selected, player);
    }

    /// Stops playback and rewinds the playhead to frame `0`.
    pub fn stop(&mut self, player: &mut Player) {
        self.playing = false;
        self.frame = 0;
        self.frame_accum = 0.0;
        self.last_audio_trigger = None;
        self.active_sound = None;
        self.audio_status = None;
        player.stop();
    }

    /// Moves the scrubber to `target` (clamped to `[0, max_frame]`) and triggers cues at `target`.
    pub fn jump_to_frame(
        &mut self,
        target: u32,
        records: Option<&Records>,
        selected: Option<&Selected>,
        player: &mut Player,
    ) {
        let max_frame = self.effective_frame_max();
        let clamped = target.min(max_frame);
        if clamped != self.frame {
            self.last_audio_trigger = None;
        }
        self.frame = clamped;
        self.frame_accum = 0.0;
        self.trigger_cues_in_range(clamped, clamped, records, selected, player);
    }

    /// Advances playback by `dt` seconds when [`Self::playing`] is active.
    pub fn advance(
        &mut self,
        dt: f32,
        records: Option<&Records>,
        selected: Option<&Selected>,
        player: &mut Player,
    ) {
        if let Some(sound) = &self.active_sound {
            player.tick(sound);
        }
        if !self.playing {
            return;
        }
        let max_frame = self.effective_frame_max();
        self.frame_accum += dt.max(0.0) * FRAMES_PER_SECOND;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "frame_accum is non-negative and bounded to small frame steps"
        )]
        let step = self.frame_accum.floor() as u32;
        if step == 0 {
            return;
        }
        self.frame_accum -= f32::from(u16::try_from(step).unwrap_or(u16::MAX));
        let prev = self.frame;
        let next = prev.saturating_add(step);
        if next > max_frame {
            self.trigger_cues_in_range(
                prev.saturating_add(1),
                max_frame,
                records,
                selected,
                player,
            );
            if self.looping {
                self.frame = 0;
                self.last_audio_trigger = None;
                self.trigger_cues_in_range(0, 0, records, selected, player);
            } else {
                self.frame = max_frame;
                self.playing = false;
            }
        } else {
            self.frame = next;
            self.trigger_cues_in_range(prev.saturating_add(1), next, records, selected, player);
        }
    }

    /// Resolves and plays the audio clips associated with `cue` through `player`.
    pub fn play_cue(
        &mut self,
        cue: &TimelineCue,
        records: Option<&Records>,
        selected: Option<&Selected>,
        player: &mut Player,
    ) {
        let Some(records) = records else {
            self.audio_status = Some("No open client records for audio cue".to_owned());
            return;
        };
        let own = selected.and_then(sound::own_archive_of);
        let Some(key) = cue_cache_key(cue) else {
            return;
        };
        if !self.sound_cues.contains_key(&key) {
            let decoded = decode_cue_clips(cue, records, own);
            self.sound_cues.insert(key.clone(), decoded);
        }
        let Some(result) = self.sound_cues.get(&key) else {
            return;
        };
        match result {
            Err(why) => {
                self.audio_status = Some(format!("Audio cue unavailable ({}): {why}", cue.label));
            }
            Ok(clips) => {
                if let Some(clip) = clips.iter().find(|c| c.sound.is_ok())
                    && let Ok(snd) = &clip.sound
                {
                    player.stop();
                    player.play(snd);
                    self.active_sound = Some(Arc::clone(snd));
                    self.audio_status = Some(match &player.refused {
                        Some(why) => format!("Cue {} decoded ({why})", clip.name),
                        None => format!("Playing cue: {}", clip.name),
                    });
                } else {
                    let detail = clips
                        .first()
                        .and_then(|c| c.sound.as_ref().err())
                        .map_or("no playable waves", String::as_str);
                    self.audio_status = Some(format!("Audio cue {}: {detail}", cue.label));
                }
            }
        }
    }

    /// Plays an archive-discovered audio entry (`.stqr`/`.sbkr`/`.srqr`) by tree entry index.
    pub fn play_archive_audio(
        &mut self,
        item: &ArchiveAudioRef,
        records: Option<&Records>,
        selected: Option<&Selected>,
        tree: &Tree,
        player: &mut Player,
    ) {
        let Some(records) = records else {
            return;
        };
        let Some(entry) = tree.entry(item.entry) else {
            return;
        };
        let cache_key = format!("{}:{}", item.class, item.path);
        if !self.sound_cues.contains_key(&cache_key) {
            let own = selected.and_then(sound::own_archive_of);
            let res = records.read_held(&entry.held).and_then(|bytes| {
                sound::decode_resource(item.class, &entry.name(), &bytes, own, records)
            });
            self.sound_cues.insert(cache_key.clone(), res);
        }
        if let Some(Ok(clips)) = self.sound_cues.get(&cache_key)
            && let Some(clip) = clips.iter().find(|c| c.sound.is_ok())
            && let Ok(snd) = &clip.sound
        {
            player.stop();
            player.play(snd);
            self.active_sound = Some(Arc::clone(snd));
            self.audio_status = Some(match &player.refused {
                Some(why) => format!("Audio {} decoded ({why})", clip.name),
                None => format!("Playing audio: {}", clip.name),
            });
        }
    }

    /// Resolves any active `uGUITelop` subtitle at `sample`.
    #[must_use]
    pub fn resolve_subtitle(
        &self,
        preview: &TimelinePreview,
        sample: &TimelineSample,
    ) -> Option<ResolvedSubtitle> {
        let active_units: BTreeSet<usize> = sample.active_units.iter().copied().collect();
        for sampled in &sample.active_tracks {
            if sampled.name != "MessageIndex" {
                continue;
            }
            let Some(unit) = owning_unit(&preview.tracks, sampled.track_index) else {
                continue;
            };
            if unit.class_name.as_deref() != Some("uGUITelop")
                || !active_units.contains(&unit.index)
            {
                continue;
            }
            let SampledValue::Int(msg_idx) = sampled.value else {
                continue;
            };
            let lookup = self
                .telop_gmds
                .get(&unit.index)
                .or(self.fallback_gmd.as_ref());
            let resolved = u32::try_from(msg_idx)
                .ok()
                .and_then(|idx| lookup.and_then(|gmd| gmd.get(idx)));
            let display = resolved
                .clone()
                .unwrap_or_else(|| format!("[msg #{msg_idx}]"));
            return Some(ResolvedSubtitle {
                unit_name: unit.name.clone(),
                message_index: msg_idx,
                text: resolved,
                display,
            });
        }
        None
    }

    fn pause_playback(&mut self, player: &mut Player) {
        if self.playing {
            self.playing = false;
            if let Some(sound) = &self.active_sound {
                player.pause(sound);
            }
        }
    }

    fn trigger_cues_in_range(
        &mut self,
        start_frame: u32,
        end_frame: u32,
        records: Option<&Records>,
        selected: Option<&Selected>,
        player: &mut Player,
    ) {
        if end_frame < start_frame {
            return;
        }
        let sound_cues: Vec<TimelineCue> = match &self.parsed {
            Some(Ok(preview)) => preview
                .cues_in_range(start_frame, end_frame)
                .into_iter()
                .filter(|cue| cue.kind == TimelineCueKind::Sound)
                .collect(),
            _ => return,
        };
        for cue in sound_cues {
            let Some(key) = cue_cache_key(&cue) else {
                continue;
            };
            if self.last_audio_trigger.as_ref() == Some(&(cue.frame, key.clone())) {
                continue;
            }
            self.last_audio_trigger = Some((cue.frame, key));
            self.play_cue(&cue, records, selected, player);
        }
    }
}

/// Computes the effective maximum frame across header `frame_max` and keyframe positions.
#[must_use]
pub fn effective_max_of(preview: &TimelinePreview) -> u32 {
    let key_max = preview
        .tracks
        .iter()
        .flat_map(|track| track.keyframes.iter().map(|key| key.frame))
        .max()
        .unwrap_or(0);
    preview.frame_max.max(key_max).max(1)
}

/// Finds the owning `Unit` or `System` track for `track_index`, if any.
#[must_use]
pub fn owning_unit(tracks: &[TimelineTrack], track_index: usize) -> Option<&TimelineTrack> {
    let mut cur = track_index;
    let mut seen = BTreeSet::new();
    while seen.insert(cur) {
        let track = tracks.get(cur)?;
        if matches!(track.track_type, TrackType::Unit | TrackType::System) {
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

fn cue_cache_key(cue: &TimelineCue) -> Option<String> {
    let path = cue.resource_path.as_deref()?.trim();
    if path.is_empty() {
        return None;
    }
    let class = cue
        .resource_class
        .as_deref()
        .unwrap_or("rSoundStreamRequest");
    Some(format!("{class}:{path}"))
}

fn decode_cue_clips(
    cue: &TimelineCue,
    records: &Records,
    own: Option<&str>,
) -> Result<Vec<Clip>, String> {
    let path = cue
        .resource_path
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .ok_or_else(|| "cue has no resource path".to_owned())?;
    let class = cue
        .resource_class
        .as_deref()
        .unwrap_or("rSoundStreamRequest");
    let res_key = crate::handlers::resource_key_of(class, path)
        .ok_or_else(|| format!("unknown sound class {class}"))?;
    let mut resolver = records.resolver();
    if let Some(archives) = &mut resolver.archives {
        archives.own = own;
    }
    let bytes = resolver.lookup(&res_key).bytes.map_err(|e| e.to_string())?;
    sound::decode_resource(class, path, &bytes, own, records)
}

fn resolve_telop_gmds(
    preview: &TimelinePreview,
    records: &Records,
    own: Option<&str>,
    layout: Layout,
) -> BTreeMap<usize, GmdLookup> {
    let mut gmds = BTreeMap::new();
    let mut resolver = records.resolver();
    if let Some(archives) = &mut resolver.archives {
        archives.own = own;
    }
    for track in &preview.tracks {
        if track.name != "MessageResource" {
            continue;
        }
        let Some(unit) = owning_unit(&preview.tracks, track.index) else {
            continue;
        };
        if unit.class_name.as_deref() != Some("uGUITelop") {
            continue;
        }
        for keyframe in &track.keyframes {
            let SampledValue::Resource { type_id, path, .. } = &keyframe.value else {
                continue;
            };
            if path.trim().is_empty() {
                continue;
            }
            let tid = if *type_id != 0 {
                *type_id
            } else if let Some(id) = type_id_of_class(GuiMessage::CLASS) {
                id
            } else {
                continue;
            };
            let key = ResourceKey::Path {
                type_id: tid,
                path: path.replace('/', "\\"),
            };
            if let Ok(bytes) = resolver.lookup(&key).bytes
                && let Ok(lookup) = GmdLookup::from_bytes(&bytes, layout)
            {
                gmds.insert(unit.index, lookup);
                break;
            }
        }
    }
    gmds
}

fn resolve_event_gmd(
    selected: &Selected,
    records: &Records,
    tree: &Tree,
    layout: Layout,
) -> Option<GmdLookup> {
    let event = EventName::of_archive(&selected.archive.replace('\\', "/"))
        .or_else(|| parse_event_from_path(&selected.entry.slashed()))?;
    let gmd_slashed = format!(
        "ui/00_message/event/st{:04}/ev{:03}",
        event.stage, event.number
    );
    let gmd_entry = tree.entries.iter().find(|e| {
        e.class == GuiMessage::CLASS && e.path.replace('\\', "/").eq_ignore_ascii_case(&gmd_slashed)
    })?;
    let bytes = records.read_held(&gmd_entry.held).ok()?;
    GmdLookup::from_bytes(&bytes, layout).ok()
}

fn parse_event_from_path(slashed: &str) -> Option<EventName> {
    for part in slashed.split(['/', '\\', '.']) {
        if let Some(ev) = EventName::parse(part) {
            return Some(ev);
        }
    }
    None
}

fn collect_archive_audio(selected: &Selected, tree: &Tree) -> Vec<ArchiveAudioRef> {
    let Some(arc_idx) = selected.entry.archive else {
        return Vec::new();
    };
    let mut audio = Vec::new();
    for (idx, entry) in tree.entries.iter().enumerate() {
        if entry.archive != Some(arc_idx) {
            continue;
        }
        if matches!(
            entry.class,
            "rSoundStreamRequest"
                | "rSoundBank"
                | "rSoundRequest"
                | "rSoundSourceMSADPCM"
                | "rSoundSourceOggVorbis"
        ) {
            audio.push(ArchiveAudioRef {
                path: entry.slashed(),
                class: entry.class,
                entry: idx,
            });
        }
    }
    audio
}
