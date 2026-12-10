//! Inline document editing in the Text tab, the Changes staging tab, and the explicit
//! confirmation modal guarding direct archive overwrites.

use crate::edit::{BufferedEdit, EditKey, EditValidation, IoNotice, key_of_selected};
use crate::export_io::{self, ShaderFormat};
use crate::state::State;
use crate::ui::Request;
use crate::ux::{ErrorBanner, Severity, text_nav, views};
use ddon_export::document::TextForm;
use eframe::egui::{self, Key, ScrollArea, TextEdit, Ui};

/// The Text tab with inline JSON editing, file upload, live validation, undo/redo, revert,
/// and scoped in-document search.
pub(crate) fn text_tab(state: &mut State, request: &mut Option<Request>, ui: &mut Ui) {
    let Some(selected) = state.selected.clone() else {
        views::text(state, ui);
        return;
    };
    let key = key_of_selected(&selected);
    text_toolbar(state, request, &key, selected.entry.class, ui);
    if state.view_state.text_search_open {
        text_search_bar(state, &key, ui);
    }
    ui.separator();
    if state
        .edits
        .draft
        .as_ref()
        .is_some_and(|draft| draft.key == key)
    {
        text_draft_editor(state, ui);
        return;
    }
    views::text(state, ui);
}

fn text_search_bar(state: &mut State, key: &EditKey, ui: &mut Ui) {
    let doc_text: Option<String> = state
        .edits
        .draft
        .as_ref()
        .filter(|d| &d.key == key)
        .map(|d| d.text.clone())
        .or_else(|| match &state.text {
            Some(Ok(t)) => Some(t.clone()),
            _ => None,
        });
    let matches = doc_text.as_deref().map_or_default(|text| {
        text_nav::find_text_matches(text, &state.view_state.text_search_query)
    });
    if !matches.is_empty() && state.view_state.text_search_current >= matches.len() {
        state.view_state.text_search_current = 0;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Find in document");
        let resp = ui
            .add(TextEdit::singleline(&mut state.view_state.text_search_query).desired_width(200.0))
            .accessible_name("Find in document");
        if state.view_state.text_search_focus {
            resp.request_focus();
            state.view_state.text_search_focus = false;
        }
        if resp.changed() {
            state.view_state.text_search_current = 0;
            if !matches.is_empty() {
                state.view_state.text_search_scroll = crate::ux::PendingScroll::ToMatch;
            }
        }
        let enter = resp.has_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let shift = ui.input(|i| i.modifiers.shift);
        if state.view_state.text_search_query.is_empty() {
            ui.weak("type to search");
        } else if matches.is_empty() {
            ui.weak("0 matches");
        } else {
            ui.label(format!(
                "{} / {}",
                state.view_state.text_search_current + 1,
                matches.len()
            ));
        }
        let prev_clicked = ui.small_button("Prev").clicked() || (enter && shift);
        let next_clicked = ui.small_button("Next").clicked() || (enter && !shift);
        if prev_clicked && !matches.is_empty() {
            state.view_state.text_search_current = if state.view_state.text_search_current == 0 {
                matches.len() - 1
            } else {
                state.view_state.text_search_current - 1
            };
            state.view_state.text_search_scroll = crate::ux::PendingScroll::ToMatch;
        } else if next_clicked && !matches.is_empty() {
            state.view_state.text_search_current =
                (state.view_state.text_search_current + 1) % matches.len();
            state.view_state.text_search_scroll = crate::ux::PendingScroll::ToMatch;
        }
        if ui
            .small_button("×")
            .on_hover_text("Close find bar")
            .clicked()
        {
            state.view_state.text_search_open = false;
        }
    });
}

