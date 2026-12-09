//! The window's commands driven by their labels: the menu's requests, the palette's commands,
//! folders, hex pages and a dependency expanded.

use crate::drawn::{type_into, window};
use ddon_client::index::ByteSource as _;
use ddon_client_fs::VersionList;
use ddon_gui::client::CacheState;
use ddon_gui::ui::Request;
use eframe::egui::Key;
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use rstest::rstest;

#[rstest]
#[case::a_folder("open client folder", Request::OpenFolder)]
#[case::an_archive("open archive", Request::OpenArchive)]
fn the_palette_asks_the_composition_root_to_pick(#[case] query: &str, #[case] asked: Request) {
    let mut harness = window(VersionList::Absent);
    palette(&mut harness, query);
    assert_eq!(harness.state_mut().take_request(), Some(asked));
}

#[test]
fn a_client_sent_from_another_thread_opens() {
    let mut harness = window(VersionList::Absent);
    let opener = harness.state().state.opener();
    let bytes = crate::common::synthetic()
        .source()
        .read(&ddon_client::index::SourceName::Archive(
            "stage/st01.arc".to_owned(),
        ))
        .expect("the archive reads");
    std::thread::spawn(move || opener.open(ddon_gui::client::Client::archive("st01.arc", bytes)))
        .join()
        .expect("the thread ends");
    harness.run();
    harness.get_by_label("st01.arc");
    harness.get_by_label_contains("1 records in 1 archives");
}

#[test]
fn the_class_filter_is_picked_from_its_list() {
    let mut harness = window(VersionList::Absent);
    harness.get_by_label("Class").click();
    harness.run();
    harness.get_by_label("rMaterial").click();
    harness.run();
    assert_eq!(
        harness.state().state.filter.class.as_deref(),
        Some("rMaterial")
    );
    harness.get_by_label("1 of 4 records");
}

/// A client folder whose files do not list.
struct Unlisted;

impl ddon_client::index::ByteSource for Unlisted {
    fn read_range(
        &self,
        name: &ddon_client::index::SourceName,
        _: u64,
        _: usize,
    ) -> std::io::Result<Vec<u8>> {
        Err(ddon_client_api::not_found(name))
    }

    fn stamp(&self, _: &ddon_client::index::SourceName) -> Option<ddon_client::index::Stamp> {
        None
    }

    fn names(&self) -> std::io::Result<Vec<ddon_client::index::SourceName>> {
        Err(std::io::Error::other("the folder does not list"))
    }
}

#[test]
fn a_folder_that_does_not_list_is_not_opened_and_says_why() {
    let mut explorer =
        ddon_gui::ui::Explorer::new(crate::common::at_once(), crate::common::no_repaint())
            .expect("the cipher keys");
    explorer.state.open(crate::common::client_of(
        std::sync::Arc::new(Unlisted),
        VersionList::Absent,
        None,
    ));
    let mut harness = egui_kittest::Harness::builder()
        .with_accessibility_check(false)
        .build_ui_state(
            |ui, explorer: &mut ddon_gui::ui::Explorer| explorer.ui(ui),
            explorer,
        );
    harness.run();
    harness.get_by_label("Not opened: client: the folder does not list");
    palette(&mut harness, "rescan");
    assert!(!harness.state().state.rescanning);
}

#[rstest]
#[case::a_folder("Open client folder", Request::OpenFolder)]
#[case::an_archive("Open archive", Request::OpenArchive)]
#[case::a_translation("Open translation", Request::OpenTranslation)]
fn the_menu_asks_the_composition_root_to_pick(#[case] button: &str, #[case] asked: Request) {
    let mut harness = window(VersionList::Absent);
    harness.get_by_label(button).click();
    harness.run();
    assert_eq!(harness.state_mut().take_request(), Some(asked));
    assert_eq!(harness.state_mut().take_request(), None);
}

fn select_material(harness: &mut egui_kittest::Harness<'static, ddon_gui::ui::Explorer>) {
    type_into(harness, "Search", "m01");
    harness.get_by_label_contains("m01.mrl").click();
    harness.run();
}

fn palette(harness: &mut egui_kittest::Harness<'static, ddon_gui::ui::Explorer>, query: &str) {
    harness.get_by_label("Command palette").click();
    harness.run();
    type_into(harness, "Palette query", query);
    harness.key_press(Key::Enter);
    harness.run();
}

#[rstest]
#[case::hex("show hex", "decoded bytes in obj/m01.arc")]
#[case::fields("show fields", "offset")]
#[case::dependencies("show dependencies", "[Resolved]")]
#[case::text("show text", "\"rMaterial\"")]
fn the_palette_shows_a_tab(#[case] query: &str, #[case] shown: &str) {
    let mut harness = window(VersionList::Absent);
    select_material(&mut harness);
    palette(&mut harness, query);
    assert!(
        harness.query_all_by_label_contains(shown).next().is_some(),
        "{shown}"
    );
}

