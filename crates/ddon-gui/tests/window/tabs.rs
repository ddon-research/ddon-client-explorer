//! The content tabs a selected file shows: the table of each family's tabs, the family of each
//! class, the dock arranged for a family with the focus moving to its main tab, and the window
//! showing a texture's 2D tab and a material's Text tab alone.

use crate::drawn::{type_into, window};
use ddon_client_fs::VersionList;
use ddon_gui::tabs::{self, CONTENT, Family};
use ddon_gui::ui::Pane;
use eframe::egui::accesskit::Role;
use egui_dock::{DockState, NodeIndex};
use egui_kittest::kittest::Queryable;
use rstest::rstest;

const EVERY_FILE: [Pane; 5] = [
    Pane::Text,
    Pane::Fields,
    Pane::Hex,
    Pane::Dependencies,
    Pane::Changes,
];

#[rstest]
#[case::nothing_selected(None, &CONTENT)]
#[case::a_picture(Some(Family::Picture), &[Pane::Text, Pane::Picture, Pane::Fields, Pane::Hex, Pane::Dependencies, Pane::Changes])]
#[case::a_mesh(Some(Family::Mesh), &[Pane::Text, Pane::Model, Pane::Fields, Pane::Hex, Pane::Dependencies, Pane::Changes])]
#[case::a_sound(Some(Family::Sound), &[Pane::Text, Pane::Sound, Pane::Fields, Pane::Hex, Pane::Dependencies, Pane::Changes])]
#[case::any_other(Some(Family::Other), &EVERY_FILE)]
fn each_family_shows_its_tabs(#[case] family: Option<Family>, #[case] shown: &[Pane]) {
    for pane in CONTENT {
        assert_eq!(
            tabs::applies(family, pane),
            shown.contains(&pane),
            "{family:?} {pane:?}"
        );
    }
}

#[rstest]
#[case::a_texture("rTexture", Family::Picture, Pane::Picture)]
#[case::a_font("rGUIFont", Family::Picture, Pane::Picture)]
#[case::a_screen("rGUI", Family::Picture, Pane::Picture)]
#[case::a_model("rModel", Family::Mesh, Pane::Model)]
#[case::a_collision("rCollision", Family::Mesh, Pane::Model)]
#[case::a_wave("rSoundSourceMSADPCM", Family::Sound, Pane::Sound)]
#[case::a_stream("rSoundSourceOggVorbis", Family::Sound, Pane::Sound)]
#[case::a_bank("rSoundBank", Family::Sound, Pane::Sound)]
#[case::a_material("rMaterial", Family::Other, Pane::Text)]
fn each_class_has_its_family_and_main_tab(
    #[case] class: &str,
    #[case] family: Family,
    #[case] main: Pane,
) {
    assert_eq!(Family::of(class), family);
    assert_eq!(family.main(), main);
}

/// The window's dock: the content tabs, the Tree split to their left.
fn dock() -> DockState<Pane> {
    let mut dock = DockState::new(CONTENT.to_vec());
    dock.main_surface_mut()
        .split_left(NodeIndex::root(), 0.35, vec![Pane::Tree]);
    dock
}

fn content_tabs(dock: &DockState<Pane>) -> Vec<Pane> {
    dock.iter_all_tabs()
        .map(|(_, pane)| *pane)
        .filter(|pane| CONTENT.contains(pane))
        .collect()
}

fn focused(dock: &mut DockState<Pane>, pane: Pane) {
    let path = dock.find_tab(&pane).expect("the tab is shown");
    dock.set_active_tab(path).expect("the tab is there");
}

fn active(dock: &DockState<Pane>) -> Pane {
    let (node, _) = dock.find_main_surface_tab(&Pane::Text).expect("Text");
    let leaf = dock.main_surface()[node].get_leaf().expect("a leaf");
    leaf.tabs[leaf.active.0]
}

#[rstest]
#[case::a_tab_that_still_applies_keeps_the_focus(Pane::Hex, Some(Family::Sound), Pane::Hex)]
#[case::a_tab_that_no_longer_applies_gives_it_to_the_main_tab(
    Pane::Picture,
    Some(Family::Sound),
    Pane::Sound
)]
#[case::to_a_file_of_no_family_of_its_own(Pane::Model, Some(Family::Other), Pane::Text)]
fn the_dock_is_arranged_for_a_family(
    #[case] before: Pane,
    #[case] family: Option<Family>,
    #[case] after: Pane,
) {
    let mut dock = dock();
    focused(&mut dock, before);
    tabs::arrange(&mut dock, family);
    let shown: Vec<Pane> = CONTENT
        .into_iter()
        .filter(|pane| tabs::applies(family, *pane))
        .collect();
    assert_eq!(content_tabs(&dock), shown);
    assert_eq!(active(&dock), after);
    assert!(dock.find_tab(&Pane::Tree).is_some(), "the tree stays");
}

#[test]
fn the_tabs_come_back_in_their_order() {
    let mut dock = dock();
    tabs::arrange(&mut dock, Some(Family::Other));
    tabs::arrange(&mut dock, Some(Family::Mesh));
    tabs::arrange(&mut dock, None);
    assert_eq!(content_tabs(&dock), CONTENT.to_vec());
}

#[test]
fn the_window_shows_the_tabs_of_the_selected_file() {
    let mut harness = window(VersionList::Absent);
    type_into(&mut harness, "Search", "m01");
    harness.get_by_label_contains("m01_BM.tex").click();
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "2D").click();
    harness.run();
    assert!(harness.query_by_role_and_label(Role::Tab, "3D").is_none());
    assert!(
        harness
            .query_by_role_and_label(Role::Tab, "Sound")
            .is_none()
    );
    harness.get_by_label_contains("m01.mrl").click();
    harness.run();
    assert!(harness.query_by_role_and_label(Role::Tab, "2D").is_none());
    harness.get_by_role_and_label(Role::Tab, "Text");
}
