//! `rScenario` (`.sce`) XFS graph traversal and enum mapping helpers.

use super::dialogue::{
    DialogueEdge, DialogueGraph, DialogueNode, DialogueNodeKind, MessageLookup,
    apply_dialogue_layout,
};
use super::xfs_util::{
    all_u32, class_name, index_instances, property, read_first_nonempty_string, read_first_u32,
    resolve_instance, text_to_string,
};
use ddon_client::xfs::{TypedClass, TypedValues, TypedXfs};
use std::collections::{BTreeMap, BTreeSet};

/// Builds a [`DialogueGraph`] from a typed XFS `rScenario` graph.
pub(crate) fn build_scenario_graph(typed: &TypedXfs, messages: MessageLookup<'_>) -> DialogueGraph {
    let mut by_id = BTreeMap::new();
    index_instances(&typed.root, &mut by_id);
    let mut builder = ScenarioBuilder::new(typed, &by_id, messages);
    let root_idx = builder.visit_node(&typed.root, true);
    builder.finish(root_idx)
}

struct PendingIdEdge {
    from_idx: usize,
    target_id: u32,
    label: String,
    condition: Option<String>,
}

struct ScenarioBuilder<'a> {
    xfs: &'a TypedXfs,
    by_id: &'a BTreeMap<u16, &'a TypedClass>,
    messages: MessageLookup<'a>,
    xfs_to_idx: BTreeMap<u16, usize>,
    logical_to_idx: BTreeMap<u32, usize>,
    used_ids: BTreeSet<u32>,
    next_fallback_id: u32,
    nodes: Vec<DialogueNode>,
    edges: Vec<DialogueEdge>,
    pending_id_edges: Vec<PendingIdEdge>,
}

impl<'a> ScenarioBuilder<'a> {
    fn new(
        xfs: &'a TypedXfs,
        by_id: &'a BTreeMap<u16, &'a TypedClass>,
        messages: MessageLookup<'a>,
    ) -> Self {
        Self {
            xfs,
            by_id,
            messages,
            xfs_to_idx: BTreeMap::new(),
            logical_to_idx: BTreeMap::new(),
            used_ids: BTreeSet::new(),
            next_fallback_id: 1,
            nodes: Vec::new(),
            edges: Vec::new(),
            pending_id_edges: Vec::new(),
        }
    }

    fn alloc_id(&mut self, preferred: Option<u32>, xfs_id: u16) -> u32 {
        if let Some(id) = preferred
            && self.used_ids.insert(id)
        {
            return id;
        }
        let xfs_u32 = u32::from(xfs_id);
        if self.used_ids.insert(xfs_u32) {
            return xfs_u32;
        }
        while !self.used_ids.insert(self.next_fallback_id) {
            self.next_fallback_id = self.next_fallback_id.saturating_add(1);
        }
        self.next_fallback_id
    }

    fn visit_node(&mut self, class: &'a TypedClass, is_root: bool) -> Option<usize> {
        let (obj, xfs_id, props) = resolve_instance(class, self.by_id)?;
        if let Some(&existing) = self.xfs_to_idx.get(&xfs_id) {
            return Some(existing);
        }

        let mut meta = self.collect_metadata(obj, xfs_id, props);
        let node_id = self.alloc_id(meta.logical_id, xfs_id);
        let name = meta
            .name
            .take()
            .unwrap_or_else(|| format!("{} #{node_id}", class_name(self.xfs, obj)));
        let text = self
            .messages
            .and_then(|lookup| meta.message_id.and_then(lookup))
            .or_else(|| meta.inline_text.take());
        let summary = text
            .clone()
            .filter(|s| !s.is_empty())
            .or_else(|| meta.message_id.map(|id| format!("[msg #{id}]")))
            .or_else(|| meta.condition.clone())
            .or_else(|| meta.task_type.clone())
            .unwrap_or_else(|| name.clone());

        let kind = classify_dialogue_node(is_root, &meta, text.is_some());

        let idx = self.nodes.len();
        self.xfs_to_idx.insert(xfs_id, idx);
        if let Some(lid) = meta.logical_id {
            self.logical_to_idx.entry(lid).or_insert(idx);
        }
        self.nodes.push(DialogueNode {
            id: node_id,
            name,
            kind,
            speaker: meta.speaker,
            condition: meta.condition,
            message_id: meta.message_id,
            text,
            summary,
            task_type: meta.task_type,
            layer: 0,
            x: 0.0,
            y: 0.0,
        });

        self.collect_class_edges(node_id, obj, props);
        self.collect_id_edges(idx, obj, props);
        Some(idx)
    }

