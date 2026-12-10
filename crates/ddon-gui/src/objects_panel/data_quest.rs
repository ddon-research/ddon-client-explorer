//! Structured Quest overview, `.qtd`/`.gmd` text entries, markers, and NPC/Stage/Map links.

use super::data::{DialogMessage, read_gmd_rows};
use crate::content::Records;
use crate::objects::archived::{
    same_archive, strip_prefix_ignore_ascii_case, strip_suffix_ignore_ascii_case,
};
use crate::objects::{
    CYCLE_QUEST_INFO, Object, QUEST_SEQUENCE, TALK_FOLDER, read_gmd, read_res, stage_maps,
};
use crate::tree::Tree;
use ddon_client::core::Resource;
use ddon_client::framed::{CycleQuestInfo, QuestMarkerInfo};
use ddon_client::gui_message::GuiMessage;
use ddon_client::quest_text::QuestText;
use ddon_client::tbl2::QuestSequenceList;
use std::collections::{BTreeMap, BTreeSet};

/// One resolved `.qtd` / `.gmd` entry of a quest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestTextEntry {
    /// Text category label (`Purpose`, `Reward`, etc.).
    pub kind_label: &'static str,
    /// Resolved message text.
    pub text: String,
}

/// Marker summary for a quest stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestMarkerSummary {
    /// Stage number.
    pub stage_no: u32,
    /// Number of markers on that stage.
    pub marker_count: usize,
}

/// Loaded payload for `Kind::Quest`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestDetail {
    /// Quest identifier (`00000001` or `qci_NN_NNNN`).
    pub id: String,
    /// Resolved quest name.
    pub name: String,
    /// Whether this entry is a cycle quest.
    pub is_cycle: bool,
    /// Sequence numbers from `QuestSequence.qsq`.
    pub sequences: Vec<u32>,
    /// Structured text entries from `.qtd` + `.gmd`.
    pub text_entries: Vec<QuestTextEntry>,
    /// Quest dialogue/message lines.
    pub gmd_lines: Vec<DialogMessage>,
    /// Marker counts per stage.
    pub markers: Vec<QuestMarkerSummary>,
    /// Linked `(stage_no, map_id)` entries.
    pub linked_stages: Vec<(u32, Option<String>)>,
    /// Linked `(npc_id, has_dialog)` entries.
    pub linked_npcs: Vec<(u32, bool)>,
    /// Extra metadata lines.
    pub extra_lines: Vec<String>,
}

const fn quest_text_type_label(kind: u32) -> &'static str {
    match kind {
        0 => "Name",
        1 => "Order",
        2 => "Purpose",
        3 => "Find Info",
        4 => "Find Info Detail",
        5 => "Contents Detail",
        6 => "Reward",
        7 => "GM Info",
        8 => "Say Pattern",
        _ => "Text",
    }
}

/// Loads [`QuestDetail`] for a chosen `Kind::Quest` object.
pub fn load_quest(records: &Records, tree: &Tree, object: &Object) -> QuestDetail {
    let stage_map: BTreeMap<u32, String> = stage_maps(records).into_iter().collect();
    if let Some(rest) = object.id.strip_prefix("qci_") {
        return load_cycle_quest(records, tree, object, &stage_map, rest);
    }
    let id = &object.id;
    let mut sequences = Vec::new();
    if let Ok(qst_id) = id.parse::<u32>()
        && let Some(QuestSequenceList::V256(qsq)) = read_res(records, QUEST_SEQUENCE)
    {
        for r in qsq.records {
            if r.qst_id == qst_id {
                sequences.push(r.seq_no);
            }
        }
    }
    let info_gmd = records
        .file(&format!(
            "quest/q{id}/ui/00_message/quest_info/q{id}_00.gmd"
        ))
        .and_then(|b| read_gmd(&b))
        .unwrap_or_default();
    let gmd_lines = records
        .file(&format!("quest/q{id}/ui/00_message/quest/q{id}.gmd"))
        .or_else(|| {
            records.file(&format!(
                "quest/q{id}/ui/00_message/quest_info/q{id}_00.gmd"
            ))
        })
        .map_or_else(Vec::new, |bytes| read_gmd_rows(&bytes));

    let mut acc = QuestScanAcc::default();
    scan_quest_archives(records, tree, id, &info_gmd, &mut acc);
    QuestDetail {
        id: object.id.clone(),
        name: object.name.clone(),
        is_cycle: false,
        sequences,
        text_entries: acc.text_entries,
        gmd_lines,
        markers: acc.markers,
        linked_stages: acc
            .stages
            .into_iter()
            .map(|st| (st, stage_map.get(&st).cloned()))
            .collect(),
        linked_npcs: acc
            .npcs
            .into_iter()
            .map(|n| (n, has_dialog_for_npc(tree, n)))
            .collect(),
        extra_lines: Vec::new(),
    }
}

