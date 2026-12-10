//! Pure model, `.gmd` message lookup resolution, pan/zoom viewport math, and search state
//! for `rAIFSM` (`.fsm`), `rScenario` (`.sce`), and `rPawnQuestTalk` (`.pqt`) graphs.

use super::SelectionKey;
use crate::content::{Records, Selected};
use crate::tree::{Entry, Tree};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::gui_message::GuiMessage;
use ddon_export::convo_graph::{
    DialogueGraph, DialogueNode, GmdLookup, MessageLookup, StateEdge, StateGraph, StateNode,
};

/// Default node card width in graph coordinates.
pub const NODE_WIDTH: f32 = 180.0;
/// Default node card height in graph coordinates.
pub const NODE_HEIGHT: f32 = 68.0;
/// Minimum interactive canvas zoom.
pub const MIN_ZOOM: f32 = 0.15;
/// Maximum interactive canvas zoom.
pub const MAX_ZOOM: f32 = 3.0;

/// Unified parsed graph payload for `rAIFSM`, `rScenario`, and `rPawnQuestTalk`.
#[derive(Debug, Clone)]
pub enum GraphModel {
    /// AI finite state machine graph (`rAIFSM`).
    Fsm(StateGraph),
    /// Scenario or pawn quest talk dialogue graph (`rScenario`, `rPawnQuestTalk`).
    Dialogue(DialogueGraph),
}

impl GraphModel {
    /// Number of nodes in the graph.
    #[must_use]
    pub fn node_count(&self) -> usize {
        match self {
            Self::Fsm(graph) => graph.nodes.len(),
            Self::Dialogue(graph) => graph.nodes.len(),
        }
    }

    /// Number of directed edges in the graph.
    #[must_use]
    pub fn edge_count(&self) -> usize {
        match self {
            Self::Fsm(graph) => graph.edges.len(),
            Self::Dialogue(graph) => graph.edges.len(),
        }
    }

    /// Deterministic `(x, y)` coordinates of node at `idx`.
    #[must_use]
    pub fn node_pos(&self, idx: usize) -> Option<(f32, f32)> {
        match self {
            Self::Fsm(graph) => graph.nodes.get(idx).map(|n| (n.x, n.y)),
            Self::Dialogue(graph) => graph.nodes.get(idx).map(|n| (n.x, n.y)),
        }
    }

    /// Numeric identifier of node at `idx`.
    #[must_use]
    pub fn node_id(&self, idx: usize) -> Option<u32> {
        match self {
            Self::Fsm(graph) => graph.nodes.get(idx).map(|n| n.id),
            Self::Dialogue(graph) => graph.nodes.get(idx).map(|n| n.id),
        }
    }

    /// Primary display name of node at `idx`.
    #[must_use]
    pub fn node_name(&self, idx: usize) -> Option<&str> {
        match self {
            Self::Fsm(graph) => graph.nodes.get(idx).map(|n| n.name.as_str()),
            Self::Dialogue(graph) => graph.nodes.get(idx).map(|n| n.name.as_str()),
        }
    }

    /// Index of the node matching numeric `id`.
    #[must_use]
    pub fn index_of_id(&self, id: u32) -> Option<usize> {
        match self {
            Self::Fsm(graph) => graph.nodes.iter().position(|n| n.id == id),
            Self::Dialogue(graph) => graph.nodes.iter().position(|n| n.id == id),
        }
    }

    /// All `(x, y)` coordinates in node order.
    #[must_use]
    pub fn positions(&self) -> Vec<(f32, f32)> {
        match self {
            Self::Fsm(graph) => graph.nodes.iter().map(|n| (n.x, n.y)).collect(),
            Self::Dialogue(graph) => graph.nodes.iter().map(|n| (n.x, n.y)).collect(),
        }
    }

    /// Whether node `idx` matches the lowercase substring `query`.
    #[must_use]
    pub fn node_matches(&self, idx: usize, query: &str) -> bool {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return true;
        }
        match self {
            Self::Fsm(graph) => graph
                .nodes
                .get(idx)
                .is_some_and(|node| fsm_node_matches(node, &q)),
            Self::Dialogue(graph) => graph
                .nodes
                .get(idx)
                .is_some_and(|node| dialogue_node_matches(node, &q)),
        }
    }
}

/// Candidate `rGUIMessage` (`.gmd`) entry discovered in the open client tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GmdCandidate {
    /// Entry index in `Tree::entries`.
    pub entry: usize,
    /// Human-readable label shown in the `.gmd` selector.
    pub label: String,
    score: u8,
}

