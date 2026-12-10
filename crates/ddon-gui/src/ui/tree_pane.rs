//! Resource tree pane drawing, multi-selection (Ctrl+Click / Shift+Click), and folder/entry
//! batch context menus.

use super::io_dispatch;
use crate::edit::EditKey;
use crate::export_io::BatchExportKind;
use crate::handlers::HandlerState;
use crate::pick;
use crate::state::{Opening, State};
use crate::tree::Row;
use crate::ui::Request;
use crate::ux::{Debounce, ErrorBanner, Severity, views};
use eframe::egui::{self, Key, ScrollArea, TextEdit, Ui};

/// Per-frame tree pane interaction flags passed from the shell.
pub(super) struct TreePaneUi<'a> {
    pub find_path: &'a mut bool,
    pub search_debounce: &'a mut Debounce,
    pub tree_keys: bool,
    pub open_content_search: &'a mut bool,
}

/// Renders the Tree pane including filters, "Other files" toggle, and virtualized rows.
pub(super) fn show(
    state: &mut State,
    handlers: &HandlerState,
    request: &mut Option<Request>,
    pane_ui: &mut TreePaneUi<'_>,
    ui: &mut Ui,
) {
    if let Opening::Indexing(name) = &state.opening {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(format!("Indexing {name}"));
        });
        return;
    }
    let mut changed = filters(
        state,
        pane_ui.find_path,
        pane_ui.search_debounce,
        pane_ui.open_content_search,
        ui,
    );
    if let Some(why) = &state.filter_error {
        ErrorBanner::show(ui, Severity::Error, &format!("Glob refused: {why}"));
    }
    if !state.tree.skipped.is_empty() && !state.include_other_files {
        let skipped: Vec<String> = state
            .tree
            .skipped
            .iter()
            .map(|(ext, count)| format!("{ext} {count}"))
            .collect();
        ui.label(format!("Not shown, no class: {}", skipped.join(", ")));
    }
    let total = if state.include_other_files {
        state.tree.total_entries()
    } else {
        state.tree.entries.len()
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("{} of {total} records", state.matching.len()));
        if state.view_state.tree_selection.len() > 1 {
            ui.weak(format!(
                "({} selected)",
                state.view_state.tree_selection.len()
            ));
        }
    });
    let outcome = if pane_ui.tree_keys && !ui.ctx().text_edit_focused() {
        views::handle_tree_keys(state, ui)
    } else {
        views::TreeKeyOutcome {
            moved: false,
            toggled: None,
            chosen: None,
        }
    };
    let mut out = TreeInteraction {
        toggled: outcome.toggled,
        chosen: outcome.chosen,
        ..TreeInteraction::default()
    };
    tree_rows(state, outcome.moved, &mut out, ui);
    apply_tree_outcomes(state, handlers, request, &mut changed, out);
}

fn apply_tree_outcomes(
    state: &mut State,
    handlers: &HandlerState,
    request: &mut Option<Request>,
    changed: &mut bool,
    out: TreeInteraction,
) {
    if let Some(row_index) = out.clicked_row {
        state.view_state.tree_cursor = Some(row_index);
    }
    if let Some((row_index, entry, mods)) = out.entry_click {
        apply_tree_selection(state, row_index, entry, mods);
    }
    if let Some(path) = out.toggled {
        state.toggle(&path);
        *changed = false;
    }
    if *changed {
        state.lay_out();
    }
    if let Some(entry) = out.chosen {
        state.select(entry);
    }
    io_dispatch::apply_tree_context(state, request, handlers, out.context_act);
    if let Some(kind) = out.entry_batch {
        let entries: Vec<usize> = state.view_state.tree_selection.iter().copied().collect();
        io_dispatch::dispatch_batch_export(state, request, &entries, kind);
    }
    if let Some((folder, kind)) = out.folder_batch {
        let entries = state.tree.entries_under_folder(&state.matching, &folder);
        io_dispatch::dispatch_batch_export(state, request, &entries, kind);
    }
}

fn filters(
    state: &mut State,
    find_path: &mut bool,
    search_debounce: &mut Debounce,
    open_content_search: &mut bool,
    ui: &mut Ui,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let f = &mut state.filter;
        changed |= combo_filter(ui, "Class", &mut f.class, &state.class_choices);
        changed |= combo_filter(ui, "Archive", &mut f.archive, &state.archive_choices);
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Glob");
        changed |= ui
            .add(TextEdit::singleline(&mut state.filter.glob).desired_width(120.0))
            .accessible_name("Glob")
            .changed();
        ui.label("Search");
        let search = ui
            .add(TextEdit::singleline(&mut state.filter.text).desired_width(120.0))
            .accessible_name("Search");
        if *find_path {
            search.request_focus();
            *find_path = false;
        }
        if search.changed() {
            if search_debounce.delay() == 0.0 {
                changed = true;
            } else {
                search_debounce.edit(ui.input(|i| i.time));
                ui.ctx().request_repaint();
            }
        }
        if search.has_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            search_debounce.cancel();
            changed = true;
        }
        if !state.filter.text.is_empty()
            && ui.small_button("×").on_hover_text("Clear search").clicked()
        {
            state.filter.text.clear();
            search_debounce.cancel();
            changed = true;
        }
        changed |= ui
            .checkbox(&mut state.include_other_files, "Other files")
            .on_hover_text("Include non-class files (.dds, .txt, .tags, .wmv, .hlp)")
            .changed();
        if ui
            .small_button("Search content...")
            .on_hover_text("Search inside .gmd, .mss, .qtd strings and names (Ctrl+Shift+F)")
            .clicked()
        {
            *open_content_search = true;
        }
    });
    changed
}

