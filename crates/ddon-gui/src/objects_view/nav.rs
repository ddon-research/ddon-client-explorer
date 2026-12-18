//! Pure keyboard navigation, sizing, ID parsing, and label formatting for [`super`].

use ddon_export::enemy::ErosionState;

pub(super) struct KeyboardAction {
    pub(super) cursor: Option<usize>,
    pub(super) choose: Option<usize>,
    pub(super) scroll_to: Option<usize>,
}

pub(super) fn bounded_list_height(
    available_height: f32,
    row_height: f32,
    share: f32,
    min_rows: f32,
) -> f32 {
    (available_height * share).max(row_height * min_rows)
}

pub(super) fn step_list_keyboard(
    listed: &[usize],
    cursor: Option<usize>,
    chosen: Option<usize>,
    down: bool,
    up: bool,
    enter: bool,
) -> KeyboardAction {
    if listed.is_empty() {
        return KeyboardAction {
            cursor: None,
            choose: None,
            scroll_to: None,
        };
    }
    let current = cursor
        .or(chosen)
        .and_then(|at| listed.iter().position(|&x| x == at));
    let mut next_cursor = None;
    let mut scroll_to = None;
    if down {
        let next = current.map_or(0, |idx| (idx + 1).min(listed.len() - 1));
        next_cursor = Some(listed[next]);
        scroll_to = next_cursor;
    } else if up {
        let next = current.map_or(0, |idx| idx.saturating_sub(1));
        next_cursor = Some(listed[next]);
        scroll_to = next_cursor;
    }
    let target = next_cursor
        .or(cursor)
        .or(chosen)
        .filter(|at| listed.contains(at));
    let choose = if enter {
        target.or_else(|| listed.first().copied())
    } else {
        None
    };
    KeyboardAction {
        cursor: next_cursor,
        choose,
        scroll_to,
    }
}

pub(super) fn parse_npc_id(id: &str) -> Result<u32, String> {
    id.trim()
        .trim_start_matches(['n', 'N'])
        .parse::<u32>()
        .map_err(|error| format!("invalid NPC id `{id}`: {error}"))
}

pub(super) fn parse_enemy_id(id: &str) -> Result<u32, String> {
    let lower = id.trim().to_ascii_lowercase();
    let parsed = match lower
        .strip_prefix("0x")
        .or_else(|| lower.strip_prefix("em"))
    {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => lower.parse(),
    };
    parsed.map_err(|error| format!("invalid enemy id `{id}`: {error}"))
}

pub(super) const fn erosion_from_choice(at: usize) -> ErosionState {
    if at == 1 {
        ErosionState::Active
    } else {
        ErosionState::Idle
    }
}

pub(super) fn npc_look_label(npc_id: u32, look: u32) -> String {
    format!("n{npc_id:04}_{look:02}.ned")
}

pub(super) fn picked_summary_label(
    name: &str,
    layout: Option<&str>,
    record: Option<i64>,
) -> String {
    let record_text = record.map_or_else(String::new, |r| format!(", record {r}"));
    let layout_text = layout.unwrap_or("the stage");
    format!("Picked: {name} ({layout_text}{record_text})")
}
