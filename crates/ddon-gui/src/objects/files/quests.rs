//! Quest and cycle-quest object file and link resolution.

use super::super::archived::{
    same_archive, strip_prefix_ignore_ascii_case, strip_suffix_ignore_ascii_case,
};
use super::super::{CYCLE_QUEST_INFO, Kind, QUEST_SEQUENCE, summarize_gmd};
use super::{File, Files, archives_files, file, find_entry, link, push_entry, read_res, summed};
use crate::{content::Records, tree::Tree};
use ddon_client::core::Resource;
use ddon_client::framed::{CycleQuestInfo, QuestMarkerInfo};
use ddon_client::quest_text::QuestText;
use ddon_client::tbl2::QuestSequenceList;
use std::collections::BTreeSet;

pub(super) fn quest_files(records: &Records, tree: &Tree, id: &str) -> Files {
    if let Some(rest) = id.strip_prefix("qci_") {
        return cycle_quest_files(records, tree, rest);
    }
    let folder = format!("quest/q{id}");
    let folder_slash = format!("{folder}/");
    let raw = archives_files(tree, |a| {
        same_archive(a, &folder)
            || strip_prefix_ignore_ascii_case(&a.replace('\\', "/"), &folder_slash).is_some()
    });
    let (mut files, mut details) = (Vec::new(), Vec::new());
    let (mut stages, mut npcs) = (BTreeSet::new(), BTreeSet::new());
    if let Ok(qst_id) = id.parse::<u32>()
        && let Some(QuestSequenceList::V256(qsq)) = read_res(records, QUEST_SEQUENCE)
    {
        let seqs: Vec<_> = qsq
            .records
            .iter()
            .filter(|r| r.qst_id == qst_id)
            .map(|r| r.seq_no)
            .collect();
        if !seqs.is_empty() {
            details.push(format!("QuestSequence (qsq): {seqs:?}"));
            let idx = find_entry(tree, "quest/QuestSequence", Some(QuestSequenceList::CLASS));
            files.push(file(format!("QuestSequence: {QUEST_SEQUENCE}"), idx));
        }
    }
    for f in raw.files {
        files.push(quest_entry_file(
            records,
            tree,
            f,
            &mut details,
            &mut stages,
            &mut npcs,
        ));
    }
    if let Some(bytes) = records.file(&format!(
        "quest/q{id}/ui/00_message/quest_info/q{id}_00.gmd"
    )) && let Some((count, sample)) = summarize_gmd(&bytes, 2)
    {
        details.push(format!(
            "quest_info ({count} lines): {}",
            sample.join(" | ")
        ));
    }
    let mut out = summed(files);
    out.details = details;
    let st_links = stages
        .into_iter()
        .map(|s| link(Kind::Stage, s.to_string(), format!("Stage st{s:04}")));
    let npc_links = npcs
        .into_iter()
        .map(|n| link(Kind::Npc, n.to_string(), format!("NPC n{n:04}")));
    out.links.extend(st_links.chain(npc_links));
    out
}

fn quest_entry_file(
    records: &Records,
    tree: &Tree,
    raw_file: File,
    details: &mut Vec<String>,
    stages: &mut BTreeSet<u32>,
    npcs: &mut BTreeSet<u32>,
) -> File {
    let Some(entry) = raw_file.entry.and_then(|at| tree.entries.get(at)) else {
        return raw_file;
    };
    let path_for = |arc: usize| {
        tree.archives.get(arc).map(|a| {
            format!(
                "{}/{}",
                strip_suffix_ignore_ascii_case(a, ".arc"),
                raw_file.label
            )
        })
    };
    let label = match entry.class {
        "rQuestList" => {
            if let Some((_, st)) = entry.path.rsplit_once("_st")
                && let Ok(st_no) = st.parse::<u32>()
            {
                stages.insert(st_no);
            }
            format!("QuestList: {}", raw_file.label)
        }
        "rQuestMarkerInfo" => {
            if let Some(p) = entry.archive.and_then(path_for)
                && let Some(QuestMarkerInfo::V1(qmi)) = read_res(records, &p)
            {
                stages.insert(qmi.stage_no);
                details.push(format!(
                    "QuestMarkerInfo (st{:04}): {} markers",
                    qmi.stage_no,
                    qmi.info_list.0.len()
                ));
            }
            format!("QuestMarkerInfo: {}", raw_file.label)
        }
        "rQuestTextData" => {
            if let Some(p) = entry.archive.and_then(path_for)
                && let Some(QuestText::V2(qtd)) = read_res(records, &p)
            {
                details.push(format!("QuestText (qtd): {} text entries", qtd.texts.len()));
            }
            format!("QuestText: {}", raw_file.label)
        }
        _ => {
            if let Some(tail) = raw_file.label.split("/npc/n").nth(1)
                && let Some(npc_id) = tail.get(..4).and_then(|s| s.parse::<u32>().ok())
            {
                npcs.insert(npc_id);
            }
            raw_file.label
        }
    };
    file(label, raw_file.entry)
}

fn cycle_quest_files(records: &Records, tree: &Tree, rest: &str) -> Files {
    let mut out = archives_files(tree, |a| same_archive(a, &format!("quest/qci_{rest}.arc")));
    let cqi = "ui/00_param/cycle_quest/cycle_quest_info";
    push_entry(
        &mut out.files,
        tree,
        CYCLE_QUEST_INFO.to_owned(),
        cqi,
        Some(CycleQuestInfo::CLASS),
    );
    if let Some((c_s, s_s)) = rest.split_once('_')
        && let (Ok(cno), Ok(sno)) = (c_s.parse::<u32>(), s_s.parse::<u32>())
        && let Some(CycleQuestInfo::V2(info)) = read_res(records, CYCLE_QUEST_INFO)
        && let Some(row) = info
            .cycle_quest_info
            .0
            .iter()
            .find(|r| r.cycle_no == cno && r.cycle_sub_no == sno)
    {
        out.details.push(format!(
            "Cycle {cno}-{sno}: situations {}",
            row.situation_info.0.len()
        ));
        if row.gather_stage_no != 0 {
            let s = row.gather_stage_no;
            out.links
                .push(link(Kind::Stage, s.to_string(), format!("Stage st{s:04}")));
        }
        if row.gather_npc_id != 0 {
            let n = row.gather_npc_id;
            out.links
                .push(link(Kind::Npc, n.to_string(), format!("NPC n{n:04}")));
        }
    }
    out.recount();
    out
}
