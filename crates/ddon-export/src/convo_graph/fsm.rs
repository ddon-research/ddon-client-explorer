//! `rAIFSM` (`.fsm`) state-machine graph builder with deterministic layered layout.

use super::ConvoGraphError;
use super::layout::assign_layered_coordinates;
use super::xfs_util::{class_name, summarize_properties};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::event_list::EventName;
use ddon_client::xfs::{AiFsm, TypedClass, TypedObject, TypedXfs, TypedXfsIndex, Xfs, XfsFile};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// DTI id of `cFSMOrderParamCallEvent`.
const CALL_EVENT_PARAM_DTI: u32 = 0x51f3_8e90;

/// Classification of a node in an `rAIFSM` state machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StateNodeKind {
    /// Entry / initial state of the root cluster.
    Entry,
    /// Standard action/decision state node.
    State,
    /// State node that hosts a nested sub-cluster (`mpSubCluster`).
    SubCluster,
    /// State node with no outgoing transitions.
    Terminal,
}

impl StateNodeKind {
    /// Lowercase label matching the serialized variant name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Entry => "entry",
            Self::State => "state",
            Self::SubCluster => "subcluster",
            Self::Terminal => "terminal",
        }
    }
}

/// One state node in a [`StateGraph`].
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StateNode {
    /// Unique numeric node identifier (logical node id when present, else XFS object id).
    pub id: u32,
    /// XFS instance id from the source file.
    pub object_id: u16,
    /// State node name (`cAIFSMNode::mName`).
    pub name: String,
    /// Enclosing cluster name or path, when nested inside a sub-cluster.
    pub cluster: Option<String>,
    /// Structural/role classification of this state.
    pub kind: StateNodeKind,
    /// Explicit category tag (`mCategory` / `mNodeCategory`) or derived kind label.
    pub category: String,
    /// Summaries of actions in `mpProcessList`.
    pub actions: Vec<String>,
    /// Zero-based topological/BFS layer assigned by the layout pass.
    pub layer: usize,
    /// Deterministic horizontal coordinate centered within the layer.
    pub x: f32,
    /// Deterministic vertical coordinate increasing by layer.
    pub y: f32,
}

/// One directed transition edge in a [`StateGraph`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StateEdge {
    /// Source [`StateNode::id`].
    pub from: u32,
    /// Target [`StateNode::id`].
    pub to: u32,
    /// Transition condition label (`"always"` when unconditional).
    pub condition: String,
    /// Optional transition evaluation priority (`mPriority` / `mOrder`).
    pub priority: Option<i32>,
    /// `true` for a structural entry edge into a nested sub-cluster.
    pub is_subcluster_link: bool,
}

/// GUI-ready state-machine graph built from an `rAIFSM` (`.fsm`) file.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StateGraph {
    /// Owner object name (`mOwnerObjectName`).
    pub owner: String,
    /// XFS minor version (`2` for season 2 `rAIFSM`).
    pub minor_version: u16,
    /// Extracted state nodes with deterministic `(x, y)` layout coordinates.
    pub nodes: Vec<StateNode>,
    /// Directed state transitions and sub-cluster entry links.
    pub edges: Vec<StateEdge>,
}

impl StateGraph {
    /// Parses an `rAIFSM` (`.fsm`) byte slice in `layout` into a [`StateGraph`].
    pub fn from_bytes(bytes: &[u8], layout: Layout) -> Result<Self, ConvoGraphError> {
        let AiFsm(file) = AiFsm::read(bytes, layout).map_err(|error| ConvoGraphError::Read {
            class: AiFsm::CLASS,
            error,
        })?;
        match file {
            XfsFile::V15(xfs) => Self::from_xfs(&xfs),
            XfsFile::Unknown { version, .. } => Err(ConvoGraphError::UnsupportedVersion {
                class: AiFsm::CLASS,
                version: u32::from(version),
            }),
        }
    }

