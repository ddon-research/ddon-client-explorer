//! The game objects: the catalogue of a stage client and the reason each kind gives, an
//! object's search and label, a stage's files, its plan, the mesh its shown places combine
//! into, a click picking a place, and the Objects pane driven in the window.

use crate::common::{at_once, client_of, no_repaint, records_of, stage_client};
use crate::drawn::type_into;
use ddon_client_fs::VersionList;
use ddon_client_test::fixture::stage::{SCENERY, STAGE, STAGE_NAME};
use ddon_export::stage::Layer;
use ddon_gui::objects::{self, Kind, Object};
use ddon_gui::stage_scene::{self, Showing, StagePlan};
use ddon_gui::ui::Explorer;
use ddon_render::glam::Vec2;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;
use std::collections::BTreeSet;
use std::sync::Arc;

#[test]
fn the_catalogue_names_the_stage_and_says_why_a_kind_is_unread() {
    let (records, tree) = records_of(&stage_client());
    let catalogue = objects::catalogue(&records, &tree);
    let stages: Vec<&Object> = catalogue
        .objects
        .iter()
        .filter(|object| object.kind == Kind::Stage)
        .collect();
    assert_eq!(stages.len(), 1);
    assert_eq!(stages[0].id, STAGE.to_string());
    assert_eq!(stages[0].name, STAGE_NAME);
    let unread: BTreeSet<Kind> = catalogue.unread.iter().map(|(kind, _)| *kind).collect();
    assert!(unread.contains(&Kind::Item), "{:?}", catalogue.unread);
    assert!(unread.contains(&Kind::Event), "{:?}", catalogue.unread);
    assert!(!unread.contains(&Kind::Stage), "{:?}", catalogue.unread);
}

#[rstest]
#[case::a_stage(Kind::Stage, false)]
#[case::an_enemy(Kind::Enemy, false)]
#[case::a_map(Kind::Map, false)]
#[case::a_quest(Kind::Quest, false)]
#[case::a_dialog(Kind::Dialog, false)]
#[case::an_item(Kind::Item, true)]
#[case::an_npc(Kind::Npc, true)]
#[case::an_event(Kind::Event, true)]
#[case::a_scene(Kind::Scene, true)]
#[case::a_screen(Kind::Gui, true)]
fn each_kind_not_named_or_not_followed_gives_its_reason(#[case] kind: Kind, #[case] reason: bool) {
    assert_eq!(kind.reason().is_some(), reason);
}

#[rstest]
#[case::by_name("test stage", true)]
#[case::by_id("7", true)]
#[case::by_detail("lestrade", true)]
#[case::in_any_case("THE TEST", true)]
#[case::the_empty_search("", true)]
#[case::no_part_of_it("cave", false)]
fn an_object_matches_its_id_name_and_detail(#[case] query: &str, #[case] matches: bool) {
    let object = Object::new(
        Kind::Stage,
        "7".to_owned(),
        "The Test Stage".to_owned(),
        "Lestrade".to_owned(),
    );
    assert_eq!(object.matches(&query.to_lowercase()), matches);
}

#[rstest]
#[case::named_with_detail("The Test Stage", "Lestrade", "The Test Stage (7, Lestrade)")]
#[case::named("The Test Stage", "", "The Test Stage (7)")]
#[case::unnamed("", "", "7")]
fn an_object_is_labelled_by_its_name_then_its_id(
    #[case] name: &str,
    #[case] detail: &str,
    #[case] label: &str,
) {
    let object = Object::new(
        Kind::Stage,
        "7".to_owned(),
        name.to_owned(),
        detail.to_owned(),
    );
    assert_eq!(object.label(), label);
}

fn stage_object() -> Object {
    Object::new(Kind::Stage, STAGE.to_string(), String::new(), String::new())
}

#[test]
fn a_stage_s_files_are_its_tree_with_each_missing_part() {
    let (records, tree) = records_of(&stage_client());
    let files = objects::files(&records, &tree, &stage_object()).expect("the stage resolves");
    let found: Vec<&str> = files
        .files
        .iter()
        .filter(|file| file.entry.is_some())
        .map(|file| file.label.as_str())
        .collect();
    assert!(
        found.iter().any(|label| label.contains(SCENERY)),
        "{found:?}"
    );
    let missing: Vec<&str> = files
        .files
        .iter()
        .filter(|file| file.entry.is_none())
        .map(|file| file.label.as_str())
        .collect();
    assert!(
        missing.iter().any(|label| label.contains("md02")),
        "{missing:?}"
    );
    assert!(files.summary.contains("missing"), "{}", files.summary);
}

#[rstest]
#[case::an_item(Kind::Item)]
#[case::an_npc(Kind::Npc)]
fn a_kind_not_followed_is_refused_with_its_reason(#[case] kind: Kind) {
    let (records, tree) = records_of(&stage_client());
    let object = Object::new(kind, "1".to_owned(), String::new(), String::new());
    let refused = objects::files(&records, &tree, &object).expect_err("refused");
    assert_eq!(Some(refused.as_str()), kind.reason());
}

/// The fixture's stage planned, each file built.
fn built() -> StagePlan {
    let client = stage_client();
    let (records, tree) = records_of(&client);
    let effect = ddon_gui::model3d::effect(&records).ok();
    let (mut plan, _) =
        stage_scene::plan(&records, &tree, effect.as_ref(), &STAGE.to_string()).expect("planned");
    let own = plan.own.clone();
    for file in &mut plan.files {
        file.built = Some(stage_scene::build(&records, &own, effect.as_ref(), file).map(Arc::new));
    }
    plan
}

