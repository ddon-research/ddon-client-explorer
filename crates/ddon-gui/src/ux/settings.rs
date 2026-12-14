//! Pure serializable window settings: geometry, dock layout, recent clients, last translation
//! CSV, open tree folders, 2D view and 3D look preferences, theme, UI scale and graphics
//! backend override.

use crate::picture::{Channels, Filtering, View};
use crate::tabs;
use crate::ui::Pane;
use ddon_render::{Fill, Look, Shading, ShadingTier, ShadowProxies};
use eframe::egui::ThemePreference;
use egui_dock::{DockState, Node, NodeIndex, TabIndex};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The most recent client paths kept in settings.
pub const MAX_RECENT_CLIENTS: usize = 10;

/// The minimum and maximum UI scale factor.
pub const UI_SCALE_RANGE: (f32, f32) = (0.75, 2.0);

/// Window size and placement in logical points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowGeometry {
    /// Inner width in logical points.
    pub width: f32,
    /// Inner height in logical points.
    pub height: f32,
    /// Outer left edge in logical points, where known.
    pub x: Option<f32>,
    /// Outer top edge in logical points, where known.
    pub y: Option<f32>,
    /// Whether the window is maximized.
    pub maximized: bool,
}

impl Default for WindowGeometry {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 800.0,
            x: None,
            y: None,
            maximized: false,
        }
    }
}

impl WindowGeometry {
    /// Bounds dimensions to sane minimum and finite values.
    pub fn clamp(&mut self) {
        if !self.width.is_finite() || self.width < 320.0 {
            self.width = 1280.0;
        }
        if !self.height.is_finite() || self.height < 240.0 {
            self.height = 800.0;
        }
        if self.x.is_some_and(|x| !x.is_finite()) {
            self.x = None;
        }
        if self.y.is_some_and(|y| !y.is_finite()) {
            self.y = None;
        }
    }
}

/// A serializable node of the dock's main surface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DockNode {
    /// A tab group holding one or more panes.
    Leaf {
        /// The panes in tab order.
        tabs: Vec<Pane>,
        /// The active tab's index.
        active: usize,
    },
    /// A side-by-side split, `fraction` given to `left`.
    Horizontal {
        /// The share of width given to `left`.
        fraction: f32,
        /// The left subtree.
        left: Box<Self>,
        /// The right subtree.
        right: Box<Self>,
    },
    /// A top-and-bottom split, `fraction` given to `top`.
    Vertical {
        /// The share of height given to `top`.
        fraction: f32,
        /// The top subtree.
        top: Box<Self>,
        /// The bottom subtree.
        bottom: Box<Self>,
    },
}

/// The window's colour theme preference.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    /// Follow the operating system's theme.
    #[default]
    System,
    /// Always use the dark theme.
    Dark,
    /// Always use the light theme.
    Light,
}

impl ThemeMode {
    /// Every theme choice in display order.
    pub const ALL: [Self; 3] = [Self::System, Self::Dark, Self::Light];

    /// The theme's label in menus.
    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }

    /// Converts to egui's theme preference.
    pub const fn preference(self) -> ThemePreference {
        match self {
            Self::System => ThemePreference::System,
            Self::Dark => ThemePreference::Dark,
            Self::Light => ThemePreference::Light,
        }
    }
}

/// The graphics backend preference for wgpu (applied at window start).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WgpuBackend {
    /// Choose the platform default backend.
    #[default]
    Auto,
    /// Force Direct3D 12.
    Dx12,
    /// Force Vulkan.
    Vulkan,
}

impl WgpuBackend {
    /// Every backend choice in display order.
    pub const ALL: [Self; 3] = [Self::Auto, Self::Dx12, Self::Vulkan];

    /// The backend's label in menus.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Dx12 => "DX12",
            Self::Vulkan => "Vulkan",
        }
    }
}

/// Persisted 2D view preferences.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the 2D tab's four RGBA channels and glyph boxes toggles"
)]
pub struct View2dSettings {
    /// Whether linear filtering is used (nearest when false).
    pub linear_filtering: bool,
    /// Red channel shown.
    pub red: bool,
    /// Green channel shown.
    pub green: bool,
    /// Blue channel shown.
    pub blue: bool,
    /// Alpha channel shown.
    pub alpha: bool,
    /// Font glyph boxes drawn over pages.
    pub glyph_boxes: bool,
}