/// 2D pan/zoom camera state for the node-graph canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraphViewport {
    /// World-space coordinate centered in the canvas.
    pub center: [f32; 2],
    /// Screen pixels per world unit.
    pub zoom: f32,
    /// Whether the viewport has auto-fitted the current graph's bounds.
    pub fitted: bool,
}

impl Default for GraphViewport {
    fn default() -> Self {
        Self {
            center: [0.0, 0.0],
            zoom: 1.0,
            fitted: false,
        }
    }
}

impl GraphViewport {
    /// Resets pan and zoom to `1:1` centered at origin.
    pub const fn reset_one_to_one(&mut self) {
        self.center = [0.0, 0.0];
        self.zoom = 1.0;
        self.fitted = true;
    }

    /// Fits all node positions comfortably within `canvas_size` pixels.
    pub fn fit_nodes(&mut self, positions: &[(f32, f32)], canvas_size: [f32; 2]) {
        if positions.is_empty() {
            self.reset_one_to_one();
            return;
        }
        let mut min_x = f32::MAX;
        let mut max_x = f32::MIN;
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        for &(x, y) in positions {
            min_x = min_x.min(x - NODE_WIDTH * 0.65);
            max_x = max_x.max(x + NODE_WIDTH * 0.65);
            min_y = min_y.min(y - NODE_HEIGHT * 0.65);
            max_y = max_y.max(y + NODE_HEIGHT * 0.65);
        }
        self.center = [f32::midpoint(min_x, max_x), f32::midpoint(min_y, max_y)];
        let span_x = (max_x - min_x).max(NODE_WIDTH);
        let span_y = (max_y - min_y).max(NODE_HEIGHT);
        let zx = (canvas_size[0] - 32.0).max(64.0) / span_x;
        let zy = (canvas_size[1] - 32.0).max(64.0) / span_y;
        self.zoom = zx.min(zy).clamp(MIN_ZOOM, 1.35);
        self.fitted = true;
    }

    /// Centers the viewport on world coordinate `pos`, clamping zoom up to a readable minimum.
    pub fn center_on(&mut self, pos: (f32, f32)) {
        self.center = [pos.0, pos.1];
        if self.zoom < 0.75 {
            self.zoom = 0.85;
        }
        self.fitted = true;
    }

    /// Adjusts zoom by `factor`, clamped within `[MIN_ZOOM, MAX_ZOOM]`.
    pub fn zoom_by(&mut self, factor: f32) {
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
    }

    /// Adjusts zoom by `factor` while keeping the world point at `offset_from_center` fixed.
    pub fn zoom_at(&mut self, factor: f32, offset_from_center: [f32; 2]) {
        let old_zoom = self.zoom;
        let new_zoom = (old_zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        if (new_zoom - old_zoom).abs() <= f32::EPSILON {
            return;
        }
        let world_x = self.center[0] + offset_from_center[0] / old_zoom;
        let world_y = self.center[1] + offset_from_center[1] / old_zoom;
        self.zoom = new_zoom;
        self.center = [
            world_x - offset_from_center[0] / new_zoom,
            world_y - offset_from_center[1] / new_zoom,
        ];
    }

    /// Pans the viewport center opposite to a screen-space drag `delta`.
    pub fn pan_by_screen(&mut self, delta: [f32; 2]) {
        self.center[0] -= delta[0] / self.zoom;
        self.center[1] -= delta[1] / self.zoom;
    }
}

/// Interactive state for the `rAIFSM`, `rScenario`, and `rPawnQuestTalk` graph viewer.
#[derive(Default)]
pub struct ConvoGraphState {
    key: Option<SelectionKey>,
    /// Parsed graph or failure reason.
    pub parsed: Option<Result<GraphModel, String>>,
    /// Index of the currently selected node in `parsed`.
    pub selected_node: Option<usize>,
    /// Case-insensitive node search/filter query.
    pub search: String,
    /// Ordinal cursor inside [`Self::matching_nodes`] for Next/Prev match focus.
    pub search_cursor: usize,
    /// Pan/zoom canvas viewport.
    pub viewport: GraphViewport,
    /// Candidate `.gmd` entries discovered for dialogue message resolution.
    pub gmd_candidates: Vec<GmdCandidate>,
    /// Active `.gmd` candidate index (`None` falls back to `[msg #N]`).
    pub active_gmd: Option<usize>,
    /// Status summary of the active `.gmd` binding.
    pub gmd_status: String,
}

impl ConvoGraphState {
    /// Ensures the parsed graph and `.gmd` lookup match `selected`.
    pub fn ensure(
        &mut self,
        selected: &Selected,
        records: Option<&Records>,
        tree: &Tree,
        layout: Layout,
    ) {
        let key = SelectionKey::of(selected);
        if self.key.as_ref() == Some(&key) && self.parsed.is_some() {
            return;
        }
        self.key = Some(key);
        self.selected_node = None;
        self.search.clear();
        self.search_cursor = 0;
        self.viewport = GraphViewport::default();
        self.gmd_candidates.clear();
        self.active_gmd = None;
        self.gmd_status.clear();

        if selected.entry.class != "rAIFSM" {
            self.gmd_candidates = discover_gmd_candidates(selected, tree);
            self.active_gmd = self.gmd_candidates.iter().position(|cand| cand.score <= 3);
        }
        self.rebuild_graph(selected, records, tree, layout);
    }

