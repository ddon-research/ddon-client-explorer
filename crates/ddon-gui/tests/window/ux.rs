//! Tests for session settings, dock split preservation, bounded cancellable worker queue,
//! progress reporting, error/warning banners, build-name syncing, navigation history,
//! shortcuts, palette improvements, Hex ASCII/jump, Fields PS4/search, and debounced Tree
//! search.

use crate::common::{at_once, client_of, no_repaint, stage_client, synthetic};
use crate::drawn::{type_into, window};
use ddon_client::{BuildNumber, ClientBuild, Platform};
use ddon_client_fs::VersionList;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_gui::client::CacheFile;
use ddon_gui::content;
use ddon_gui::palette::{self, Item, Recent, Searched, Selection};
use ddon_gui::picture::Filtering;
use ddon_gui::sound::{Audio, Sound, Speaker, Status};
use ddon_gui::state::{Opening, State};
use ddon_gui::tabs::{self, CONTENT, Family};
use ddon_gui::tree::{self, Row};
use ddon_gui::ui::{Explorer, Pane, Request};
use ddon_gui::ux::{
    self, CancelToken, Debounce, DockNode, History, JobQueue, Look3dSettings, Settings, ThemeMode,
    View2dSettings, WgpuBackend, WindowGeometry,
};
use ddon_render::{Fill, Shading};
use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers, OutputCommand};
use egui_dock::{DockState, NodeIndex};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};

fn copied(harness: &Harness<'_, Explorer>) -> Vec<String> {
    harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn build_harness(explorer: Explorer) -> Harness<'static, Explorer> {
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 860.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    harness.run();
    harness
}

fn failing_cache() -> CacheFile {
    CacheFile {
        read: Box::new(|| Err(std::io::ErrorKind::NotFound.into())),
        write: Box::new(|_| {
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "read-only",
            ))
        }),
    }
}

#[test]
fn arrange_preserves_user_split_leaves_across_family_changes() {
    let mut dock = DockState::new(vec![
        Pane::Text,
        Pane::Model,
        Pane::Sound,
        Pane::Fields,
        Pane::Hex,
        Pane::Dependencies,
    ]);
    dock.main_surface_mut()
        .split_left(NodeIndex::root(), 0.3, vec![Pane::Tree, Pane::Objects]);
    let right_node = dock.find_tab(&Pane::Text).expect("Text exists").node;
    dock.main_surface_mut()
        .split_right(right_node, 0.6, vec![Pane::Picture]);

    for family in [
        Some(Family::Other),
        Some(Family::Mesh),
        Some(Family::Sound),
        Some(Family::Picture),
        None,
    ] {
        tabs::arrange(&mut dock, family);
        let pic = dock.find_tab(&Pane::Picture).expect("Picture split kept");
        let text = dock.find_tab(&Pane::Text).expect("Text leaf kept");
        assert_ne!(
            pic.node, text.node,
            "Picture stays in its own split for {family:?}"
        );
        let pic_count = dock
            .iter_all_tabs()
            .filter(|(_, pane)| **pane == Pane::Picture)
            .count();
        assert_eq!(pic_count, 1, "Picture is never duplicated");
    }
}

#[test]
fn arrange_keeps_focus_on_user_split_when_not_focused_on_text_leaf() {
    let mut dock = DockState::new(vec![
        Pane::Text,
        Pane::Picture,
        Pane::Model,
        Pane::Sound,
        Pane::Fields,
        Pane::Dependencies,
    ]);
    let root = NodeIndex::root();
    dock.main_surface_mut()
        .split_below(root, 0.5, vec![Pane::Hex]);
    let hex_path = dock.find_tab(&Pane::Hex).expect("Hex exists");
    dock.set_active_tab(hex_path).expect("Hex focuses");
    dock.set_focused_node_and_surface(egui_dock::NodePath {
        surface: hex_path.surface,
        node: hex_path.node,
    });
    tabs::arrange(&mut dock, Some(Family::Mesh));
    let focused = dock.focused_leaf().expect("focused leaf stays");
    assert_eq!(focused.node, hex_path.node);
}

