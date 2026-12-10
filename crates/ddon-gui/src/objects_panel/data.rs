//! Structured data models and loaders for Dialog and Job & Skill panels.

use crate::content::Records;
use crate::objects::{
    Object, TALK_FOLDER, entries_by_ext, find_by_suffix, find_entry_by_id, read_entry, read_gmd,
    read_gmd_keyed, read_gmd_messages,
};
use crate::picture::{self, Rgba};
use crate::tree::Tree;
use ddon_client::core::Resource;
use ddon_client::enrich::{ABILITY_INFO, ABILITY_NAMES, JOB_NAMES};
use ddon_client::gui_message::GuiMessage;
use ddon_client::tbl2::{
    AcquirementAbilityData, AcquirementCustomSkillData, AcquirementNormalSkillData, JobMasterCtrl,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// A single message row inside a `.gmd` dialog table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogMessage {
    /// Zero-based index inside the `.gmd` message array.
    pub index: usize,
    /// Optional key name from the `.gmd` index table.
    pub key: String,
    /// Decoded UTF-8 message text.
    pub text: String,
}

/// A linked conversation or state graph entry (`.fsm`, `.sce`, `.pqt`) for a dialog object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogGraphLink {
    /// Tree entry index.
    pub entry: usize,
    /// Display label.
    pub label: String,
    /// Resource class (`rAIFSM`, `rScenario`, `rPawnQuestTalk`).
    pub class: &'static str,
}

/// Loaded payload for a `Kind::Dialog` object.
#[derive(Debug, Clone)]
pub struct DialogDetail {
    /// Object id (`n0007` or message path).
    pub id: String,
    /// Display title.
    pub title: String,
    /// Resolved `.gmd` message entries.
    pub messages: Vec<DialogMessage>,
    /// Linked `.fsm`/`.sce`/`.pqt` graph entries.
    pub graphs: Vec<DialogGraphLink>,
    /// Linked NPC id when `id` is `nNNNN`.
    pub npc_id: Option<String>,
}

/// Decodes `bytes` as a `.gmd` table into `(index, key, text)` rows.
pub(crate) fn read_gmd_rows(bytes: &[u8]) -> Vec<DialogMessage> {
    let Ok(GuiMessage::V10302(package)) = GuiMessage::read(bytes, ddon_client::Layout::Pc) else {
        return Vec::new();
    };
    let mut index_keys: BTreeMap<usize, String> = BTreeMap::new();
    for idx in &package.indices {
        if let Ok(pos) = usize::try_from(idx.index) {
            let name = String::from_utf8_lossy(idx.name.as_bytes()).into_owned();
            index_keys.entry(pos).or_insert(name);
        }
    }
    package
        .messages
        .iter()
        .enumerate()
        .map(|(index, msg)| DialogMessage {
            index,
            key: index_keys.remove(&index).unwrap_or_default(),
            text: String::from_utf8_lossy(msg.as_bytes()).into_owned(),
        })
        .collect()
}

/// Loads [`DialogDetail`] for a chosen `Kind::Dialog` object.
pub fn load_dialog(records: &Records, tree: &Tree, object: &Object) -> DialogDetail {
    let mut messages = Vec::new();
    let mut graphs = Vec::new();
    let npc_id = object
        .id
        .strip_prefix('n')
        .or_else(|| object.id.strip_prefix('N'))
        .filter(|rest| rest.len() == 4 && rest.bytes().all(|b| b.is_ascii_digit()))
        .map(|rest| rest.trim_start_matches('0').to_owned())
        .map(|trimmed| {
            if trimmed.is_empty() {
                "0".to_owned()
            } else {
                trimmed
            }
        });

    if object.id.contains('/') {
        if let Some(idx) = find_entry_by_id(tree, &object.id, Some(GuiMessage::CLASS))
            && let Ok(bytes) = records.read_held(&tree.entries[idx].held)
        {
            messages = read_gmd_rows(&bytes);
        }
    } else {
        let gmd_path = format!("{TALK_FOLDER}{}", object.id);
        let mut arcs = BTreeSet::new();
        for entry in &tree.entries {
            if entry.path.eq_ignore_ascii_case(&gmd_path) {
                if entry.class == GuiMessage::CLASS
                    && messages.is_empty()
                    && let Ok(bytes) = records.read_held(&entry.held)
                {
                    messages = read_gmd_rows(&bytes);
                }
                if let Some(arc) = entry.archive {
                    arcs.insert(arc);
                }
            }
        }
        let stem_lower = object.id.to_ascii_lowercase();
        for (idx, entry) in tree.entries.iter().enumerate() {
            if !matches!(entry.class, "rAIFSM" | "rScenario" | "rPawnQuestTalk") {
                continue;
            }
            let in_arc = entry.archive.is_some_and(|a| arcs.contains(&a));
            let name_matches = entry.name().to_ascii_lowercase().contains(&stem_lower);
            if in_arc || name_matches {
                graphs.push(DialogGraphLink {
                    entry: idx,
                    label: entry.slashed(),
                    class: entry.class,
                });
            }
        }
    }

    let title = if object.name.is_empty() {
        object.id.clone()
    } else {
        format!("{} ({})", object.name, object.id)
    };
    DialogDetail {
        id: object.id.clone(),
        title,
        messages,
        graphs,
        npc_id,
    }
}

