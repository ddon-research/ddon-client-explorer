//! The window's drop-down: a combo box that opens on a focused search field over its choices.
//! The search keeps the choices holding its text in any case, anywhere in the label; the
//! arrows move the highlight, Enter picks the highlighted choice and Escape closes the list.
//!
//! The list draws only the rows in view, each the same height, so a list of any length costs
//! a screenful a frame. The choices' lower-case labels are made once, when the choices are,
//! and each search's matches are kept until its text or the choices change.

use eframe::egui::{self, Id, Key, Modifiers, ScrollArea, TextEdit, Ui};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

/// The rows a list shows at most before it scrolls.
pub const ROWS: usize = 12;

/// A drop-down's choices: their labels, and the same in lower case for the search.
#[derive(Debug, Clone)]
pub struct Choices {
    labels: Vec<String>,
    lower: Vec<String>,
    /// A hash of the labels, so a search's kept matches know their list.
    stamp: u64,
}

impl Default for Choices {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl Choices {
    /// The choices `labels`, in their order.
    pub fn new(labels: Vec<String>) -> Self {
        let lower = labels.iter().map(|label| label.to_lowercase()).collect();
        let mut hasher = DefaultHasher::new();
        labels.hash(&mut hasher);
        Self {
            labels,
            lower,
            stamp: hasher.finish(),
        }
    }

    /// How many choices there are.
    pub const fn len(&self) -> usize {
        self.labels.len()
    }

    /// Whether there are none.
    pub const fn is_empty(&self) -> bool {
        self.labels.is_empty()
    }

    /// The label of choice `at`.
    pub fn label(&self, at: usize) -> Option<&str> {
        self.labels.get(at).map(String::as_str)
    }

    /// The choices whose label holds `query`, in any case, by their place, in order.
    pub fn matching(&self, query: &str) -> Vec<usize> {
        let query = query.to_lowercase();
        self.lower
            .iter()
            .enumerate()
            .filter(|(_, label)| label.contains(&query))
            .map(|(at, _)| at)
            .collect()
    }
}

/// An open list's search: its text, the matches kept for it, and the highlighted match.
#[derive(Debug, Clone, Default)]
struct Search {
    query: String,
    /// The text and the list the matches were found for.
    found_for: Option<(String, u64)>,
    matches: Arc<Vec<usize>>,
    highlight: usize,
}

/// A drop-down labelled `label`, showing `shown` while closed, over `choices`; the choice
/// picked this frame, by its place.
pub fn combo(ui: &mut Ui, label: &str, shown: &str, choices: &Choices) -> Option<usize> {
    let id = ui.make_persistent_id(("pick", label));
    let mut picked = None;
    let response = egui::ComboBox::from_label(label)
        .selected_text(shown)
        .show_ui(ui, |ui| picked = list(ui, id, label, choices));
    if response.inner.is_none() || picked.is_some() {
        ui.data_mut(|data| data.remove::<Search>(id));
    }
    picked
}

/// The open list: the search field, then the rows in view.
fn list(ui: &mut Ui, id: Id, label: &str, choices: &Choices) -> Option<usize> {
    let mut search = ui.data_mut(|data| data.get_temp::<Search>(id).unwrap_or_default());
    let (down, up, enter) = ui.input_mut(|input| {
        (
            input.consume_key(Modifiers::NONE, Key::ArrowDown),
            input.consume_key(Modifiers::NONE, Key::ArrowUp),
            input.key_pressed(Key::Enter),
        )
    });
    let edit = ui.add(TextEdit::singleline(&mut search.query).hint_text("Search"));
    edit.clone().accessible_name(format!("{label} search"));
    edit.request_focus();
    let found_for = Some((search.query.clone(), choices.stamp));
    if search.found_for != found_for {
        search.matches = Arc::new(choices.matching(&search.query));
        search.found_for = found_for;
        search.highlight = 0;
    }
    let count = search.matches.len();
    let moved = down || up;
    if down && search.highlight + 1 < count {
        search.highlight += 1;
    }
    if up {
        search.highlight = search.highlight.saturating_sub(1);
    }
    let mut picked = None;
    if enter {
        picked = search.matches.get(search.highlight).copied();
    }
    let height = ui.spacing().interact_size.y;
    let mut area = ScrollArea::vertical()
        .max_height(height * row_count(ROWS))
        .auto_shrink([false, true]);
    if moved {
        area = area
            .vertical_scroll_offset(height * row_count(search.highlight.saturating_sub(ROWS / 2)));
    }
    let matches = Arc::clone(&search.matches);
    area.show_rows(ui, height, count, |ui, range| {
        for row in range {
            let Some(&at) = matches.get(row) else {
                continue;
            };
            let text = choices.label(at).unwrap_or_default();
            if ui.selectable_label(row == search.highlight, text).clicked() {
                picked = Some(at);
            }
        }
    });
    if count == 0 {
        ui.label("No match");
    }
    if picked.is_some() {
        ui.close();
    }
    ui.data_mut(|data| data.insert_temp(id, search));
    picked
}

/// `rows` as a count of row heights.
fn row_count(rows: usize) -> f32 {
    u16::try_from(rows).map_or(f32::from(u16::MAX), f32::from)
}
