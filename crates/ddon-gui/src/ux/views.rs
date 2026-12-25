//! Status bar, tree keyboard traversal, and content tab views (Text, Fields, Hex,
//! Dependencies).

use crate::client::BuildShown;
use crate::content::{self, Dependency};
use crate::state::{State, Translating};
use crate::tree::{self, Row};
use crate::ux::{self, ErrorBanner, Severity, text_nav};
use crate::view3d::Drawing;
use eframe::egui::text::LayoutJob;
use eframe::egui::{self, Color32, FontId, Key, ScrollArea, TextEdit, TextFormat, Ui};

/// The status bar: build, counts, cache, translation, selected record info, GPU adapter and
/// active job progress.
pub(crate) fn status(state: &mut State, drawing: &Drawing, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        status_build(state, ui);
        status_counts_and_cache(state, ui);
        status_selection(state, ui);
        status_gpu_and_jobs(state, drawing, ui);
    });
}

fn status_build(state: &mut State, ui: &mut Ui) {
    ui.label(state.build.to_string());
    let mut build_changed = false;
    let mut build_committed = false;
    if let BuildShown::Absent(name) = &mut state.build {
        ui.label("Build name");
        let response = ui
            .add(TextEdit::singleline(name).desired_width(120.0))
            .accessible_name("Build name");
        build_changed = response.changed();
        build_committed = response.lost_focus();
    }
    if build_changed {
        state.sync_build_from_name();
    }
    if build_committed {
        state.commit_build_catalogue();
    }
}

fn status_counts_and_cache(state: &State, ui: &mut Ui) {
    if let Some(records) = &state.records {
        ui.separator();
        ui.label(format!(
            "{} records in {} archives",
            records.index.records(),
            records.index.archive_count()
        ));
    }
    if let Some(cache) = &state.cache {
        ui.separator();
        ui.label(cache.to_string());
    }
    if state.rescanning {
        ui.separator();
        ui.label("rescanning");
    }
    if !matches!(state.translating, Translating::None) {
        ui.separator();
        ui.label(state.translating.to_string());
    }
}

fn status_selection(state: &State, ui: &mut Ui) {
    let Some(selected) = &state.selected else {
        return;
    };
    ui.separator();
    let decoded = selected
        .bytes
        .as_ref()
        .map_or(0, |bytes| u64::try_from(bytes.len()).unwrap_or(u64::MAX));
    ui.label(format!(
        "{} ({}, {} / {})",
        selected.entry.slashed(),
        selected.archive,
        ux::format_bytes(selected.stored()),
        ux::format_bytes(decoded),
    ));
}

fn status_gpu_and_jobs(state: &mut State, drawing: &Drawing, ui: &mut Ui) {
    ui.separator();
    match drawing {
        Drawing::Device(device) => ui.label(format!("GPU: {}", device.adapter)),
        Drawing::Unavailable(_) => ui.label("GPU: unavailable"),
    };
    let jobs = state.active_jobs();
    if !jobs.is_empty() {
        ui.separator();
        ui.spinner();
        let summary: Vec<String> = jobs.iter().map(ux::JobProgress::summary).collect();
        ui.label(summary.join(" · "));
        if ui.small_button("Cancel").clicked() {
            state.cancel_jobs();
        }
    }
    status_activity_badge(state, ui);
}

fn status_activity_badge(state: &mut State, ui: &mut Ui) {
    ui.separator();
    let total = state.activity.len();
    let (errors, warnings) = state.activity.unread_counts();
    let label = if errors > 0 && warnings > 0 {
        format!("Log ({total} · {errors} err, {warnings} warn)")
    } else if errors > 0 {
        format!("Log ({total} · {errors} err)")
    } else if warnings > 0 {
        format!("Log ({total} · {warnings} warn)")
    } else {
        format!("Log ({total})")
    };
    let text = if errors > 0 {
        egui::RichText::new(label).color(Color32::from_rgb(230, 85, 85))
    } else if warnings > 0 {
        egui::RichText::new(label).color(Color32::from_rgb(220, 165, 50))
    } else {
        egui::RichText::new(label)
    };
    if ui
        .add(egui::Button::new(text).small())
        .on_hover_text("Toggle Activity Log panel")
        .clicked()
    {
        state.activity.toggle();
    }
}

/// Tree keyboard traversal outcome for one frame.
pub(crate) struct TreeKeyOutcome {
    pub(crate) moved: bool,
    pub(crate) toggled: Option<String>,
    pub(crate) chosen: Option<usize>,
}

