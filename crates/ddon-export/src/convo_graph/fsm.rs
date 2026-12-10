//! `rAIFSM` (`.fsm`) state-machine graph builder with deterministic layered layout.

use super::ConvoGraphError;
use super::layout::assign_layered_coordinates;
use super::xfs_util::{
    class_name, index_instances, property, read_first_nonempty_string, read_first_u32, read_i32,
    read_string, resolve_instance, summarize_properties,
};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::event_list::EventName;
use ddon_client::xfs::{AiFsm, TypedClass, TypedValues, TypedXfs, Xfs, XfsFile};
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
        let mut by_id = BTreeMap::new();
        index_instances(&typed.root, &mut by_id);

        let Some((root_obj, _, root_props)) = resolve_instance(&typed.root, &by_id) else {
            return Ok(Self {
                owner: String::new(),
                minor_version: typed.minor_version,
                nodes: Vec::new(),
                edges: Vec::new(),
            });
        };
        let owner =
            read_string(&typed, root_obj, root_props, "mOwnerObjectName").unwrap_or_default();
        let initial_id = read_first_u32(
            &typed,
            root_obj,
            root_props,
            &["mInitialStateId", "mFirstNodeId", "mDefaultNodeId"],
        );
        let initial_name = read_first_nonempty_string(
            &typed,
            root_obj,
            root_props,
            &["mInitialStateName", "mFirstNodeName", "mDefaultNodeName"],
        );

        let mut builder = FsmBuilder::new(&typed, &by_id);
        if let Some(TypedValues::Classes(roots)) =
            property(&typed, root_obj, root_props, "mpRootCluster")
        {
            for root in roots {
                builder.visit_cluster(root, None, None);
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
    xfs: &'a TypedXfs,
    by_id: &'a BTreeMap<u16, &'a TypedClass>,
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
    fn new(xfs: &'a TypedXfs, by_id: &'a BTreeMap<u16, &'a TypedClass>) -> Self {
        Self {
            xfs,
            by_id,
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
        let Some((obj, id, props)) = resolve_instance(cluster, self.by_id) else {
            return;
        };
        if !self.visited_clusters.insert(id) {
            return;
        }
        let own_name = read_first_nonempty_string(
            self.xfs,
            obj,
            props,
            &["mName", "mClusterName", "mOwnerObjectName"],
        );
        let cluster_label = match (parent_cluster_name, own_name) {
            (Some(parent), Some(child)) => Some(format!("{parent}/{child}")),
            (Some(parent), None) => Some(parent.to_owned()),
            (None, Some(child)) => Some(child),
            (None, None) => parent_node_idx.map(|idx| self.nodes[idx].name.clone()),
        };

        let Some(TypedValues::Classes(nodes)) = property(self.xfs, obj, props, "mpNodeList") else {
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
        let (obj, xfs_id, props) = resolve_instance(node, self.by_id)?;
        if !self.visited_nodes.insert(xfs_id) {
            return self.xfs_to_idx.get(&xfs_id).copied();
        }
        let logical_id = read_first_u32(self.xfs, obj, props, &["mUniqueId", "mId", "mNodeId"]);
        let node_id = self.alloc_id(logical_id, xfs_id);
        let name = read_first_nonempty_string(self.xfs, obj, props, &["mName", "mNodeName"])
            .unwrap_or_else(|| format!("State_{node_id}"));
        let explicit_category = read_first_nonempty_string(
            self.xfs,
            obj,
            props,
            &["mCategory", "mNodeCategory", "mTag"],
        );
        let actions = self.extract_actions(obj, props);
        let subclusters = match property(self.xfs, obj, props, "mpSubCluster") {
            Some(TypedValues::Classes(list)) => list.as_slice(),
            _ => &[],
        };
        let has_sub = subclusters
            .iter()
            .any(|sub| resolve_instance(sub, self.by_id).is_some());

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

        self.collect_links(idx, obj, props);
        for sub in subclusters {
            self.visit_cluster(sub, cluster, Some(idx));
        }
        Some(idx)
    }

    fn collect_links(&mut self, from_idx: usize, obj: u16, props: &'a [TypedValues]) {
        for prop_name in ["mpLinkList", "mpTransitionList", "mpNextList"] {
            if let Some(TypedValues::Classes(links)) = property(self.xfs, obj, props, prop_name) {
                for link in links {
                    self.pending_links.push(PendingLink { from_idx, link });
                }
            }
        }
    }

    fn extract_actions(&self, obj: u16, props: &[TypedValues]) -> Vec<String> {
        let Some(TypedValues::Classes(processes)) = property(self.xfs, obj, props, "mpProcessList")
        else {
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

    fn summarize_process(&self, process: &TypedClass) -> Option<String> {
        let (proc_obj, _, proc_props) = resolve_instance(process, self.by_id)?;
        let container = read_first_nonempty_string(
            self.xfs,
            proc_obj,
            proc_props,
            &["mContainerName", "mName"],
        )
        .unwrap_or_else(|| class_name(self.xfs, proc_obj));
        let param = match property(self.xfs, proc_obj, proc_props, "mpParameter") {
            Some(TypedValues::Classes(classes)) => classes
                .first()
                .and_then(|cls| resolve_instance(cls, self.by_id)),
            _ => None,
        };
        let Some((param_obj, _, param_props)) = param else {
            return Some(container);
        };
        let is_call_event = self
            .xfs
            .objects
            .get(usize::from(param_obj))
            .is_some_and(|ty| ty.dti == CALL_EVENT_PARAM_DTI);
        if is_call_event {
            return Some(self.format_call_event(&container, param_obj, param_props));
        }
        let details = summarize_properties(self.xfs, param_obj, param_props, 3);
        if details.is_empty() {
            let param_cls = class_name(self.xfs, param_obj);
            Some(format!("{container}({param_cls})"))
        } else {
            Some(format!("{container}({})", details.join(", ")))
        }
    }

    fn format_call_event(&self, container: &str, obj: u16, props: &[TypedValues]) -> String {
        let stage_no = read_i32(self.xfs, obj, props, "mStageNo").unwrap_or(-1);
        let event_no = read_i32(self.xfs, obj, props, "mEventNo").unwrap_or(-1);
        match (u16::try_from(stage_no), u16::try_from(event_no)) {
            (Ok(stage), Ok(number)) => {
                let name = EventName { stage, number };
                format!("{container}({name})")
            }
            _ => format!("{container}(stage={stage_no}, event={event_no})"),
        }
    }

    fn resolve_link_target(&self, obj: u16, props: &[TypedValues]) -> Option<usize> {
        for ref_prop in [
            "mpDestinationNode",
            "mpDestNode",
            "mpTargetNode",
            "mpNextNode",
            "mpLinkNode",
            "mpNode",
        ] {
            if let Some(TypedValues::Classes(targets)) = property(self.xfs, obj, props, ref_prop)
                && let Some(first) = targets.first()
                && let Some((_, target_xfs_id, _)) = resolve_instance(first, self.by_id)
                && let Some(&target_idx) = self.xfs_to_idx.get(&target_xfs_id)
            {
                return Some(target_idx);
            }
        }
        if let Some(target_id) = read_first_u32(
            self.xfs,
            obj,
            props,
            &[
                "mDestinationNodeId",
                "mDestNodeId",
                "mTargetNodeId",
                "mNextNodeId",
                "mLinkNodeId",
                "mDestId",
                "mNodeId",
                "mUniqueId",
            ],
        ) && let Some(&target_idx) = self.logical_to_idx.get(&target_id)
        {
            return Some(target_idx);
        }
        let target_name = read_first_nonempty_string(
            self.xfs,
            obj,
            props,
            &[
                "mDestinationNodeName",
                "mDestNodeName",
                "mTargetNodeName",
                "mNextNodeName",
            ],
        )?;
        self.name_to_idx.get(&target_name).copied()
    }

    fn resolve_condition(&self, obj: u16, props: &[TypedValues]) -> String {
        if let Some(label) = read_first_nonempty_string(
            self.xfs,
            obj,
            props,
            &["mConditionName", "mCondition", "mLabel", "mName"],
        ) {
            return label;
        }
        for cond_prop in ["mpCondition", "mpConditionList", "mpEvaluate", "mpJudge"] {
            if let Some(TypedValues::Classes(items)) = property(self.xfs, obj, props, cond_prop)
                && let Some(first) = items.first()
                && let Some((cond_obj, _, cond_props)) = resolve_instance(first, self.by_id)
            {
                if let Some(cond_name) = read_first_nonempty_string(
                    self.xfs,
                    cond_obj,
                    cond_props,
                    &["mName", "mConditionName", "mLabel"],
                ) {
                    return cond_name;
                }
                let cls = class_name(self.xfs, cond_obj);
                let details = summarize_properties(self.xfs, cond_obj, cond_props, 2);
                if details.is_empty() {
                    return cls;
                }
                return format!("{cls}({})", details.join(", "));
            }
        }
        if let Some(cond_id) = read_first_u32(
            self.xfs,
            obj,
            props,
            &["mConditionId", "mConditionNo", "mJudgeId", "mConditionType"],
        ) {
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
            let Some((link_obj, _, link_props)) = resolve_instance(pending.link, self.by_id) else {
                continue;
            };
            let Some(to_idx) = self.resolve_link_target(link_obj, link_props) else {
                continue;
            };
            let condition = self.resolve_condition(link_obj, link_props);
            let priority = read_i32(self.xfs, link_obj, link_props, "mPriority")
                .or_else(|| read_i32(self.xfs, link_obj, link_props, "mOrder"));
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
            minor_version: self.xfs.minor_version,
            nodes: self.nodes,
            edges,
        }
    }
}
