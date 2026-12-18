//! Specialized interactive handlers for structured client formats: searchable/editable message
//! and parameter tables (`rGUIMessage`, `rMsgSet`, `rQuestTextData`, `rTbl2`, `rTable`, XFS),
//! shader and material inspectors (`rShaderPackage`, `rShader2`, `rMaterial`), effect emitter
//! trees (`rEffectList`, `rEffectProvider`, `rEffectAnim`, `rEffect2D`, `rEffectStrip`), 3D
//! motion/camera players and collision/navigation/model overlays, `rScheduler` timeline
//! scrubbing, and `rAIFSM`/`rScenario`/`rPawnQuestTalk` node-graph viewers.

pub mod convo_graph;
pub mod convo_graph_ui;
pub mod effects;
pub mod effects_3d;
pub mod event_3d;
mod event_3d_paint;
mod event_3d_scene;
pub mod geom3d;
pub mod gui_edit;
pub(crate) mod gui_overlay;
pub mod material;
pub mod material_edit;
mod material_states;
mod material_ui;
pub mod motion3d;
pub(crate) mod motion3d_ui;
pub mod shader;
mod shader_attach;
pub mod shader_diag;
mod shader_diag_ui;
mod shader_mfx;
pub mod shader_replace;
mod shader_replace_fxc;
pub mod shader_reverse;
pub mod table;
mod table_delimited;
pub(crate) mod table_enrich;
mod table_extract;
mod table_ui;
pub mod timeline;
pub mod timeline_ui;

use crate::content::{Records, Selected};
use crate::state::State;
use crate::tree::Tree;
use ddon_client::catalog;
use ddon_client::core::Family as SchemaFamily;
use ddon_client::deps::ResourceKey;
use ddon_client::dti::{ResPathId, type_id_of_class};
use ddon_client::resolve::Origin;
use ddon_export::document;
use ddon_export::edit_ledger::{self, ClassLedger, Edit};
use ddon_export::texture::Coverage;
use eframe::egui::Ui;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

/// Classes routed to the Table pane in addition to every `Family::Tbl2` and `Family::Xfs` class.
pub const TABLE_CLASSES: [&str; 24] = [
    "rGUIMessage",
    "rMsgSet",
    "rQuestTextData",
    "rStartPos",
    "rStageList",
    "rStageInfo",
    "rStageAdjoinList",
    "rLayout",
    "rItemList",
    "rNpcLedgerList",
    "rOmParamTable",
    "rFreeF32Tbl",
    "rStaminaDecTbl",
    "rAbilityList",
    "rMagicCommandList",
    "rEmoteGroup",
    "rFieldAreaList",
    "rFieldAreaAdjoinList",
    "rMapSpotData",
    "rMapSpotStageList",
    "rSoundBossBgm",
    "rGuiIconInfo",
    "rLinkageEnemy",
    "rArchiveListArray",
];

/// Classes routed to the Inspector pane.
pub const INSPECTOR_CLASSES: [&str; 12] = [
    "rShaderPackage",
    "rShader2",
    "rMaterial",
    "rEffectList",
    "rEffectProvider",
    "rEffectAnim",
    "rEffect2D",
    "rEffectStrip",
    "rScheduler",
    "rAIFSM",
    "rScenario",
    "rPawnQuestTalk",
];

/// Whether `class` has an interactive spreadsheet view in the Table pane.
#[must_use]
pub fn shows_table(class: &str) -> bool {
    if TABLE_CLASSES.contains(&class) {
        return true;
    }
    catalog::by_class(class)
        .is_some_and(|info| matches!(info.family, SchemaFamily::Tbl2 | SchemaFamily::Xfs))
}

/// Whether `class` has a dedicated inspector view in the Inspector pane.
#[must_use]
pub fn shows_inspector(class: &str) -> bool {
    INSPECTOR_CLASSES.contains(&class)
}

/// Editability classification for a resource class or field from the edit ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedgerBadge {
    /// Every field is editable by document or interchange import.
    Editable,
    /// Editable wherever a file carries no kept bytes.
    ByFiles,
    /// Bytes recomputed by the writer from other fields.
    Derived,
    /// One or more byte fields are kept verbatim without a field layout.
    Opaque,
}