    fn collect_metadata(&self, obj: u16, xfs_id: u16, props: &'a [TypedValues]) -> NodeMeta {
        let mut meta = NodeMeta::default();
        let mut seen = BTreeSet::new();
        seen.insert(xfs_id);
        self.extract_meta_from_instance(obj, props, &mut meta);

        for inline_prop in [
            "mpParam",
            "mpArg",
            "mpArgList",
            "mpCondition",
            "mpConditionList",
            "mpData",
        ] {
            if let Some(TypedValues::Classes(items)) = property(self.xfs, obj, props, inline_prop) {
                for item in items {
                    if let Some((sub_obj, sub_id, sub_props)) = resolve_instance(item, self.by_id)
                        && seen.insert(sub_id)
                    {
                        self.extract_meta_from_instance(sub_obj, sub_props, &mut meta);
                    }
                }
            }
        }
        meta
    }

    fn extract_meta_from_instance(&self, obj: u16, props: &[TypedValues], meta: &mut NodeMeta) {
        if meta.logical_id.is_none() {
            meta.logical_id = read_first_u32(
                self.xfs,
                obj,
                props,
                &["mUniqueId", "mId", "mScenarioId", "mNo", "mNodeId"],
            );
        }
        if meta.name.is_none() {
            meta.name = read_first_nonempty_string(
                self.xfs,
                obj,
                props,
                &["mName", "mTitle", "mLabel", "mChoiceText"],
            );
        }
        if meta.speaker.is_none() {
            meta.speaker = read_first_nonempty_string(
                self.xfs,
                obj,
                props,
                &[
                    "mSpeaker",
                    "mSpeakerName",
                    "mNpcName",
                    "mOwnerObjectName",
                    "mTalker",
                ],
            )
            .or_else(|| {
                read_first_u32(self.xfs, obj, props, &["mNpcId", "mSpeakerId", "mCharaId"])
                    .map(|npc_id| format!("NPC #{npc_id}"))
            });
        }
        if meta.message_id.is_none() {
            meta.message_id = read_first_u32(
                self.xfs,
                obj,
                props,
                &[
                    "mMsgId",
                    "mMessageId",
                    "mMsgIndex",
                    "mGmdIdx",
                    "mGmdIndex",
                    "mTextId",
                    "mTalkId",
                    "mMsgNo",
                    "mChoiceMsgId",
                    "mTitleMsgId",
                    "mDescMsgId",
                ],
            );
        }
        if meta.inline_text.is_none() {
            meta.inline_text = read_first_nonempty_string(
                self.xfs,
                obj,
                props,
                &["mText", "mMsg", "mMessage", "mTalkText", "mComment"],
            );
        }
        if read_first_nonempty_string(self.xfs, obj, props, &["mChoiceText"]).is_some()
            || read_first_u32(self.xfs, obj, props, &["mChoiceMsgId"]).is_some()
            || class_name(self.xfs, obj).contains("Choice")
        {
            meta.is_choice = true;
        }
        if meta.task_type.is_none() {
            meta.task_type = self.format_task_metadata(obj, props);
        }
        if meta.condition.is_none() {
            meta.condition = self.format_condition_metadata(obj, props);
        }
    }

