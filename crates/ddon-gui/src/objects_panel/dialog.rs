//! Searchable `.gmd` dialogue reader and conversation-graph launcher for `Kind::Dialog`.

use super::data::DialogDetail;
use crate::objects::Kind;
use crate::state::{InspectorFocus, State};
use eframe::egui::{self, ScrollArea, TextEdit, Ui};

/// Draws the rich Dialog panel inside `Pane::ObjectDetails`.
pub(crate) fn show(state: &mut State, detail: &DialogDetail, query: &mut String, ui: &mut Ui) {
    ui.heading(&detail.title);

    let mut open_graph: Option<usize> = None;
    let mut jump_npc = false;
    ui.horizontal_wrapped(|ui| {
        if let Some(first) = detail.graphs.first()
            && ui.button("Open Conversation Graph").clicked()
        {
            open_graph = Some(first.entry);
        }
        if detail.npc_id.is_some() && ui.button("Show NPC in 3D").clicked() {
            jump_npc = true;
        }
        ui.weak(format!("{} messages", detail.messages.len()));
    });

    if detail.graphs.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            ui.weak("Graphs:");
            for graph in &detail.graphs {
                if ui
                    .small_button(format!("{} ({})", graph.label, graph.class))
                    .clicked()
                {
                    open_graph = Some(graph.entry);
                }
            }
        });
    }

    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Search dialogue:");
        ui.add(TextEdit::singleline(query).desired_width(220.0))
            .accessible_name("Search dialogue");
        if !query.is_empty() && ui.small_button("Clear").clicked() {
            query.clear();
        }
    });

    let lower = query.trim().to_ascii_lowercase();
    let filtered: Vec<_> = detail
        .messages
        .iter()
        .filter(|m| {
            !m.text.trim().is_empty()
                && (lower.is_empty()
                    || m.text.to_ascii_lowercase().contains(&lower)
                    || m.key.to_ascii_lowercase().contains(&lower)
                    || m.index.to_string().contains(&lower))
        })
        .collect();

    ui.weak(format!("Showing {} non-empty entries", filtered.len()));
    ui.separator();

    ScrollArea::vertical()
        .id_salt("dialog_reader_rows")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for msg in filtered {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong(format!("#{}", msg.index));
                        if !msg.key.is_empty() {
                            ui.monospace(&msg.key);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Copy").clicked() {
                                ui.ctx().copy_text(msg.text.clone());
                            }
                        });
                    });
                    ui.label(&msg.text);
                });
            }
        });

    if let Some(entry) = open_graph {
        state.reveal(entry);
        state.select(entry);
        state.game.open_inspector = InspectorFocus::Activate;
    } else if jump_npc && let Some(npc_id) = &detail.npc_id {
        state.jump_to(Kind::Npc, npc_id);
    }
}
