//! Unit and `egui_kittest` tests for the `rScheduler` timeline scrubber, `Objects -> Events`
//! cutscene timeline launch with `.stqr`/`.sbkr` audio playback, and `rAIFSM` / `rScenario` /
//! `rPawnQuestTalk` + `.gmd` interactive node-graph viewer.

mod fixtures;
pub(crate) use fixtures::build_complex_fsm;

use crate::common::{BUILD, at_once, client_of, no_repaint};
use ddon_client::BuildNumber;
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_gui::handlers::convo_graph::{ConvoGraphState, GraphViewport, rect_edge_point};
use ddon_gui::handlers::timeline::TimelineState;
use ddon_gui::handlers::{self};
use ddon_gui::palette::{Action, FileShown, Selection};
use ddon_gui::sound::{Audio, Sound, Speaker, Status};
use ddon_gui::state::State;
use ddon_gui::tabs::{self, Family};
use ddon_gui::ui::{Explorer, Pane};
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use fixtures::{
    build_branching_scenario, build_event_scheduler, build_gmd_bytes, build_pqt_bytes,
    event_timeline_client,
};
use rstest::rstest;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct RecordingSpeaker {
    plays: Arc<Mutex<Vec<(usize, usize)>>>,
    paused: Arc<Mutex<usize>>,
    stopped: Arc<Mutex<usize>>,
}

impl Speaker for RecordingSpeaker {
    fn play(&mut self, sound: &Sound, from: usize) -> Result<(), String> {
        self.plays
            .lock()
            .map_err(|err| err.to_string())?
            .push((sound.frames(), from));
        Ok(())
    }

    fn pause(&mut self) {
        *self.paused.lock().expect("speaker lock") += 1;
    }

    fn resume(&mut self) {}

    fn stop(&mut self) {
        *self.stopped.lock().expect("speaker lock") += 1;
    }

    fn played(&self) -> usize {
        0
    }

    fn ended(&self) -> bool {
        false
    }

    fn set_volume(&mut self, _volume: f32) {}
}

fn open_window(client: &SyntheticClient) -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("explorer builds");
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    let mut runner = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 860.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut Explorer| app.ui(ui), explorer);
    runner.run();
    runner
}