impl LedgerBadge {
    /// Short badge label displayed in tables and headers.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Editable => "editable",
            Self::ByFiles => "by-files",
            Self::Derived => "derived",
            Self::Opaque => "opaque",
        }
    }
}

/// Cached edit ledger summary for every schema class.
#[derive(Debug, Clone)]
pub struct ClassLedgerSummary {
    /// Overall class badge.
    pub badge: LedgerBadge,
    /// Per-field ledger entries from `ddon_export::edit_ledger`.
    pub fields: Vec<(String, LedgerBadge)>,
}

static LEDGER_MAP: OnceLock<BTreeMap<String, ClassLedgerSummary>> = OnceLock::new();

/// Edit-ledger classification for `class`, computed once from the document schemas.
#[must_use]
pub fn ledger_for_class(class: &str) -> ClassLedgerSummary {
    let map = LEDGER_MAP.get_or_init(|| {
        let schemas = document::json_schemas();
        let ledgers = edit_ledger::ledger(&schemas, &|route| !route.is_empty());
        ledgers
            .into_iter()
            .map(|entry| (entry.class.clone(), summarize_ledger(&entry)))
            .collect()
    });
    map.get(class).cloned().unwrap_or(ClassLedgerSummary {
        badge: LedgerBadge::Opaque,
        fields: Vec::new(),
    })
}

fn summarize_ledger(entry: &ClassLedger) -> ClassLedgerSummary {
    let fields: Vec<(String, LedgerBadge)> = entry
        .fields
        .iter()
        .map(|field| {
            let badge = match &field.edit {
                Edit::Payload { .. } => LedgerBadge::Editable,
                Edit::Derived => LedgerBadge::Derived,
                Edit::ByFiles => LedgerBadge::ByFiles,
                Edit::Opaque => LedgerBadge::Opaque,
            };
            (field.path.clone(), badge)
        })
        .collect();
    let badge = if entry.editable {
        if !fields.is_empty() && fields.iter().all(|(_, kind)| *kind == LedgerBadge::Derived) {
            LedgerBadge::Derived
        } else {
            LedgerBadge::Editable
        }
    } else if entry.by_files {
        LedgerBadge::ByFiles
    } else {
        LedgerBadge::Opaque
    };
    ClassLedgerSummary { badge, fields }
}

/// Fingerprint of the currently selected record and its active byte buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionKey {
    /// Archive name (or loose-folder sentinel).
    pub archive: String,
    /// Entry path inside the archive or native folder.
    pub path: String,
    /// Resource DTI type id.
    pub type_id: u32,
    /// Pointer identity of the active byte buffer (changes on edit overlay).
    pub bytes_addr: usize,
    /// Length of the active byte buffer.
    pub bytes_len: usize,
}

impl SelectionKey {
    /// Captures the identity of `selected`.
    #[must_use]
    pub fn of(selected: &Selected) -> Self {
        let (bytes_addr, bytes_len) = match &selected.bytes {
            Ok(bytes) => (Arc::as_ptr(bytes).addr(), bytes.len()),
            Err(_) => (0, 0),
        };
        Self {
            archive: selected.archive.clone(),
            path: selected.entry.path.clone(),
            type_id: selected.entry.type_id,
            bytes_addr,
            bytes_len,
        }
    }
}

/// Interactive state for all specialized format handlers, held by the window.
#[derive(Default)]
pub struct HandlerState {
    /// Interactive message/parameter table state.
    pub table: table::TableState,
    /// Shader package (`.spkg`) and effect file (`.mfx`) inspector state.
    pub shader: shader::ShaderState,
    /// Material (`.mrl`) inspector state.
    pub material: material::MaterialState,
    /// Effect (`.efl`/`.epv`/`.ean`/`.e2d`/`.efs`) inspector state.
    pub effects: effects::EffectState,
    /// `rScheduler` (`.sdl`) timeline scrubber state.
    pub timeline: timeline::TimelineState,
    /// `rScheduler` live 3D cutscene preview player.
    pub event_3d: event_3d::Event3dPlayer,
    /// `rAIFSM` / `rScenario` / `rPawnQuestTalk` node-graph viewer state.
    pub convo_graph: convo_graph::ConvoGraphState,
    /// 3D motion, camera, collision, navigation, and model overlay state.
    pub scene3d: motion3d::Scene3dState,
    /// Interactive 2D font glyph/sample and GUI sequence/node state.
    pub view2d_extra: View2dExtra,
}