/// Summary of a normal skill linked to a job.
#[derive(Debug, Clone)]
pub struct NormalSkillEntry {
    /// Object identifier (`nsd:NN:idx`).
    pub object_id: String,
    /// Resolved skill name.
    pub name: String,
    /// Resolved skill description.
    pub description: String,
    /// Internal skill number.
    pub skill_no: u16,
    /// Skill index in the table.
    pub index: u8,
    /// Skill category id.
    pub category: u8,
    /// Equipment slot number.
    pub slot_no: u8,
    /// Prerequisite skill index.
    pub pre_skill_index: u8,
    /// Required job level.
    pub need_lv: u16,
    /// Required JP cost.
    pub need_jp: u32,
    /// Icon identifier.
    pub icon_id: u16,
    /// Decoded skill icon texture, if present.
    pub icon: Option<Arc<Rgba>>,
}

/// One level step of a custom skill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillLevelEntry {
    /// One-based skill level number.
    pub level: usize,
    /// Required job level.
    pub need_lv: u16,
    /// Required JP cost.
    pub need_jp: u32,
    /// Level-specific description text.
    pub description: String,
}

/// Summary of a custom skill and all of its upgrade levels.
#[derive(Debug, Clone)]
pub struct CustomSkillEntry {
    /// Object identifier (`csd:NN:id`).
    pub object_id: String,
    /// Custom skill id.
    pub skill_id: u16,
    /// Resolved skill name.
    pub name: String,
    /// Icon identifier.
    pub icon_id: u16,
    /// Decoded skill icon texture, if present.
    pub icon: Option<Arc<Rgba>>,
    /// Per-level upgrade requirements and descriptions.
    pub levels: Vec<SkillLevelEntry>,
}

/// Summary of an ability (`abd`).
#[derive(Debug, Clone)]
pub struct AbilityEntry {
    /// Object identifier (`abd:id`).
    pub object_id: String,
    /// Ability id.
    pub ability_id: u16,
    /// Resolved ability name.
    pub name: String,
    /// Resolved ability description.
    pub description: String,
    /// Ability equip cost.
    pub cost: u16,
    /// Sort order index.
    pub sort_no: u16,
    /// Whether pawns are barred from equipping this ability.
    pub is_pawn_disable: bool,
    /// Icon identifier.
    pub icon_id: u16,
    /// Decoded ability icon texture, if present.
    pub icon: Option<Arc<Rgba>>,
    /// Per-level `(lv, param)` table entries.
    pub level_params: Vec<(i32, i32)>,
}