    /// Builds a [`StateGraph`] from a parsed XFS v15 `rAIFSM` graph.
    pub fn from_xfs(xfs: &Xfs) -> Result<Self, ConvoGraphError> {
        let typed = TypedXfs::of(xfs).map_err(|error| ConvoGraphError::Read {
            class: AiFsm::CLASS,
            error,
        })?;
        let index = typed.index();
        let Some(root) = index.root() else {
            return Ok(Self {
                owner: String::new(),
                minor_version: typed.minor_version,
                nodes: Vec::new(),
                edges: Vec::new(),
            });
        };
        let owner = root.string("mOwnerObjectName").unwrap_or_default();
        let initial_id = root.first_u32(&["mInitialStateId", "mFirstNodeId", "mDefaultNodeId"]);
        let initial_name = root.first_nonempty_string(&[
            "mInitialStateName",
            "mFirstNodeName",
            "mDefaultNodeName",
        ]);

        let mut builder = FsmBuilder::new(&index);
        if let Some(roots) = root.classes("mpRootCluster") {
            for root_cluster in roots {
                builder.visit_cluster(root_cluster, None, None);
            }
        }
        Ok(builder.finish(owner, initial_id, initial_name.as_deref()))
    }
}

struct PendingLink<'a> {
    from_idx: usize,
    link: &'a TypedClass,
}

struct PendingSubcluster {
    from_idx: usize,
    to_idx: usize,
}

struct FsmBuilder<'a> {
    index: &'a TypedXfsIndex<'a>,
    visited_clusters: BTreeSet<u16>,
    visited_nodes: BTreeSet<u16>,
    used_ids: BTreeSet<u32>,
    next_fallback_id: u32,
    nodes: Vec<StateNode>,
    xfs_to_idx: BTreeMap<u16, usize>,
    logical_to_idx: BTreeMap<u32, usize>,
    name_to_idx: BTreeMap<String, usize>,
    has_subcluster: Vec<bool>,
    pending_links: Vec<PendingLink<'a>>,
    pending_subclusters: Vec<PendingSubcluster>,
}