fn text_toolbar(
    state: &mut State,
    request: &mut Option<Request>,
    key: &EditKey,
    class: &'static str,
    ui: &mut Ui,
) {
    let editing_this = state
        .edits
        .draft
        .as_ref()
        .is_some_and(|draft| &draft.key == key);
    let is_dirty = state.edits.stack.is_dirty(key);
    let byte_delta = state.edits.entries().get(key).map(BufferedEdit::byte_delta);
    ui.horizontal_wrapped(|ui| {
        if is_dirty {
            let delta = byte_delta.map_or_else(String::new, format_delta);
            ui.strong(format!("Modified ({delta})"));
            ui.separator();
        }
        if editing_this {
            if ui.button("Validate").clicked() {
                state.validate_draft();
            }
            if ui.button("Apply").clicked() {
                let _ = state.apply_draft();
            }
            if ui.button("Cancel").clicked() {
                state.cancel_text_edit();
            }
        } else {
            let text_ready = matches!(state.text, Some(Ok(_)));
            if ui
                .add_enabled(text_ready, egui::Button::new("Edit JSON"))
                .clicked()
            {
                let _ = state.start_text_edit();
            }
            if ui
                .button("Import file...")
                .on_hover_text("Import JSON / YAML or raw bytes into the edit buffer")
                .clicked()
            {
                *request = Some(Request::ImportEditFile {
                    key: key.clone(),
                    class,
                });
            }
            ui.separator();
            text_export_buttons(state, request, class, ui);
        }
        ui.separator();
        if ui
            .add_enabled(state.edits.stack.can_undo(), egui::Button::new("Undo"))
            .on_hover_text("Undo edit (Ctrl+Z)")
            .clicked()
        {
            state.undo_edit();
        }
        if ui
            .add_enabled(state.edits.stack.can_redo(), egui::Button::new("Redo"))
            .on_hover_text("Redo edit (Ctrl+Y)")
            .clicked()
        {
            state.redo_edit();
        }
        if ui
            .add_enabled(is_dirty, egui::Button::new("Revert Entry"))
            .clicked()
        {
            state.revert_entry(key);
        }
        ui.separator();
        if ui
            .selectable_label(state.view_state.text_search_open, "Find...")
            .on_hover_text("Search inside document (Ctrl+F)")
            .clicked()
        {
            state.view_state.text_search_open = !state.view_state.text_search_open;
            if state.view_state.text_search_open {
                state.view_state.text_search_focus = true;
            }
        }
    });
}

fn text_draft_editor(state: &mut State, ui: &mut Ui) {
    if let Some(validation) = state
        .edits
        .draft
        .as_ref()
        .and_then(|draft| draft.validation.clone())
        && let Some((pointer, message)) = show_validation_clickable(ui, &validation)
        && let Some(draft) = state.edits.draft.as_ref()
    {
        let line = pointer
            .as_deref()
            .and_then(|p| text_nav::pointer_to_line(&draft.text, p))
            .or_else(|| text_nav::extract_line_from_error(&message));
        state.view_state.text_jump_line = line;
    }
    let jump_line = state.view_state.text_jump_line.take();
    let search_scroll = std::mem::take(&mut state.view_state.text_search_scroll)
        == crate::ux::PendingScroll::ToMatch;
    if let Some(draft) = state.edits.draft.as_mut() {
        let cursor_range = resolve_draft_cursor_jump(
            &draft.text,
            jump_line,
            search_scroll,
            &state.view_state.text_search_query,
            state.view_state.text_search_current,
        );
        let line_count = draft.text.split('\n').count().max(1);
        let gutter: String = (1..=line_count)
            .map(|n| format!("{n:>4}"))
            .collect::<Vec<_>>()
            .join("\n");
        ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.monospace(gutter);
                let mut output = TextEdit::multiline(&mut draft.text)
                    .code_editor()
                    .desired_width(f32::INFINITY)
                    .desired_rows(24)
                    .show(ui);
                (*output.response).clone().accessible_name("Document JSON");
                if let Some((start, end)) = cursor_range {
                    output
                        .state
                        .cursor
                        .set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(start),
                            egui::text::CCursor::new(end),
                        )));
                    output.state.store(ui.ctx(), output.response.id);
                    output.response.request_focus();
                }
            });
        });
    }
}