/// Loaded payload for `Kind::JobSkill`.
#[derive(Debug, Clone)]
pub enum JobSkillDetail {
    /// Job overview linking normal skills, custom skills, and abilities.
    Job {
        /// Numeric job id.
        job_id: u32,
        /// Zero-padded two-digit job suffix.
        nn: String,
        /// Resolved job name.
        name: String,
        /// Resolved job description.
        description: String,
        /// Starting job level from `rJobMasterCtrl`.
        start_lv: Option<u32>,
        /// Unlock area id from `rJobMasterCtrl`.
        area_id: Option<u32>,
        /// Unlock area rank from `rJobMasterCtrl`.
        area_rank: Option<u32>,
        /// Optional job tutorial quest id.
        tutorial_quest: Option<u32>,
        /// Optional job master tutorial quest id.
        master_quest: Option<u32>,
        /// Normal skills belonging to this job.
        normal_skills: Vec<NormalSkillEntry>,
        /// Custom skills belonging to this job.
        custom_skills: Vec<CustomSkillEntry>,
        /// Abilities loaded from `.abd`.
        abilities: Vec<AbilityEntry>,
    },
    /// Individual normal skill detail.
    NormalSkill {
        /// Two-digit job suffix.
        nn: String,
        /// Job display label.
        job_label: String,
        /// Normal skill data.
        skill: NormalSkillEntry,
    },
    /// Individual custom skill detail with level steps.
    CustomSkill {
        /// Two-digit job suffix.
        nn: String,
        /// Job display label.
        job_label: String,
        /// Custom skill data.
        skill: CustomSkillEntry,
    },
    /// Individual ability detail.
    Ability {
        /// Ability data.
        ability: AbilityEntry,
    },
}

/// Resolves a skill or ability `.tex` icon by `icon_id`.
pub(crate) fn load_skill_icon(
    records: &Records,
    tree: &Tree,
    is_ability: bool,
    icon_id: u16,
) -> Option<Arc<Rgba>> {
    if icon_id == 0 {
        return None;
    }
    let prefix = if is_ability { "ability" } else { "skill" };
    let direct = format!("ui/uGUISkill/ui/00_common/{prefix}/{prefix}_{icon_id:04}_ID.tex");
    if let Some(raw) = records.file(&direct)
        && let Ok(rgba) = picture::texture_rgba(&raw)
    {
        return Some(Arc::new(rgba));
    }
    let suffix = format!("/{prefix}_{icon_id:04}_id");
    let idx = find_by_suffix(tree, &suffix, Some("rTexture"))?;
    let raw = records.read_held(&tree.entries[idx].held).ok()?;
    picture::texture_rgba(&raw).ok().map(Arc::new)
}

fn load_job_names(records: &Records, tree: &Tree) -> BTreeMap<u32, String> {
    let mut out = BTreeMap::new();
    let parsed = records
        .file(JOB_NAMES)
        .and_then(|b| read_gmd_keyed(&b))
        .or_else(|| {
            find_by_suffix(tree, "/job_name.gmd", Some(GuiMessage::CLASS))
                .and_then(|idx| records.read_held(&tree.entries[idx].held).ok())
                .and_then(|b| read_gmd_keyed(&b))
        });
    let Some((msgs, keys)) = parsed else {
        return out;
    };
    for (k, v) in keys {
        if let Some(id) = k
            .strip_prefix("JOB_NAME_")
            .and_then(|n| n.parse::<u32>().ok())
        {
            out.insert(id, v);
        }
    }
    for (i, msg) in msgs.into_iter().enumerate() {
        if let Ok(id) = u32::try_from(i)
            && !msg.trim().is_empty()
        {
            out.entry(id).or_insert(msg);
        }
    }
    out
}

fn skill_messages(records: &Records, tree: &Tree, suffix: &str) -> Vec<String> {
    find_by_suffix(tree, suffix, Some(GuiMessage::CLASS))
        .and_then(|idx| tree.entries.get(idx))
        .and_then(|e| read_gmd_messages(records, e))
        .unwrap_or_default()
}

fn load_normal_skills_for(records: &Records, tree: &Tree, nn: &str) -> Vec<NormalSkillEntry> {
    let Some(idx) = find_by_suffix(tree, &format!("/normal_skill_data_{nn}.nsd"), None) else {
        return Vec::new();
    };
    let Some(AcquirementNormalSkillData::V5(body)) = read_entry(records, &tree.entries[idx]) else {
        return Vec::new();
    };
    let names = skill_messages(records, tree, &format!("/normal_skill_name_{nn}.gmd"));
    let infos = skill_messages(records, tree, &format!("/normal_skill_info_{nn}.gmd"));
    body.records
        .into_iter()
        .enumerate()
        .map(|(i, row)| {
            let name = names
                .get(usize::from(row.msg_index))
                .filter(|s| !s.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| format!("Normal Skill #{}", row.skill_no));
            let description = infos
                .get(usize::from(row.msg_index))
                .cloned()
                .unwrap_or_default();
            NormalSkillEntry {
                object_id: format!("nsd:{nn}:{i}"),
                name,
                description,
                skill_no: row.skill_no,
                index: row.index,
                category: row.category,
                slot_no: row.slot_no,
                pre_skill_index: row.pre_skill_index,
                need_lv: row.need_lv,
                need_jp: row.need_jp,
                icon_id: row.icon_id,
                icon: load_skill_icon(records, tree, false, row.icon_id),
            }
        })
        .collect()
}