/// Handles Up/Down/Left/Right/Enter traversal over `state.rows`.
pub(crate) fn handle_tree_keys(state: &mut State, ui: &Ui) -> TreeKeyOutcome {
    let mut outcome = TreeKeyOutcome {
        moved: false,
        toggled: None,
        chosen: None,
    };
    let count = state.rows.len();
    if count == 0 {
        state.view_state.tree_cursor = None;
        return outcome;
    }
    if let Some(cursor) = state.view_state.tree_cursor
        && cursor >= count
    {
        state.view_state.tree_cursor = Some(count - 1);
    }
    let keys = read_tree_keys(ui);
    if keys.down {
        let next = state
            .view_state
            .tree_cursor
            .map_or(0, |at| (at + 1).min(count - 1));
        state.view_state.tree_cursor = Some(next);
        outcome.moved = true;
    } else if keys.up {
        let next = state
            .view_state
            .tree_cursor
            .map_or(0, |at| at.saturating_sub(1));
        state.view_state.tree_cursor = Some(next);
        outcome.moved = true;
    }
    apply_row_action(state, keys, count, &mut outcome);
    outcome
}

#[derive(Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "five navigation key edge flags sampled from one input frame"
)]
struct TreeKeys {
    up: bool,
    down: bool,
    left: bool,
    right: bool,
    enter: bool,
}

fn read_tree_keys(ui: &Ui) -> TreeKeys {
    ui.input(|input| {
        let bare = !input.modifiers.alt && !input.modifiers.command;
        TreeKeys {
            up: bare && input.key_pressed(Key::ArrowUp),
            down: bare && input.key_pressed(Key::ArrowDown),
            left: bare && input.key_pressed(Key::ArrowLeft),
            right: bare && input.key_pressed(Key::ArrowRight),
            enter: bare && input.key_pressed(Key::Enter),
        }
    })
}

fn apply_row_action(state: &mut State, keys: TreeKeys, count: usize, outcome: &mut TreeKeyOutcome) {
    let Some(cursor) = state.view_state.tree_cursor else {
        return;
    };
    let Some(row) = state.rows.get(cursor).cloned() else {
        return;
    };
    match row {
        Row::Folder { path, open, .. } => {
            if keys.enter || (keys.right && !open) || (keys.left && open) {
                outcome.toggled = Some(path);
            } else if keys.right && cursor + 1 < count {
                state.view_state.tree_cursor = Some(cursor + 1);
                outcome.moved = true;
            } else if keys.left
                && let Some(parent) = tree::parent_row(&state.rows, cursor)
            {
                state.view_state.tree_cursor = Some(parent);
                outcome.moved = true;
            }
        }
        Row::Entry { entry, .. } => {
            if keys.enter {
                outcome.chosen = Some(entry);
            } else if keys.left
                && let Some(parent) = tree::parent_row(&state.rows, cursor)
            {
                state.view_state.tree_cursor = Some(parent);
                outcome.moved = true;
            }
        }
    }
}

fn nothing_selected(ui: &mut Ui) {
    ui.label("No record selected");
}

/// The Text tab with line numbers, virtualized scrolling, and scoped search highlight.
pub(crate) fn text(state: &mut State, ui: &mut Ui) {
    if state.selected.is_none() {
        nothing_selected(ui);
        return;
    }
    state.want_text();
    let Some(result) = state.text.clone() else {
        ui.spinner();
        return;
    };
    match result {
        Ok(text) => {
            if ui.button("Copy text").clicked() {
                ui.ctx().copy_text(text.clone());
            }
            draw_numbered_text(state, &text, ui);
        }
        Err(why) => {
            ErrorBanner::show(ui, Severity::Error, &format!("Refused: {why}"));
        }
    }
}

fn draw_numbered_text(state: &mut State, text: &str, ui: &mut Ui) {
    let lines: Vec<&str> = text.split('\n').collect();
    let matches =
        if state.view_state.text_search_open && !state.view_state.text_search_query.is_empty() {
            text_nav::find_text_matches(text, &state.view_state.text_search_query)
        } else {
            Vec::new()
        };
    let active_match_idx =
        (!matches.is_empty()).then(|| state.view_state.text_search_current.min(matches.len() - 1));
    let row_height = ui.text_style_height(&egui::TextStyle::Monospace).max(16.0);
    let digits = lines.len().max(1).to_string().len().max(3);
    let mut scroll_target = state.view_state.text_jump_line.take();
    if scroll_target.is_some() {
        state.view_state.text_highlighted_line = scroll_target;
    }
    if std::mem::take(&mut state.view_state.text_search_scroll) == crate::ux::PendingScroll::ToMatch
        && let Some(m_idx) = active_match_idx
        && let Some(m) = matches.get(m_idx)
    {
        scroll_target = Some(m.line);
        state.view_state.text_highlighted_line = Some(m.line);
    }
    let mut scroll = ScrollArea::both()
        .id_salt("text_doc_scroll")
        .auto_shrink(false);
    if let Some(target_line) = scroll_target {
        #[expect(
            clippy::cast_precision_loss,
            reason = "bounded pixel scroll offset for line index"
        )]
        let offset = (target_line as f32) * (row_height + ui.spacing().item_spacing.y);
        scroll = scroll.vertical_scroll_offset(offset.max(0.0));
    }
    let highlighted_line = state.view_state.text_highlighted_line;
    let font_id = egui::TextStyle::Monospace.resolve(ui.style());
    let text_color = ui.visuals().text_color();
    let gutter_color = ui.visuals().weak_text_color();
    scroll.show_rows(ui, row_height, lines.len(), |ui, range| {
        for line_idx in range {
            let line = lines
                .get(line_idx)
                .map_or("", |s| s.strip_suffix('\r').unwrap_or(s));
            let line_bg = if highlighted_line == Some(line_idx) {
                Some(Color32::from_rgba_unmultiplied(70, 125, 210, 45))
            } else {
                None
            };
            let job = build_text_line_job(
                line_idx,
                digits,
                line,
                &matches,
                active_match_idx,
                &font_id,
                text_color,
                gutter_color,
                line_bg,
            );
            ui.label(job);
        }
    });
}