/// Interactive 2D extras for fonts (glyph selection and sample text) and `rGUI` screens
/// (sequence selection, looping, and hidden nodes).
#[derive(Debug, Clone)]
pub struct View2dExtra {
    /// Selection fingerprint these extras apply to.
    pub key: Option<SelectionKey>,
    /// Selected glyph index on the active font page.
    pub selected_glyph: Option<usize>,
    /// Sample text rendered in the font preview strip.
    pub sample_text: String,
    /// Active `rGUI` sequence name.
    pub gui_sequence: String,
    /// Whether `rGUI` playback loops at the final frame.
    pub gui_loop: bool,
    /// Hidden `rGUI` node/instance names (`Request.hidden`).
    pub gui_hidden: std::collections::BTreeSet<String>,
    /// Filter query for the `rGUI` node list.
    pub gui_node_filter: String,
    /// Optional language short name (`"jpn"`, `"eng"`, ...) for `rGUI` loaded variants.
    pub gui_language: Option<String>,
    /// Whether `rGUI` document export cuts sprite PNG tiles into `sprites/`.
    pub gui_export_sprites: bool,
    /// Active coverage mode (`Colour` or `Alpha`) for `rTexture` PNG export and import.
    pub texture_coverage: Coverage,
    /// Whether clickable widget bounding boxes are drawn over `rGUI` screens.
    pub show_gui_boxes: bool,
    /// Node path of the currently selected widget in `rGUI` 2D inspection.
    pub selected_gui_widget: Option<String>,
}

impl Default for View2dExtra {
    fn default() -> Self {
        Self {
            key: None,
            selected_glyph: None,
            sample_text: "Sample 0123 ABC".to_owned(),
            gui_sequence: "DEFAULT".to_owned(),
            gui_loop: true,
            gui_hidden: std::collections::BTreeSet::new(),
            gui_node_filter: String::new(),
            gui_language: None,
            gui_export_sprites: false,
            texture_coverage: Coverage::Colour,
            show_gui_boxes: true,
            selected_gui_widget: None,
        }
    }
}

impl View2dExtra {
    /// Resets per-selection state when a different record is chosen.
    pub fn sync_selection(&mut self, selected: &Selected) {
        let key = SelectionKey::of(selected);
        if self.key.as_ref() != Some(&key) {
            self.key = Some(key);
            self.selected_glyph = None;
            "DEFAULT".clone_into(&mut self.gui_sequence);
            self.gui_hidden.clear();
            self.gui_node_filter.clear();
            self.gui_export_sprites = false;
            self.texture_coverage = Coverage::Colour;
            self.selected_gui_widget = None;
        }
    }
}

/// Target record a clickable jump in a table, material, or effect inspector points to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpTarget {
    /// Human-readable label shown on the link button.
    pub label: String,
    /// Resource key resolved through the client's routes.
    pub key: ResourceKey,
}

/// Finds the tree entry index corresponding to `key`, preferring `own_archive` when provided.
#[must_use]
pub fn resolve_tree_entry(
    tree: &Tree,
    records: &Records,
    key: &ResourceKey,
    own_archive: Option<&str>,
) -> Option<usize> {
    let mut resolver = records.resolver();
    if let Some(archives) = &mut resolver.archives {
        archives.own = own_archive;
    }
    match resolver.locate(key) {
        Origin::Loose { file } => tree.loose(&file),
        Origin::OwnArchive {
            archive, record, ..
        }
        | Origin::Indexed {
            archive, record, ..
        } => tree.record(&archive, record),
        Origin::RunTimeOnly { .. } | Origin::Absent { .. } => None,
    }
}

/// Builds a [`ResourceKey`] from a resource class name and path string (slashes normalized).
#[must_use]
pub fn resource_key_of(class: &str, path: &str) -> Option<ResourceKey> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let stem = trimmed
        .rsplit_once('.')
        .map_or(trimmed, |(before, _)| before)
        .replace('/', "\\");
    let type_id = type_id_of_class(class)?;
    Some(ResourceKey::Path {
        type_id,
        path: stem,
    })
}