    /// Switches the active `.gmd` candidate (`None` = `[msg #N]` fallback) and rebuilds the graph.
    pub fn select_gmd(
        &mut self,
        candidate_idx: Option<usize>,
        selected: &Selected,
        records: Option<&Records>,
        tree: &Tree,
        layout: Layout,
    ) {
        let valid = candidate_idx.filter(|&i| i < self.gmd_candidates.len());
        if self.active_gmd == valid {
            return;
        }
        self.active_gmd = valid;
        self.rebuild_graph(selected, records, tree, layout);
    }

    fn rebuild_graph(
        &mut self,
        selected: &Selected,
        records: Option<&Records>,
        tree: &Tree,
        layout: Layout,
    ) {
        let bytes = match &selected.bytes {
            Ok(bytes) => bytes.as_slice(),
            Err(why) => {
                self.parsed = Some(Err(why.clone()));
                return;
            }
        };
        let lookup = self.load_active_gmd(records, tree, layout);
        let parsed = match selected.entry.class {
            "rAIFSM" => StateGraph::from_bytes(bytes, layout)
                .map(GraphModel::Fsm)
                .map_err(|err| err.to_string()),
            "rScenario" => {
                let resolver = lookup.as_ref().map(|gmd| move |id: u32| gmd.get(id));
                let msg_lookup: MessageLookup<'_> = resolver
                    .as_ref()
                    .map(|cb| cb as &dyn Fn(u32) -> Option<String>);
                DialogueGraph::from_scenario(bytes, layout, msg_lookup)
                    .map(GraphModel::Dialogue)
                    .map_err(|err| err.to_string())
            }
            "rPawnQuestTalk" => {
                let resolver = lookup.as_ref().map(|gmd| move |id: u32| gmd.get(id));
                let msg_lookup: MessageLookup<'_> = resolver
                    .as_ref()
                    .map(|cb| cb as &dyn Fn(u32) -> Option<String>);
                DialogueGraph::from_pawn_quest_talk(bytes, layout, msg_lookup)
                    .map(GraphModel::Dialogue)
                    .map_err(|err| err.to_string())
            }
            other => Err(format!("unsupported graph class {other}")),
        };
        if let Ok(model) = &parsed
            && self.selected_node.is_some_and(|i| i >= model.node_count())
        {
            self.selected_node = None;
        }
        self.parsed = Some(parsed);
    }

    fn load_active_gmd(
        &mut self,
        records: Option<&Records>,
        tree: &Tree,
        layout: Layout,
    ) -> Option<GmdLookup> {
        let Some(cand_idx) = self.active_gmd else {
            "No .gmd linked (fallback [msg #N])".clone_into(&mut self.gmd_status);
            return None;
        };
        let cand = self.gmd_candidates.get(cand_idx)?;
        let Some(records) = records else {
            "No open client records for .gmd lookup".clone_into(&mut self.gmd_status);
            return None;
        };
        let bytes = tree
            .entry(cand.entry)
            .and_then(|entry| records.read_held(&entry.held).ok());
        let Some(bytes) = bytes else {
            self.gmd_status = format!("{} unreadable (fallback [msg #N])", cand.label);
            return None;
        };
        match GmdLookup::from_bytes(&bytes, layout) {
            Ok(lookup) => {
                self.gmd_status = format!("{} ({} messages)", cand.label, lookup.len());
                Some(lookup)
            }
            Err(err) => {
                self.gmd_status = format!("{} refused: {err}", cand.label);
                None
            }
        }
    }

