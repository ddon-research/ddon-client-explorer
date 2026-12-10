//! In-game style Job, Custom Skill (with clickable level progression), Normal Skill, and
//! Ability browser for `Kind::JobSkill`.

use super::data::{AbilityEntry, CustomSkillEntry, JobSkillDetail, NormalSkillEntry};
use super::{RichPanelState, draw_rgba};
use crate::objects::Kind;
use crate::state::State;
use eframe::egui::{self, ScrollArea, TextEdit, Ui};

/// Draws the rich Job & Skill panel inside `Pane::ObjectDetails`.
pub(crate) fn show(
    state: &mut State,
    detail: &JobSkillDetail,
    panel: &mut RichPanelState,
    ui: &mut Ui,
) {
    match detail {
        JobSkillDetail::Job {
            job_id,
            nn,
            name,
            description,
            start_lv,
            area_id,
            area_rank,
            tutorial_quest,
            master_quest,
            normal_skills,
            custom_skills,
            abilities,
        } => {
            show_job(
                state,
                *job_id,
                nn,
                name,
                description,
                *start_lv,
                *area_id,
                *area_rank,
                *tutorial_quest,
                *master_quest,
                normal_skills,
                custom_skills,
                abilities,
                panel,
                ui,
            );
        }
        JobSkillDetail::CustomSkill {
            nn,
            job_label,
            skill,
        } => {
            show_custom_skill(state, nn, job_label, skill, panel, ui);
        }
        JobSkillDetail::NormalSkill {
            nn,
            job_label,
            skill,
        } => {
            show_normal_skill(state, nn, job_label, skill, panel, ui);
        }
        JobSkillDetail::Ability { ability } => {
            show_ability(ability, panel, ui);
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "job overview rendering parameters"
)]
fn show_job(
    state: &mut State,
    job_id: u32,
    nn: &str,
    name: &str,
    description: &str,
    start_lv: Option<u32>,
    area_id: Option<u32>,
    area_rank: Option<u32>,
    tutorial_quest: Option<u32>,
    master_quest: Option<u32>,
    normal_skills: &[NormalSkillEntry],
    custom_skills: &[CustomSkillEntry],
    abilities: &[AbilityEntry],
    panel: &mut RichPanelState,
    ui: &mut Ui,
) {
    ui.heading(format!("{name} (Job {job_id:02})"));
    if !description.trim().is_empty() {
        ui.label(description);
    }
    let mut jump: Option<(Kind, String)> = None;
    ui.horizontal_wrapped(|ui| {
        if let Some(lv) = start_lv {
            ui.label(format!("Start Lv {lv}"));
        }
        if let Some(area) = area_id.filter(|&a| a != 0)
            && ui
                .button(format!(
                    "Unlock Area {area} (Rank {})",
                    area_rank.unwrap_or(0)
                ))
                .clicked()
        {
            jump = Some((Kind::Area, format!("area:{area}")));
        }
        if let Some(q) = tutorial_quest
            && ui.button(format!("Tutorial Quest q{q:08}")).clicked()
        {
            jump = Some((Kind::Quest, format!("{q:08}")));
        }
        if let Some(q) = master_quest
            && ui.button(format!("Master Quest q{q:08}")).clicked()
        {
            jump = Some((Kind::Quest, format!("{q:08}")));
        }
    });

    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Filter skills:");
        ui.add(TextEdit::singleline(&mut panel.job_query).desired_width(200.0))
            .accessible_name("Filter skills");
    });
    let q = panel.job_query.trim().to_ascii_lowercase();

    ScrollArea::vertical()
        .id_salt(("job_overview", nn))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if let Some(picked) = show_custom_list(custom_skills, &q, panel, ui) {
                jump = Some(picked);
            }
            ui.separator();
            if let Some(picked) = show_normal_list(normal_skills, &q, panel, ui) {
                jump = Some(picked);
            }
            ui.separator();
            if let Some(picked) = show_ability_list(abilities, &q, panel, ui) {
                jump = Some(picked);
            }
        });

    if let Some((kind, id)) = jump {
        state.jump_to(kind, &id);
    }
}

