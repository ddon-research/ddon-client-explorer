//! `rScenario` (`.sce`), `rPawnQuestTalk` (`.pqt`), and `.gmd` dialogue graph builder with
//! deterministic layered layout.

use super::ConvoGraphError;
use super::dialogue_pqt::build_pawn_quest_talk_graph;
use super::dialogue_scenario::build_scenario_graph;
use super::layout::assign_layered_coordinates;
use super::xfs_util::text_to_string;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::framed::{PawnQuestTalk, PawnQuestTalkV1};
use ddon_client::gui_message::{GuiMessage, Package};
use ddon_client::xfs::{Scenario, TypedXfs, Xfs, XfsFile};
use serde::Serialize;
use std::collections::BTreeMap;

/// Optional callback resolving a message index to its localized string.
pub type MessageLookup<'a> = Option<&'a dyn Fn(u32) -> Option<String>>;

/// In-memory lookup table parsed from an `rGUIMessage` (`.gmd`) package.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GmdLookup {
    messages: Vec<String>,
    keys: BTreeMap<String, u32>,
}

impl GmdLookup {
    /// Parses an `rGUIMessage` (`.gmd`) byte slice in `layout`.
    pub fn from_bytes(bytes: &[u8], layout: Layout) -> Result<Self, ConvoGraphError> {
        let message_pkg =
            GuiMessage::read(bytes, layout).map_err(|error| ConvoGraphError::Read {
                class: GuiMessage::CLASS,
                error,
            })?;
        match message_pkg {
            GuiMessage::V10302(pkg) => Ok(Self::from_package(&pkg)),
            GuiMessage::Unknown { version, .. } => Err(ConvoGraphError::UnsupportedVersion {
                class: GuiMessage::CLASS,
                version,
            }),
        }
    }

    /// Builds a [`GmdLookup`] from a parsed [`Package`].
    #[must_use]
    pub fn from_package(package: &Package) -> Self {
        let messages = package.messages.iter().map(text_to_string).collect();
        let mut keys = BTreeMap::new();
        for index in &package.indices {
            keys.entry(text_to_string(&index.name))
                .or_insert(index.index);
        }
        Self { messages, keys }
    }

    /// Returns the message at `index`, or `None` if out of bounds.
    #[must_use]
    pub fn get(&self, index: u32) -> Option<String> {
        usize::try_from(index)
            .ok()
            .and_then(|idx| self.messages.get(idx))
            .cloned()
    }

    /// Returns the message associated with named `key`, if present.
    #[must_use]
    pub fn get_by_key(&self, key: &str) -> Option<String> {
        self.keys.get(key).and_then(|&idx| self.get(idx))
    }

    /// Number of messages in the package.
    #[must_use]
    pub fn len(&self) -> usize {
        self.messages.len()
    }

    /// Returns `true` when the package holds no messages.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }
}

/// Role classification of a node in a [`DialogueGraph`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DialogueNodeKind {
    /// Entry root of the scenario or talk table.
    Root,
    /// Quest/scenario task step (`cScenario` / `cScenarioParam`).
    Task,
    /// Spoken line or message entry.
    Dialogue,
    /// Player or script choice option.
    Choice,
    /// Branching dispatcher or grouping node.
    Branch,
    /// Condition gate node.
    Condition,
    /// Leaf node with no outgoing edges.
    Terminal,
}

/// One node in a [`DialogueGraph`].
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DialogueNode {
    /// Unique numeric node identifier.
    pub id: u32,
    /// Node name or label.
    pub name: String,
    /// Structural/semantic role of this node.
    pub kind: DialogueNodeKind,
    /// Resolved or labeled speaker name, when known.
    pub speaker: Option<String>,
    /// Gate condition summary (`mCheckType`, `mStatus`, `mCondition`, etc.), when present.
    pub condition: Option<String>,
    /// Message index or group serial used for `.gmd` lookup, when present.
    pub message_id: Option<u32>,
    /// Resolved message text (or inline text), when available.
    pub text: Option<String>,
    /// Concise display text falling back to `[msg #N]` or metadata when lookup is absent.
    pub summary: String,
    /// Formatted scenario task/boot/priority metadata, when present.
    pub task_type: Option<String>,
    /// Zero-based topological/BFS layer assigned by the layout pass.
    pub layer: usize,
    /// Deterministic horizontal coordinate centered within the layer.
    pub x: f32,
    /// Deterministic vertical coordinate increasing by layer.
    pub y: f32,
}