    /// Indices of nodes matching [`Self::search`]; empty when `search` is blank or no graph is loaded.
    #[must_use]
    pub fn matching_nodes(&self) -> Vec<usize> {
        let q = self.search.trim();
        if q.is_empty() {
            return Vec::new();
        }
        let Some(Ok(model)) = &self.parsed else {
            return Vec::new();
        };
        (0..model.node_count())
            .filter(|&idx| model.node_matches(idx, q))
            .collect()
    }

    /// Selects and centers the viewport on node `idx`.
    pub fn focus_node(&mut self, idx: usize) {
        let Some(Ok(model)) = &self.parsed else {
            return;
        };
        if let Some(pos) = model.node_pos(idx) {
            self.selected_node = Some(idx);
            self.viewport.center_on(pos);
        }
    }

    /// Selects and centers the viewport on the node with numeric `id`.
    pub fn select_node_by_id(&mut self, id: u32) {
        let Some(Ok(model)) = &self.parsed else {
            return;
        };
        if let Some(idx) = model.index_of_id(id) {
            self.selected_node = Some(idx);
            if let Some(pos) = model.node_pos(idx) {
                self.viewport.center_on(pos);
            }
        }
    }

    /// Advances to the next matching search node and centers the viewport on it.
    pub fn focus_next_match(&mut self) {
        let matches = self.matching_nodes();
        if matches.is_empty() {
            return;
        }
        self.search_cursor = (self.search_cursor + 1) % matches.len();
        self.focus_node(matches[self.search_cursor]);
    }

    /// Steps to the previous matching search node and centers the viewport on it.
    pub fn focus_prev_match(&mut self) {
        let matches = self.matching_nodes();
        if matches.is_empty() {
            return;
        }
        self.search_cursor = if self.search_cursor == 0 {
            matches.len() - 1
        } else {
            self.search_cursor - 1
        };
        self.focus_node(matches[self.search_cursor]);
    }

    /// Outgoing edges from `node_id` as `(target_id, target_name, label, extra)`.
    #[must_use]
    pub fn outgoing_edges(&self, node_id: u32) -> Vec<(u32, String, String, String)> {
        let Some(Ok(model)) = &self.parsed else {
            return Vec::new();
        };
        match model {
            GraphModel::Fsm(graph) => graph
                .edges
                .iter()
                .filter(|edge| edge.from == node_id)
                .map(|edge| {
                    let target_name = graph
                        .nodes
                        .iter()
                        .find(|n| n.id == edge.to)
                        .map_or_else(|| format!("#{}", edge.to), |n| n.name.clone());
                    let extra = format_fsm_edge_extra(edge);
                    (edge.to, target_name, edge.condition.clone(), extra)
                })
                .collect(),
            GraphModel::Dialogue(graph) => graph
                .edges
                .iter()
                .filter(|edge| edge.from == node_id)
                .map(|edge| {
                    let target_name = graph
                        .nodes
                        .iter()
                        .find(|n| n.id == edge.to)
                        .map_or_else(|| format!("#{}", edge.to), |n| n.name.clone());
                    let extra = edge.condition.clone().unwrap_or_default();
                    (edge.to, target_name, edge.label.clone(), extra)
                })
                .collect(),
        }
    }

