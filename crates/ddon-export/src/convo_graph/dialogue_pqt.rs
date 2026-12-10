//! `rPawnQuestTalk` (`.pqt`) dialogue tree builder.

use super::dialogue::{
    DialogueEdge, DialogueGraph, DialogueNode, DialogueNodeKind, MessageLookup,
    apply_dialogue_layout,
};
use ddon_client::framed::{PawnQuestTalkV1, RPawnQuestTalkCTalkData};
use std::collections::BTreeMap;

/// Builds a [`DialogueGraph`] from a parsed [`PawnQuestTalkV1`] record list.
pub(crate) fn build_pawn_quest_talk_graph(
    pqt: &PawnQuestTalkV1,
    messages: MessageLookup<'_>,
) -> DialogueGraph {
    let entries = &pqt.talk_data_list.0;
    if entries.is_empty() {
        return DialogueGraph {
            title: String::from("PawnQuestTalk"),
            nodes: Vec::new(),
            edges: Vec::new(),
        };
    }

    let mut nodes = vec![make_pqt_root()];
    let mut group_indices: BTreeMap<(u8, u8), usize> = BTreeMap::new();
    let mut edges = Vec::new();
    let mut edge_pairs = Vec::new();
    let mut next_id = 1u32;

    for entry in entries {
        let group_key = (entry.res_type, entry.msg_type);
        let group_idx = *group_indices.entry(group_key).or_insert_with(|| {
            let idx = nodes.len();
            let id = next_id;
            next_id = next_id.saturating_add(1);
            nodes.push(make_pqt_group(id, entry));
            edge_pairs.push((0, idx));
            edges.push(DialogueEdge {
                from: 0,
                to: id,
                label: pqt_res_type_name(entry.res_type).to_owned(),
                condition: None,
            });
            idx
        });

        let talk_idx = nodes.len();
        let talk_id = next_id;
        next_id = next_id.saturating_add(1);
        let group_id = nodes[group_idx].id;
        nodes.push(make_pqt_talk(talk_id, entry, messages));
        edge_pairs.push((group_idx, talk_idx));
        edges.push(DialogueEdge {
            from: group_id,
            to: talk_id,
            label: format!("personality {}", entry.parsonality),
            condition: Some(pqt_msg_type_name(entry.msg_type).to_owned()),
        });
    }

    apply_dialogue_layout(&mut nodes, &edge_pairs);
    DialogueGraph {
        title: String::from("PawnQuestTalk"),
        nodes,
        edges,
    }
}

fn make_pqt_root() -> DialogueNode {
    DialogueNode {
        id: 0,
        name: String::from("PawnQuestTalk"),
        kind: DialogueNodeKind::Root,
        speaker: None,
        condition: None,
        message_id: None,
        text: None,
        summary: String::from("PawnQuestTalk"),
        task_type: None,
        layer: 0,
        x: 0.0,
        y: 0.0,
    }
}

fn make_pqt_group(id: u32, entry: &RPawnQuestTalkCTalkData) -> DialogueNode {
    let msg_name = pqt_msg_type_name(entry.msg_type);
    let res_name = pqt_res_type_name(entry.res_type);
    let label = format!("{msg_name} ({res_name})");
    DialogueNode {
        id,
        name: label.clone(),
        kind: DialogueNodeKind::Branch,
        speaker: None,
        condition: Some(res_name.to_owned()),
        message_id: None,
        text: None,
        summary: label,
        task_type: Some(msg_name.to_owned()),
        layer: 0,
        x: 0.0,
        y: 0.0,
    }
}

fn make_pqt_talk(
    id: u32,
    entry: &RPawnQuestTalkCTalkData,
    messages: MessageLookup<'_>,
) -> DialogueNode {
    let msg_name = pqt_msg_type_name(entry.msg_type);
    let res_name = pqt_res_type_name(entry.res_type);
    let text = messages.and_then(|lookup| lookup(entry.group_serial));
    let summary = text
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("[msg #{}]", entry.group_serial));
    DialogueNode {
        id,
        name: format!("Talk #{id} (serial {})", entry.group_serial),
        kind: DialogueNodeKind::Dialogue,
        speaker: Some(format!("Pawn (personality {})", entry.parsonality)),
        condition: Some(format!("{msg_name} / {res_name}")),
        message_id: Some(entry.group_serial),
        text,
        summary,
        task_type: Some(msg_name.to_owned()),
        layer: 0,
        x: 0.0,
        y: 0.0,
    }
}

fn pqt_msg_type_name(value: u8) -> &'static str {
    match value {
        0 => "MSGTYPE_BATTLE_ORDER_UI",
        1 => "MSGTYPE_BATTLE_ORDER",
        2 => "MSGTYPE_BATTLE_NO_ORDER",
        3 => "MSGTYPE_BATTLE_TALK",
        4 => "MSGTYPE_DELIVER_ORDER_UI",
        5 => "MSGTYPE_DELIVER_ORDER",
        6 => "MSGTYPE_DELIVER_NO_ORDER",
        7 => "MSGTYPE_DELIVER_DELIVER",
        8 => "MSGTYPE_DELIVER_NO_DELIVER",
        9 => "MSGTYPE_PHOTO_ORDER_UI",
        10 => "MSGTYPE_PHOTO_ORDER",
        11 => "MSGTYPE_PHOTO_NO_ORDER",
        12 => "MSGTYPE_PHOTO_TALK",
        13 => "MSGTYPE_PHOTO_CLEAR",
        _ => "MSGTYPE_UNKNOWN",
    }
}

fn pqt_res_type_name(value: u8) -> &'static str {
    match value {
        0 => "RESTYPE_PAWN_STAGE",
        1 => "RESTYPE_QUEST",
        _ => "RESTYPE_UNKNOWN",
    }
}