#[test]
fn the_palette_clears_the_filters_and_escape_closes_it() {
    let mut harness = window(VersionList::Absent);
    type_into(&mut harness, "Search", "sky");
    palette(&mut harness, "clear filters");
    assert!(harness.state().state.filter.is_empty());
    harness.get_by_label("Command palette").click();
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, "Palette query")
            .is_none()
    );
}

#[test]
fn the_palette_rescans_a_client_folder() {
    let cache = crate::common::MemoryCache::default();
    let mut explorer =
        ddon_gui::ui::Explorer::new(crate::common::at_once(), crate::common::no_repaint())
            .expect("the cipher keys");
    explorer.state.open(crate::common::client_of(
        std::sync::Arc::new(crate::common::synthetic().source()),
        VersionList::Absent,
        Some(&cache),
    ));
    explorer.state.receive();
    explorer.state.rescan();
    explorer.state.receive();
    assert_eq!(
        explorer.state.cache,
        Some(CacheState::Rescanned {
            added: 0,
            removed: 0,
            changed: 0
        })
    );
    assert!(cache.bytes().is_some());
}

#[test]
fn a_folder_opens_and_closes_by_its_row() {
    let mut harness = window(VersionList::Absent);
    harness.get_by_label("> obj").click();
    harness.run();
    harness.get_by_label("v obj");
    harness.get_by_label_contains("> m01").click();
    harness.run();
    harness.get_by_label_contains("m01_NM.tex");
    harness.get_by_label("v obj").click();
    harness.run();
    assert!(harness.query_by_label_contains("m01_NM.tex").is_none());
}

#[test]
fn the_hex_tab_pages_and_a_dependency_expands() {
    let mut harness = window(VersionList::Absent);
    select_material(&mut harness);
    harness.get_by_role_and_label(Role::Tab, "Hex").click();
    harness.run();
    harness.get_by_label("Next page").click();
    harness.run();
    harness.get_by_label("Previous page").click();
    harness.run();
    harness.get_by_label("page 1 of 1");
    harness
        .get_by_role_and_label(Role::Tab, "Dependencies")
        .click();
    harness.run();
    let before = harness.query_all_by_label_contains("+ ").count();
    assert_eq!(before, 2, "two textures to expand");
    harness
        .query_all_by_label_contains("+ ")
        .next()
        .expect("a texture to expand")
        .click();
    harness.run();
    assert_eq!(harness.query_all_by_label_contains("+ ").count(), 1);
}

fn step_until(
    state: &mut ddon_gui::state::State,
    queue: &std::sync::Arc<std::sync::Mutex<std::collections::VecDeque<ddon_gui::state::Job>>>,
    stop: impl Fn(&ddon_gui::state::State) -> bool,
) {
    for _ in 0..32 {
        let Some(job) = queue.lock().expect("lock").pop_front() else {
            break;
        };
        job();
        state.receive();
        if stop(state) {
            break;
        }
    }
}

#[test]
fn combine_stage_debounces_while_shown_layers_remain_pending() {
    use crate::common::{client_of, no_repaint, stage_client};
    use ddon_client::deps::ResourceKey;
    use ddon_export::stage::Layer;
    use ddon_gui::stage_scene::StageFile;
    use ddon_gui::state::{Job, State};
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    let queue: Arc<Mutex<VecDeque<Job>>> = Arc::new(Mutex::new(VecDeque::new()));
    let q_spawn = Arc::clone(&queue);
    let spawn = Arc::new(move |job: Job| q_spawn.lock().expect("lock").push_back(job));
    let mut state = State::new(spawn, no_repaint()).expect("keys");
    state.open(client_of(
        Arc::new(stage_client().source()),
        VersionList::Absent,
        None,
    ));
    step_until(&mut state, &queue, |s| s.game.catalogue.is_some());
    let stage_pos = state
        .game
        .catalogue
        .as_ref()
        .expect("catalogue")
        .objects
        .iter()
        .position(|o| o.kind == ddon_gui::objects::Kind::Stage)
        .expect("stage");
    state.choose(stage_pos);
    step_until(&mut state, &queue, |s| s.game.stage.is_some());

    let pop = |label| queue.lock().expect("lock").pop_front().expect(label);
    let (scenery, objects, ground, initial) = (pop("s"), pop("o"), pop("g"), pop("init"));
    assert!(queue.lock().expect("lock").is_empty());

    let extra = StageFile::new(
        Layer::Objects,
        ResourceKey::Path {
            type_id: 0,
            path: "extra".to_owned(),
        },
        None,
    );
    state
        .game
        .stage
        .as_mut()
        .expect("stage")
        .plan
        .files
        .push(extra);

    initial();
    scenery();
    state.receive();
    pop("first mesh")();
    state.receive();
    assert!(matches!(
        state.game.stage.as_ref().expect("stage").mesh,
        Some(Ok(_))
    ));

    objects();
    state.receive();
    assert!(
        queue.lock().expect("lock").is_empty(),
        "intermediate combine debounced"
    );

    state.show_layout(0);
    state.receive();
    assert!(
        queue.lock().expect("lock").is_empty(),
        "show_layout updates instanced visibility synchronously without rebuild"
    );

    ground();
    state.receive();
    pop("ground immediate")();
    state.receive();
}