#[derive(Default)]
struct TreeInteraction {
    clicked_row: Option<usize>,
    entry_click: Option<(usize, usize, egui::Modifiers)>,
    toggled: Option<String>,
    chosen: Option<usize>,
    context_act: Option<(usize, crate::palette::Action)>,
    entry_batch: Option<BatchExportKind>,
    folder_batch: Option<(String, BatchExportKind)>,
}

fn apply_tree_selection(state: &mut State, row_index: usize, entry: usize, mods: egui::Modifiers) {
    if mods.shift
        && let Some(anchor) = state.view_state.tree_anchor
    {
        let (lo, hi) = if anchor <= row_index {
            (anchor, row_index)
        } else {
            (row_index, anchor)
        };
        if !mods.command {
            state.view_state.tree_selection.clear();
        }
        for r in lo..=hi {
            if let Some(Row::Entry { entry: idx, .. }) = state.rows.get(r) {
                state.view_state.tree_selection.insert(*idx);
            }
        }
    } else if mods.command {
        if state.view_state.tree_selection.is_empty()
            && let Some(sel) = &state.selected
            && let Some(prev) = (0..state.tree.total_entries()).find(|&i| {
                state
                    .tree
                    .entry(i)
                    .is_some_and(|e| e.held == sel.entry.held)
            })
        {
            state.view_state.tree_selection.insert(prev);
        }
        if !state.view_state.tree_selection.remove(&entry) {
            state.view_state.tree_selection.insert(entry);
        }
        state.view_state.tree_anchor = Some(row_index);
    } else {
        state.view_state.tree_selection.clear();
        state.view_state.tree_selection.insert(entry);
        state.view_state.tree_anchor = Some(row_index);
    }
}

fn tree_rows(state: &State, cursor_moved: bool, out: &mut TreeInteraction, ui: &mut Ui) {
    let height = ui.text_style_height(&egui::TextStyle::Body);
    let mods = ui.input(|i| i.modifiers);
    ScrollArea::vertical().auto_shrink(false).show_rows(
        ui,
        height,
        state.rows.len(),
        |ui, range| {
            for row_index in range {
                if let Some(row) = state.rows.get(row_index) {
                    draw_tree_row(state, row_index, row, cursor_moved, mods, out, ui);
                }
            }
        },
    );
}

fn draw_tree_row(
    state: &State,
    row_index: usize,
    row: &Row,
    cursor_moved: bool,
    mods: egui::Modifiers,
    out: &mut TreeInteraction,
    ui: &mut Ui,
) {
    let is_cursor = state.view_state.tree_cursor == Some(row_index);
    let selected = state.selected.as_ref().map(|s| &s.entry.held);
    match row {
        Row::Folder { path, depth, open } => {
            let name = path.rsplit('\\').next().unwrap_or(path);
            let mark = if *open { "v" } else { ">" };
            let resp =
                ui.selectable_label(is_cursor, format!("{}{mark} {name}", "  ".repeat(*depth)));
            if cursor_moved && is_cursor {
                resp.scroll_to_me(None);
            }
            if resp.clicked() {
                out.clicked_row = Some(row_index);
                out.toggled = Some(path.clone());
            }
            resp.context_menu(|ui| {
                io_dispatch::folder_context_menu(path, &mut out.folder_batch, ui);
            });
        }
        Row::Entry { entry, depth } => {
            let Some(found) = state.tree.entry(*entry) else {
                return;
            };
            let archive = found.archive.map_or_else(
                || crate::state::LOOSE.to_owned(),
                |idx| state.tree.archives.get(idx).cloned().unwrap_or_default(),
            );
            let key = EditKey::new(archive, found.slashed(), found.type_id);
            let mark = if state.edits.stack.is_dirty(&key) {
                "* "
            } else {
                ""
            };
            let label = format!("{}{mark}{}", "  ".repeat(*depth), found.name());
            let is_multi = state.view_state.tree_selection.contains(entry);
            let resp = ui.selectable_label(
                is_cursor || selected == Some(&found.held) || is_multi,
                label,
            );
            if cursor_moved && is_cursor {
                resp.scroll_to_me(None);
            }
            if resp.clicked() {
                out.clicked_row = Some(row_index);
                out.entry_click = Some((row_index, *entry, mods));
                out.chosen = Some(*entry);
            }
            let multi_count = if is_multi {
                state.view_state.tree_selection.len()
            } else {
                1
            };
            resp.context_menu(|ui| {
                io_dispatch::entry_context_menu(
                    found.class,
                    *entry,
                    multi_count,
                    &mut out.context_act,
                    &mut out.entry_batch,
                    ui,
                );
            });
        }
    }
}

fn combo_filter(
    ui: &mut Ui,
    label: &str,
    slot: &mut Option<String>,
    choices: &pick::Choices,
) -> bool {
    let shown = slot.as_deref().unwrap_or("any");
    if let Some(at) = pick::combo(ui, label, shown, choices) {
        *slot = choices.label(at).filter(|_| at > 0).map(str::to_owned);
        return true;
    }
    false
}