#[expect(
    clippy::too_many_arguments,
    reason = "per-line LayoutJob formatting for line gutter and search highlights"
)]
fn build_text_line_job(
    line_idx: usize,
    digits: usize,
    line: &str,
    matches: &[text_nav::TextMatch],
    active_match_idx: Option<usize>,
    font_id: &FontId,
    text_color: Color32,
    gutter_color: Color32,
    line_bg: Option<Color32>,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    let gutter = format!("{:>digits$} | ", line_idx + 1);
    job.append(
        &gutter,
        0.0,
        TextFormat {
            font_id: font_id.clone(),
            color: gutter_color,
            background: line_bg.unwrap_or(Color32::TRANSPARENT),
            ..Default::default()
        },
    );
    let mut cursor = 0usize;
    for (m_idx, m) in matches.iter().enumerate() {
        if m.line != line_idx || m.line_byte_start < cursor || m.line_byte_end > line.len() {
            continue;
        }
        if m.line_byte_start > cursor {
            job.append(
                &line[cursor..m.line_byte_start],
                0.0,
                TextFormat {
                    font_id: font_id.clone(),
                    color: text_color,
                    background: line_bg.unwrap_or(Color32::TRANSPARENT),
                    ..Default::default()
                },
            );
        }
        let is_active = active_match_idx == Some(m_idx);
        let bg = if is_active {
            Color32::from_rgb(225, 135, 35)
        } else {
            Color32::from_rgb(160, 140, 40)
        };
        job.append(
            &line[m.line_byte_start..m.line_byte_end],
            0.0,
            TextFormat {
                font_id: font_id.clone(),
                color: Color32::BLACK,
                background: bg,
                ..Default::default()
            },
        );
        cursor = m.line_byte_end;
    }
    if cursor < line.len() {
        job.append(
            &line[cursor..],
            0.0,
            TextFormat {
                font_id: font_id.clone(),
                color: text_color,
                background: line_bg.unwrap_or(Color32::TRANSPARENT),
                ..Default::default()
            },
        );
    }
    job
}

/// The Fields tab, showing PC and PS4 layouts with live field search.
pub(crate) fn fields(state: &mut State, ui: &mut Ui) {
    let Some(selected) = &state.selected else {
        nothing_selected(ui);
        return;
    };
    ui.horizontal(|ui| {
        ui.label("Filter");
        ui.add(
            TextEdit::singleline(&mut state.view_state.fields_filter)
                .desired_width(180.0)
                .hint_text("record, field or kind"),
        )
        .accessible_name("Field search");
        if !state.view_state.fields_filter.is_empty()
            && ui
                .small_button("×")
                .on_hover_text("Clear field search")
                .clicked()
        {
            state.view_state.fields_filter.clear();
        }
    });
    let paired = content::paired_fields(selected);
    let rows = content::filter_fields(&paired, &state.view_state.fields_filter);
    ScrollArea::both().auto_shrink(false).show(ui, |ui| {
        egui::Grid::new("fields").striped(true).show(ui, |ui| {
            for heading in [
                "record",
                "field",
                "kind",
                "offset",
                "width",
                "PS4 offset",
                "PS4 width",
            ] {
                ui.strong(heading);
            }
            ui.end_row();
            for row in rows {
                ui.label(row.pc.record);
                ui.label(row.pc.name);
                ui.label(row.pc.kind);
                ui.label(opt_usize(row.pc.offset));
                ui.label(opt_usize(row.pc.width));
                ui.label(opt_usize(row.ps4_offset));
                ui.label(opt_usize(row.ps4_width));
                ui.end_row();
            }
        });
    });
}