    /// Incoming edges into `node_id` as `(source_id, source_name, label, extra)`.
    #[must_use]
    pub fn incoming_edges(&self, node_id: u32) -> Vec<(u32, String, String, String)> {
        let Some(Ok(model)) = &self.parsed else {
            return Vec::new();
        };
        match model {
            GraphModel::Fsm(graph) => graph
                .edges
                .iter()
                .filter(|edge| edge.to == node_id)
                .map(|edge| {
                    let source_name = graph
                        .nodes
                        .iter()
                        .find(|n| n.id == edge.from)
                        .map_or_else(|| format!("#{}", edge.from), |n| n.name.clone());
                    let extra = format_fsm_edge_extra(edge);
                    (edge.from, source_name, edge.condition.clone(), extra)
                })
                .collect(),
            GraphModel::Dialogue(graph) => graph
                .edges
                .iter()
                .filter(|edge| edge.to == node_id)
                .map(|edge| {
                    let source_name = graph
                        .nodes
                        .iter()
                        .find(|n| n.id == edge.from)
                        .map_or_else(|| format!("#{}", edge.from), |n| n.name.clone());
                    let extra = edge.condition.clone().unwrap_or_default();
                    (edge.from, source_name, edge.label.clone(), extra)
                })
                .collect(),
        }
    }
}

/// Ray-box intersection point on the perimeter of an axis-aligned rectangle centered at `center`
/// with `half_size` along the ray toward `towards`.
#[must_use]
pub fn rect_edge_point(center: [f32; 2], half_size: [f32; 2], towards: [f32; 2]) -> [f32; 2] {
    let dx = towards[0] - center[0];
    let dy = towards[1] - center[1];
    if dx.abs() < 1e-4 && dy.abs() < 1e-4 {
        return center;
    }
    let tx = if dx.abs() > 1e-4 {
        half_size[0] / dx.abs()
    } else {
        f32::MAX
    };
    let ty = if dy.abs() > 1e-4 {
        half_size[1] / dy.abs()
    } else {
        f32::MAX
    };
    let t = tx.min(ty);
    [center[0] + dx * t, center[1] + dy * t]
}

fn format_fsm_edge_extra(edge: &StateEdge) -> String {
    let mut parts = Vec::new();
    if let Some(prio) = edge.priority {
        parts.push(format!("priority {prio}"));
    }
    if edge.is_subcluster_link {
        parts.push("subcluster".to_owned());
    }
    parts.join(", ")
}

fn fsm_node_matches(node: &StateNode, q: &str) -> bool {
    node.name.to_ascii_lowercase().contains(q)
        || node.id.to_string().contains(q)
        || node.category.to_ascii_lowercase().contains(q)
        || node
            .cluster
            .as_deref()
            .is_some_and(|c| c.to_ascii_lowercase().contains(q))
        || node
            .actions
            .iter()
            .any(|a| a.to_ascii_lowercase().contains(q))
}

fn dialogue_node_matches(node: &DialogueNode, q: &str) -> bool {
    node.name.to_ascii_lowercase().contains(q)
        || node.id.to_string().contains(q)
        || node.summary.to_ascii_lowercase().contains(q)
        || node
            .text
            .as_deref()
            .is_some_and(|t| t.to_ascii_lowercase().contains(q))
        || node
            .speaker
            .as_deref()
            .is_some_and(|s| s.to_ascii_lowercase().contains(q))
        || node
            .condition
            .as_deref()
            .is_some_and(|c| c.to_ascii_lowercase().contains(q))
        || node
            .task_type
            .as_deref()
            .is_some_and(|t| t.to_ascii_lowercase().contains(q))
}

fn discover_gmd_candidates(selected: &Selected, tree: &Tree) -> Vec<GmdCandidate> {
    let sel_stem = file_stem(&selected.entry.path);
    let sel_arc = selected.entry.archive;
    let sel_tags = extract_scope_tags(&selected.entry.slashed());
    let mut candidates: Vec<GmdCandidate> = tree
        .entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.class == GuiMessage::CLASS)
        .map(|(idx, entry)| {
            let score = score_gmd_candidate(entry, sel_arc, sel_stem, &sel_tags);
            GmdCandidate {
                entry: idx,
                label: entry.slashed(),
                score,
            }
        })
        .collect();
    candidates.sort_by(|a, b| a.score.cmp(&b.score).then_with(|| a.label.cmp(&b.label)));
    candidates
}

fn score_gmd_candidate(
    entry: &Entry,
    sel_arc: Option<usize>,
    sel_stem: &str,
    sel_tags: &[String],
) -> u8 {
    let same_arc = sel_arc.is_some() && entry.archive == sel_arc;
    let gmd_stem = file_stem(&entry.path);
    let same_stem = !sel_stem.is_empty() && gmd_stem.eq_ignore_ascii_case(sel_stem);
    let slashed_lower = entry.slashed().to_ascii_lowercase();
    let tag_hit = sel_tags
        .iter()
        .any(|tag| slashed_lower.contains(tag.as_str()));

    if same_arc && same_stem {
        0
    } else if same_arc && !slashed_lower.contains("quest_info") {
        1
    } else if same_arc {
        2
    } else if same_stem || tag_hit {
        3
    } else {
        4
    }
}

fn file_stem(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

fn extract_scope_tags(slashed: &str) -> Vec<String> {
    let mut tags = Vec::new();
    for seg in slashed.split(['/', '\\', '.']) {
        let lower = seg.to_ascii_lowercase();
        let is_quest = lower.starts_with('q')
            && lower.len() >= 5
            && lower[1..].chars().all(|c| c.is_ascii_digit());
        let is_npc = lower.starts_with('n')
            && lower.len() >= 4
            && lower[1..].chars().all(|c| c.is_ascii_digit());
        if is_quest || is_npc {
            tags.push(lower);
        }
    }
    tags
}