fn resolve_draft_cursor_jump(
    text: &str,
    jump_line: Option<usize>,
    search_scroll: bool,
    query: &str,
    current_match: usize,
) -> Option<(usize, usize)> {
    if let Some(line) = jump_line {
        let offset = text_nav::char_offset_of_line(text, line);
        return Some((offset, offset));
    }
    if search_scroll && !query.is_empty() {
        let matches = text_nav::find_text_matches(text, query);
        if let Some(m) = matches.get(current_match.min(matches.len().saturating_sub(1))) {
            return Some((m.doc_char_start, m.doc_char_end));
        }
    }
    None
}

/// The Changes staging tab: modified entries, field-level JSON diffs, byte deltas, validation
/// findings, reference warnings, round-trip checks, and safe write/overwrite actions.
/// Returns `true` when the user clicked a validation error to jump into the Text pane.
pub(crate) fn changes_tab(state: &mut State, request: &mut Option<Request>, ui: &mut Ui) -> bool {
    show_io_notice(state, ui);
    let dirty_count = state.edits.stack.dirty_count();
    let dirty_archives = state.edits.dirty_archives();
    let has_rom = state
        .client_shown()
        .is_some_and(|shown| shown.rom.is_some());

    changes_toolbar(state, request, dirty_count, &dirty_archives, has_rom, ui);
    ui.separator();

    if state.edits.stack.is_empty() {
        ui.label("No pending edits. Open a record in the Text tab and click Edit JSON or Import file... to stage changes in memory.");
        return false;
    }

    changes_table(state, ui);
    ui.separator();
    if let Some(active) = state.edits.selected_change.clone()
        && let Some(edit) = state.edits.entries().get(&active).cloned()
        && let Some((pointer, message)) = show_entry_detail(ui, &edit)
    {
        return state.jump_to_validation_error(&active, pointer.as_deref(), &message);
    }
    false
}

fn show_io_notice(state: &mut State, ui: &mut Ui) {
    let Some(notice) = state.edits.last_io_notice.clone() else {
        return;
    };
    let dismissed = if notice.is_error {
        ErrorBanner::show_dismissible(ui, Severity::Error, &notice.message)
    } else {
        let mut close = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(&notice.message);
            if ui.small_button("Dismiss").clicked() {
                close = true;
            }
        });
        close
    };
    if dismissed {
        state.edits.last_io_notice = None;
    }
}

fn changes_table(state: &mut State, ui: &mut Ui) {
    let keys: Vec<EditKey> = state.edits.entries().keys().cloned().collect();
    if state.edits.selected_change.is_none() {
        state.edits.selected_change = keys.first().cloned();
    }
    let mut inspect_key = None;
    let mut validate_key = None;
    let mut revert_key = None;
    let mut select_key = None;

    ScrollArea::vertical()
        .id_salt("changes_list")
        .max_height(220.0)
        .show(ui, |ui| {
            egui::Grid::new("changes_table")
                .striped(true)
                .show(ui, |ui| {
                    for heading in ["Archive", "Entry", "Class", "Delta", "Status", "Actions"] {
                        ui.strong(heading);
                    }
                    ui.end_row();
                    for key in &keys {
                        let Some(edit) = state.edits.entries().get(key) else {
                            continue;
                        };
                        let selected = state.edits.selected_change.as_ref() == Some(key);
                        ui.label(&edit.key.archive);
                        if ui.selectable_label(selected, &edit.key.entry).clicked() {
                            select_key = Some(key.clone());
                        }
                        ui.label(edit.class);
                        ui.label(format_delta(edit.byte_delta()));
                        ui.label(status_label(&edit.validation));
                        ui.horizontal(|ui| {
                            if ui.small_button("Inspect").clicked() {
                                inspect_key = Some(key.clone());
                            }
                            if ui.small_button("Validate").clicked() {
                                validate_key = Some(key.clone());
                            }
                            if ui.small_button("Revert Entry").clicked() {
                                revert_key = Some(key.clone());
                            }
                        });
                        ui.end_row();
                    }
                });
        });

    if let Some(key) = select_key {
        state.edits.selected_change = Some(key);
    }
    if let Some(key) = inspect_key {
        state.edits.selected_change = Some(key.clone());
        state.select_by_edit_key(&key);
    }
    if let Some(key) = validate_key {
        state.revalidate_entry(&key);
    }
    if let Some(key) = revert_key {
        state.revert_entry(&key);
    }
}

