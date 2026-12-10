//! Egui rendering for the interactive message and parameter table pane ([`super::table`]).

use super::table::{
    CellKind, DelimitedFormat, EditingCell, SortDir, TableCell, TableData, TableState,
    apply_cell_edit,
};
use super::{LedgerBadge, jump_to_key};
use crate::content::Selected;
use crate::edit::{first_validation_failure, key_of_selected};
use crate::export_io;
use crate::state::State;
use crate::ui::Request;
use crate::ux::{ErrorBanner, Severity};
use ddon_client::deps::ResourceKey;
use ddon_export::document::TextForm;
use eframe::egui::{self, Color32, Key, Modifiers, RichText, ScrollArea, TextEdit, Ui};

/// Draws the Table pane.
pub(crate) fn tab(
    state: &mut State,
    table_state: &mut TableState,
    request: &mut Option<Request>,
    ui: &mut Ui,
) {
    let (Some(selected), Some(records)) = (state.selected.clone(), state.records.clone()) else {
        ui.label("No record selected");
        return;
    };
    if !super::shows_table(selected.entry.class) {
        ui.label(format!(
            "No table view of {}: open a message, rTbl2, rTable, rLayout, or XFS record",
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
    draw_header(state, &selected, ui, &data, &visible, table_state, request);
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

fn draw_header(
    state: &State,
    selected: &Selected,
    ui: &mut Ui,
    data: &TableData,
    visible: &[usize],
    table_state: &mut TableState,
    request: &mut Option<Request>,
) {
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
        if ui.button("Export CSV...").clicked() {
            *request = Some(Request::Export(export_io::export_table_delimited(
                selected,
                data,
                visible,
                DelimitedFormat::Csv,
            )));
        }
        if ui.button("Export TSV...").clicked() {
            *request = Some(Request::Export(export_io::export_table_delimited(
                selected,
                data,
                visible,
                DelimitedFormat::Tsv,
            )));
        }
        if ui.button("Import CSV / TSV...").clicked() {
            match export_io::prepare_table_import(state, data) {
                Ok(req) => *request = Some(Request::Import(req)),
                Err(why) => table_state.notice = Some((true, why)),
            }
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
        let is_text = editing.kind == CellKind::Text;
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("Edit cell ({}, {})", editing.row, editing.col));
            let submit = if is_text {
                ui.add(
                    TextEdit::multiline(&mut editing.draft)
                        .desired_width(480.0)
                        .desired_rows(4),
                )
                .accessible_name("Cell value");
                ui.input(|i| {
                    i.modifiers.matches_logically(Modifiers::COMMAND) && i.key_pressed(Key::Enter)
                })
            } else {
                let resp = ui
                    .add(TextEdit::singleline(&mut editing.draft).desired_width(320.0))
                    .accessible_name("Cell value");
                resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
            };
            let hint = if is_text {
                "Apply multiline edit (Ctrl+Enter)"
            } else {
                "Apply edit (Enter)"
            };
            if ui.button("Apply edit").on_hover_text(hint).clicked() || submit {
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
    let spacing = 6.0;
    let row_height = ui.spacing().interact_size.y.max(20.0) + 4.0;
    let total_width = data.col_widths.iter().sum::<f32>()
        + spacing * f32::from(u16::try_from(data.columns.len().saturating_sub(1)).unwrap_or(0));

    ScrollArea::horizontal()
        .id_salt("handler_table_hscroll")
        .auto_shrink(false)
        .show(ui, |ui| {
            draw_column_headers(ui, data, table_state, spacing);
            draw_column_filters(ui, data, table_state, spacing);
            ui.separator();

            let mut vscroll = ScrollArea::vertical()
                .id_salt("handler_table_vscroll")
                .auto_shrink(false);
            if let Some(target_row) = table_state.scroll_to_row.take()
                && let Some(vis_pos) = visible.iter().position(|&r| r == target_row)
            {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "bounded pixel offset for visible row index"
                )]
                let offset = (vis_pos as f32) * (row_height + ui.spacing().item_spacing.y);
                vscroll = vscroll.vertical_scroll_offset(offset.max(0.0));
            }
            vscroll.show_rows(ui, row_height, visible.len(), |ui, range| {
                for vis_idx in range {
                    let Some(&row_idx) = visible.get(vis_idx) else {
                        continue;
                    };
                    let Some(row) = data.rows.get(row_idx) else {
                        continue;
                    };
                    draw_virtual_row(
                        ui,
                        data,
                        row_idx,
                        vis_idx,
                        &row.cells,
                        row_height,
                        total_width,
                        spacing,
                        table_state,
                        jump_target,
                    );
                }
            });
        });
}

fn draw_column_headers(ui: &mut Ui, data: &TableData, table_state: &mut TableState, spacing: f32) {
    let header_h = ui.spacing().interact_size.y;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = spacing;
        for (col_idx, col) in data.columns.iter().enumerate() {
            let col_w = data.col_widths.get(col_idx).copied().unwrap_or(110.0);
            let arrow = match table_state.sort {
                Some((c, SortDir::Asc)) if c == col_idx => " ^",
                Some((c, SortDir::Desc)) if c == col_idx => " v",
                _ => "",
            };
            if ui
                .add_sized(
                    [col_w, header_h],
                    egui::Button::new(format!("{col}{arrow}")),
                )
                .clicked()
            {
                table_state.sort = Some(match table_state.sort {
                    Some((c, SortDir::Asc)) if c == col_idx => (col_idx, SortDir::Desc),
                    _ => (col_idx, SortDir::Asc),
                });
            }
        }
    });
}

fn draw_column_filters(ui: &mut Ui, data: &TableData, table_state: &mut TableState, spacing: f32) {
    let filter_h = ui.spacing().interact_size.y;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = spacing;
        for (col_idx, filter) in table_state.column_filters.iter_mut().enumerate() {
            let col_w = data.col_widths.get(col_idx).copied().unwrap_or(110.0);
            let hint = data.columns.get(col_idx).map_or("filter", String::as_str);
            ui.add_sized(
                [col_w, filter_h],
                TextEdit::singleline(filter).hint_text(format!("filter {hint}")),
            );
        }
    });
}