#[test]
fn a_stage_is_planned_as_stage_export_places_it() {
    let plan = built();
    let places = |layer: Layer| {
        plan.placed
            .iter()
            .filter(|placed| placed.layer == layer)
            .count()
    };
    assert_eq!(places(Layer::Scenery), 1);
    assert_eq!(places(Layer::Objects), 2);
    assert_eq!(places(Layer::ScrollCollision), 1);
    assert_eq!(plan.layouts, ["scr\\st0007\\etc\\st0007_s00"]);
    let records: BTreeSet<Option<i64>> = plan
        .placed
        .iter()
        .filter(|placed| placed.layer == Layer::Objects)
        .map(|placed| placed.record)
        .collect();
    assert_eq!(records, BTreeSet::from([Some(10), Some(14)]));
    assert!(
        plan.lines.iter().any(|line| line.contains("md02")),
        "{:?}",
        plan.lines
    );
    for file in &plan.files {
        assert!(
            matches!(file.built, Some(Ok(_))),
            "{} {:?}",
            file.key,
            file.built.as_ref().map(|built| built.as_ref().err())
        );
    }
    // The scenery model, the object model and the scroll collision mesh; md02 is missing.
    assert_eq!(plan.files.len(), 3);
}

fn showing(layers: &[Layer], layout: Option<&str>) -> Showing {
    Showing {
        layers: layers.iter().copied().collect(),
        layout: layout.map(str::to_owned),
    }
}

#[rstest]
#[case::the_default(Showing::default(), 3)]
#[case::the_scenery_alone(showing(&[Layer::Scenery], None), 1)]
#[case::the_objects_of_their_layout(showing(&[Layer::Objects], Some("scr\\st0007\\etc\\st0007_s00")), 2)]
#[case::the_objects_of_another_layout(showing(&[Layer::Objects], Some("another")), 0)]
#[case::every_layer(showing(&Layer::ALL, None), 4)]
fn the_places_shown_are_drawn(#[case] showing: Showing, #[case] places: usize) {
    let plan = built();
    assert_eq!(stage_scene::shown(&plan, &showing).count(), places);
    let mesh = stage_scene::combine(&plan, &showing);
    let drawn = mesh.map(|mesh| mesh.summary);
    if places == 0 {
        assert!(drawn.is_err(), "{drawn:?}");
    } else {
        let summary = drawn.expect("drawn");
        assert!(
            summary.contains(&format!("{places} places drawn")),
            "{summary}"
        );
    }
}

#[test]
fn nothing_is_drawn_before_a_file_is_built() {
    let client = stage_client();
    let (records, tree) = records_of(&client);
    let (plan, _) = stage_scene::plan(&records, &tree, None, &STAGE.to_string()).expect("planned");
    let refused = stage_scene::combine(&plan, &Showing::default()).expect_err("nothing built");
    assert!(refused.contains("3 places to build"), "{refused}");
}

#[rstest]
#[case::the_place_under_the_cursor(true)]
#[case::a_corner_with_nothing(false)]
fn a_click_picks_the_place_under_it(#[case] on_it: bool) {
    let plan = built();
    let showing = showing(&[Layer::Objects], None);
    let mesh = stage_scene::combine(&plan, &showing).expect("drawn");
    let orbit = ddon_gui::orbit::Orbit::framing(mesh.bounds);
    let first = stage_scene::shown(&plan, &showing).next().expect("a place");
    let at = if on_it {
        let placed = &plan.placed[first];
        let built = plan.files[placed.file].built.as_ref().expect("built");
        let local = built
            .as_ref()
            .expect("read")
            .bounds()
            .expect("drawn")
            .center();
        let centre = placed.matrix.transform_point3(local);
        let projected = orbit.project(1.0, centre).expect("in front");
        Vec2::new(projected.x, projected.y)
    } else {
        Vec2::new(-0.999, 0.999)
    };
    let picked = stage_scene::pick(&plan, &showing, &orbit, 1.0, at);
    if on_it {
        let picked = picked.expect("a place is picked");
        assert_eq!(plan.placed[picked].layer, Layer::Objects);
    } else {
        assert_eq!(picked, None);
    }
}

fn stage_window() -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("the cipher keys");
    explorer.state.open(client_of(
        Arc::new(stage_client().source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1200.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    harness.run_steps(8);
    harness
}

#[test]
fn a_stage_chosen_in_the_objects_pane_is_drawn_whole_and_its_files_open() {
    let mut harness = stage_window();
    harness.get_by_role_and_label(Role::Tab, "Objects").click();
    harness.run_steps(8);
    harness.get_by_label_contains("Stages 1");
    type_into(&mut harness, "Find object", "test");
    harness.get_by_label_contains(STAGE_NAME).click();
    harness.run_steps(8);
    harness.get_by_label_contains("completeness:");
    harness.get_by_label_contains("stage 7: 3 places drawn");
    harness.get_by_label_contains("scenery 1");
    harness
        .get_by_label_contains(&format!("unit md01 mpModel {SCENERY}"))
        .click();
    harness.run_steps(8);
    let selected = harness
        .state()
        .state
        .selected
        .as_ref()
        .expect("a file is open");
    assert_eq!(selected.entry.path, SCENERY);
    harness.get_by_label("Show the stage in 3D").click();
    harness.run_steps(8);
    harness.get_by_label_contains("stage 7: 3 places drawn");
}