fn opt_usize(value: Option<usize>) -> String {
    value.map_or_else(String::new, |n| n.to_string())
}

/// The Hex tab, with ASCII column and hex offset jump.
pub(crate) fn hex(state: &mut State, ui: &mut Ui) {
    let Some(selected) = &state.selected else {
        nothing_selected(ui);
        return;
    };
    let bytes = match &selected.bytes {
        Ok(bytes) => bytes.clone(),
        Err(why) => {
            ErrorBanner::show(ui, Severity::Error, &format!("Not read: {why}"));
            return;
        }
    };
    let pages = content::pages(bytes.len()).max(1);
    ui.label(format!(
        "{} stored bytes, {} decoded bytes in {}",
        selected.stored(),
        bytes.len(),
        selected.archive
    ));
    let jump = hex_controls(state, pages, ui);
    if jump {
        apply_hex_jump(state, bytes.len());
    }
    if let Some(why) = &state.view_state.hex_jump_error {
        ErrorBanner::show(ui, Severity::Warning, why);
    }
    ScrollArea::both().auto_shrink(false).show(ui, |ui| {
        ui.monospace(content::hex_page(&bytes, state.hex_page));
    });
}

fn hex_controls(state: &mut State, pages: usize, ui: &mut Ui) -> bool {
    let mut jump = false;
    ui.horizontal(|ui| {
        if ui.button("Previous page").clicked() {
            state.hex_page = state.hex_page.saturating_sub(1);
        }
        ui.label(format!("page {} of {pages}", state.hex_page + 1));
        if ui.button("Next page").clicked() && state.hex_page + 1 < pages {
            state.hex_page += 1;
        }
        ui.separator();
        ui.label("Offset");
        let input = ui
            .add(
                TextEdit::singleline(&mut state.view_state.hex_jump)
                    .desired_width(90.0)
                    .hint_text("0x0"),
            )
            .accessible_name("Hex offset");
        if input.has_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            jump = true;
        }
        if ui.button("Jump").clicked() {
            jump = true;
        }
    });
    jump
}

fn apply_hex_jump(state: &mut State, len: usize) {
    match content::parse_hex_offset(&state.view_state.hex_jump) {
        Ok(offset) if len > 0 && offset >= len => {
            state.view_state.hex_jump_error =
                Some(format!("offset {offset:#x} is past the end ({len:#x})"));
        }
        Ok(offset) => {
            state.hex_page = content::page_of_offset(offset, len);
            state.view_state.hex_jump_error = None;
        }
        Err(why) => {
            state.view_state.hex_jump_error = Some(why);
        }
    }
}

/// The Dependencies tab, with clickable resolved target buttons.
pub(crate) fn dependencies(state: &mut State, ui: &mut Ui) {
    let Some(root) = &state.dependencies else {
        nothing_selected(ui);
        return;
    };
    let mut expand = None;
    let mut open = None;
    ScrollArea::both().auto_shrink(false).show(ui, |ui| {
        dependency(
            root,
            &state.tree,
            &mut Vec::new(),
            &mut expand,
            &mut open,
            ui,
        );
    });
    if let Some(path) = expand {
        state.expand(&path);
    }
    if let Some(entry) = open {
        state.reveal(entry);
        state.select(entry);
    }
}

fn dependency(
    node: &Dependency,
    tree: &tree::Tree,
    path: &mut Vec<usize>,
    expand: &mut Option<Vec<usize>>,
    open: &mut Option<usize>,
    ui: &mut Ui,
) {
    let line = format!(
        "{} {} [{:?}] {}",
        node.edge(),
        node.node.key,
        node.status(),
        node.completeness()
    );
    let target = if path.is_empty() {
        None
    } else {
        content::dependency_entry(tree, node)
    };
    match &node.children {
        None => {
            ui.horizontal(|ui| {
                if ui.small_button("+ ").clicked() {
                    *expand = Some(path.clone());
                }
                dependency_label(&line, target, open, ui);
            });
        }
        Some(Err(why)) => {
            ErrorBanner::show(ui, Severity::Error, &format!("{line}: {why}"));
        }
        Some(Ok(children)) => {
            dependency_label(&line, target, open, ui);
            ui.indent(path.clone(), |ui| {
                for (at, child) in children.iter().enumerate() {
                    path.push(at);
                    dependency(child, tree, path, expand, open, ui);
                    path.pop();
                }
            });
        }
    }
}

fn dependency_label(line: &str, target: Option<usize>, open: &mut Option<usize>, ui: &mut Ui) {
    if let Some(entry) = target {
        if ui.button(line).clicked() {
            *open = Some(entry);
        }
    } else {
        ui.label(line);
    }
}