fn changes_toolbar(
    state: &mut State,
    request: &mut Option<Request>,
    dirty_count: usize,
    dirty_archives: &[String],
    has_rom: bool,
    ui: &mut Ui,
) {
    ui.horizontal_wrapped(|ui| {
        if dirty_count == 0 {
            ui.strong("No pending edits");
        } else {
            ui.strong(format!(
                "{dirty_count} modified entries across {} archives",
                dirty_archives.len()
            ));
        }
        ui.separator();
        if ui
            .add_enabled(state.edits.stack.can_undo(), egui::Button::new("Undo"))
            .clicked()
        {
            state.undo_edit();
        }
        if ui
            .add_enabled(state.edits.stack.can_redo(), egui::Button::new("Redo"))
            .clicked()
        {
            state.redo_edit();
        }
        if ui
            .add_enabled(
                !state.edits.stack.is_empty(),
                egui::Button::new("Revert All"),
            )
            .clicked()
        {
            state.revert_all();
        }
        ui.separator();
        if ui
            .add_enabled(dirty_count > 0, egui::Button::new("Save Mod..."))
            .on_hover_text("Write mod.json and edited documents into a separate folder")
            .clicked()
        {
            match state.prepare_save_mod() {
                Ok(bundle) => *request = Some(Request::SaveMod(bundle)),
                Err(errors) => set_error_notice(state, &errors),
            }
        }
        if ui
            .add_enabled(
                !dirty_archives.is_empty(),
                egui::Button::new("Build Modded Archives..."),
            )
            .on_hover_text("Build verified patched .arc files into a separate output folder")
            .clicked()
        {
            match state.build_modded_archives() {
                Ok(bundle) => *request = Some(Request::BuildModdedArchives(bundle)),
                Err(errors) => set_error_notice(state, &errors),
            }
        }
        replace_action_controls(state, dirty_archives, has_rom, ui);
    });
}

fn replace_action_controls(
    state: &mut State,
    dirty_archives: &[String],
    has_rom: bool,
    ui: &mut Ui,
) {
    let can_replace = has_rom && !dirty_archives.is_empty();
    if dirty_archives.len() <= 1 {
        if ui
            .add_enabled(can_replace, egui::Button::new("Replace in Archive..."))
            .on_hover_text("Open confirmation modal before overwriting a client archive")
            .clicked()
            && let Some(archive) = dirty_archives.first()
            && let Err(errors) = state.prepare_replace_in_archive(archive)
        {
            set_error_notice(state, &errors);
        }
        return;
    }
    ui.add_enabled_ui(can_replace, |ui| {
        ui.menu_button("Replace in Archive...", |ui| {
            for archive in dirty_archives {
                if ui.button(archive).clicked() {
                    if let Err(errors) = state.prepare_replace_in_archive(archive) {
                        set_error_notice(state, &errors);
                    }
                    ui.close();
                }
            }
        });
    });
}

fn show_entry_detail(ui: &mut Ui, edit: &BufferedEdit) -> Option<(Option<String>, String)> {
    ui.strong(format!("{} ({})", edit.key.entry, edit.key.archive));
    ui.label(format!(
        "class: {}  |  base_sha256: {}  |  size: {} -> {} ({})",
        edit.class,
        edit.base_sha256,
        edit.base_bytes.len(),
        edit.edited_bytes().len(),
        format_delta(edit.byte_delta())
    ));
    let jumped = show_validation_clickable(ui, &edit.validation);
    ui.separator();
    ui.strong(format!(
        "Field-level diff ({} changes)",
        edit.field_diffs.len()
    ));
    ScrollArea::both()
        .id_salt("changes_diff")
        .auto_shrink(false)
        .show(ui, |ui| {
            if edit.field_diffs.is_empty() {
                ui.label("No field-level JSON differences recorded.");
            } else {
                for change in &edit.field_diffs {
                    ui.monospace(change.summary());
                }
            }
        });
    jumped
}