/// Builds a [`ResourceKey`] from a `cResPath` raw `u64` id.
#[must_use]
pub const fn res_path_key(raw_id: u64) -> Option<ResourceKey> {
    if raw_id == 0 {
        return None;
    }
    Some(ResourceKey::Id(ResPathId(raw_id)))
}

/// Reveals and selects the entry targeted by `key` in `state`; returns `true` when found.
pub fn jump_to_key(state: &mut State, key: &ResourceKey) -> bool {
    let Some(records) = state.records.as_ref() else {
        return false;
    };
    let own = state.selected.as_ref().map(|sel| sel.archive.as_str());
    let Some(entry) = resolve_tree_entry(&state.tree, records, key, own) else {
        return false;
    };
    state.reveal(entry);
    state.select(entry);
    true
}

/// Collects candidate sound resource paths from a serialized XFS JSON tree.
pub(crate) fn collect_xfs_sound_paths(
    value: &serde_json::Value,
    out: &mut std::collections::BTreeSet<String>,
) {
    match value {
        serde_json::Value::String(s) => {
            let ext_match = std::path::Path::new(s)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("sbkr") || e.eq_ignore_ascii_case("srqr"));
            if s.contains('\\') || s.contains('/') || ext_match {
                out.insert(s.clone());
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                collect_xfs_sound_paths(item, out);
            }
        }
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                if k != "database" && k != "types" {
                    collect_xfs_sound_paths(v, out);
                }
            }
        }
        _ => {}
    }
}

/// Extracts `(loop_start, loop_end)` frame range from Vorbis `LOOPSTART`/`LOOPLENGTH` tags.
#[must_use]
pub(crate) fn ogg_loop_range(ogg: &[u8]) -> Option<(usize, usize)> {
    let text = String::from_utf8_lossy(ogg);
    let parse_tag = |tag: &str| -> Option<usize> {
        let at = text.find(tag)? + tag.len();
        let digits: String = text[at..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse::<usize>().ok()
    };
    let start = parse_tag("LOOPSTART=")?;
    let len = parse_tag("LOOPLENGTH=")?;
    (len > 0).then_some((start, start.saturating_add(len)))
}

/// Renders the Table pane for the currently selected record.
pub fn table_tab(
    state: &mut State,
    handlers: &mut HandlerState,
    request: &mut Option<crate::ui::Request>,
    ui: &mut Ui,
) {
    table_ui::tab(state, &mut handlers.table, request, ui);
}

/// Renders the Inspector pane for the currently selected record or active 3D preview.
pub fn inspector_tab(
    state: &mut State,
    handlers: &mut HandlerState,
    request: &mut Option<crate::ui::Request>,
    ui: &mut Ui,
) {
    if state.game.stage_shown().is_some() {
        handlers.shader.replace.clear_for_selection();
        shader_diag::draw_scene_inspector(state, &mut handlers.shader, ui);
        return;
    }
    handlers
        .shader
        .replace
        .sync_selection(state.selected.as_ref());
    handlers
        .shader
        .sync_pending_program(state.selected.as_ref());
    let Some(selected) = &state.selected else {
        ui.label("No record selected");
        return;
    };
    let class = selected.entry.class;
    match class {
        "rShaderPackage" | "rShader2" => shader::tab(state, &mut handlers.shader, request, ui),
        "rMaterial" => material::tab(state, &mut handlers.material, &mut handlers.shader, ui),
        "rEffectList" | "rEffectProvider" | "rEffectAnim" | "rEffect2D" | "rEffectStrip" => {
            effects::tab(state, &mut handlers.effects, ui);
        }
        "rScheduler" => {
            timeline_ui::tab_with_3d(state, &mut handlers.timeline, &mut handlers.event_3d, ui);
        }
        "rAIFSM" | "rScenario" | "rPawnQuestTalk" => {
            convo_graph_ui::tab(state, &mut handlers.convo_graph, ui);
        }
        "rModel" => shader_diag::draw_scene_inspector(state, &mut handlers.shader, ui),
        _ => {
            ui.label(format!(
                "No specialized inspector for {class}: it inspects {}",
                INSPECTOR_CLASSES.join(", ")
            ));
        }
    }
}