#[test]
fn settings_json_round_trip_and_clamping() {
    let mut settings = Settings {
        window: WindowGeometry {
            width: 1600.0,
            height: 920.0,
            x: Some(40.0),
            y: Some(25.0),
            maximized: true,
        },
        dock: ux::capture_dock(&tabs::default_dock()),
        recent_clients: vec!["D:/a".to_owned(), "D:/b".to_owned()],
        last_translation: Some("D:/t.csv".to_owned()),
        open_folders: BTreeSet::from(["obj".to_owned(), "obj\\m01".to_owned()]),
        view_2d: View2dSettings {
            linear_filtering: true,
            red: true,
            green: false,
            blue: true,
            alpha: false,
            glyph_boxes: false,
        },
        look_3d: Look3dSettings {
            wireframe: true,
            normal_shading: true,
            ..Look3dSettings::default()
        },
        theme: ThemeMode::Dark,
        ui_scale: 1.25,
        wgpu_backend: WgpuBackend::Vulkan,
    };
    let json = settings.to_json().expect("serializes");
    let decoded = Settings::from_json(&json).expect("deserializes");
    assert_eq!(decoded, settings);

    settings.ui_scale = 99.0;
    settings.window.width = -10.0;
    for i in 0..20 {
        settings.remember_client(&format!("client-{i}"));
    }
    settings.clamp();
    assert_eq!(settings.ui_scale, 2.0);
    assert_eq!(settings.window.width, 1280.0);
    assert_eq!(
        settings.recent_clients.len(),
        ux::settings::MAX_RECENT_CLIENTS
    );
    assert_eq!(settings.recent_clients[0], "client-19");

    // Malformed dock falls back to default.
    let bad = DockNode::Leaf {
        tabs: vec![Pane::Hex],
        active: 0,
    };
    let restored = ux::restore_dock(&bad);
    assert!(restored.find_tab(&Pane::Tree).is_some());
    assert!(restored.find_tab(&Pane::Text).is_some());

    // Exact snake_case JSON shape preserved for shading and shading_tier.
    let parsed: serde_json::Value = serde_json::from_str(&json).expect("valid json");
    assert_eq!(parsed["look_3d"]["shading"], "shaded");
    assert_eq!(parsed["look_3d"]["shading_tier"], "technique_mapped");
    assert!(
        Settings::from_json(r#"{"look_3d":{"shading":null,"shading_tier":"native_spkg"}}"#)
            .expect("null shading parses")
            .look_3d
            .shading
            .is_none()
    );
    assert!(Settings::from_json(r#"{"look_3d":{"shading":"bogus"}}"#).is_err());
    assert!(Settings::from_json(r#"{"look_3d":{"shading_tier":"bogus"}}"#).is_err());
}

#[test]
fn explorer_with_settings_injects_and_snapshots_session_state() {
    let mut dock = tabs::default_dock();
    let text_node = dock.find_tab(&Pane::Text).expect("Text").node;
    dock.main_surface_mut()
        .split_right(text_node, 0.5, vec![Pane::Hex]);
    let initial = Settings {
        dock: ux::capture_dock(&dock),
        recent_clients: vec!["D:/recent/client".to_owned()],
        open_folders: BTreeSet::from(["obj".to_owned()]),
        view_2d: View2dSettings {
            linear_filtering: true,
            ..View2dSettings::default()
        },
        look_3d: Look3dSettings {
            wireframe: true,
            normal_shading: false,
            shading: None,
            show_helpers: false,
            ..Look3dSettings::default()
        },
        theme: ThemeMode::Light,
        ui_scale: 1.25,
        wgpu_backend: WgpuBackend::Dx12,
        ..Settings::default()
    };
    let mut explorer =
        Explorer::with_settings(at_once(), no_repaint(), initial).expect("cipher keys");
    assert_eq!(
        explorer.state.open_folders,
        BTreeSet::from(["obj".to_owned()])
    );
    assert_eq!(explorer.state.view.filtering, Filtering::Linear);
    assert_eq!(explorer.state.look.fill, Fill::Edges);
    assert_eq!(explorer.state.look.shading, Shading::Lit);
    assert_eq!(explorer.settings.theme, ThemeMode::Light);
    assert_eq!(explorer.settings.wgpu_backend, WgpuBackend::Dx12);

    let snap = explorer.snapshot_settings(None);
    assert_eq!(snap.wgpu_backend, WgpuBackend::Dx12);
    assert!(snap.dock.is_some());
    explorer.reset_layout();
    assert_eq!(
        explorer
            .dock()
            .iter_all_tabs()
            .filter(|(_, pane)| CONTENT.contains(pane))
            .count(),
        CONTENT.len()
    );
}

#[test]
fn bounded_job_queue_caps_concurrency_and_skips_cancelled_jobs() {
    let queue = JobQueue::new(2, 16);
    let active = Arc::new(AtomicUsize::new(0));
    let peak = Arc::new(AtomicUsize::new(0));
    let ran = Arc::new(AtomicUsize::new(0));
    let barrier = Arc::new(Barrier::new(3));
    let cancel_skipped = CancelToken::new();
    cancel_skipped.cancel();

    for _ in 0..2 {
        let active = Arc::clone(&active);
        let peak = Arc::clone(&peak);
        let ran = Arc::clone(&ran);
        let barrier = Arc::clone(&barrier);
        queue.submit(
            CancelToken::new(),
            Box::new(move || {
                let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(now, Ordering::SeqCst);
                barrier.wait();
                ran.fetch_add(1, Ordering::SeqCst);
                active.fetch_sub(1, Ordering::SeqCst);
            }),
        );
    }
    let skipped_ran = Arc::new(AtomicUsize::new(0));
    let skipped_clone = Arc::clone(&skipped_ran);
    queue.submit(
        cancel_skipped,
        Box::new(move || {
            skipped_clone.fetch_add(1, Ordering::SeqCst);
        }),
    );

    barrier.wait();
    drop(queue);
    assert_eq!(ran.load(Ordering::SeqCst), 2);
    assert!(peak.load(Ordering::SeqCst) <= 2);
    assert_eq!(skipped_ran.load(Ordering::SeqCst), 0);
}

#[test]
fn state_tracks_job_progress_and_cancellation() {
    let deferred: Arc<std::sync::Mutex<Vec<ddon_gui::state::Job>>> =
        Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = Arc::clone(&deferred);
    let spawn: ddon_gui::state::Spawn = Arc::new(move |job| {
        sink.lock().expect("locks").push(job);
    });
    let mut state = State::new(spawn, no_repaint()).expect("cipher keys");
    state.open(client_of(
        Arc::new(stage_client().source()),
        VersionList::Absent,
        None,
    ));
    let indexing = state.active_jobs();
    assert_eq!(indexing.len(), 1);
    assert!(indexing[0].label.starts_with("Indexing"));

    // Run indexing job only; catalogue job will now be queued.
    let job = deferred.lock().expect("locks").remove(0);
    job();
    state.receive();
    assert!(
        state
            .active_jobs()
            .iter()
            .any(|job| job.label == "Catalogue"),
        "catalogue job reported while queued"
    );

    // Cancel remaining jobs; running them should be skipped cleanly.
    state.cancel_jobs();
    assert_eq!(state.active_jobs(), []);
    let queued: Vec<_> = deferred.lock().expect("locks").drain(..).collect();
    for job in queued {
        job();
    }
    state.receive();
    assert!(
        state.game.catalogue.is_none(),
        "cancelled catalogue skipped"
    );
}

#[test]
fn opener_fail_and_unwritten_cache_surface_styled_banners_with_copy() {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("cipher keys");
    let mut client = client_of(Arc::new(synthetic().source()), VersionList::Absent, None);
    client.cache = Some(failing_cache());
    explorer.state.open(client);
    let mut harness = build_harness(explorer);

    harness.get_by_label_contains("Cache not written: read-only");
    harness.get_by_label("Copy error").click();
    harness.step();
    assert!(
        copied(&harness)
            .iter()
            .any(|text| text.contains("Cache not written: read-only"))
    );
    harness.get_by_label("Dismiss").click();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Cache not written:")
            .is_none()
    );

    let opener = harness.state().state.opener();
    opener.fail("bad/path: not a client folder".to_owned());
    harness.run();
    assert_eq!(
        harness.state().state.opening,
        Opening::Failed("bad/path: not a client folder".to_owned())
    );
    harness.get_by_label("Not opened: bad/path: not a client folder");
}

#[test]
fn typing_build_name_updates_client_build() {
    let mut harness = window(VersionList::Absent);
    type_into(&mut harness, "Build name", "ps4 03040000");
    harness.run();
    assert_eq!(
        harness.state().state.client_build(),
        ClientBuild {
            platform: Platform::Ps4,
            number: BuildNumber::new(3_040_000),
        }
    );
}

#[test]
fn resolved_dependency_button_reveals_and_selects_target() {
    let mut harness = window(VersionList::Absent);
    type_into(&mut harness, "Search", "m01");
    harness.get_by_label_contains("m01.mrl").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Tab, "Dependencies")
        .click();
    harness.run();
    harness
        .query_all_by_label_contains("m01_BM")
        .next()
        .expect("resolved texture button")
        .click();
    harness.run();
    let selected = harness
        .state()
        .state
        .selected
        .as_ref()
        .map(|s| s.entry.slashed());
    assert_eq!(selected.as_deref(), Some("obj/m01/m01_BM.tex"));
}

#[test]
fn history_back_and_forward_via_api_and_shortcuts() {
    let mut history = History::with_limit(3);
    assert!(!history.can_back());
    assert!(!history.can_forward());
    history.visit(1);
    history.visit(1);
    history.visit(2);
    history.visit(3);
    history.visit(4);
    assert_eq!(history.len(), 3);
    assert_eq!(history.current(), Some(&4));
    assert_eq!(history.back(), Some(&3));
    assert_eq!(history.back(), Some(&2));
    assert_eq!(history.back(), None);
    history.visit(9);
    assert!(!history.can_forward());
    assert_eq!(history.current(), Some(&9));

    let mut harness = window(VersionList::Absent);
    type_into(&mut harness, "Search", "m01");
    harness.get_by_label_contains("m01.mrl").click();
    harness.run();
    harness.get_by_label_contains("m01_BM.tex").click();
    harness.run();
    assert_eq!(
        harness
            .state()
            .state
            .selected
            .as_ref()
            .map(|s| s.entry.slashed())
            .as_deref(),
        Some("obj/m01/m01_BM.tex")
    );
    harness.key_combination_modifiers(Modifiers::ALT, &[Key::ArrowLeft]);
    harness.run();
    assert_eq!(
        harness
            .state()
            .state
            .selected
            .as_ref()
            .map(|s| s.entry.slashed())
            .as_deref(),
        Some("obj/m01/m01.mrl")
    );
    harness.key_combination_modifiers(Modifiers::ALT, &[Key::ArrowRight]);
    harness.run();
    assert_eq!(
        harness
            .state()
            .state
            .selected
            .as_ref()
            .map(|s| s.entry.slashed())
            .as_deref(),
        Some("obj/m01/m01_BM.tex")
    );
}

#[test]
fn tree_keyboard_traversal_and_escape_clear_filters() {
    let rows = vec![
        Row::Folder {
            path: "obj".to_owned(),
            depth: 0,
            open: true,
        },
        Row::Folder {
            path: "obj\\m01".to_owned(),
            depth: 1,
            open: true,
        },
        Row::Entry { entry: 0, depth: 2 },
    ];
    assert_eq!(tree::parent_row(&rows, 0), None);
    assert_eq!(tree::parent_row(&rows, 1), Some(0));
    assert_eq!(tree::parent_row(&rows, 2), Some(1));

    let mut harness = window(VersionList::Absent);
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert_eq!(harness.state().state.view_state.tree_cursor, Some(0));
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert!(harness.state().state.open_folders.contains("obj"));
    harness.key_press(Key::ArrowDown);
    harness.run();
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert!(harness.state().state.open_folders.contains("obj\\m01"));
    harness.key_press(Key::ArrowDown);
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert!(harness.state().state.selected.is_some());

    // Escape clears active tree filters.
    type_into(&mut harness, "Search", "sky");
    assert!(!harness.state().state.filter.is_empty());
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.state().state.filter.is_empty());
}

#[test]
fn palette_toggles_focuses_once_and_matches_multi_term() {
    let objects = [(0, "Stages: Cave of Trials (7)".to_owned())];
    let paths = [
        (0, "obj/m01/m01_BM.tex".to_owned()),
        (1, "stage/st01/sky.tex".to_owned()),
    ];
    let found = palette::matches(
        "obj tex",
        &Selection::default(),
        Searched {
            objects: objects.into_iter(),
            paths: paths.into_iter(),
        },
        &Recent::default(),
        20,
    );
    assert_eq!(
        found.iter().map(|line| line.item).collect::<Vec<_>>(),
        vec![Item::Path(0)]
    );

    let mut harness = window(VersionList::Absent);
    harness.key_combination_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, &[Key::P]);
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::TextInput, "Palette query")
            .is_focused()
    );
    // Moving focus to another input is not stolen back on subsequent frames.
    harness
        .get_by_role_and_label(Role::TextInput, "Search")
        .focus();
    harness.run();
    assert!(
        !harness
            .get_by_role_and_label(Role::TextInput, "Palette query")
            .is_focused()
    );
    // Ctrl+Shift+P again closes the palette.
    harness.key_combination_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, &[Key::P]);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, "Palette query")
            .is_none()
    );
}