impl Default for View2dSettings {
    fn default() -> Self {
        Self {
            linear_filtering: false,
            red: true,
            green: true,
            blue: true,
            alpha: true,
            glyph_boxes: true,
        }
    }
}

impl View2dSettings {
    /// Captures preferences from a live 2D [`View`].
    pub const fn from_view(view: &View) -> Self {
        Self {
            linear_filtering: matches!(view.filtering, Filtering::Linear),
            red: view.channels.red,
            green: view.channels.green,
            blue: view.channels.blue,
            alpha: view.channels.alpha,
            glyph_boxes: view.glyph_boxes,
        }
    }

    /// Applies these preferences onto `view`.
    pub const fn apply_to(self, view: &mut View) {
        view.filtering = if self.linear_filtering {
            Filtering::Linear
        } else {
            Filtering::Nearest
        };
        view.channels = Channels {
            red: self.red,
            green: self.green,
            blue: self.blue,
            alpha: self.alpha,
        };
        view.glyph_boxes = self.glyph_boxes;
    }
}

/// Persisted surface shading mode for the 3D viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShadingMode {
    /// Raw material and vertex colours without lighting.
    Unlit,
    /// Fixed key light + flat ambient.
    Lit,
    /// Tangent-space normal mapping, specular, hemisphere ambient, and emissive.
    Shaded,
    /// Surface normals as RGB colours.
    Normals,
}

impl From<Shading> for ShadingMode {
    fn from(shading: Shading) -> Self {
        match shading {
            Shading::Unlit => Self::Unlit,
            Shading::Lit => Self::Lit,
            Shading::Shaded => Self::Shaded,
            Shading::Normals => Self::Normals,
        }
    }
}

impl From<ShadingMode> for Shading {
    fn from(mode: ShadingMode) -> Self {
        match mode {
            ShadingMode::Unlit => Self::Unlit,
            ShadingMode::Lit => Self::Lit,
            ShadingMode::Shaded => Self::Shaded,
            ShadingMode::Normals => Self::Normals,
        }
    }
}

/// Persisted 3D shading tier preference when [`ShadingMode::Shaded`] is active.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShadingTierMode {
    /// Baseline Blinn-Phong shader.
    Standard,
    /// MFX technique-mapped forward shaders (default).
    #[default]
    TechniqueMapped,
    /// Native translated `.spkg` shaders with Tier-1 fallback.
    NativeSpkg,
}

impl From<ShadingTier> for ShadingTierMode {
    fn from(tier: ShadingTier) -> Self {
        match tier {
            ShadingTier::Standard => Self::Standard,
            ShadingTier::TechniqueMapped => Self::TechniqueMapped,
            ShadingTier::NativeSpkg => Self::NativeSpkg,
        }
    }
}

impl From<ShadingTierMode> for ShadingTier {
    fn from(mode: ShadingTierMode) -> Self {
        match mode {
            ShadingTierMode::Standard => Self::Standard,
            ShadingTierMode::TechniqueMapped => Self::TechniqueMapped,
            ShadingTierMode::NativeSpkg => Self::NativeSpkg,
        }
    }
}

/// Persisted 3D look preferences.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look3dSettings {
    /// Draw wireframe edges rather than filled faces.
    pub wireframe: bool,
    /// Legacy normal-shading flag; used only when `shading` is `None`.
    pub normal_shading: bool,
    /// Surface shading mode; when `None`, falls back to `normal_shading`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shading: Option<ShadingMode>,
    /// Show helper and shadow-proxy primitives.
    #[serde(default)]
    pub show_helpers: bool,
    /// Active shading tier when `Shaded` is selected.
    #[serde(default)]
    pub shading_tier: ShadingTierMode,
}

impl Default for Look3dSettings {
    fn default() -> Self {
        Self {
            wireframe: false,
            normal_shading: false,
            shading: Some(ShadingMode::Shaded),
            show_helpers: false,
            shading_tier: ShadingTierMode::TechniqueMapped,
        }
    }
}

