//! Which content tabs a selected file shows, decided once by its class's family: a picture
//! shows 2D, a mesh 3D, a sound Sound, and every file Text, Fields, Hex and Dependencies.
//! When the selection changes, the dock keeps the tabs that apply in their order, and a
//! focused tab that no longer applies gives the focus to the file's main tab.

use crate::ui::Pane;
use crate::{model3d, picture, sound};
use egui_dock::{DockState, NodeIndex, SurfaceIndex};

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
pub const CONTENT: [Pane; 7] = [
    Pane::Text,
    Pane::Picture,
    Pane::Model,
    Pane::Sound,
    Pane::Fields,
    Pane::Hex,
    Pane::Dependencies,
];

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

/// Sets the dock's content tabs to those that apply to `family`: the others removed, the
/// missing ones put back in the Text tab's place in [`CONTENT`]'s order, and a focused tab
/// that no longer applies leaving the focus to the family's main tab.
pub fn arrange(dock: &mut DockState<Pane>, family: Option<Family>) {
    let Some((node, _)) = dock.find_main_surface_tab(&Pane::Text) else {
        return;
    };
    let focused = leaf_tabs(dock, node).and_then(|(tabs, active)| tabs.get(active).copied());
    dock.retain_tabs(|pane| !CONTENT.contains(pane) || applies(family, *pane));
    let Some((node, _)) = dock.find_main_surface_tab(&Pane::Text) else {
        return;
    };
    for (place, pane) in CONTENT.iter().enumerate() {
        if !applies(family, *pane) || dock.find_tab(pane).is_some() {
            continue;
        }
        let before = CONTENT[..place]
            .iter()
            .filter(|earlier| leaf_tabs(dock, node).is_some_and(|(tabs, _)| tabs.contains(earlier)))
            .count();
        if let Some(leaf) = dock[SurfaceIndex::main()][node].get_leaf_mut() {
            leaf.insert_tab(before.min(leaf.tabs.len()), *pane);
        }
    }
    let focus = match focused {
        Some(pane) if applies(family, pane) => pane,
        Some(_) => family.map_or(Pane::Text, Family::main),
        None => return,
    };
    if let Some(path) = dock.find_tab(&focus) {
        let _ = dock.set_active_tab(path);
    }
}

/// The tabs of the leaf `node` on the main surface, and its active tab's index.
fn leaf_tabs(dock: &DockState<Pane>, node: NodeIndex) -> Option<(Vec<Pane>, usize)> {
    let leaf = dock[SurfaceIndex::main()][node].get_leaf()?;
    Some((leaf.tabs.clone(), leaf.active.0))
}
