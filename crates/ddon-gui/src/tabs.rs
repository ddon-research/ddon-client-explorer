//! Which content tabs a selected file shows, decided once by its class's family: a picture
//! shows 2D, a mesh 3D, a sound Sound, a message or parameter table Table, a shader, material,
//! effect, scheduler timeline, or state/dialogue graph Inspector, and every file Text, Fields,
//! Hex, Dependencies and Changes.
//! When the selection changes, the primary content leaf keeps the tabs that apply in their
//! order while preserving any user-created dock splits and tab groups, and a focused tab that
//! no longer applies gives the focus to the file's main tab.

use crate::ui::Pane;
use crate::{handlers, model3d, picture, sound};
use egui_dock::{DockState, NodeIndex, SurfaceIndex, TabIndex};

/// A class's family, by the tab that draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// A texture, a font or a screen: the 2D tab.
    Picture,
    /// A model, collision, navigation mesh, motion list or camera list: the 3D tab.
    Mesh,
    /// A wave, a stream, a bank or a sound request/SE table: the Sound tab.
    Sound,
    /// A message table, parameter table or XFS graph: the Table tab.
    Table,
    /// A shader package, effect resource, scheduler timeline, or state/dialogue graph: the Inspector tab.
    Inspector,
    /// Any other class.
    Other,
}

impl Family {
    /// The family of `class`.
    pub fn of(class: &str) -> Self {
        if picture::shows(class) {
            Self::Picture
        } else if class != "rMaterial" && handlers::shows_inspector(class) {
            Self::Inspector
        } else if model3d::shows(class) {
            Self::Mesh
        } else if sound::plays(class) {
            Self::Sound
        } else if handlers::shows_table(class) {
            Self::Table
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
            Self::Table => Pane::Table,
            Self::Inspector => Pane::Inspector,
            Self::Other => Pane::Text,
        }
    }
}

/// The content tabs, in the order the dock shows them.
pub const CONTENT: [Pane; 11] = [
    Pane::ObjectDetails,
    Pane::Text,
    Pane::Table,
    Pane::Inspector,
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
        Pane::ObjectDetails => false,
        Pane::Picture => matches!(family, Family::Picture),
        Pane::Model => matches!(family, Family::Mesh),
        Pane::Sound => matches!(family, Family::Sound),
        Pane::Table => matches!(family, Family::Table),
        Pane::Inspector => matches!(family, Family::Inspector),
        _ => true,
    }
}

/// Whether `pane` applies to a selected file of `class` (handling multi-pane classes such as
/// `rMaterial` and XFS sound resources). When `class` is `None`, only [`Pane::Changes`] applies
/// so raw-file tabs do not show `"No record selected"`.
pub fn applies_class(class: Option<&str>, pane: Pane) -> bool {
    let Some(class) = class else {
        return matches!(pane, Pane::Changes);
    };
    match pane {
        Pane::ObjectDetails => false,
        Pane::Picture => picture::shows(class),
        Pane::Model => model3d::shows(class),
        Pane::Sound => sound::plays(class),
        Pane::Table => handlers::shows_table(class),
        Pane::Inspector => handlers::shows_inspector(class) || class == "rModel",
        _ => true,
    }
}

/// The main content tab for `class`, defaulting to [`Pane::Changes`] when none is selected.
pub fn main_for_class(class: Option<&str>) -> Pane {
    let Some(class) = class else {
        return Pane::Changes;
    };
    if class == "rMaterial" {
        Pane::Inspector
    } else if class == crate::tree::OTHER_CLASS {
        Pane::Hex
    } else {
        Family::of(class).main()
    }
}

/// What the primary content leaf currently displays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentMode<'a> {
    /// No record, stage preview, or map preview is active.
    Empty,
    /// A 3D stage, NPC, enemy, or equipment preview is active without a selected record.
    StagePreview,
    /// A 2D field map preview is active without a selected record.
    MapPreview,
    /// A selected record of `class` is active.
    Record(&'a str),
    /// A rich domain object panel is active in [`Pane::ObjectDetails`].
    ObjectDetails,
}

/// Whether `pane` applies under `mode`.
pub fn applies_mode(mode: ContentMode<'_>, pane: Pane) -> bool {
    match mode {
        ContentMode::Empty => matches!(pane, Pane::Changes),
        ContentMode::StagePreview => matches!(pane, Pane::Model | Pane::Inspector | Pane::Changes),
        ContentMode::MapPreview => applies_class(Some("rTexture"), pane),
        ContentMode::Record(class) => applies_class(Some(class), pane),
        ContentMode::ObjectDetails => matches!(pane, Pane::ObjectDetails | Pane::Changes),
    }
}

/// The primary tab to focus under `mode`.
pub fn main_for_mode(mode: ContentMode<'_>) -> Pane {
    match mode {
        ContentMode::Empty => Pane::Changes,
        ContentMode::StagePreview => Pane::Model,
        ContentMode::MapPreview => Pane::Picture,
        ContentMode::Record(class) => main_for_class(Some(class)),
        ContentMode::ObjectDetails => Pane::ObjectDetails,
    }
}

/// Sets the primary content leaf's tabs to those that apply to `family` without disturbing
/// any other split leaf or tab group: non-applicable family tabs are removed from `Pane::Text`'s
/// leaf only, missing applicable tabs (not already placed in any split) are inserted into
/// `Pane::Text`'s leaf in [`CONTENT`]'s order, and a focused tab removed from that leaf hands
/// focus to the family's main tab.
pub fn arrange(dock: &mut DockState<Pane>, family: Option<Family>) {
    let target = family.map_or(Pane::Text, Family::main);
    arrange_with(dock, |pane| applies(family, pane), target);
}

/// Arranges the primary content leaf's tabs for a selected record of `class` (or only
/// [`Pane::Changes`] when `class` is `None`).
pub fn arrange_for_class(dock: &mut DockState<Pane>, class: Option<&str>) {
    let target = main_for_class(class);
    arrange_with(dock, |pane| applies_class(class, pane), target);
}

/// Arranges the primary content leaf's tabs for `mode`.
pub fn arrange_for_mode(dock: &mut DockState<Pane>, mode: ContentMode<'_>) {
    arrange_for_mode_with(dock, mode, false, false);
}

/// Arranges the primary content leaf's tabs for `mode`, keeping [`Pane::ObjectDetails`] when
/// `object_details` is true and [`Pane::Picture`] when `has_map` is true.
pub fn arrange_for_mode_with(
    dock: &mut DockState<Pane>,
    mode: ContentMode<'_>,
    object_details: bool,
    has_map: bool,
) {
    let target = main_for_mode(mode);
    arrange_with(
        dock,
        |pane| {
            applies_mode(mode, pane)
                || (object_details && pane == Pane::ObjectDetails)
                || (has_map && pane == Pane::Picture)
        },
        target,
    );
}

fn arrange_with(dock: &mut DockState<Pane>, keeps: impl Fn(Pane) -> bool, fallback: Pane) {
    let Some(path) = dock
        .find_tab(&Pane::Text)
        .or_else(|| dock.find_tab(&Pane::Changes))
        .or_else(|| CONTENT.iter().find_map(|pane| dock.find_tab(pane)))
    else {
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
            .retain(|pane| !CONTENT.contains(pane) || keeps(*pane));
    }
    for (place, pane) in CONTENT.iter().enumerate() {
        if !keeps(*pane) || dock.find_tab(pane).is_some() {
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
    let target = if keeps(before) { before } else { fallback };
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