fn open_state(client: &SyntheticClient) -> State {
    let mut state = State::new(at_once(), no_repaint()).expect("state builds");
    state.open(client_of(
        Arc::new(client.source()),
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    state.receive();
    state
}

fn select_class(state: &mut State, class: &str) {
    let idx = state
        .tree
        .entries
        .iter()
        .position(|e| e.class == class)
        .expect("class entry");
    state.select(idx);
    state.receive();
}

#[rstest]
#[case::scheduler("rScheduler")]
#[case::aifsm("rAIFSM")]
#[case::scenario("rScenario")]
#[case::pqt("rPawnQuestTalk")]
fn inspector_classes_route_to_inspector_pane(#[case] class: &str) {
    assert!(handlers::shows_inspector(class));
    assert_eq!(Family::of(class), Family::Inspector);
    assert_eq!(Family::of(class).main(), Pane::Inspector);
    assert!(tabs::applies_class(Some(class), Pane::Inspector));
    assert_eq!(tabs::main_for_class(Some(class)), Pane::Inspector);

    let sel = Selection {
        file: Some(FileShown {
            class,
            path: "sample\\entry",
            archive: "sample.arc",
        }),
        ..Selection::default()
    };
    assert_eq!(Action::Show(Pane::Inspector).refusal(&sel), None);
}

#[test]
fn timeline_state_scrubs_and_resolves_subtitles() {
    let client = event_timeline_client();
    let mut state = open_state(&client);
    select_class(&mut state, "rScheduler");
    let selected = state.selected.clone().expect("selected sdl");
    let mut tl = TimelineState::default();
    tl.ensure(
        &selected,
        state.records.as_ref(),
        &state.tree,
        state.client_build().layout(),
    );

    assert_eq!(tl.effective_frame_max(), 40);
    assert_ne!(tl.telop_gmds.len(), 0);
    assert_ne!(tl.archive_audio.len(), 0);

    let preview = tl
        .parsed
        .as_ref()
        .and_then(|res| res.as_ref().ok())
        .expect("parsed timeline")
        .clone();

    tl.jump_to_frame(
        10,
        state.records.as_ref(),
        Some(&selected),
        &mut state.player,
    );
    let sub10 = tl
        .resolve_subtitle(&preview, &preview.sample(tl.frame))
        .expect("subtitle at frame 10");
    assert_eq!(sub10.display, "The dragon awakens!");

    tl.jump_to_frame(
        20,
        state.records.as_ref(),
        Some(&selected),
        &mut state.player,
    );
    let sub20 = tl
        .resolve_subtitle(&preview, &preview.sample(tl.frame))
        .expect("subtitle at frame 20");
    assert_eq!(sub20.display, "Prepare for battle.");

    tl.jump_to_frame(
        35,
        state.records.as_ref(),
        Some(&selected),
        &mut state.player,
    );
    assert!(
        tl.resolve_subtitle(&preview, &preview.sample(tl.frame))
            .is_none()
    );
}

#[test]
fn timeline_state_plays_loops_and_triggers_audio() {
    let client = event_timeline_client();
    let mut state = open_state(&client);
    let plays = Arc::new(Mutex::new(Vec::new()));
    let paused = Arc::new(Mutex::new(0_usize));
    let stopped = Arc::new(Mutex::new(0_usize));
    state
        .player
        .set_audio(Audio::Device(Box::new(RecordingSpeaker {
            plays: Arc::clone(&plays),
            paused: Arc::clone(&paused),
            stopped: Arc::clone(&stopped),
        })));

    select_class(&mut state, "rScheduler");
    let selected = state.selected.clone().expect("selected sdl");
    let mut tl = TimelineState::default();
    tl.ensure(
        &selected,
        state.records.as_ref(),
        &state.tree,
        state.client_build().layout(),
    );

    tl.jump_to_frame(
        0,
        state.records.as_ref(),
        Some(&selected),
        &mut state.player,
    );
    tl.toggle_play(state.records.as_ref(), Some(&selected), &mut state.player);
    assert!(tl.playing);
    tl.advance(
        0.5,
        state.records.as_ref(),
        Some(&selected),
        &mut state.player,
    );
    assert_eq!(tl.frame, 15);
    assert_ne!(plays.lock().expect("lock").len(), 0);
    assert_eq!(state.player.status, Status::Playing);

    tl.step_forward(state.records.as_ref(), Some(&selected), &mut state.player);
    assert!(!tl.playing);
    assert_eq!(tl.frame, 16);
    tl.step_back(state.records.as_ref(), Some(&selected), &mut state.player);
    assert_eq!(tl.frame, 15);

    let bank_item = tl
        .archive_audio
        .iter()
        .find(|item| item.class == "rSoundBank")
        .expect("sbkr item")
        .clone();
    let before_plays = plays.lock().expect("lock").len();
    tl.play_archive_audio(
        &bank_item,
        state.records.as_ref(),
        Some(&selected),
        &state.tree,
        &mut state.player,
    );
    assert_eq!(plays.lock().expect("lock").len(), before_plays + 1);

    tl.looping = true;
    tl.jump_to_frame(
        39,
        state.records.as_ref(),
        Some(&selected),
        &mut state.player,
    );
    tl.toggle_play(state.records.as_ref(), Some(&selected), &mut state.player);
    tl.advance(
        0.1,
        state.records.as_ref(),
        Some(&selected),
        &mut state.player,
    );
    assert_eq!(tl.frame, 0);

    tl.stop(&mut state.player);
    assert!(!tl.playing);
    assert_eq!(tl.frame, 0);
}

#[test]
fn objects_event_jump_opens_cutscene_timeline_in_inspector_and_scrubs() {
    let client = event_timeline_client();
    let mut runner = open_window(&client);
    let plays = Arc::new(Mutex::new(Vec::new()));
    runner
        .state_mut()
        .state
        .player
        .set_audio(Audio::Device(Box::new(RecordingSpeaker {
            plays: Arc::clone(&plays),
            paused: Arc::new(Mutex::new(0)),
            stopped: Arc::new(Mutex::new(0)),
        })));

    runner.get_by_role_and_label(Role::Tab, "Objects").click();
    runner.run();
    runner.get_by_label_contains("Events ").click();
    runner.run();
    runner.get_by_label_contains("st0100ev001").click();
    runner.run();
    runner.get_by_label("Open Cutscene Timeline").click();
    runner.run_steps(8);

    runner.get_by_label_contains("rScheduler Timeline");
    runner.get_by_label("Cue Markers");
    runner.get_by_label_contains("Sampled Frame 0");

    runner.get_by_label("f10").click();
    runner.run();
    runner.get_by_label("The dragon awakens!");

    runner.get_by_label("f15").click();
    runner.run();
    assert_ne!(plays.lock().expect("lock").len(), 0);

    runner.get_by_label("Step Forward").click();
    runner.run();
    runner.get_by_label_contains("Sampled Frame 16");
    runner.get_by_label("Step Back").click();
    runner.run();
    runner.get_by_label_contains("Sampled Frame 15");

    let filter = runner.get_by_label("Filter tracks");
    filter.click();
    filter.type_text("cam01");
    runner.run();
    runner.get_by_label("Clear").click();
    runner.run();

    runner.get_by_label("Play").click();
    runner.run_steps(2);
    runner.get_by_label("Pause").click();
    runner.run_steps(8);
    runner.get_by_label("Stop").click();
    runner.run();
    runner.get_by_label_contains("Sampled Frame 0");

    runner
        .get_by_role_and_label(Role::Slider, "Cue Ruler")
        .click();
    runner.run();
    assert!(runner.state().handlers.timeline.frame > 0);
}

#[test]
fn graph_viewport_and_convo_state_unit_operations() {
    let mut vp = GraphViewport::default();
    vp.fit_nodes(&[(-220.0, 0.0), (220.0, 280.0)], [640.0, 480.0]);
    assert!(vp.fitted);
    assert!((vp.center[0]).abs() < 1.0);
    assert!((vp.center[1] - 140.0).abs() < 1.0);

    let prev_zoom = vp.zoom;
    vp.zoom_at(1.5, [40.0, -20.0]);
    assert!(vp.zoom > prev_zoom);
    vp.pan_by_screen([20.0, 10.0]);
    vp.center_on((100.0, 50.0));
    assert_eq!(vp.center, [100.0, 50.0]);
    vp.reset_one_to_one();
    assert_eq!(vp.zoom, 1.0);

    let edge = rect_edge_point([0.0, 0.0], [90.0, 34.0], [0.0, 140.0]);
    assert!((edge[0]).abs() < 1e-4);
    assert!((edge[1] - 34.0).abs() < 1e-4);

    let client = SyntheticClient::pc(BuildNumber::new(BUILD)).archive(
        "ai/fsm.arc",
        &[ArchiveEntry {
            path: "enemy\\em010100\\ai\\em010100",
            class: "rAIFSM",
            bytes: build_complex_fsm(),
        }],
    );
    let mut state = open_state(&client);
    select_class(&mut state, "rAIFSM");
    let selected = state.selected.clone().expect("selected fsm");
    let mut gs = ConvoGraphState::default();
    gs.ensure(
        &selected,
        state.records.as_ref(),
        &state.tree,
        state.client_build().layout(),
    );
    gs.search = "SubAction".to_owned();
    let matches = gs.matching_nodes();
    assert_eq!(matches.len(), 1);
    gs.focus_next_match();
    assert_eq!(gs.selected_node, Some(matches[0]));
    gs.focus_prev_match();
    assert_eq!(gs.selected_node, Some(matches[0]));
}

#[test]
fn fsm_graph_ui_renders_pan_zoom_search_and_transitions() {
    let client = SyntheticClient::pc(BuildNumber::new(BUILD)).archive(
        "ai/fsm.arc",
        &[ArchiveEntry {
            path: "enemy\\em010100\\ai\\em010100",
            class: "rAIFSM",
            bytes: build_complex_fsm(),
        }],
    );
    let mut runner = open_window(&client);
    let idx = runner
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rAIFSM")
        .expect("fsm entry");
    runner.state_mut().state.select(idx);
    runner.run();

    runner.get_by_label_contains("rAIFSM (em010100)");
    runner.get_by_label("Node Graph Canvas");
    runner.get_by_label("4 nodes");
    runner.get_by_label("4 edges");

    runner.get_by_label("+").click();
    runner.run();
    runner.get_by_label("-").click();
    runner.run();
    runner.get_by_label("1:1").click();
    runner.run();
    assert!((runner.state().handlers.convo_graph.viewport.zoom - 1.0).abs() < 1e-4);
    runner.get_by_label("Fit").click();
    runner.run();

    let search = runner.get_by_label("Search nodes");
    search.click();
    search.type_text("IdleState");
    runner.run();
    runner.get_by_label("1 matches");
    runner.get_by_label("Center Selected").click();
    runner.run();
    runner.get_by_label_contains("State: IdleState");
    runner.get_by_label_contains("Wait(");

    runner.get_by_label_contains("-> CombatEntry").click();
    runner.run();
    runner.get_by_label_contains("State: CombatEntry");
    runner.get_by_label_contains("<- IdleState");

    let canvas_center = runner
        .get_by_role_and_label(Role::Image, "Node Graph Canvas")
        .rect()
        .center();
    let before_center = runner.state().handlers.convo_graph.viewport.center;
    runner.hover_at(canvas_center);
    runner.drag_at(canvas_center);
    runner.run();
    runner.hover_at(canvas_center + eframe::egui::vec2(24.0, 12.0));
    runner.run();
    runner.drop_at(canvas_center + eframe::egui::vec2(24.0, 12.0));
    runner.run();
    assert_ne!(
        runner.state().handlers.convo_graph.viewport.center,
        before_center
    );
    let before_zoom = runner.state().handlers.convo_graph.viewport.zoom;
    runner.hover_at(canvas_center);
    runner.event(eframe::egui::Event::MouseWheel {
        unit: eframe::egui::MouseWheelUnit::Point,
        delta: eframe::egui::vec2(0.0, 120.0),
        phase: eframe::egui::TouchPhase::Move,
        source: eframe::egui::MouseWheelSource::Unknown,
        modifiers: eframe::egui::Modifiers::NONE,
    });
    runner.run_steps(6);
    assert!(runner.state().handlers.convo_graph.viewport.zoom > before_zoom);
    runner.get_by_label("Clear").click();
    runner.run();
    runner.get_by_label("Fit").click();
    runner.run();
    runner
        .get_by_role_and_label(Role::Image, "Node Graph Canvas")
        .click();
    runner.run();
}

#[rstest]
#[case::scenario_with_gmd("rScenario", true)]
#[case::scenario_without_gmd("rScenario", false)]
#[case::pqt_with_gmd("rPawnQuestTalk", true)]
#[case::pqt_without_gmd("rPawnQuestTalk", false)]
fn dialogue_graph_viewer_resolves_gmd_or_falls_back(#[case] class: &str, #[case] with_gmd: bool) {
    let mut entries = vec![
        ArchiveEntry {
            path: "quest\\q0001\\q0001_talk",
            class: "rScenario",
            bytes: build_branching_scenario(),
        },
        ArchiveEntry {
            path: "quest\\q0001\\n0005",
            class: "rPawnQuestTalk",
            bytes: build_pqt_bytes(),
        },
    ];
    let gmd_bytes = build_gmd_bytes(
        "q0001",
        &[
            ("Q0001_00", "Arisen, will you aid us?"),
            ("Q0001_01", "Thank you. Head to the rift."),
            ("Q0001_02", "Return when you are ready."),
        ],
    );
    if with_gmd {
        entries.push(ArchiveEntry {
            path: "quest\\q0001\\q0001_talk",
            class: "rGUIMessage",
            bytes: gmd_bytes,
        });
    }
    let client = SyntheticClient::pc(BuildNumber::new(BUILD)).archive("quest/q0001.arc", &entries);
    let mut runner = open_window(&client);
    let idx = runner
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == class)
        .expect("dialogue entry");
    runner.state_mut().state.select(idx);
    runner.run();

    runner.get_by_label("Node Graph Canvas");
    let first_node_label = if class == "rScenario" {
        "PromptChoice"
    } else {
        "Talk #2"
    };
    runner.get_by_label_contains(first_node_label).click();
    runner.run();

    if with_gmd {
        runner.get_by_label_contains("Arisen, will you aid us?");
        let selected = runner
            .state()
            .state
            .selected
            .clone()
            .expect("selected dialogue");
        let records = runner.state().state.records.clone();
        let tree = Arc::clone(&runner.state().state.tree);
        let layout = runner.state().state.client_build().layout();
        runner.state_mut().handlers.convo_graph.select_gmd(
            None,
            &selected,
            records.as_ref(),
            &tree,
            layout,
        );
        runner.run();
        runner.get_by_label_contains("[msg #0]");
    } else {
        runner.get_by_label_contains("[msg #0]");
    }
}

#[test]
fn timeline_and_graph_refuse_malformed_bytes_gracefully() {
    let client = SyntheticClient::pc(BuildNumber::new(BUILD)).archive(
        "bad/broken.arc",
        &[
            ArchiveEntry {
                path: "bad\\broken_sdl",
                class: "rScheduler",
                bytes: b"BAD_SDL".to_vec(),
            },
            ArchiveEntry {
                path: "bad\\broken_fsm",
                class: "rAIFSM",
                bytes: b"BAD_FSM".to_vec(),
            },
            ArchiveEntry {
                path: "bad\\broken_sce",
                class: "rScenario",
                bytes: b"BAD_SCE".to_vec(),
            },
            ArchiveEntry {
                path: "bad\\broken_pqt",
                class: "rPawnQuestTalk",
                bytes: b"BAD_PQT".to_vec(),
            },
        ],
    );
    let mut runner = open_window(&client);

    let sdl_idx = runner
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rScheduler")
        .expect("sdl");
    runner.state_mut().state.select(sdl_idx);
    runner.run();
    runner.get_by_label_contains("Timeline refused:");

    for cls in ["rAIFSM", "rScenario", "rPawnQuestTalk"] {
        let idx = runner
            .state()
            .state
            .tree
            .entries
            .iter()
            .position(|e| e.class == cls)
            .expect("entry");
        runner.state_mut().state.select(idx);
        runner.run();
        runner.get_by_label_contains("Graph refused:");
    }
    let _ = build_event_scheduler();
}