fn show_validation_clickable(
    ui: &mut Ui,
    validation: &EditValidation,
) -> Option<(Option<String>, String)> {
    let mut jumped = None;
    if let Some(summary) = &validation.round_trip_summary {
        ui.label(format!("Round-trip check: {summary}"));
    }
    if let Some(exceeded) = &validation.round_trip_exceeded {
        ui.horizontal_wrapped(|ui| {
            ErrorBanner::show(
                ui,
                Severity::Error,
                &format!("Tolerance exceeded: {exceeded}"),
            );
            if ui.small_button("Jump to document").clicked() {
                jumped = Some((None, exceeded.clone()));
            }
        });
    }
    for error in &validation.errors {
        let text = match &error.pointer {
            Some(pointer) => format!("{pointer}: {}", error.message),
            None => error.message.clone(),
        };
        ui.horizontal_wrapped(|ui| {
            ErrorBanner::show(ui, Severity::Error, &text);
            if ui.small_button("Jump to field").clicked() {
                jumped = Some((error.pointer.clone(), error.message.clone()));
            }
        });
    }
    for finding in &validation.findings {
        ui.horizontal_wrapped(|ui| {
            ErrorBanner::show(ui, Severity::Error, &format!("Load finding: {finding}"));
            if ui.small_button("Jump to document").clicked() {
                jumped = Some((None, finding.clone()));
            }
        });
    }
    for warning in &validation.reference_warnings {
        ErrorBanner::show(
            ui,
            Severity::Warning,
            &format!("Reference warning: {warning}"),
        );
    }
    if validation.is_valid() && validation.reference_warnings.is_empty() {
        ui.label("Validation passed.");
    }
    jumped
}

/// Explicit confirmation modal guarding direct archive mutation (`Replace in Archive...`).
pub(crate) fn replace_modal(state: &mut State, request: &mut Option<Request>, ui: &Ui) {
    if state.edits.pending_replace.is_none() {
        return;
    }
    let mut cancel = false;
    let mut confirm = false;
    egui::Window::new("Confirm Archive Overwrite")
        .collapsible(false)
        .resizable(true)
        .show(ui.ctx(), |ui| {
            let Some(confirmation) = state.edits.pending_replace.as_mut() else {
                return;
            };
            ErrorBanner::show(
                ui,
                Severity::Warning,
                "This overwrites a client .arc file on disk. Default workflows use Save Mod... or Build Modded Archives... into a separate folder.",
            );
            ui.label(format!("Target path: {}", confirmation.target_path));
            ui.label(format!("Archive: {}", confirmation.archive));
            ui.separator();
            ui.strong(format!("Affected entries ({})", confirmation.entries.len()));
            ScrollArea::vertical()
                .id_salt("replace_modal_entries")
                .max_height(160.0)
                .show(ui, |ui| {
                    for entry in &confirmation.entries {
                        ui.monospace(format!(
                            "{} [{}] {}  base_sha256={}",
                            entry.entry,
                            entry.class,
                            format_delta(entry.byte_delta),
                            entry.base_sha256
                        ));
                    }
                });
            ui.separator();
            if confirmation.preflight_errors.is_empty() {
                ui.label("Pre-flight SHA-256 and read-back verification passed.");
            } else {
                for err in &confirmation.preflight_errors {
                    ErrorBanner::show(ui, Severity::Error, err);
                }
            }
            ui.checkbox(
                &mut confirmation.create_backup,
                "Create .bak backup before overwriting",
            );
            ui.separator();
            let can_confirm = confirmation.preflight_errors.is_empty();
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
                if ui
                    .add_enabled(can_confirm, egui::Button::new("Confirm Overwrite"))
                    .clicked()
                {
                    confirm = true;
                }
            });
        });
    if cancel {
        state.cancel_replace_in_archive();
    } else if confirm {
        match state.confirm_replace_in_archive() {
            Ok(plan) => *request = Some(Request::ReplaceInArchive(plan)),
            Err(err) => set_error_notice(state, &[err]),
        }
    }
}

