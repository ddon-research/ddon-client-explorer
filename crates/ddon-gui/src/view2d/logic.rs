//! Pure selection, playback, filtering, and formatting logic for the 2D tab ([`super`]).

use crate::export_io::Coverage;
use crate::handlers::View2dExtra;
use crate::picture::{Channels, Filtering, GlyphBox, Picture, ScreenView};
use std::sync::Arc;

/// Cache/job key for custom-rendered `rGUI` frames.
pub(super) type CustomScreenKey = (usize, String, u32, Vec<String>, Option<String>);

/// What the uploaded texture shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Shown {
    /// The decoded level's images, by their allocation.
    pub(super) images: usize,
    pub(super) layer: usize,
    pub(super) channels: Channels,
    pub(super) filtering: Filtering,
}

/// Screen playback frame interval (30 frames per second).
pub(super) const SCREEN_FRAME_DT: f32 = 1.0 / 30.0;

pub(super) fn screen_uses_custom_render(screen: &ScreenView, extra: &View2dExtra) -> bool {
    extra.gui_sequence != screen.layered.format
        || !extra.gui_hidden.is_empty()
        || extra.gui_language.is_some()
}

pub(super) fn screen_max_frames(screen: &ScreenView, sequence: &str) -> u32 {
    screen
        .sequences
        .iter()
        .find(|(n, _)| n == sequence)
        .map_or(0, |(_, f)| *f)
}

pub(super) fn screen_level_count(picture: &Picture, sequence: &str) -> u32 {
    match picture {
        Picture::Screen(screen) => screen
            .sequences
            .iter()
            .find(|(n, _)| n == sequence)
            .map_or(picture.levels(), |(_, f)| f.saturating_add(1)),
        _ => picture.levels(),
    }
}

pub(super) fn custom_screen_key(
    level: u32,
    picture: &Arc<Picture>,
    extra: &View2dExtra,
) -> Option<CustomScreenKey> {
    let Picture::Screen(screen) = picture.as_ref() else {
        return None;
    };
    if !screen_uses_custom_render(screen, extra) {
        return None;
    }
    let hidden: Vec<String> = extra.gui_hidden.iter().cloned().collect();
    let max_frames = screen_max_frames(screen, &extra.gui_sequence);
    let frame = level.min(max_frames);
    Some((
        Arc::as_ptr(picture).addr(),
        extra.gui_sequence.clone(),
        frame,
        hidden,
        extra.gui_language.clone(),
    ))
}

pub(super) fn advance_screen_playback(
    playing: &mut bool,
    elapsed: &mut f32,
    level: &mut u32,
    screen_levels: u32,
    loop_playback: bool,
    dt: f32,
) {
    *elapsed += dt;
    if *elapsed >= SCREEN_FRAME_DT {
        *elapsed %= SCREEN_FRAME_DT;
        if *level + 1 < screen_levels {
            *level += 1;
        } else if loop_playback {
            *level = 0;
        } else {
            *playing = false;
        }
    }
}

pub(super) fn language_choices() -> Vec<String> {
    let mut languages = vec!["default".to_owned()];
    languages.extend(
        ddon_client::deps::LANGUAGE_SHORT_NAMES
            .iter()
            .map(|&name| name.to_owned()),
    );
    languages
}

pub(super) fn language_for_choice(at: usize) -> Option<String> {
    at.checked_sub(1)
        .and_then(|idx| ddon_client::deps::LANGUAGE_SHORT_NAMES.get(idx))
        .map(|&name| name.to_owned())
}

pub(super) const fn coverage_for_choice(at: usize) -> Coverage {
    if at == 1 {
        Coverage::Alpha
    } else {
        Coverage::Colour
    }
}

pub(super) fn normalize_node_filter(filter: &str) -> String {
    filter.trim().to_lowercase()
}

pub(super) fn node_matches_filter(node: &str, query: &str) -> bool {
    query.is_empty()
        || if node.is_ascii() && query.is_ascii() {
            node.as_bytes()
                .windows(query.len())
                .any(|w| w.eq_ignore_ascii_case(query.as_bytes()))
        } else {
            node.to_lowercase().contains(query)
        }
}

pub(super) fn format_glyph(glyph: &GlyphBox) -> String {
    let ch = char::from_u32(glyph.code)
        .filter(|c| !c.is_control())
        .map_or_else(|| "?".to_owned(), |c| format!("'{c}'"));
    format!(
        "{ch} U+{:04X} (x={}, y={}, {}x{})",
        glyph.code, glyph.x, glyph.y, glyph.width, glyph.height
    )
}