fn show_custom_list(
    custom_skills: &[CustomSkillEntry],
    q: &str,
    panel: &mut RichPanelState,
    ui: &mut Ui,
) -> Option<(Kind, String)> {
    let mut jump = None;
    ui.strong(format!("Custom Skills ({})", custom_skills.len()));
    for cs in custom_skills {
        if !q.is_empty() && !cs.name.to_ascii_lowercase().contains(q) {
            continue;
        }
        ui.horizontal(|ui| {
            if let Some(icon) = &cs.icon {
                draw_rgba(
                    ui,
                    &mut panel.textures,
                    &format!("skill_{}", cs.icon_id),
                    icon,
                    egui::vec2(28.0, 28.0),
                );
            }
            if ui.button(&cs.name).clicked() {
                jump = Some((Kind::JobSkill, cs.object_id.clone()));
            }
            ui.weak(format!("({} levels)", cs.levels.len()));
        });
    }
    jump
}

fn show_normal_list(
    normal_skills: &[NormalSkillEntry],
    q: &str,
    panel: &mut RichPanelState,
    ui: &mut Ui,
) -> Option<(Kind, String)> {
    let mut jump = None;
    ui.strong(format!("Normal Skills ({})", normal_skills.len()));
    for ns in normal_skills {
        if !q.is_empty() && !ns.name.to_ascii_lowercase().contains(q) {
            continue;
        }
        ui.horizontal(|ui| {
            if let Some(icon) = &ns.icon {
                draw_rgba(
                    ui,
                    &mut panel.textures,
                    &format!("skill_{}", ns.icon_id),
                    icon,
                    egui::vec2(28.0, 28.0),
                );
            }
            if ui.button(&ns.name).clicked() {
                jump = Some((Kind::JobSkill, ns.object_id.clone()));
            }
            ui.weak(format!("Lv {} | JP {}", ns.need_lv, ns.need_jp));
        });
    }
    jump
}

fn show_ability_list(
    abilities: &[AbilityEntry],
    q: &str,
    panel: &mut RichPanelState,
    ui: &mut Ui,
) -> Option<(Kind, String)> {
    let mut jump = None;
    ui.strong(format!("Abilities ({})", abilities.len()));
    for ab in abilities {
        if !q.is_empty()
            && !ab.name.to_ascii_lowercase().contains(q)
            && !ab.description.to_ascii_lowercase().contains(q)
        {
            continue;
        }
        ui.horizontal(|ui| {
            if let Some(icon) = &ab.icon {
                draw_rgba(
                    ui,
                    &mut panel.textures,
                    &format!("ability_{}", ab.icon_id),
                    icon,
                    egui::vec2(24.0, 24.0),
                );
            }
            if ui.button(&ab.name).clicked() {
                jump = Some((Kind::JobSkill, ab.object_id.clone()));
            }
            ui.weak(format!("Cost {}", ab.cost));
        });
    }
    jump
}