impl<'a> FsmBuilder<'a> {
    fn new(index: &'a TypedXfsIndex<'a>) -> Self {
        Self {
            index,
            visited_clusters: BTreeSet::new(),
            visited_nodes: BTreeSet::new(),
            used_ids: BTreeSet::new(),
            next_fallback_id: 1,
            nodes: Vec::new(),
            xfs_to_idx: BTreeMap::new(),
            logical_to_idx: BTreeMap::new(),
            name_to_idx: BTreeMap::new(),
            has_subcluster: Vec::new(),
            pending_links: Vec::new(),
            pending_subclusters: Vec::new(),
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

    fn visit_cluster(
        &mut self,
        cluster: &'a TypedClass,
        parent_cluster_name: Option<&str>,
        parent_node_idx: Option<usize>,
    ) {
        let Some(obj) = self.index.resolve(cluster) else {
            return;
        };
        if !self.visited_clusters.insert(obj.id()) {
            return;
        }
        let own_name = obj.first_nonempty_string(&["mName", "mClusterName", "mOwnerObjectName"]);
        let cluster_label = match (parent_cluster_name, own_name) {
            (Some(parent), Some(child)) => Some(format!("{parent}/{child}")),
            (Some(parent), None) => Some(parent.to_owned()),
            (None, Some(child)) => Some(child),
            (None, None) => parent_node_idx.map(|idx| self.nodes[idx].name.clone()),
        };

        let Some(nodes) = obj.classes("mpNodeList") else {
            return;
        };
        let mut first_child_idx = None;
        for node in nodes {
            if let Some(child_idx) = self.visit_node(node, cluster_label.as_deref())
                && first_child_idx.is_none()
            {
                first_child_idx = Some(child_idx);
            }
        }
        if let (Some(from_idx), Some(to_idx)) = (parent_node_idx, first_child_idx) {
            self.pending_subclusters
                .push(PendingSubcluster { from_idx, to_idx });
        }
    }

    fn visit_node(&mut self, node: &'a TypedClass, cluster: Option<&str>) -> Option<usize> {
        let obj = self.index.resolve(node)?;
        let xfs_id = obj.id();
        if !self.visited_nodes.insert(xfs_id) {
            return self.xfs_to_idx.get(&xfs_id).copied();
        }
        let logical_id = obj.first_u32(&["mUniqueId", "mId", "mNodeId"]);
        let node_id = self.alloc_id(logical_id, xfs_id);
        let name = obj
            .first_nonempty_string(&["mName", "mNodeName"])
            .unwrap_or_else(|| format!("State_{node_id}"));
        let explicit_category = obj.first_nonempty_string(&["mCategory", "mNodeCategory", "mTag"]);
        let actions = self.extract_actions(obj);
        let subclusters = obj.classes("mpSubCluster").unwrap_or(&[]);
        let has_sub = subclusters
            .iter()
            .any(|sub| self.index.resolve(sub).is_some());

        let idx = self.nodes.len();
        self.nodes.push(StateNode {
            id: node_id,
            object_id: xfs_id,
            name: name.clone(),
            cluster: cluster.map(str::to_owned),
            kind: StateNodeKind::State,
            category: explicit_category.unwrap_or_default(),
            actions,
            layer: 0,
            x: 0.0,
            y: 0.0,
        });
        self.has_subcluster.push(has_sub);
        self.xfs_to_idx.insert(xfs_id, idx);
        if let Some(lid) = logical_id {
            self.logical_to_idx.entry(lid).or_insert(idx);
        }
        self.name_to_idx.entry(name).or_insert(idx);

        self.collect_links(idx, obj);
        for sub in subclusters {
            self.visit_cluster(sub, cluster, Some(idx));
        }
        Some(idx)
    }

    fn collect_links(&mut self, from_idx: usize, obj: TypedObject<'a>) {
        for prop_name in ["mpLinkList", "mpTransitionList", "mpNextList"] {
            if let Some(links) = obj.classes(prop_name) {
                for link in links {
                    self.pending_links.push(PendingLink { from_idx, link });
                }
            }
        }
    }

    fn extract_actions(&self, obj: TypedObject<'a>) -> Vec<String> {
        let Some(processes) = obj.classes("mpProcessList") else {
            return Vec::new();
        };
        let mut actions = Vec::new();
        for process in processes {
            if let Some(summary) = self.summarize_process(process) {
                actions.push(summary);
            }
        }
        actions
    }

    fn summarize_process(&self, process: &'a TypedClass) -> Option<String> {
        let proc = self.index.resolve(process)?;
        let container = proc
            .first_nonempty_string(&["mContainerName", "mName"])
            .unwrap_or_else(|| class_name(self.index.xfs(), proc.object()));
        let param = proc
            .classes("mpParameter")
            .and_then(|classes| classes.first())
            .and_then(|cls| self.index.resolve(cls));
        let Some(param_obj) = param else {
            return Some(container);
        };
        if param_obj.dti() == Some(CALL_EVENT_PARAM_DTI) {
            return Some(format_call_event(&container, param_obj));
        }
        let details = summarize_properties(
            self.index.xfs(),
            param_obj.object(),
            param_obj.properties(),
            3,
        );
        if details.is_empty() {
            let param_cls = class_name(self.index.xfs(), param_obj.object());
            Some(format!("{container}({param_cls})"))
        } else {
            Some(format!("{container}({})", details.join(", ")))
        }
    }

    fn resolve_link_target(&self, obj: TypedObject<'a>) -> Option<usize> {
        for ref_prop in [
            "mpDestinationNode",
            "mpDestNode",
            "mpTargetNode",
            "mpNextNode",
            "mpLinkNode",
            "mpNode",
        ] {
            if let Some(targets) = obj.classes(ref_prop)
                && let Some(first) = targets.first()
                && let Some(target) = self.index.resolve(first)
                && let Some(&target_idx) = self.xfs_to_idx.get(&target.id())
            {
                return Some(target_idx);
            }
        }
        if let Some(target_id) = obj.first_u32(&[
            "mDestinationNodeId",
            "mDestNodeId",
            "mTargetNodeId",
            "mNextNodeId",
            "mLinkNodeId",
            "mDestId",
            "mNodeId",
            "mUniqueId",
        ]) && let Some(&target_idx) = self.logical_to_idx.get(&target_id)
        {
            return Some(target_idx);
        }
        let target_name = obj.first_nonempty_string(&[
            "mDestinationNodeName",
            "mDestNodeName",
            "mTargetNodeName",
            "mNextNodeName",
        ])?;
        self.name_to_idx.get(&target_name).copied()
    }

    fn resolve_condition(&self, obj: TypedObject<'a>) -> String {
        if let Some(label) =
            obj.first_nonempty_string(&["mConditionName", "mCondition", "mLabel", "mName"])
        {
            return label;
        }
        for cond_prop in ["mpCondition", "mpConditionList", "mpEvaluate", "mpJudge"] {
            if let Some(items) = obj.classes(cond_prop)
                && let Some(first) = items.first()
                && let Some(cond) = self.index.resolve(first)
            {
                if let Some(cond_name) =
                    cond.first_nonempty_string(&["mName", "mConditionName", "mLabel"])
                {
                    return cond_name;
                }
                let cls = class_name(self.index.xfs(), cond.object());
                let details =
                    summarize_properties(self.index.xfs(), cond.object(), cond.properties(), 2);
                if details.is_empty() {
                    return cls;
                }
                return format!("{cls}({})", details.join(", "));
            }
        }
        if let Some(cond_id) =
            obj.first_u32(&["mConditionId", "mConditionNo", "mJudgeId", "mConditionType"])
        {
            return format!("cond#{cond_id}");
        }
        String::from("always")
    }

    fn finish(
        mut self,
        owner: String,
        initial_id: Option<u32>,
        initial_name: Option<&str>,
    ) -> StateGraph {
        let mut edges = Vec::new();
        let mut edge_pairs = Vec::new();
        let mut out_degree = vec![0usize; self.nodes.len()];

        for pending in &self.pending_links {
            let Some(link) = self.index.resolve(pending.link) else {
                continue;
            };
            let Some(to_idx) = self.resolve_link_target(link) else {
                continue;
            };
            let condition = self.resolve_condition(link);
            let priority = link.i32("mPriority").or_else(|| link.i32("mOrder"));
            out_degree[pending.from_idx] += 1;
            edge_pairs.push((pending.from_idx, to_idx));
            edges.push(StateEdge {
                from: self.nodes[pending.from_idx].id,
                to: self.nodes[to_idx].id,
                condition,
                priority,
                is_subcluster_link: false,
            });
        }

        for sub in &self.pending_subclusters {
            edge_pairs.push((sub.from_idx, sub.to_idx));
            edges.push(StateEdge {
                from: self.nodes[sub.from_idx].id,
                to: self.nodes[sub.to_idx].id,
                condition: String::from("subcluster"),
                priority: None,
                is_subcluster_link: true,
            });
        }

        let entry_idx = initial_id
            .and_then(|id| self.logical_to_idx.get(&id).copied())
            .or_else(|| initial_name.and_then(|name| self.name_to_idx.get(name).copied()))
            .or_else(|| (!self.nodes.is_empty()).then_some(0));

        let placements = assign_layered_coordinates(self.nodes.len(), &edge_pairs);
        for (idx, node) in self.nodes.iter_mut().enumerate() {
            let kind = if self.has_subcluster[idx] {
                StateNodeKind::SubCluster
            } else if Some(idx) == entry_idx {
                StateNodeKind::Entry
            } else if out_degree[idx] == 0 {
                StateNodeKind::Terminal
            } else {
                StateNodeKind::State
            };
            node.kind = kind;
            if node.category.is_empty() {
                kind.as_str().clone_into(&mut node.category);
            }
            node.layer = placements[idx].layer;
            node.x = placements[idx].x;
            node.y = placements[idx].y;
        }

        StateGraph {
            owner,
            minor_version: self.index.xfs().minor_version,
            nodes: self.nodes,
            edges,
        }
    }
}

fn format_call_event(container: &str, obj: TypedObject<'_>) -> String {
    let stage_no = obj.i32("mStageNo").unwrap_or(-1);
    let event_no = obj.i32("mEventNo").unwrap_or(-1);
    match (u16::try_from(stage_no), u16::try_from(event_no)) {
        (Ok(stage), Ok(number)) => {
            let name = EventName { stage, number };
            format!("{container}({name})")
        }
        _ => format!("{container}(stage={stage_no}, event={event_no})"),
    }
}