    fn format_task_metadata(&self, obj: u16, props: &[TypedValues]) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(val) = read_first_u32(self.xfs, obj, props, &["mTaskType"]) {
            parts.push(scenario_task_name(val).to_owned());
        }
        if let Some(val) = read_first_u32(self.xfs, obj, props, &["mBootType"]) {
            parts.push(scenario_boot_name(val).to_owned());
        }
        if let Some(val) = read_first_u32(self.xfs, obj, props, &["mPriority"]) {
            parts.push(scenario_prio_name(val).to_owned());
        }
        (!parts.is_empty()).then(|| parts.join(" | "))
    }

    fn format_condition_metadata(&self, obj: u16, props: &[TypedValues]) -> Option<String> {
        if let Some(text) = read_first_nonempty_string(
            self.xfs,
            obj,
            props,
            &["mCondition", "mConditionName", "mFlagName"],
        ) {
            return Some(text);
        }
        let mut parts = Vec::new();
        if let Some(val) = read_first_u32(self.xfs, obj, props, &["mCheckType"]) {
            parts.push(scenario_check_name(val).to_owned());
        }
        if let Some(val) = read_first_u32(self.xfs, obj, props, &["mStatus"])
            && let Some(flags) = scenario_status_flags(val)
        {
            parts.push(flags);
        }
        if let Some(val) = read_first_u32(self.xfs, obj, props, &["mFlag", "mFlagId"]) {
            parts.push(format!("flag#{val}"));
        }
        if let Some(val) = read_first_u32(self.xfs, obj, props, &["mQuestId"]) {
            parts.push(format!("quest#{val}"));
        }
        (!parts.is_empty()).then(|| parts.join(" & "))
    }

    fn collect_class_edges(&mut self, from_id: u32, obj: u16, props: &'a [TypedValues]) {
        let Some(records) = self.xfs.records(obj) else {
            return;
        };
        let record_names: Vec<String> = records.iter().map(|r| text_to_string(&r.name)).collect();
        for (prop_name, values) in record_names.iter().zip(props) {
            if is_inline_meta_prop(prop_name) {
                continue;
            }
            let TypedValues::Classes(children) = values else {
                continue;
            };
            let default_label = edge_label_from_prop(prop_name);
            for child in children {
                let Some(to_idx) = self.visit_node(child, false) else {
                    continue;
                };
                let to_node = &self.nodes[to_idx];
                let label =
                    if to_node.kind == DialogueNodeKind::Choice && !to_node.summary.is_empty() {
                        to_node.summary.clone()
                    } else {
                        default_label.clone()
                    };
                self.edges.push(DialogueEdge {
                    from: from_id,
                    to: to_node.id,
                    label,
                    condition: to_node.condition.clone(),
                });
            }
        }
    }

    fn collect_id_edges(&mut self, from_idx: usize, obj: u16, props: &[TypedValues]) {
        for (prop_name, label) in [
            ("mNextId", "next"),
            ("mNextNo", "next"),
            ("mNextIds", "next"),
            ("mTrueId", "true"),
            ("mFalseId", "false"),
            ("mBranchIds", "branch"),
            ("mJumpId", "jump"),
        ] {
            if let Some(values) = property(self.xfs, obj, props, prop_name) {
                for target_id in all_u32(values) {
                    self.pending_id_edges.push(PendingIdEdge {
                        from_idx,
                        target_id,
                        label: label.to_owned(),
                        condition: None,
                    });
                }
            }
        }
    }

    fn finish(mut self, root_idx: Option<usize>) -> DialogueGraph {
        let id_to_idx: BTreeMap<u32, usize> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(idx, node)| (node.id, idx))
            .collect();

        for pending in self.pending_id_edges {
            let target_idx = self
                .logical_to_idx
                .get(&pending.target_id)
                .or_else(|| id_to_idx.get(&pending.target_id))
                .copied();
            if let Some(to_idx) = target_idx {
                self.edges.push(DialogueEdge {
                    from: self.nodes[pending.from_idx].id,
                    to: self.nodes[to_idx].id,
                    label: pending.label,
                    condition: pending
                        .condition
                        .or_else(|| self.nodes[to_idx].condition.clone()),
                });
            }
        }

        dedup_edges(&mut self.edges);

        let mut out_degree = vec![0usize; self.nodes.len()];
        let mut edge_pairs = Vec::new();
        for edge in &self.edges {
            if let (Some(&from_i), Some(&to_i)) =
                (id_to_idx.get(&edge.from), id_to_idx.get(&edge.to))
            {
                out_degree[from_i] += 1;
                edge_pairs.push((from_i, to_i));
            }
        }

        for (idx, node) in self.nodes.iter_mut().enumerate() {
            if Some(idx) != root_idx {
                if out_degree[idx] > 1 && node.kind == DialogueNodeKind::Task {
                    node.kind = DialogueNodeKind::Branch;
                } else if out_degree[idx] == 0
                    && matches!(
                        node.kind,
                        DialogueNodeKind::Task | DialogueNodeKind::Condition
                    )
                {
                    node.kind = DialogueNodeKind::Terminal;
                }
            }
        }

        apply_dialogue_layout(&mut self.nodes, &edge_pairs);
        let title = root_idx
            .and_then(|idx| self.nodes.get(idx))
            .map_or_else(|| String::from("Scenario"), |node| node.name.clone());

        DialogueGraph {
            title,
            nodes: self.nodes,
            edges: self.edges,
        }
    }
}

#[derive(Default)]
struct NodeMeta {
    logical_id: Option<u32>,
    name: Option<String>,
    speaker: Option<String>,
    condition: Option<String>,
    message_id: Option<u32>,
    inline_text: Option<String>,
    task_type: Option<String>,
    is_choice: bool,
}