#[rstest]
#[case::prefixed("0x1000", Ok(0x1000))]
#[case::upper("0X20", Ok(0x20))]
#[case::bare("ff", Ok(0xff))]
#[case::empty("   ", Err("enter a hex offset"))]
#[case::bad("0xzz", Err("invalid hex offset `0xzz`"))]
fn hex_offset_parsing(#[case] input: &str, #[case] expected: Result<usize, &str>) {
    assert_eq!(
        content::parse_hex_offset(input),
        expected.map_err(str::to_owned)
    );
}

#[test]
fn hex_ascii_column_and_offset_jump_and_fields_ps4_search() {
    let mut big = vec![0u8; content::PAGE * 2 + 32];
    big[0..4].copy_from_slice(b"TEX\0");
    big[4..8].copy_from_slice(b"ABCD");
    let page0 = content::hex_page(&big, 0);
    assert!(page0.contains("|TEX.ABCD........|"), "{page0}");
    assert_eq!(content::page_of_offset(content::PAGE + 16, big.len()), 1);

    let client = synthetic().archive(
        "big.arc",
        &[ArchiveEntry {
            path: "big\\blob",
            class: "rTexture",
            bytes: big,
        }],
    );
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("cipher keys");
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = build_harness(explorer);
    type_into(&mut harness, "Search", "blob");
    harness.get_by_label_contains("blob.tex").click();
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "Hex").click();
    harness.run();
    type_into(&mut harness, "Hex offset", "0x1000");
    harness.get_by_label("Jump").click();
    harness.run();
    assert_eq!(harness.state().state.hex_page, 1);
    harness.get_by_label("page 2 of 3");

    // Fields tab shows PS4 columns and filters rows.
    harness.get_by_role_and_label(Role::Tab, "Fields").click();
    harness.run();
    harness.get_by_label("PS4 offset");
    harness.get_by_label("PS4 width");
    type_into(&mut harness, "Field search", "width");
    assert_eq!(harness.state().state.view_state.fields_filter, "width");
}