/// One directed edge in a [`DialogueGraph`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DialogueEdge {
    /// Source [`DialogueNode::id`].
    pub from: u32,
    /// Target [`DialogueNode::id`].
    pub to: u32,
    /// Transition or branch label.
    pub label: String,
    /// Optional condition expression attached to the branch.
    pub condition: Option<String>,
}

/// GUI-ready dialogue and quest-flow graph built from `rScenario` (`.sce`) or
/// `rPawnQuestTalk` (`.pqt`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DialogueGraph {
    /// Graph title (root scenario name or `"PawnQuestTalk"`).
    pub title: String,
    /// Extracted nodes with deterministic `(x, y)` layout coordinates.
    pub nodes: Vec<DialogueNode>,
    /// Directed edges connecting dialogue/task nodes.
    pub edges: Vec<DialogueEdge>,
}

impl DialogueGraph {
    /// Builds a [`DialogueGraph`] from an `rScenario` (`.sce`) byte slice in `layout`, resolving
    /// message indices through `messages` when provided.
    pub fn from_scenario(
        bytes: &[u8],
        layout: Layout,
        messages: MessageLookup<'_>,
    ) -> Result<Self, ConvoGraphError> {
        let Scenario(file) =
            Scenario::read(bytes, layout).map_err(|error| ConvoGraphError::Read {
                class: Scenario::CLASS,
                error,
            })?;
        match file {
            XfsFile::V15(xfs) => Self::from_scenario_xfs(&xfs, messages),
            XfsFile::Unknown { version, .. } => Err(ConvoGraphError::UnsupportedVersion {
                class: Scenario::CLASS,
                version: u32::from(version),
            }),
        }
    }

    /// Builds a [`DialogueGraph`] from a parsed XFS v15 `rScenario` graph.
    pub fn from_scenario_xfs(
        xfs: &Xfs,
        messages: MessageLookup<'_>,
    ) -> Result<Self, ConvoGraphError> {
        let typed = TypedXfs::of(xfs).map_err(|error| ConvoGraphError::Read {
            class: Scenario::CLASS,
            error,
        })?;
        Ok(build_scenario_graph(&typed, messages))
    }

    /// Builds a [`DialogueGraph`] from an `rPawnQuestTalk` (`.pqt`) byte slice in `layout`,
    /// resolving `group_serial` message indices through `messages` when provided.
    pub fn from_pawn_quest_talk(
        bytes: &[u8],
        layout: Layout,
        messages: MessageLookup<'_>,
    ) -> Result<Self, ConvoGraphError> {
        let pqt = PawnQuestTalk::read(bytes, layout).map_err(|error| ConvoGraphError::Read {
            class: PawnQuestTalk::CLASS,
            error,
        })?;
        match pqt {
            PawnQuestTalk::V1(v1) => Ok(Self::from_pawn_quest_talk_v1(&v1, messages)),
            PawnQuestTalk::Unknown { version, .. } => Err(ConvoGraphError::UnsupportedVersion {
                class: PawnQuestTalk::CLASS,
                version,
            }),
        }
    }

    /// Builds a [`DialogueGraph`] from a parsed [`PawnQuestTalkV1`] record list.
    #[must_use]
    pub fn from_pawn_quest_talk_v1(pqt: &PawnQuestTalkV1, messages: MessageLookup<'_>) -> Self {
        build_pawn_quest_talk_graph(pqt, messages)
    }
}

pub(crate) fn apply_dialogue_layout(nodes: &mut [DialogueNode], edge_pairs: &[(usize, usize)]) {
    let placements = assign_layered_coordinates(nodes.len(), edge_pairs);
    for (node, placement) in nodes.iter_mut().zip(placements) {
        node.layer = placement.layer;
        node.x = placement.x;
        node.y = placement.y;
    }
}
