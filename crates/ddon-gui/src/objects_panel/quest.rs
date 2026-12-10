//! Structured Quest overview, `.qtd`/`.gmd` text entries, markers, and NPC/Stage/Map jump
//! links for `Kind::Quest`.

use super::data_quest::QuestDetail;
use crate::objects::Kind;
use crate::state::State;
use eframe::egui::{self, ScrollArea, Ui};
use std::collections::BTreeSet;

/// Draws the rich Quest panel inside `Pane::ObjectDetails`.
pub(crate) fn show(state: &mut State, detail: &QuestDetail, ui: &mut Ui) {
    let title = if detail.name.is_empty() {
        format!("Quest {}", detail.id)
    } else {
        format!("{} ({})", detail.name, detail.id)
    };
    ui.heading(title);
    if detail.is_cycle {
        ui.weak("Cycle Quest");
    }
    if !detail.sequences.is_empty() {
        ui.weak(format!("Sequences (qsq): {:?}", detail.sequences));
    }
    for line in &detail.extra_lines {
        ui.label(line);
    }

    let mut jump: Option<(Kind, String)> = None;
    if !detail.linked_stages.is_empty() || !detail.linked_npcs.is_empty() {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let mut seen_maps = BTreeSet::new();
            for (st, map) in &detail.linked_stages {
                if ui.button(format!("Stage st{st:04}")).clicked() {
                    jump = Some((Kind::Stage, st.to_string()));
                }
                if let Some(m) = map
                    && seen_maps.insert(m.clone())
                    && ui.button(format!("Map: {m}")).clicked()
                {
                    jump = Some((Kind::Map, m.clone()));
                }
            }
            for &(npc_id, has_dialog) in &detail.linked_npcs {
                if ui.button(format!("NPC n{npc_id:04}")).clicked() {
                    jump = Some((Kind::Npc, npc_id.to_string()));
                }
                if has_dialog && ui.button(format!("Dialog n{npc_id:04}")).clicked() {
                    jump = Some((Kind::Dialog, format!("n{npc_id:04}")));
                }
            }
        });
    }

    if !detail.markers.is_empty() {
        ui.separator();
        ui.strong("Objectives / Map Markers");
        for m in &detail.markers {
            ui.label(format!(
                "Stage st{:04}: {} markers",
                m.stage_no, m.marker_count
            ));
        }
    }

    ui.separator();
    ScrollArea::vertical()
        .id_salt(("quest_detail_scroll", &detail.id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if !detail.text_entries.is_empty() {
                ui.strong("Quest Summary & Objectives");
                for entry in &detail.text_entries {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.strong(entry.kind_label);
                        ui.label(&entry.text);
                    });
                }
                ui.separator();
            }
            if !detail.gmd_lines.is_empty() {
                ui.strong(format!("Quest Messages ({})", detail.gmd_lines.len()));
                for row in &detail.gmd_lines {
                    if row.text.trim().is_empty() {
                        continue;
                    }
                    ui.horizontal(|ui| {
                        ui.strong(format!("#{}", row.index));
                        if !row.key.is_empty() {
                            ui.monospace(&row.key);
                        }
                        ui.label(&row.text);
                    });
                }
            }
        });

    if let Some((kind, id)) = jump {
        state.jump_to(kind, &id);
    }
}