#[test]
fn debounced_tree_search_and_inline_clear() {
    let mut debounce = Debounce::new(0.15);
    debounce.edit(1.0);
    assert!(!debounce.poll(1.10));
    debounce.edit(1.10);
    assert!(!debounce.poll(1.20));
    assert!(debounce.poll(1.26));
    assert!(!debounce.poll(1.50));

    let mut harness = window(VersionList::Absent);
    harness.state_mut().set_search_debounce(0.15);
    harness
        .get_by_role_and_label(Role::TextInput, "Search")
        .focus();
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, "Search")
        .type_text("sky");
    // Step once: still debouncing, not yet filtered down to 1.
    harness.step();
    assert_eq!(harness.state().state.matching.len(), 4);
    // Inline clear resets immediately.
    harness.get_by_label("×").click();
    harness.run();
    assert_eq!(harness.state().state.filter.text, "");
    assert_eq!(harness.state().state.matching.len(), 4);
}

struct FakeSpeaker {
    playing: bool,
}

impl Speaker for FakeSpeaker {
    fn play(&mut self, _sound: &Sound, _from: usize) -> Result<(), String> {
        self.playing = true;
        Ok(())
    }
    fn pause(&mut self) {
        self.playing = false;
    }
    fn resume(&mut self) {
        self.playing = true;
    }
    fn stop(&mut self) {
        self.playing = false;
    }
    fn played(&self) -> usize {
        0
    }
    fn ended(&self) -> bool {
        false
    }
    fn set_volume(&mut self, _volume: f32) {}
}