fn show_custom_skill(
    state: &mut State,
    nn: &str,
    job_label: &str,
    skill: &CustomSkillEntry,
    panel: &mut RichPanelState,
    ui: &mut Ui,
) {
    let mut back_to_job = false;
    ui.horizontal(|ui| {
        if let Some(icon) = &skill.icon {
            draw_rgba(
                ui,
                &mut panel.textures,
                &format!("skill_{}", skill.icon_id),
                icon,
                egui::vec2(48.0, 48.0),
            );
        }
        ui.vertical(|ui| {
            ui.heading(&skill.name);
            ui.horizontal(|ui| {
                ui.weak(format!(
                    "Custom Skill #{} | Icon {} | {job_label}",
                    skill.skill_id, skill.icon_id
                ));
                if ui.small_button(format!("Back to {job_label}")).clicked() {
                    back_to_job = true;
                }
            });
        });
    });

    ui.separator();
    if skill.levels.is_empty() {
        ui.label("No upgrade levels recorded.");
    } else {
        if panel.skill_level >= skill.levels.len() {
            panel.skill_level = 0;
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong("Level:");
            for (i, lv) in skill.levels.iter().enumerate() {
                if ui
                    .selectable_label(panel.skill_level == i, format!("Lv {}", lv.level))
                    .clicked()
                {
                    panel.skill_level = i;
                }
            }
        });
        if let Some(lv) = skill.levels.get(panel.skill_level) {
            ui.separator();
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.strong(format!("Level {}", lv.level));
                ui.horizontal(|ui| {
                    ui.label(format!("Required Job Lv: {}", lv.need_lv));
                    ui.separator();
                    ui.label(format!("Required JP: {}", lv.need_jp));
                });
                ui.separator();
                if lv.description.trim().is_empty() {
                    ui.weak("No description text for this level.");
                } else {
                    ui.label(&lv.description);
                }
            });
        }
    }

    if back_to_job {
        state.jump_to(Kind::JobSkill, &format!("job:{nn}"));
    }
}

fn show_normal_skill(
    state: &mut State,
    nn: &str,
    job_label: &str,
    skill: &NormalSkillEntry,
    panel: &mut RichPanelState,
    ui: &mut Ui,
) {
    let mut back_to_job = false;
    ui.horizontal(|ui| {
        if let Some(icon) = &skill.icon {
            draw_rgba(
                ui,
                &mut panel.textures,
                &format!("skill_{}", skill.icon_id),
                icon,
                egui::vec2(48.0, 48.0),
            );
        }
        ui.vertical(|ui| {
            ui.heading(&skill.name);
            ui.horizontal(|ui| {
                ui.weak(format!("Normal Skill #{} | {job_label}", skill.skill_no));
                if ui.small_button(format!("Back to {job_label}")).clicked() {
                    back_to_job = true;
                }
            });
        });
    });
    ui.separator();
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.label(format!(
            "Required Lv: {} | Required JP: {} | Slot: {} | Category: {}",
            skill.need_lv, skill.need_jp, skill.slot_no, skill.category
        ));
        ui.label(format!(
            "Index: {} | Pre-skill index: {} | Icon ID: {}",
            skill.index, skill.pre_skill_index, skill.icon_id
        ));
        if !skill.description.trim().is_empty() {
            ui.separator();
            ui.label(&skill.description);
        }
    });
    if back_to_job {
        state.jump_to(Kind::JobSkill, &format!("job:{nn}"));
    }
}

fn show_ability(ability: &AbilityEntry, panel: &mut RichPanelState, ui: &mut Ui) {
    ui.horizontal(|ui| {
        if let Some(icon) = &ability.icon {
            draw_rgba(
                ui,
                &mut panel.textures,
                &format!("ability_{}", ability.icon_id),
                icon,
                egui::vec2(48.0, 48.0),
            );
        }
        ui.vertical(|ui| {
            ui.heading(&ability.name);
            ui.weak(format!(
                "Ability #{} | Cost {} | Sort {} | Icon {}",
                ability.ability_id, ability.cost, ability.sort_no, ability.icon_id
            ));
        });
    });
    ui.separator();
    if !ability.description.trim().is_empty() {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.label(&ability.description);
        });
    }
    if ability.is_pawn_disable {
        ui.weak("Disabled for Pawns");
    }
    if !ability.level_params.is_empty() {
        ui.separator();
        ui.strong("Ability Level Parameters");
        egui::Grid::new("ability_level_params")
            .striped(true)
            .show(ui, |ui| {
                ui.strong("Lv");
                ui.strong("Param");
                ui.end_row();
                for &(lv, param) in &ability.level_params {
                    ui.label(lv.to_string());
                    ui.label(param.to_string());
                    ui.end_row();
                }
            });
    }
}
