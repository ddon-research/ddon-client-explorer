//! Jobs, normal/custom skills, and abilities domain objects and files.

use super::{
    entries_by_ext, find_by_suffix, push_archive_prefix, read_entry, read_gmd_messages,
    suffix_entry,
};
use crate::content::Records;
use crate::objects::files::{Files, file, link, summed};
use crate::objects::{Kind, Object};
use crate::tree::Tree;
use ddon_client::ability_list::AbilityList;
use ddon_client::core::Resource;
use ddon_client::enrich::{ABILITY_INFO, ABILITY_NAMES};
use ddon_client::gui_message::GuiMessage;
use ddon_client::tbl2::{
    AcquirementAbilityData, AcquirementCustomSkillData, AcquirementNormalSkillData, CJobMasterCtrl,
    JobMasterCtrl,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn append(
    records: &Records,
    tree: &Tree,
    job_names: &BTreeMap<u32, String>,
    objects: &mut Vec<Object>,
    unread: &mut Vec<(Kind, String)>,
) {
    let jmc_map = read_jmc(records, tree);
    let job_infos = find_by_suffix(tree, "/job_info.gmd", Some(GuiMessage::CLASS))
        .and_then(|idx| tree.entries.get(idx))
        .and_then(|e| read_gmd_messages(records, e))
        .unwrap_or_default();

    for (&job_id, job_name) in job_names {
        let mut parts = vec![format!("Job {job_id:02}")];
        if let Some(ctrl) = jmc_map.get(&job_id) {
            parts.push(format!(
                "StartLv {}, Area {}",
                ctrl.start_job_level, ctrl.area_id
            ));
        }
        if let Some(info) = usize::try_from(job_id)
            .ok()
            .and_then(|i| job_infos.get(i))
            .map(|s| s.replace("\r\n", " ").replace('\n', " "))
            .filter(|s| !s.trim().is_empty())
        {
            parts.push(truncate_str(&info, 48));
        }
        objects.push(Object::new(
            Kind::JobSkill,
            format!("job:{job_id:02}"),
            job_name.clone(),
            parts.join(" | "),
        ));
    }

    append_normal_skills(records, tree, job_names, objects, unread);
    append_custom_skills(records, tree, job_names, objects, unread);
    append_abilities(records, tree, objects, unread);
}

fn read_jmc(records: &Records, tree: &Tree) -> BTreeMap<u32, CJobMasterCtrl> {
    let mut map = BTreeMap::new();
    for (_, entry) in entries_by_ext(tree, "jmc") {
        if let Some(JobMasterCtrl::V256(body)) = read_entry(records, entry) {
            for row in body.records {
                map.entry(row.job_id).or_insert(row);
            }
        }
    }
    map
}

fn append_normal_skills(
    records: &Records,
    tree: &Tree,
    job_names: &BTreeMap<u32, String>,
    objects: &mut Vec<Object>,
    unread: &mut Vec<(Kind, String)>,
) {
    for (_, entry) in entries_by_ext(tree, "nsd") {
        let Some(nn) = suffix_digits(&entry.name(), "normal_skill_data_", ".nsd") else {
            continue;
        };
        let Some(AcquirementNormalSkillData::V5(body)) = read_entry(records, entry) else {
            unread.push((
                Kind::JobSkill,
                format!("{} failed to read", entry.slashed()),
            ));
            continue;
        };
        let msgs = skill_gmd_messages(records, tree, &format!("/normal_skill_name_{nn}.gmd"));
        let job_lbl = job_label(job_names, &nn);
        for (idx, row) in body.records.iter().enumerate() {
            let name = msgs
                .get(usize::from(row.msg_index))
                .cloned()
                .unwrap_or_default();
            let detail = format!(
                "Normal Skill | {job_lbl} | Lv {} | JP {} | #{}",
                row.need_lv, row.need_jp, row.skill_no
            );
            objects.push(Object::new(
                Kind::JobSkill,
                format!("nsd:{nn}:{idx}"),
                name,
                detail,
            ));
        }
    }
}

fn append_custom_skills(
    records: &Records,
    tree: &Tree,
    job_names: &BTreeMap<u32, String>,
    objects: &mut Vec<Object>,
    unread: &mut Vec<(Kind, String)>,
) {
    for (_, entry) in entries_by_ext(tree, "csd") {
        let Some(nn) = suffix_digits(&entry.name(), "costom_skill_data_", ".csd") else {
            continue;
        };
        let Some(AcquirementCustomSkillData::V1(body)) = read_entry(records, entry) else {
            unread.push((
                Kind::JobSkill,
                format!("{} failed to read", entry.slashed()),
            ));
            continue;
        };
        let msgs = skill_gmd_messages(records, tree, &format!("/custom_skill_name_{nn}.gmd"));
        let job_lbl = job_label(job_names, &nn);
        for row in &body.records {
            let name = msgs
                .get(usize::from(row.msg_name_index))
                .cloned()
                .unwrap_or_default();
            let detail = format!("Custom Skill | {job_lbl} | {} levels", row.lv_array.0.len());
            objects.push(Object::new(
                Kind::JobSkill,
                format!("csd:{nn}:{}", row.id),
                name,
                detail,
            ));
        }
    }
}

fn append_abilities(
    records: &Records,
    tree: &Tree,
    objects: &mut Vec<Object>,
    unread: &mut Vec<(Kind, String)>,
) {
    let entries = entries_by_ext(tree, "abd");
    if entries.is_empty() {
        return;
    }
    let msgs = records
        .file(ABILITY_NAMES)
        .and_then(|b| crate::objects::read_gmd(&b))
        .or_else(|| {
            find_by_suffix(tree, "/ability_name.gmd", Some(GuiMessage::CLASS))
                .and_then(|idx| tree.entries.get(idx))
                .and_then(|e| read_gmd_messages(records, e))
        })
        .unwrap_or_default();
    let mut seen_ids = BTreeSet::new();
    for (_, entry) in entries {
        let Some(AcquirementAbilityData::V3(body)) = read_entry(records, entry) else {
            unread.push((
                Kind::JobSkill,
                format!("{} failed to read", entry.slashed()),
            ));
            continue;
        };
        for row in &body.records {
            if !seen_ids.insert(row.id) {
                continue;
            }
            let name = msgs
                .get(usize::from(row.msg_name_index))
                .cloned()
                .unwrap_or_default();
            let detail = format!("Ability | Cost {} | Sort {}", row.cost, row.sort_no);
            objects.push(Object::new(
                Kind::JobSkill,
                format!("abd:{}", row.id),
                name,
                detail,
            ));
        }
    }
}

fn suffix_digits(name: &str, prefix: &str, ext: &str) -> Option<String> {
    let inner = name.strip_prefix(prefix)?.strip_suffix(ext)?;
    (!inner.is_empty()).then(|| inner.to_owned())
}

fn job_label(job_names: &BTreeMap<u32, String>, nn: &str) -> String {
    nn.parse::<u32>()
        .ok()
        .and_then(|id| job_names.get(&id))
        .filter(|s| !s.is_empty())
        .cloned()
        .unwrap_or_else(|| format!("Job {nn}"))
}

fn skill_gmd_messages(records: &Records, tree: &Tree, suffix: &str) -> Vec<String> {
    find_by_suffix(tree, suffix, Some(GuiMessage::CLASS))
        .and_then(|idx| tree.entries.get(idx))
        .and_then(|e| read_gmd_messages(records, e))
        .unwrap_or_default()
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    let mut out: String = s.chars().take(max_chars).collect();
    if s.chars().count() > max_chars {
        out.push_str("...");
    }
    out
}

pub(super) fn files(records: &Records, tree: &Tree, id: &str) -> Result<Files, String> {
    if let Some(nn) = id.strip_prefix("job:") {
        return job_files(records, tree, nn);
    }
    if let Some(rest) = id.strip_prefix("nsd:")
        && let Some((nn, idx_str)) = rest.split_once(':')
    {
        return normal_skill_files(records, tree, nn, idx_str);
    }
    if let Some(rest) = id.strip_prefix("csd:")
        && let Some((nn, skill_id)) = rest.split_once(':')
    {
        return custom_skill_files(records, tree, nn, skill_id);
    }
    if let Some(ab_id) = id.strip_prefix("abd:") {
        return ability_files(records, tree, ab_id);
    }
    Err(format!("{id}: unknown job/skill id"))
}

fn job_files(records: &Records, tree: &Tree, nn: &str) -> Result<Files, String> {
    let job_id: u32 = nn.parse().map_err(|_| format!("{nn}: invalid job id"))?;
    let mut files = Vec::new();
    let mut details = Vec::new();
    let mut links = Vec::new();

    for suffix in [
        "/job_name.gmd",
        "/job_info.gmd",
        &format!("/normal_skill_data_{nn}.nsd"),
        &format!("/normal_skill_name_{nn}.gmd"),
        &format!("/normal_skill_info_{nn}.gmd"),
        &format!("/costom_skill_data_{nn}.csd"),
        &format!("/custom_skill_name_{nn}.gmd"),
        &format!("/custom_skill_info_{nn}.gmd"),
    ] {
        if let Some((lbl, idx)) = suffix_entry(tree, suffix, None) {
            files.push(file(lbl, Some(idx)));
        }
    }
    append_job_skill_links(records, tree, nn, &mut links);
    for (_, entry) in entries_by_ext(tree, "jmc") {
        if let Some(idx) = tree.entries.iter().position(|e| e == entry) {
            files.push(file(entry.slashed(), Some(idx)));
        }
        if let Some(JobMasterCtrl::V256(body)) = read_entry(records, entry)
            && let Some(ctrl) = body.records.iter().find(|r| r.job_id == job_id)
        {
            details.push(format!(
                "JobMasterCtrl: start lv {}, area {}, rank {}",
                ctrl.start_job_level, ctrl.area_id, ctrl.area_rank
            ));
            if ctrl.job_tutorial_quest_id != 0 {
                links.push(link(
                    Kind::Quest,
                    format!("{:08}", ctrl.job_tutorial_quest_id),
                    format!("Tutorial Quest q{:08}", ctrl.job_tutorial_quest_id),
                ));
            }
            if ctrl.job_master_tutorial_quest_id != 0 {
                links.push(link(
                    Kind::Quest,
                    format!("{:08}", ctrl.job_master_tutorial_quest_id),
                    format!("Master Quest q{:08}", ctrl.job_master_tutorial_quest_id),
                ));
            }
            if ctrl.area_id != 0 {
                links.push(link(
                    Kind::Area,
                    format!("area:{}", ctrl.area_id),
                    format!("Area {}", ctrl.area_id),
                ));
            }
        }
    }
    if let Some(idx) = find_by_suffix(tree, "/job_info.gmd", Some(GuiMessage::CLASS))
        && let Some(entry) = tree.entries.get(idx)
        && let Some(msgs) = read_gmd_messages(records, entry)
        && let Some(info) = usize::try_from(job_id).ok().and_then(|i| msgs.get(i))
    {
        let clean = info.replace("\r\n", " ").replace('\n', " ");
        if !clean.trim().is_empty() {
            details.push(format!("Description: {clean}"));
        }
    }
    let arc_prefix = format!("job{job_id:02}");
    push_archive_prefix(tree, &arc_prefix, &mut files);

    let mut out = summed(files);
    out.details = details;
    out.links = links;
    Ok(out)
}

fn append_job_skill_links(
    records: &Records,
    tree: &Tree,
    nn: &str,
    links: &mut Vec<crate::objects::files::ObjectLink>,
) {
    let nsd_names = skill_gmd_messages(records, tree, &format!("/normal_skill_name_{nn}.gmd"));
    if let Some(idx) = find_by_suffix(tree, &format!("/normal_skill_data_{nn}.nsd"), None)
        && let Some(AcquirementNormalSkillData::V5(body)) = read_entry(records, &tree.entries[idx])
    {
        for (i, row) in body.records.iter().enumerate() {
            let name = nsd_names
                .get(usize::from(row.msg_index))
                .filter(|s| !s.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| format!("Normal Skill #{}", row.skill_no));
            links.push(link(Kind::JobSkill, format!("nsd:{nn}:{i}"), name));
        }
    }
    let csd_names = skill_gmd_messages(records, tree, &format!("/custom_skill_name_{nn}.gmd"));
    if let Some(idx) = find_by_suffix(tree, &format!("/costom_skill_data_{nn}.csd"), None)
        && let Some(AcquirementCustomSkillData::V1(body)) = read_entry(records, &tree.entries[idx])
    {
        for row in &body.records {
            let name = csd_names
                .get(usize::from(row.msg_name_index))
                .filter(|s| !s.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| format!("Custom Skill #{}", row.id));
            links.push(link(Kind::JobSkill, format!("csd:{nn}:{}", row.id), name));
        }
    }
}

fn normal_skill_files(
    records: &Records,
    tree: &Tree,
    nn: &str,
    idx_str: &str,
) -> Result<Files, String> {
    let row_idx: usize = idx_str
        .parse()
        .map_err(|_| format!("{idx_str}: invalid normal skill index"))?;
    let nsd_suffix = format!("/normal_skill_data_{nn}.nsd");
    let entry_idx = find_by_suffix(tree, &nsd_suffix, None)
        .ok_or_else(|| format!("normal_skill_data_{nn}.nsd not found"))?;
    let entry = &tree.entries[entry_idx];
    let Some(AcquirementNormalSkillData::V5(body)) = read_entry(records, entry) else {
        return Err(format!("{} failed to read", entry.slashed()));
    };
    let row = body
        .records
        .get(row_idx)
        .ok_or_else(|| format!("normal skill index {row_idx} out of range"))?;

    let mut files = vec![file(entry.slashed(), Some(entry_idx))];
    if let Some((lbl, idx)) = suffix_entry(
        tree,
        &format!("/normal_skill_name_{nn}.gmd"),
        Some(GuiMessage::CLASS),
    ) {
        files.push(file(lbl, Some(idx)));
    }
    if let Some((lbl, idx)) = suffix_entry(
        tree,
        &format!("/normal_skill_info_{nn}.gmd"),
        Some(GuiMessage::CLASS),
    ) {
        files.push(file(lbl, Some(idx)));
    }
    let info_msgs = skill_gmd_messages(records, tree, &format!("/normal_skill_info_{nn}.gmd"));
    push_archive_prefix(tree, &format!("job{nn}"), &mut files);

    let mut out = summed(files);
    out.details.push(format!(
        "Skill #{}, index {}, category {}, slot {}, pre-skill {}",
        row.skill_no, row.index, row.category, row.slot_no, row.pre_skill_index
    ));
    out.details.push(format!(
        "Need Lv {}, Need JP {}, Icon {}",
        row.need_lv, row.need_jp, row.icon_id
    ));
    if let Some(desc) = info_msgs
        .get(usize::from(row.msg_index))
        .filter(|s| !s.trim().is_empty())
    {
        out.details.push(format!(
            "Description: {}",
            desc.replace("\r\n", " ").replace('\n', " ")
        ));
    }
    out.links.push(link(
        Kind::JobSkill,
        format!("job:{nn}"),
        format!("Job {nn}"),
    ));
    Ok(out)
}

fn custom_skill_files(
    records: &Records,
    tree: &Tree,
    nn: &str,
    skill_id: &str,
) -> Result<Files, String> {
    let target_id: u16 = skill_id
        .parse()
        .map_err(|_| format!("{skill_id}: invalid custom skill id"))?;
    let csd_suffix = format!("/costom_skill_data_{nn}.csd");
    let entry_idx = find_by_suffix(tree, &csd_suffix, None)
        .ok_or_else(|| format!("costom_skill_data_{nn}.csd not found"))?;
    let entry = &tree.entries[entry_idx];
    let Some(AcquirementCustomSkillData::V1(body)) = read_entry(records, entry) else {
        return Err(format!("{} failed to read", entry.slashed()));
    };
    let row = body
        .records
        .iter()
        .find(|r| r.id == target_id)
        .ok_or_else(|| format!("custom skill {target_id} not found"))?;

    let mut files = vec![file(entry.slashed(), Some(entry_idx))];
    if let Some((lbl, idx)) = suffix_entry(
        tree,
        &format!("/custom_skill_name_{nn}.gmd"),
        Some(GuiMessage::CLASS),
    ) {
        files.push(file(lbl, Some(idx)));
    }
    if let Some((lbl, idx)) = suffix_entry(
        tree,
        &format!("/custom_skill_info_{nn}.gmd"),
        Some(GuiMessage::CLASS),
    ) {
        files.push(file(lbl, Some(idx)));
    }
    let info_msgs = skill_gmd_messages(records, tree, &format!("/custom_skill_info_{nn}.gmd"));
    push_archive_prefix(tree, &format!("job{nn}_cs"), &mut files);

    let mut out = summed(files);
    out.details.push(format!(
        "Custom Skill id {}, icon {}, {} levels",
        row.id,
        row.icon_id,
        row.lv_array.0.len()
    ));
    for (lv_i, lv) in row.lv_array.0.iter().enumerate() {
        let exp = info_msgs
            .get(usize::from(lv.msg_exp_index))
            .map(|s| s.replace("\r\n", " ").replace('\n', " "))
            .filter(|s| !s.trim().is_empty());
        match exp {
            Some(text) => out.details.push(format!(
                "  Lv {}: need player lv {}, need JP {} — {text}",
                lv_i + 1,
                lv.need_lv,
                lv.need_jp
            )),
            None => out.details.push(format!(
                "  Lv {}: need player lv {}, need JP {}, exp msg {}",
                lv_i + 1,
                lv.need_lv,
                lv.need_jp,
                lv.msg_exp_index
            )),
        }
    }
    out.links.push(link(
        Kind::JobSkill,
        format!("job:{nn}"),
        format!("Job {nn}"),
    ));
    Ok(out)
}

fn ability_files(records: &Records, tree: &Tree, ab_id: &str) -> Result<Files, String> {
    let target_id: u16 = ab_id
        .parse()
        .map_err(|_| format!("{ab_id}: invalid ability id"))?;
    let mut found_row = None;
    let mut files = Vec::new();
    for (idx, entry) in entries_by_ext(tree, "abd") {
        files.push(file(entry.slashed(), Some(idx)));
        if found_row.is_none()
            && let Some(AcquirementAbilityData::V3(body)) = read_entry(records, entry)
        {
            found_row = body.records.into_iter().find(|r| r.id == target_id);
        }
    }
    let row = found_row.ok_or_else(|| format!("ability {target_id} not found"))?;
    for (idx, entry) in entries_by_ext(tree, "abl") {
        files.push(file(entry.slashed(), Some(idx)));
    }
    if let Some((lbl, idx)) = suffix_entry(tree, "/ability_name.gmd", Some(GuiMessage::CLASS)) {
        files.push(file(lbl, Some(idx)));
    }
    if let Some((lbl, idx)) = suffix_entry(tree, "/ability_info.gmd", Some(GuiMessage::CLASS)) {
        files.push(file(lbl, Some(idx)));
    }

    let mut details = vec![format!(
        "Ability id {}, cost {}, icon {}, sort {}, pawn disable {}",
        row.id, row.cost, row.icon_id, row.sort_no, row.is_pawn_disable.0
    )];
    let info_msgs = records
        .file(ABILITY_INFO)
        .and_then(|b| crate::objects::read_gmd(&b))
        .or_else(|| {
            find_by_suffix(tree, "/ability_info.gmd", Some(GuiMessage::CLASS))
                .and_then(|idx| tree.entries.get(idx))
                .and_then(|e| read_gmd_messages(records, e))
        });
    if let Some(desc) = info_msgs.and_then(|m| m.get(usize::from(row.msg_exp_index)).cloned()) {
        let clean = desc.replace("\r\n", " ").replace('\n', " ");
        if !clean.trim().is_empty() {
            details.push(format!("Description: {clean}"));
        }
    }
    if let Some((_, entry)) = entries_by_ext(tree, "abl").first()
        && let Some(AbilityList::V8(abl)) = read_entry(records, entry)
        && let Some(ab_data) = abl.abilities.0.get(usize::from(row.id))
    {
        details.push(format!(
            "AbilityList params: {} param groups",
            ab_data.params.0.len()
        ));
    }

    let mut out = summed(files);
    out.details = details;
    Ok(out)
}