fn load_custom_skills_for(records: &Records, tree: &Tree, nn: &str) -> Vec<CustomSkillEntry> {
    let Some(idx) = find_by_suffix(tree, &format!("/costom_skill_data_{nn}.csd"), None) else {
        return Vec::new();
    };
    let Some(AcquirementCustomSkillData::V1(body)) = read_entry(records, &tree.entries[idx]) else {
        return Vec::new();
    };
    let names = skill_messages(records, tree, &format!("/custom_skill_name_{nn}.gmd"));
    let infos = skill_messages(records, tree, &format!("/custom_skill_info_{nn}.gmd"));
    body.records
        .into_iter()
        .map(|row| {
            let name = names
                .get(usize::from(row.msg_name_index))
                .filter(|s| !s.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| format!("Custom Skill #{}", row.id));
            let levels = row
                .lv_array
                .0
                .into_iter()
                .enumerate()
                .map(|(lv_i, lv)| SkillLevelEntry {
                    level: lv_i + 1,
                    need_lv: lv.need_lv,
                    need_jp: lv.need_jp,
                    description: infos
                        .get(usize::from(lv.msg_exp_index))
                        .cloned()
                        .unwrap_or_default(),
                })
                .collect();
            CustomSkillEntry {
                object_id: format!("csd:{nn}:{}", row.id),
                skill_id: row.id,
                name,
                icon_id: row.icon_id,
                icon: load_skill_icon(records, tree, false, row.icon_id),
                levels,
            }
        })
        .collect()
}

fn load_all_abilities(records: &Records, tree: &Tree) -> Vec<AbilityEntry> {
    let names = records
        .file(ABILITY_NAMES)
        .and_then(|b| read_gmd(&b))
        .or_else(|| {
            find_by_suffix(tree, "/ability_name.gmd", Some(GuiMessage::CLASS))
                .and_then(|idx| read_gmd_messages(records, &tree.entries[idx]))
        })
        .unwrap_or_default();
    let infos = records
        .file(ABILITY_INFO)
        .and_then(|b| read_gmd(&b))
        .or_else(|| {
            find_by_suffix(tree, "/ability_info.gmd", Some(GuiMessage::CLASS))
                .and_then(|idx| read_gmd_messages(records, &tree.entries[idx]))
        })
        .unwrap_or_default();
    let abl = entries_by_ext(tree, "abl")
        .first()
        .and_then(|(_, e)| read_entry::<ddon_client::ability_list::AbilityList>(records, e));

    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for (_, entry) in entries_by_ext(tree, "abd") {
        let Some(AcquirementAbilityData::V3(body)) = read_entry(records, entry) else {
            continue;
        };
        for row in body.records {
            if !seen.insert(row.id) {
                continue;
            }
            let name = names
                .get(usize::from(row.msg_name_index))
                .filter(|s| !s.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| format!("Ability #{}", row.id));
            let description = infos
                .get(usize::from(row.msg_exp_index))
                .cloned()
                .unwrap_or_default();
            let mut level_params = Vec::new();
            if let Some(ddon_client::ability_list::AbilityList::V8(list)) = &abl
                && let Some(data) = list.abilities.0.get(usize::from(row.id))
            {
                for group in &data.params.0 {
                    for p in &group.data.0 {
                        level_params.push((p.lv, p.param));
                    }
                }
            }
            out.push(AbilityEntry {
                object_id: format!("abd:{}", row.id),
                ability_id: row.id,
                name,
                description,
                cost: row.cost,
                sort_no: row.sort_no,
                is_pawn_disable: row.is_pawn_disable.0,
                icon_id: row.icon_id,
                icon: load_skill_icon(records, tree, true, row.icon_id),
                level_params,
            });
        }
    }
    out
}