fn classify_dialogue_node(is_root: bool, meta: &NodeMeta, has_text: bool) -> DialogueNodeKind {
    if is_root {
        DialogueNodeKind::Root
    } else if meta.is_choice {
        DialogueNodeKind::Choice
    } else if meta.message_id.is_some() || has_text {
        DialogueNodeKind::Dialogue
    } else if meta.task_type.is_some() {
        DialogueNodeKind::Task
    } else if meta.condition.is_some() {
        DialogueNodeKind::Condition
    } else {
        DialogueNodeKind::Task
    }
}

fn is_inline_meta_prop(prop_name: &str) -> bool {
    matches!(
        prop_name,
        "mpParam" | "mpArg" | "mpArgList" | "mpCondition" | "mpConditionList" | "mpData"
    )
}

fn edge_label_from_prop(prop_name: &str) -> String {
    let trimmed = prop_name
        .strip_prefix("mp")
        .or_else(|| prop_name.strip_prefix('m'))
        .unwrap_or(prop_name);
    let stem = trimmed.strip_suffix("List").unwrap_or(trimmed);
    if stem.is_empty() {
        String::from("next")
    } else {
        stem.to_ascii_lowercase()
    }
}

fn dedup_edges(edges: &mut Vec<DialogueEdge>) {
    let mut seen = BTreeSet::new();
    edges.retain(|edge| seen.insert((edge.from, edge.to, edge.label.clone())));
}

fn scenario_task_name(value: u32) -> &'static str {
    match value {
        0 => "SCENARIO_TASK_SCE",
        1 => "SCENARIO_TASK_DOOR",
        2 => "SCENARIO_TASK_FSM",
        3 => "SCENARIO_TASK_CUSTOM",
        4 => "SCENARIO_TASK_MAX",
        5 => "SCENARIO_TASK_ERROR",
        _ => "SCENARIO_TASK_UNKNOWN",
    }
}

fn scenario_boot_name(value: u32) -> &'static str {
    match value {
        0 => "SCENARIO_BOOT_NO_AREA",
        1 => "SCENARIO_BOOT_LATER",
        2 => "SCENARIO_BOOT_DURING",
        3 => "SCENARIO_BOOT_ONCE",
        4 => "SCENARIO_BOOT_TRIGGER",
        5 => "SCENARIO_BOOT_BTN",
        6 => "SCENARIO_BOOT_BTN_ONCE",
        7 => "SCENARIO_BOOT_MAX",
        _ => "SCENARIO_BOOT_UNKNOWN",
    }
}

fn scenario_prio_name(value: u32) -> &'static str {
    match value {
        0 => "SCENARIO_PRIO_00_MAX",
        1 => "SCENARIO_PRIO_01",
        2 => "SCENARIO_PRIO_02",
        3 => "SCENARIO_PRIO_03",
        4 => "SCENARIO_PRIO_04_DEF",
        5 => "SCENARIO_PRIO_05",
        6 => "SCENARIO_PRIO_06",
        7 => "SCENARIO_PRIO_07",
        8 => "SCENARIO_PRIO_08_MIN",
        _ => "SCENARIO_PRIO_UNKNOWN",
    }
}

fn scenario_check_name(value: u32) -> &'static str {
    match value {
        0 => "SCENARIO_CHECK_OR",
        1 => "SCENARIO_CHECK_AND",
        2 => "SCENARIO_CHECK_EACH",
        _ => "SCENARIO_CHECK_UNKNOWN",
    }
}

fn scenario_status_flags(value: u32) -> Option<String> {
    const FLAGS: [(u32, &str); 9] = [
        (1, "SCENARIO_STATUS_HIT"),
        (2, "SCENARIO_STATUS_DEAD"),
        (4, "SCENARIO_STATUS_SLEEP"),
        (8, "SCENARIO_STATUS_DONE"),
        (16, "SCENARIO_STATUS_DO"),
        (32, "SCENARIO_STATUS_BURIAL"),
        (64, "SCENARIO_STATUS_DEL_EV_START"),
        (128, "SCENARIO_STATUS_INIT"),
        (256, "SCENARIO_STATUS_GAME_STOP"),
    ];
    if value == 0 {
        return Some(String::from("SCENARIO_STATUS_NONE"));
    }
    let names: Vec<&str> = FLAGS
        .iter()
        .filter_map(|&(bit, name)| ((value & bit) != 0).then_some(name))
        .collect();
    (!names.is_empty()).then(|| names.join(" | "))
}