#[expect(
    clippy::too_many_arguments,
    reason = "virtualized row layout parameters for aligned columns"
)]
fn draw_virtual_row(
    ui: &mut Ui,
    data: &TableData,
    row_idx: usize,
    vis_idx: usize,
    cells: &[TableCell],
    row_height: f32,
    total_width: f32,
    spacing: f32,
    table_state: &mut TableState,
    jump_target: &mut Option<ResourceKey>,
) {
    let (row_rect, _) = ui.allocate_exact_size(
        egui::vec2(total_width.max(ui.available_width()), row_height),
        egui::Sense::hover(),
    );
    if table_state.highlighted_row == Some(row_idx) {
        ui.painter().rect_filled(
            row_rect,
            2.0,
            Color32::from_rgba_unmultiplied(60, 120, 210, 45),
        );
    } else if vis_idx % 2 == 1 {
        ui.painter()
            .rect_filled(row_rect, 0.0, ui.visuals().faint_bg_color);
    }

    let mut x = row_rect.left();
    for (col_idx, cell) in cells.iter().enumerate() {
        let col_w = data.col_widths.get(col_idx).copied().unwrap_or(110.0);
        let cell_rect =
            egui::Rect::from_min_size(egui::pos2(x, row_rect.top()), egui::vec2(col_w, row_height));
        ui.scope_builder(egui::UiBuilder::new().max_rect(cell_rect), |ui| {
            ui.set_clip_rect(cell_rect.intersect(ui.clip_rect()));
            ui.horizontal(|ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                draw_cell_contents(ui, row_idx, col_idx, cell, table_state, jump_target);
            });
        });
        x += col_w + spacing;
    }
}

fn draw_cell_contents(
    ui: &mut Ui,
    row_idx: usize,
    col_idx: usize,
    cell: &TableCell,
    table_state: &mut TableState,
    jump_target: &mut Option<ResourceKey>,
) {
    let preview = if cell.raw.contains(['\n', '\r']) {
        cell.raw.replace("\r\n", " ").replace(['\n', '\r'], " ")
    } else {
        cell.raw.clone()
    };
    if let Some(pointer) = &cell.pointer
        && cell.kind != CellKind::ReadOnly
    {
        let text = if preview.is_empty() {
            "<empty>"
        } else {
            preview.as_str()
        };
        if ui.selectable_label(false, text).clicked() {
            table_state.highlighted_row = Some(row_idx);
            table_state.editing = Some(EditingCell {
                row: row_idx,
                col: col_idx,
                draft: cell.raw.clone(),
                pointer: pointer.clone(),
                kind: cell.kind,
            });
        }
    } else {
        ui.label(&preview);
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
            let reason = first_validation_failure(&validation);
            table_state.notice = Some((true, format!("Edit refused: {reason}")));
        }
    }
}