fn pcm16_wave() -> Vec<u8> {
    let mut format = Vec::new();
    for half in [1u16, 1u16] {
        format.extend(half.to_le_bytes());
    }
    for word in [8_000u32, 16_000u32] {
        format.extend(word.to_le_bytes());
    }
    for half in [2u16, 16u16] {
        format.extend(half.to_le_bytes());
    }
    let data: Vec<u8> = [0i16; 800]
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect();
    let mut body = b"WAVE".to_vec();
    for (id, chunk) in [(*b"fmt ", format), (*b"data", data)] {
        body.extend(id);
        body.extend(
            u32::try_from(chunk.len())
                .expect("small chunk")
                .to_le_bytes(),
        );
        body.extend(chunk);
    }
    let mut file = b"RIFF".to_vec();
    file.extend(u32::try_from(body.len()).expect("small wave").to_le_bytes());
    file.extend(body);
    file
}

#[test]
fn space_toggles_sound_playback_and_menus_work() {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("cipher keys");
    explorer.settings.remember_client("D:/clients/ddon");
    let sound_bytes = pcm16_wave();
    let client = synthetic().archive(
        "sound/se/test.arc",
        &[ArchiveEntry {
            path: "sound\\se\\ping",
            class: "rSoundSourceMSADPCM",
            bytes: sound_bytes,
        }],
    );
    explorer
        .state
        .set_audio(Audio::Device(Box::new(FakeSpeaker { playing: false })));
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = build_harness(explorer);

    // Help -> Keyboard shortcuts opens the cheat sheet.
    harness.get_by_label("Help").click();
    harness.run();
    harness.get_by_label("Keyboard shortcuts").click();
    harness.run();
    assert!(harness.state().show_shortcuts_help);
    harness.get_by_label("Close").click();
    harness.run();
    assert!(!harness.state().show_shortcuts_help);

    // File -> Recent clients requests opening the saved path.
    harness.get_by_label("File").click();
    harness.run();
    harness.get_by_label("Recent clients").hover();
    harness.run();
    harness.get_by_label("D:/clients/ddon").click();
    harness.run();
    assert_eq!(
        harness.state_mut().take_request(),
        Some(Request::OpenPath("D:/clients/ddon".to_owned()))
    );

    // Sound tab Space toggles play/pause.
    type_into(&mut harness, "Search", "ping");
    harness.get_by_label_contains("ping.xsew").click();
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "Sound").click();
    harness.run();
    // Defocus Search so Space goes to the Sound player.
    harness.get_by_role_and_label(Role::Tab, "Sound").focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run_steps(2);
    assert_eq!(harness.state().state.player.status, Status::Playing);
    harness.key_press(Key::Space);
    harness.run_steps(2);
    assert_eq!(harness.state().state.player.status, Status::Paused);
}

#[rstest]
#[case::zero(0, "0 B")]
#[case::bytes(420, "420 B")]
#[case::kib(1536, "1.5 KiB")]
#[case::mib(2 * 1024 * 1024, "2.0 MiB")]
#[case::gib(2 * 1024 * 1024 * 1024, "2.00 GiB")]
fn format_bytes_formats_sizes(#[case] bytes: u64, #[case] expected: &str) {
    assert_eq!(ux::format_bytes(bytes), expected);
}
