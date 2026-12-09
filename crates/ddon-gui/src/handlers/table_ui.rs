//! Egui rendering for the interactive message and parameter table pane ([`super::table`]).

use super::table::{CellKind, EditingCell, SortDir, TableData, TableState, apply_cell_edit};
use super::{LedgerBadge, jump_to_key};
use crate::content::Selected;
use crate::edit::key_of_selected;
use crate::state::State;
use crate::ux::{ErrorBanner, Severity};
use ddon_client::deps::ResourceKey;
use ddon_export::document::TextForm;
use eframe::egui::{self, Color32, RichText, ScrollArea, TextEdit, Ui};

/// Draws the Table pane.
pub(crate) fn tab(state: &mut State, table_state: &mut TableState, ui: &mut Ui) {
    let (Some(selected), Some(records)) = (state.selected.clone(), state.records.clone()) else {
        ui.label("No record selected");
        return;
    };
    if !super::shows_table(selected.entry.class) {
        ui.label(format!(
            "No table view of {}: open a message, rTbl2, rTable, or XFS record",
            selected.entry.class
        ));
        return;
    }
    table_state.ensure(
        &selected,
        &records,
        state.client_build(),
        state.translating.translation(),
    );
    let data = match &table_state.data {
        None => return drop(ui.spinner()),
        Some(Err(why)) => {
            ErrorBanner::show(ui, Severity::Error, &format!("Table refused: {why}"));
            return;
        }
        Some(Ok(data)) => data.clone(),
    };
    if table_state.column_filters.len() != data.columns.len() {
        table_state.column_filters = vec![String::new(); data.columns.len()];
    }
    let visible = data.visible_rows(
        &table_state.query,
        &table_state.column_filters,
        table_state.sort,
    );
    draw_header(ui, &data, &visible, table_state);
    if let Some((is_err, msg)) = &table_state.notice {
        if *is_err {
            ErrorBanner::show(ui, Severity::Error, msg);
        } else {
            ui.label(msg);
        }
    }
    let mut jump_target: Option<ResourceKey> = None;
    let mut commit_edit: Option<CellCommit> = None;
    draw_inline_editor(ui, table_state, &mut commit_edit);
    draw_grid(ui, &data, &visible, table_state, &mut jump_target);
    if let Some(edit) = commit_edit {
        apply_staged_edit(
            state,
            &selected,
            &data,
            table_state,
            &edit.pointer,
            edit.kind,
            &edit.draft,
        );
    }
    if let Some(key) = jump_target {
        let _ = jump_to_key(state, &key);
    }
}

fn draw_header(ui: &mut Ui, data: &TableData, visible: &[usize], table_state: &mut TableState) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(&data.class);
        draw_ledger_badge(ui, data.ledger.badge);
        ui.label(format!(
            "{} ({} of {} shown)",
            data.subtitle,
            visible.len(),
            data.rows.len()
        ));
        ui.separator();
        ui.label("Search");
        ui.add(TextEdit::singleline(&mut table_state.query).desired_width(180.0))
            .accessible_name("Table search");
        if !table_state.query.is_empty() && ui.small_button("Clear").clicked() {
            table_state.query.clear();
        }
        if ui.button("Copy CSV").clicked() {
            ui.ctx().copy_text(data.to_csv(visible));
            table_state.notice = Some((false, format!("Copied {} rows as CSV", visible.len())));
        }
        if ui.button("Copy TSV").clicked() {
            ui.ctx().copy_text(data.to_tsv(visible));
            table_state.notice = Some((false, format!("Copied {} rows as TSV", visible.len())));
        }
    });
    if !data.ledger.fields.is_empty() {
        ui.collapsing(
            format!("Edit ledger fields ({})", data.ledger.fields.len()),
            |ui| {
                for (path, badge) in &data.ledger.fields {
                    ui.horizontal(|ui| {
                        draw_ledger_badge(ui, *badge);
                        ui.monospace(path);
                    });
                }
            },
        );
    }
    ui.separator();
}

fn draw_ledger_badge(ui: &mut Ui, badge: LedgerBadge) {
    let color = match badge {
        LedgerBadge::Editable => Color32::from_rgb(70, 190, 110),
        LedgerBadge::ByFiles => Color32::from_rgb(220, 175, 65),
        LedgerBadge::Derived => Color32::from_rgb(105, 170, 235),
        LedgerBadge::Opaque => Color32::from_rgb(210, 95, 95),
    };
    ui.label(
        RichText::new(format!("[{}]", badge.label()))
            .color(color)
            .strong(),
    );
}

struct CellCommit {
    pointer: String,
    kind: CellKind,
    draft: String,
}