impl Look3dSettings {
    /// Captures preferences from a live 3D [`Look`].
    pub const fn from_look(look: Look) -> Self {
        let shading = match look.shading {
            Shading::Unlit => ShadingMode::Unlit,
            Shading::Lit => ShadingMode::Lit,
            Shading::Shaded => ShadingMode::Shaded,
            Shading::Normals => ShadingMode::Normals,
        };
        let shading_tier = match look.shading_tier {
            ShadingTier::Standard => ShadingTierMode::Standard,
            ShadingTier::TechniqueMapped => ShadingTierMode::TechniqueMapped,
            ShadingTier::NativeSpkg => ShadingTierMode::NativeSpkg,
        };
        Self {
            wireframe: matches!(look.fill, Fill::Edges),
            normal_shading: matches!(look.shading, Shading::Normals),
            shading: Some(shading),
            show_helpers: matches!(look.proxies, ShadowProxies::Show),
            shading_tier,
        }
    }

    /// Converts into a live 3D [`Look`].
    pub const fn to_look(self) -> Look {
        let shading = match self.shading {
            Some(ShadingMode::Unlit) => Shading::Unlit,
            Some(ShadingMode::Lit) => Shading::Lit,
            Some(ShadingMode::Shaded) => Shading::Shaded,
            Some(ShadingMode::Normals) => Shading::Normals,
            None => {
                if self.normal_shading {
                    Shading::Normals
                } else {
                    Shading::Lit
                }
            }
        };
        let shading_tier = match self.shading_tier {
            ShadingTierMode::Standard => ShadingTier::Standard,
            ShadingTierMode::TechniqueMapped => ShadingTier::TechniqueMapped,
            ShadingTierMode::NativeSpkg => ShadingTier::NativeSpkg,
        };
        Look {
            fill: if self.wireframe {
                Fill::Edges
            } else {
                Fill::Faces
            },
            shading,
            proxies: if self.show_helpers {
                ShadowProxies::Show
            } else {
                ShadowProxies::Hide
            },
            shading_tier,
            ..Look::DEFAULT
        }
    }
}

/// Persisted window settings, serialized as JSON.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Window size, position and maximized state.
    pub window: WindowGeometry,
    /// Saved dock layout of the main surface, if any.
    pub dock: Option<DockNode>,
    /// Recently opened client folders and archives, most recent first.
    pub recent_clients: Vec<String>,
    /// Path to the last loaded translation CSV.
    pub last_translation: Option<String>,
    /// Tree folders expanded while no filter is set.
    pub open_folders: BTreeSet<String>,
    /// 2D viewer preferences.
    pub view_2d: View2dSettings,
    /// 3D viewer preferences.
    pub look_3d: Look3dSettings,
    /// Colour theme preference.
    pub theme: ThemeMode,
    /// UI zoom factor.
    pub ui_scale: f32,
    /// Preferred wgpu backend at startup.
    pub wgpu_backend: WgpuBackend,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            window: WindowGeometry::default(),
            dock: None,
            recent_clients: Vec::new(),
            last_translation: None,
            open_folders: BTreeSet::new(),
            view_2d: View2dSettings::default(),
            look_3d: Look3dSettings::default(),
            theme: ThemeMode::System,
            ui_scale: 1.0,
            wgpu_backend: WgpuBackend::Auto,
        }
    }
}

impl Settings {
    /// Serializes settings to pretty JSON.
    ///
    /// # Errors
    ///
    /// Returns any JSON formatting error.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Deserializes settings from JSON and clamps out-of-range numeric fields.
    ///
    /// # Errors
    ///
    /// Returns any JSON parse error.
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        let mut settings: Self = serde_json::from_str(text)?;
        settings.clamp();
        Ok(settings)
    }

    /// Clamps numeric fields and recent client count to valid bounds.
    pub fn clamp(&mut self) {
        self.window.clamp();
        if !self.ui_scale.is_finite() {
            self.ui_scale = 1.0;
        }
        self.ui_scale = self.ui_scale.clamp(UI_SCALE_RANGE.0, UI_SCALE_RANGE.1);
        self.recent_clients.truncate(MAX_RECENT_CLIENTS);
    }

    /// Records `path` as the most recently opened client, deduplicated and capped at
    /// [`MAX_RECENT_CLIENTS`].
    pub fn remember_client(&mut self, path: &str) {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            return;
        }
        self.recent_clients.retain(|existing| existing != trimmed);
        self.recent_clients.insert(0, trimmed.to_owned());
        self.recent_clients.truncate(MAX_RECENT_CLIENTS);
    }
}