#[derive(Default)]
struct QuestScanAcc {
    stages: BTreeSet<u32>,
    npcs: BTreeSet<u32>,
    text_entries: Vec<QuestTextEntry>,
    markers: Vec<QuestMarkerSummary>,
}

fn load_cycle_quest(
    records: &Records,
    tree: &Tree,
    object: &Object,
    stage_map: &BTreeMap<u32, String>,
    rest: &str,
) -> QuestDetail {
    let mut stages = BTreeSet::new();
    let mut npcs = BTreeSet::new();
    let mut gmd_lines = Vec::new();
    let mut extra_lines = Vec::new();
    if let Some((c_s, s_s)) = rest.split_once('_')
        && let (Ok(cno), Ok(sno)) = (c_s.parse::<u32>(), s_s.parse::<u32>())
        && let Some(CycleQuestInfo::V2(info)) = read_res(records, CYCLE_QUEST_INFO)
        && let Some(row) = info
            .cycle_quest_info
            .0
            .into_iter()
            .find(|r| r.cycle_no == cno && r.cycle_sub_no == sno)
    {
        extra_lines.push(format!(
            "Cycle {cno}-{sno} | {} situations",
            row.situation_info.0.len()
        ));
        if row.gather_stage_no != 0 {
            stages.insert(row.gather_stage_no);
        }
        if row.gather_npc_id != 0 {
            npcs.insert(row.gather_npc_id);
        }
        let gmd_path = format!(
            "quest/qci_{cno:02}_{sno:04}/ui/00_message/cycle_quest/cycle_quest_info{cno}-{sno}.gmd"
        );
        if let Some(bytes) = records.file(&gmd_path) {
            gmd_lines = read_gmd_rows(&bytes);
        }
    }
    QuestDetail {
        id: object.id.clone(),
        name: object.name.clone(),
        is_cycle: true,
        sequences: Vec::new(),
        text_entries: Vec::new(),
        gmd_lines,
        markers: Vec::new(),
        linked_stages: stages
            .into_iter()
            .map(|st| (st, stage_map.get(&st).cloned()))
            .collect(),
        linked_npcs: npcs
            .into_iter()
            .map(|n| (n, has_dialog_for_npc(tree, n)))
            .collect(),
        extra_lines,
    }
}

fn scan_quest_archives(
    records: &Records,
    tree: &Tree,
    id: &str,
    info_gmd: &[String],
    acc: &mut QuestScanAcc,
) {
    let folder = format!("quest/q{id}");
    let folder_slash = format!("{folder}/");
    for entry in &tree.entries {
        let Some(arc_name) = entry.archive.and_then(|a| tree.archives.get(a)) else {
            continue;
        };
        let in_quest = same_archive(arc_name, &folder)
            || strip_prefix_ignore_ascii_case(&arc_name.replace('\\', "/"), &folder_slash)
                .is_some();
        if !in_quest {
            continue;
        }
        let arc_stem = strip_suffix_ignore_ascii_case(arc_name, ".arc");
        let full_path = format!("{arc_stem}/{}", entry.slashed());
        match entry.class {
            "rQuestList" => {
                if let Some((_, st)) = entry.path.rsplit_once("_st")
                    && let Ok(st_no) = st.parse::<u32>()
                {
                    acc.stages.insert(st_no);
                }
            }
            "rQuestMarkerInfo" => {
                if let Some(QuestMarkerInfo::V1(qmi)) = read_res(records, &full_path) {
                    acc.stages.insert(qmi.stage_no);
                    acc.markers.push(QuestMarkerSummary {
                        stage_no: qmi.stage_no,
                        marker_count: qmi.info_list.0.len(),
                    });
                }
            }
            "rQuestTextData" => {
                if let Some(QuestText::V2(qtd)) = read_res(records, &full_path) {
                    for td in qtd.texts {
                        if let Some(text) = usize::try_from(td.msg_gmd_idx)
                            .ok()
                            .and_then(|i| info_gmd.get(i))
                            .filter(|s| !s.trim().is_empty())
                        {
                            acc.text_entries.push(QuestTextEntry {
                                kind_label: quest_text_type_label(td.kind),
                                text: text.clone(),
                            });
                        }
                    }
                }
            }
            _ => {
                if let Some(tail) = entry.slashed().split("/npc/n").nth(1)
                    && let Some(npc_id) = tail.get(..4).and_then(|s| s.parse::<u32>().ok())
                {
                    acc.npcs.insert(npc_id);
                }
            }
        }
    }
}

fn has_dialog_for_npc(tree: &Tree, npc_id: u32) -> bool {
    let target = format!("{TALK_FOLDER}n{npc_id:04}");
    tree.entries
        .iter()
        .any(|e| e.class == GuiMessage::CLASS && e.path.eq_ignore_ascii_case(&target))
}