fn draw_inline_editor(ui: &mut Ui, table_state: &mut TableState, commit: &mut Option<CellCommit>) {
    let mut close = false;
    if let Some(editing) = &mut table_state.editing {
        ui.horizontal(|ui| {
            ui.strong(format!("Edit cell ({}, {})", editing.row, editing.col));
            let resp = ui
                .add(TextEdit::singleline(&mut editing.draft).desired_width(320.0))
                .accessible_name("Cell value");
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("Apply edit").clicked() || enter {
                *commit = Some(CellCommit {
                    pointer: editing.pointer.clone(),
                    kind: editing.kind,
                    draft: editing.draft.clone(),
                });
                close = true;
            }
            if ui.button("Cancel").clicked() {
                close = true;
            }
        });
        ui.separator();
    }
    if close {
        table_state.editing = None;
    }
}

fn draw_grid(
    ui: &mut Ui,
    data: &TableData,
    visible: &[usize],
    table_state: &mut TableState,
    jump_target: &mut Option<ResourceKey>,
) {
    let max_display = visible.len().min(500);
    if visible.len() > max_display {
        ui.weak(format!(
            "Showing first {max_display} of {} matching rows (narrow search or column filters to inspect more)",
            visible.len()
        ));
    }
    ScrollArea::both().auto_shrink(false).show(ui, |ui| {
        egui::Grid::new("handler_table_grid")
            .striped(true)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                for (col_idx, col) in data.columns.iter().enumerate() {
                    let arrow = match table_state.sort {
                        Some((c, SortDir::Asc)) if c == col_idx => " ^",
                        Some((c, SortDir::Desc)) if c == col_idx => " v",
                        _ => "",
                    };
                    if ui.button(format!("{col}{arrow}")).clicked() {
                        table_state.sort = Some(match table_state.sort {
                            Some((c, SortDir::Asc)) if c == col_idx => (col_idx, SortDir::Desc),
                            _ => (col_idx, SortDir::Asc),
                        });
                    }
                }
                ui.end_row();
                for (col_idx, filter) in table_state.column_filters.iter_mut().enumerate() {
                    let hint = data.columns.get(col_idx).map_or("filter", String::as_str);
                    ui.add(
                        TextEdit::singleline(filter)
                            .hint_text(format!("filter {hint}"))
                            .desired_width(110.0),
                    );
                }
                ui.end_row();
                for &row_idx in visible.iter().take(max_display) {
                    let Some(row) = data.rows.get(row_idx) else {
                        continue;
                    };
                    for (col_idx, cell) in row.cells.iter().enumerate() {
                        ui.horizontal(|ui| {
                            if let Some(pointer) = &cell.pointer
                                && cell.kind != CellKind::ReadOnly
                            {
                                let text = if cell.raw.is_empty() {
                                    "<empty>"
                                } else {
                                    cell.raw.as_str()
                                };
                                if ui.selectable_label(false, text).clicked() {
                                    table_state.editing = Some(EditingCell {
                                        row: row_idx,
                                        col: col_idx,
                                        draft: cell.raw.clone(),
                                        pointer: pointer.clone(),
                                        kind: cell.kind,
                                    });
                                }
                            } else {
                                ui.label(&cell.raw);
                            }
                            if let Some(badge) = &cell.badge {
                                ui.label(
                                    RichText::new(format!("[{badge}]"))
                                        .small()
                                        .color(Color32::from_rgb(130, 200, 255)),
                                );
                            }
                            if let Some(jump) = &cell.jump
                                && ui.small_button(format!("-> {}", jump.label)).clicked()
                            {
                                *jump_target = Some(jump.key.clone());
                            }
                        });
                    }
                    ui.end_row();
                }
            });
    });
}

fn apply_staged_edit(
    state: &mut State,
    selected: &Selected,
    data: &TableData,
    table_state: &mut TableState,
    pointer: &str,
    kind: CellKind,
    draft: &str,
) {
    let key = key_of_selected(selected);
    let updated_json = match apply_cell_edit(&data.document, pointer, kind, draft) {
        Ok(json) => json,
        Err(why) => {
            table_state.notice = Some((true, why));
            return;
        }
    };
    match state.stage_document_edit(key, selected.entry.class, &updated_json, TextForm::Json) {
        Ok(()) => {
            table_state.invalidate();
            table_state.notice = Some((false, format!("Staged edit at `{pointer}`")));
        }
        Err(validation) => {
            let reason = validation
                .errors
                .first()
                .map_or("validation failed", |e| e.message.as_str());
            table_state.notice = Some((true, format!("Edit refused: {reason}")));
        }
    }
}