/// Confirmation modal summarizing staged `.lot`, model, and collision edits from a stage import.
pub(crate) fn stage_import_modal(state: &mut State, ui: &Ui) {
    if state.edits.pending_stage_import.is_none() {
        return;
    }
    let mut cancel = false;
    let mut confirm = false;
    egui::Window::new("Confirm Stage Import Edits")
        .collapsible(false)
        .resizable(true)
        .show(ui.ctx(), |ui| {
            let Some(outcome) = state.edits.pending_stage_import.as_ref() else {
                return;
            };
            ui.strong(format!(
                "Stage st{:04} ({}): {} changed file(s), {} unchanged",
                outcome.stage,
                outcome.scene_name,
                outcome.staged.len(),
                outcome.unchanged_count
            ));
            ui.separator();
            ScrollArea::vertical()
                .id_salt("stage_import_modal_summary")
                .max_height(180.0)
                .show(ui, |ui| {
                    for line in &outcome.summary_lines {
                        ui.label(line);
                    }
                    ui.separator();
                    for item in &outcome.staged {
                        ui.monospace(format!(
                            "{} [{}] {} bytes",
                            item.key.entry,
                            item.class,
                            item.bytes.len()
                        ));
                    }
                });
            ui.separator();
            let count = outcome.staged.len();
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
                if ui.button(format!("Stage {count} Edit(s)")).clicked() {
                    confirm = true;
                }
            });
        });
    if cancel {
        state.cancel_stage_import();
    } else if confirm && let Err(err) = state.confirm_stage_import() {
        set_error_notice(state, &[err]);
    }
}

fn status_label(validation: &EditValidation) -> String {
    if !validation.is_valid() {
        format!(
            "Errors ({})",
            validation.errors.len()
                + validation.findings.len()
                + usize::from(validation.round_trip_exceeded.is_some())
        )
    } else if validation.warning_count() > 0 {
        format!("Warnings ({})", validation.warning_count())
    } else {
        "Valid".to_owned()
    }
}

fn format_delta(delta: i64) -> String {
    if delta > 0 {
        format!("+{delta} B")
    } else {
        format!("{delta} B")
    }
}

fn set_error_notice(state: &mut State, errors: &[String]) {
    state.edits.last_io_notice = Some(IoNotice {
        is_error: true,
        message: errors.join("; "),
    });
}

fn text_export_buttons(state: &mut State, request: &mut Option<Request>, class: &str, ui: &mut Ui) {
    let mut export = None;
    let mut import = None;
    if ui.button("Extract Raw...").clicked() {
        export = Some(
            state
                .selected
                .as_ref()
                .ok_or_else(|| "no record selected".to_owned())
                .and_then(export_io::export_raw),
        );
    }
    if ui.button("Export JSON...").clicked() {
        export = Some(export_io::export_document(state, TextForm::Json));
    }
    if ui.button("Export YAML...").clicked() {
        export = Some(export_io::export_document(state, TextForm::Yaml));
    }
    if class == "rShaderPackage" {
        if ui.button("Export HLSL...").clicked() {
            export = Some(export_io::export_shader(state, ShaderFormat::Hlsl));
        }
        if ui.button("Export WGSL...").clicked() {
            export = Some(export_io::export_shader(state, ShaderFormat::Wgsl));
        }
    } else if class == "rShader2" && ui.button("Export HLSL...").clicked() {
        export = Some(export_io::export_shader(state, ShaderFormat::Hlsl));
    } else if class == "rBrowserFont" {
        if ui.button("Export BMFont + PNG Pages...").clicked() {
            export = Some(export_io::export_font_bmfont(state));
        }
        if ui.button("Import BMFont...").clicked() {
            import = Some(export_io::prepare_font_import(state));
        }
    }
    if let Some(result) = export {
        match result {
            Ok(payload) => *request = Some(Request::Export(payload)),
            Err(why) => set_error_notice(state, &[why]),
        }
    }
    if let Some(result) = import {
        match result {
            Ok(req) => *request = Some(Request::Import(req)),
            Err(why) => set_error_notice(state, &[why]),
        }
    }
}