/// Loads [`JobSkillDetail`] for a chosen `Kind::JobSkill` object.
///
/// # Errors
///
/// Returns an error if the job or skill id cannot be parsed or is absent.
pub fn load_job_skill(
    records: &Records,
    tree: &Tree,
    object: &Object,
) -> Result<JobSkillDetail, String> {
    let job_names = load_job_names(records, tree);
    let label_for = |nn: &str| {
        nn.parse::<u32>()
            .ok()
            .and_then(|id| job_names.get(&id))
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| format!("Job {nn}"))
    };
    if let Some(nn) = object.id.strip_prefix("job:") {
        return load_job_overview(records, tree, nn, &label_for(nn));
    }
    if let Some(rest) = object.id.strip_prefix("nsd:")
        && let Some((nn, idx_str)) = rest.split_once(':')
    {
        let idx: usize = idx_str
            .parse()
            .map_err(|_| format!("{idx_str}: invalid normal skill index"))?;
        let skill = load_normal_skills_for(records, tree, nn)
            .into_iter()
            .nth(idx)
            .ok_or_else(|| format!("normal skill {idx} not found"))?;
        return Ok(JobSkillDetail::NormalSkill {
            nn: nn.to_owned(),
            job_label: label_for(nn),
            skill,
        });
    }
    if let Some(rest) = object.id.strip_prefix("csd:")
        && let Some((nn, skill_id_str)) = rest.split_once(':')
    {
        let target_id: u16 = skill_id_str
            .parse()
            .map_err(|_| format!("{skill_id_str}: invalid custom skill id"))?;
        let skill = load_custom_skills_for(records, tree, nn)
            .into_iter()
            .find(|s| s.skill_id == target_id)
            .ok_or_else(|| format!("custom skill {target_id} not found"))?;
        return Ok(JobSkillDetail::CustomSkill {
            nn: nn.to_owned(),
            job_label: label_for(nn),
            skill,
        });
    }
    if let Some(ab_str) = object.id.strip_prefix("abd:") {
        let target_id: u16 = ab_str
            .parse()
            .map_err(|_| format!("{ab_str}: invalid ability id"))?;
        let ability = load_all_abilities(records, tree)
            .into_iter()
            .find(|a| a.ability_id == target_id)
            .ok_or_else(|| format!("ability {target_id} not found"))?;
        return Ok(JobSkillDetail::Ability { ability });
    }
    Err(format!("{}: unknown job/skill id", object.id))
}

fn load_job_overview(
    records: &Records,
    tree: &Tree,
    nn: &str,
    name: &str,
) -> Result<JobSkillDetail, String> {
    let job_id: u32 = nn.parse().map_err(|_| format!("{nn}: invalid job id"))?;
    let job_infos = skill_messages(records, tree, "/job_info.gmd");
    let description = usize::try_from(job_id)
        .ok()
        .and_then(|i| job_infos.get(i).cloned())
        .unwrap_or_default();
    let mut ctrl_found = None;
    for (_, entry) in entries_by_ext(tree, "jmc") {
        if let Some(JobMasterCtrl::V256(body)) = read_entry(records, entry)
            && let Some(ctrl) = body.records.into_iter().find(|r| r.job_id == job_id)
        {
            ctrl_found = Some(ctrl);
            break;
        }
    }
    Ok(JobSkillDetail::Job {
        job_id,
        nn: nn.to_owned(),
        name: name.to_owned(),
        description,
        start_lv: ctrl_found.as_ref().map(|c| c.start_job_level),
        area_id: ctrl_found.as_ref().map(|c| c.area_id),
        area_rank: ctrl_found.as_ref().map(|c| c.area_rank),
        tutorial_quest: ctrl_found
            .as_ref()
            .map(|c| c.job_tutorial_quest_id)
            .filter(|&q| q != 0),
        master_quest: ctrl_found
            .as_ref()
            .map(|c| c.job_master_tutorial_quest_id)
            .filter(|&q| q != 0),
        normal_skills: load_normal_skills_for(records, tree, nn),
        custom_skills: load_custom_skills_for(records, tree, nn),
        abilities: load_all_abilities(records, tree),
    })
}
