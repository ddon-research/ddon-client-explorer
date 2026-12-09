//! Which content tabs a selected file shows, decided once by its class's family: a picture
//! shows 2D, a mesh 3D, a sound Sound, and every file Text, Fields, Hex and Dependencies.
//! When the selection changes, the primary content leaf keeps the tabs that apply in their
//! order while preserving any user-created dock splits and tab groups, and a focused tab that
//! no longer applies gives the focus to the file's main tab.

use crate::ui::Pane;
use crate::{model3d, picture, sound};
use egui_dock::{DockState, NodeIndex, SurfaceIndex, TabIndex};

/// A class's family, by the tab that draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// A texture, a font or a screen: the 2D tab.
    Picture,
    /// A model or a collision: the 3D tab.
    Mesh,
    /// A wave, a stream or a bank: the Sound tab.
    Sound,
    /// Any other class.
    Other,
}

impl Family {
    /// The family of `class`.
    pub fn of(class: &str) -> Self {
        if picture::shows(class) {
            Self::Picture
        } else if model3d::shows(class) {
            Self::Mesh
        } else if sound::plays(class) {
            Self::Sound
        } else {
            Self::Other
        }
    }

    /// The tab a file of the family opens on.
    pub const fn main(self) -> Pane {
        match self {
            Self::Picture => Pane::Picture,
            Self::Mesh => Pane::Model,
            Self::Sound => Pane::Sound,
            Self::Other => Pane::Text,
        }
    }
}

/// The content tabs, in the order the dock shows them.
pub const CONTENT: [Pane; 8] = [
    Pane::Text,
    Pane::Picture,
    Pane::Model,
    Pane::Sound,
    Pane::Fields,
    Pane::Hex,
    Pane::Dependencies,
    Pane::Changes,
];

/// Builds the default dock layout: Tree and Objects split on the left, all content tabs on
/// the right.
pub fn default_dock() -> DockState<Pane> {
    let mut dock = DockState::new(CONTENT.to_vec());
    let surface = dock.main_surface_mut();
    surface.split_left(NodeIndex::root(), 0.35, vec![Pane::Tree, Pane::Objects]);
    dock
}

/// Whether `pane` applies to a file of `family`; with no file selected, every content tab
/// does.
pub const fn applies(family: Option<Family>, pane: Pane) -> bool {
    let Some(family) = family else {
        return true;
    };
    match pane {
        Pane::Picture => matches!(family, Family::Picture),
        Pane::Model => matches!(family, Family::Mesh),
        Pane::Sound => matches!(family, Family::Sound),
        _ => true,
    }
}

/// Sets the primary content leaf's tabs to those that apply to `family` without disturbing
/// any other split leaf or tab group: non-applicable family tabs are removed from `Pane::Text`'s
/// leaf only, missing applicable tabs (not already placed in any split) are inserted into
/// `Pane::Text`'s leaf in [`CONTENT`]'s order, and a focused tab removed from that leaf hands
/// focus to the family's main tab.
pub fn arrange(dock: &mut DockState<Pane>, family: Option<Family>) {
    let Some(path) = dock.find_tab(&Pane::Text) else {
        return;
    };
    let (surface, node) = (path.surface, path.node);
    let leaf_focused = dock
        .focused_leaf()
        .is_none_or(|focused| focused.surface == surface && focused.node == node);
    let focused =
        leaf_tabs(dock, surface, node).and_then(|(tabs, active)| tabs.get(active).copied());
    if let Some(leaf) = dock[surface][node].get_leaf_mut() {
        leaf.tabs
            .retain(|pane| !CONTENT.contains(pane) || applies(family, *pane));
    }
    for (place, pane) in CONTENT.iter().enumerate() {
        if !applies(family, *pane) || dock.find_tab(pane).is_some() {
            continue;
        }
        let before = CONTENT[..place]
            .iter()
            .filter(|earlier| {
                leaf_tabs(dock, surface, node).is_some_and(|(tabs, _)| tabs.contains(earlier))
            })
            .count();
        if let Some(leaf) = dock[surface][node].get_leaf_mut() {
            leaf.insert_tab(before.min(leaf.tabs.len()), *pane);
        }
    }
    let Some(before) = focused else {
        return;
    };
    let target = if applies(family, before) {
        before
    } else {
        family.map_or(Pane::Text, Family::main)
    };
    if let Some(leaf) = dock[surface][node].get_leaf_mut() {
        let local = leaf
            .tabs
            .iter()
            .position(|pane| *pane == target)
            .or_else(|| leaf.tabs.iter().position(|pane| *pane == Pane::Text))
            .unwrap_or(0);
        leaf.active = TabIndex(local);
    }
    if leaf_focused && let Some(path) = dock.find_tab(&target) {
        let _ = dock.set_active_tab(path);
    }
}

/// The tabs of the leaf `node` on `surface`, and its active tab's index.
fn leaf_tabs(
    dock: &DockState<Pane>,
    surface: SurfaceIndex,
    node: NodeIndex,
) -> Option<(Vec<Pane>, usize)> {
    let leaf = dock[surface][node].get_leaf()?;
    Some((leaf.tabs.clone(), leaf.active.0))
}