/// Captures the dock's main surface tree into a serializable [`DockNode`].
pub fn capture_dock(dock: &DockState<Pane>) -> Option<DockNode> {
    capture_node(dock.main_surface(), NodeIndex::root())
}

fn capture_node(tree: &egui_dock::Tree<Pane>, index: NodeIndex) -> Option<DockNode> {
    if index.0 >= tree.len() {
        return None;
    }
    match &tree[index] {
        Node::Empty => None,
        Node::Leaf(leaf) => {
            if leaf.tabs.is_empty() {
                None
            } else {
                Some(DockNode::Leaf {
                    tabs: leaf.tabs.clone(),
                    active: leaf.active.0.min(leaf.tabs.len().saturating_sub(1)),
                })
            }
        }
        Node::Horizontal(split) => Some(DockNode::Horizontal {
            fraction: split.fraction.clamp(0.05, 0.95),
            left: Box::new(capture_node(tree, index.left())?),
            right: Box::new(capture_node(tree, index.right())?),
        }),
        Node::Vertical(split) => Some(DockNode::Vertical {
            fraction: split.fraction.clamp(0.05, 0.95),
            top: Box::new(capture_node(tree, index.left())?),
            bottom: Box::new(capture_node(tree, index.right())?),
        }),
    }
}

/// Restores a [`DockState`] from a saved [`DockNode`], falling back to the default layout if
/// the saved tree is empty or missing essential panes (`Tree`, `Objects`, `Text`).
pub fn restore_dock(saved: &DockNode) -> DockState<Pane> {
    let mut seen = Vec::new();
    collect_panes(saved, &mut seen);
    let essential = [
        Pane::Tree,
        Pane::Objects,
        Pane::Text,
        Pane::Fields,
        Pane::Hex,
        Pane::Dependencies,
    ];
    if !essential.iter().all(|pane| seen.contains(pane)) {
        return tabs::default_dock();
    }
    let mut dock = DockState::new(vec![Pane::Text]);
    let mut used = Vec::new();
    if !apply_node(dock.main_surface_mut(), NodeIndex::root(), saved, &mut used) {
        return tabs::default_dock();
    }
    dock
}

fn collect_panes(node: &DockNode, out: &mut Vec<Pane>) {
    match node {
        DockNode::Leaf { tabs, .. } => out.extend(tabs.iter().copied()),
        DockNode::Horizontal { left, right, .. } => {
            collect_panes(left, out);
            collect_panes(right, out);
        }
        DockNode::Vertical { top, bottom, .. } => {
            collect_panes(top, out);
            collect_panes(bottom, out);
        }
    }
}

fn apply_node(
    tree: &mut egui_dock::Tree<Pane>,
    at: NodeIndex,
    node: &DockNode,
    used: &mut Vec<Pane>,
) -> bool {
    match node {
        DockNode::Leaf { tabs, active } => {
            let unique: Vec<Pane> = tabs
                .iter()
                .copied()
                .filter(|pane| {
                    if used.contains(pane) {
                        false
                    } else {
                        used.push(*pane);
                        true
                    }
                })
                .collect();
            if unique.is_empty() {
                return false;
            }
            let Some(leaf) = tree[at].get_leaf_mut() else {
                return false;
            };
            leaf.active = TabIndex((*active).min(unique.len().saturating_sub(1)));
            leaf.tabs = unique;
            true
        }
        DockNode::Horizontal {
            fraction,
            left,
            right,
        } => {
            let ratio = if fraction.is_finite() {
                fraction.clamp(0.05, 0.95)
            } else {
                0.5
            };
            let [first, second] = tree.split_right(at, ratio, vec![Pane::Text]);
            apply_node(tree, first, left, used) && apply_node(tree, second, right, used)
        }
        DockNode::Vertical {
            fraction,
            top,
            bottom,
        } => {
            let ratio = if fraction.is_finite() {
                fraction.clamp(0.05, 0.95)
            } else {
                0.5
            };
            let [first, second] = tree.split_below(at, ratio, vec![Pane::Text]);
            apply_node(tree, first, top, used) && apply_node(tree, second, bottom, used)
        }
    }
}
