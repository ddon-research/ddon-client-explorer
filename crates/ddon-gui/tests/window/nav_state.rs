//! Window navigation, tab visibility, auto-open object modes, Activity Log, and Wave 14
//! stage sector / auxiliary-vs-missing tests.

use crate::common::{BUILD, at_once, client_of, no_repaint, records_of, stage_client};
use ddon_client::core::{RelOffset, Resource};
use ddon_client::dti::type_id_of_class;
use ddon_client::effect_list::EffectList;
use ddon_client::gui_message::{GuiMessage, Index as GmdIndex, Package};
use ddon_client::scheduler::{MetaText, Name, Schedule, Scheduler, Track};
use ddon_client::xfs::{Bytes, ObjectType, Scenario, TypedClass, TypedValues, TypedXfs, XfsFile};
use ddon_client::{BuildNumber, Layout, Text};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::{ArchiveEntry, texture};
use ddon_client_test::fixture::gui::{Named, screen};
use ddon_client_test::fixture::stage::{SCENERY, STAGE, STAGE_NAME};
use ddon_export::stage::{StageLight, StageLightKind};
use ddon_gui::objects::Kind;
use ddon_gui::stage_scene::{self, SectorFilter, stage_light_to_scene_light};
use ddon_gui::state::{ActivitySeverity, Flat, NavTarget, ObjectViewMode, Viewing};
use ddon_gui::tabs::{self, ContentMode};
use ddon_gui::ui::{Explorer, Pane};
use ddon_render::plan::SceneLight;
use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::sync::Arc;

fn open_harness(client: &SyntheticClient) -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("cipher keys");
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1200.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, exp: &mut Explorer| exp.ui(ui), explorer);
    harness.run_steps(6);
    harness
}

fn active_tab(harness: &mut Harness<'static, Explorer>) -> Option<Pane> {
    let dock = harness.state_mut().dock_mut();
    let path = dock
        .find_tab(&Pane::Changes)
        .or_else(|| dock.find_tab(&Pane::Text))?;
    let leaf = dock[path.surface][path.node].get_leaf()?;
    leaf.tabs.get(leaf.active.0).copied()
}

fn gmd_bytes(lines: &[&str]) -> Vec<u8> {
    let indices = lines
        .iter()
        .enumerate()
        .map(|(i, _)| GmdIndex {
            index: u32::try_from(i).expect("index"),
            same_hash_different_name: None,
            hash_a: None,
            hash_b: None,
            name: Text::from(format!("KEY_{i}").as_str()),
            link: None,
        })
        .collect();
    let messages = lines.iter().map(|s| Text::from(*s)).collect();
    GuiMessage::V10302(Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("test_pkg"),
        hash_table: None,
        indices,
        messages,
    })
    .write(Layout::Pc)
    .expect("gmd writes")
}

fn minimal_scenario_bytes() -> Vec<u8> {
    let typed = TypedXfs {
        minor_version: 6,
        max_object_id: 2,
        reserved: 0,
        objects: vec![ObjectType {
            dti: 0x65b2_75e5,
            init: false,
            reserved: 0,
            properties: vec![
                ddon_client::xfs::Property {
                    name: "mName".into(),
                    kind: 14,
                    attr: 0,
                    bytes: Bytes::Pointer,
                    disable: false,
                    offset: 0,
                    count: 0,
                    setter: 0,
                    setcount: 0,
                },
                ddon_client::xfs::Property {
                    name: "mpElementList".into(),
                    kind: 2,
                    attr: 0,
                    bytes: Bytes::Pointer,
                    disable: false,
                    offset: 0,
                    count: 0,
                    setter: 0,
                    setcount: 0,
                },
            ],
        }],
        root: TypedClass::Instance {
            object: 0,
            id: 0,
            properties: vec![
                TypedValues::Strings(vec![Text::from("q0001_talk")]),
                TypedValues::Classes(vec![TypedClass::Null { inst: false, id: 0 }]),
            ],
        },
    };
    Scenario(XfsFile::V15(typed.graph().expect("valid scenario")))
        .write(Layout::Pc)
        .expect("scenario writes")
}

const MINIMAL_EFL_JSON: &str = r#"{"V20120306":{"base_fps":60.0,"unit_generator_type":0,"unit_move_type":0,"joint_share":0,"header_0415":0,"header_1616":0,"header_3218":0,"header_321c":0,"offsets":[0,0,0,0],"params":{"index":[{"generator":{"joint_index":0,"offset":0},"particle":{"particle_type":0,"offset":0},"life":{"generator_type":0,"life_type":0,"offset":0},"moves":{"move_type":0,"particle_alternative_flag":0,"offset":0}}],"joints":[],"records":[]}}}"#;

fn choose_first_of(harness: &mut Harness<'static, Explorer>, kind: Kind) {
    let at = harness
        .state()
        .state
        .game
        .catalogue
        .as_ref()
        .and_then(|c| c.objects.iter().position(|o| o.kind == kind))
        .expect("object of kind in catalogue");
    harness.state_mut().state.game.kind = Some(kind);
    harness.state_mut().state.choose(at);
    harness.run_steps(6);
}

#[test]
fn maps_to_quests_resets_flat_and_clears_stale_selection() {
    let mut client = stage_client();
    client = client.archive(
        "quest/q00000001.arc",
        &[ArchiveEntry {
            path: "ui\\00_message\\quest_info\\q00000001_00",
            class: "rGUIMessage",
            bytes: gmd_bytes(&["First Quest"]),
        }],
    );
    let mut harness = open_harness(&client);

    let gmd_entry = harness
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.slashed().contains("q00000001_00"))
        .expect("quest talk gmd");
    harness.state_mut().state.select(gmd_entry);
    harness.run_steps(4);
    assert!(harness.state().state.selected.is_some());

    // Switch to Map: clears selected .gmd and sets Flat::Map.
    choose_first_of(&mut harness, Kind::Map);
    assert!(harness.state().state.selected.is_none());
    assert_eq!(harness.state().state.game.flat, Flat::Map);

    // Switch to Quest: resets Flat::File so "Planning the map" spinner never persists.
    choose_first_of(&mut harness, Kind::Quest);
    assert_eq!(harness.state().state.game.flat, Flat::File);
    assert!(harness.state().state.game.map.is_none());
    assert!(harness.state().state.selected.is_none());
    assert!(
        harness
            .query_by_label_contains("Planning the map")
            .is_none()
    );
}

#[test]
fn back_navigation_returns_from_clicked_stage_texture_to_stage_3d() {
    let mut harness = open_harness(&stage_client());
    harness.get_by_role_and_label(Role::Tab, "Objects").click();
    harness.run_steps(4);

    let btn = format!("{STAGE_NAME} ({STAGE})");
    harness.get_by_role_and_label(Role::Button, &btn).click();
    harness.run_steps(8);
    assert_eq!(harness.state().state.game.viewing, Viewing::Stage);
    assert!(harness.state().state.game.stage_shown().is_some());
    assert_eq!(active_tab(&mut harness), Some(Pane::Model));

    // Click a stage file listed inside the Stage panel.
    harness
        .get_by_label_contains(&format!("unit md01 mpModel {SCENERY}"))
        .click();
    harness.run_steps(6);
    assert_eq!(harness.state().state.game.viewing, Viewing::File);
    assert!(harness.state().state.selected.is_some());
    assert!(harness.state().state.history.can_back());

    // Toolbar Back restores Stage 3D and focuses 3D tab.
    harness
        .get_all_by_role_and_label(Role::Button, "Back")
        .next()
        .expect("toolbar Back")
        .click();
    harness.run_steps(6);
    assert_eq!(harness.state().state.game.viewing, Viewing::Stage);
    assert!(harness.state().state.game.stage_shown().is_some());
    assert!(harness.state().state.selected.is_none());
    assert_eq!(active_tab(&mut harness), Some(Pane::Model));
    assert_eq!(
        harness.state().state.history.current(),
        Some(&NavTarget::Object {
            kind: Kind::Stage,
            id: STAGE.to_string(),
            view: ObjectViewMode::Stage3d,
        })
    );

    // Alt+Right steps forward to the file again without creating duplicate entries.
    let history_len = harness.state().state.history.len();
    harness.key_combination_modifiers(Modifiers::ALT, &[Key::ArrowRight]);
    harness.run_steps(6);
    assert_eq!(harness.state().state.history.len(), history_len);
    assert!(harness.state().state.selected.is_some());

    // Alt+Left steps back to Stage 3D.
    harness.key_combination_modifiers(Modifiers::ALT, &[Key::ArrowLeft]);
    harness.run_steps(6);
    assert_eq!(harness.state().state.game.viewing, Viewing::Stage);
    assert!(harness.state().state.selected.is_none());
}

#[test]
fn screens_effects_and_scenarios_auto_select_and_focus_right_pane() {
    let efl_bytes = serde_json::from_str::<EffectList>(MINIMAL_EFL_JSON)
        .expect("efl json")
        .write(Layout::Pc)
        .expect("efl writes");
    let tex = Named::Texture {
        rtype: 0,
        path: Some("ui\\00_test\\tex_ID"),
    };
    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .archive(
            "ui/test_screen.arc",
            &[
                ArchiveEntry {
                    path: "ui\\00_test\\screen",
                    class: "rGUI",
                    bytes: screen(&[tex]),
                },
                ArchiveEntry {
                    path: "ui\\00_test\\tex_ID",
                    class: "rTexture",
                    bytes: texture(),
                },
            ],
        )
        .archive(
            "effect_common.arc",
            &[ArchiveEntry {
                path: "effect\\efl\\fire",
                class: "rEffectList",
                bytes: efl_bytes,
            }],
        )
        .archive(
            "quest/q0001.arc",
            &[ArchiveEntry {
                path: "quest\\q0001\\talk",
                class: "rScenario",
                bytes: minimal_scenario_bytes(),
            }],
        );

    assert_eq!(Kind::Scene.title(), "Scenarios");
    let mut harness = open_harness(&client);

    // Choosing a Screen auto-selects its rGUI entry and focuses 2D.
    choose_first_of(&mut harness, Kind::Gui);
    assert_eq!(
        harness
            .state()
            .state
            .selected
            .as_ref()
            .map(|s| s.entry.class),
        Some("rGUI")
    );
    assert_eq!(active_tab(&mut harness), Some(Pane::Picture));

    // Choosing an Effect auto-selects its primary .efl entry and focuses 3D.
    choose_first_of(&mut harness, Kind::Effect);
    assert_eq!(
        harness
            .state()
            .state
            .selected
            .as_ref()
            .map(|s| s.entry.class),
        Some("rEffectList")
    );
    assert_eq!(active_tab(&mut harness), Some(Pane::Model));

    // Choosing a Scenario auto-selects its .sce entry and focuses Inspector.
    choose_first_of(&mut harness, Kind::Scene);
    assert_eq!(
        harness
            .state()
            .state
            .selected
            .as_ref()
            .map(|s| s.entry.class),
        Some("rScenario")
    );
    assert_eq!(active_tab(&mut harness), Some(Pane::Inspector));
}

#[test]
fn inapplicable_no_record_selected_tabs_hide_cleanly() {
    assert!(!tabs::applies_class(None, Pane::Text));
    assert!(!tabs::applies_class(None, Pane::Fields));
    assert!(!tabs::applies_class(None, Pane::Hex));
    assert!(!tabs::applies_class(None, Pane::Dependencies));
    assert!(!tabs::applies_class(None, Pane::Table));
    assert!(tabs::applies_class(None, Pane::Changes));
    assert!(!tabs::applies_mode(ContentMode::StagePreview, Pane::Text));
    assert!(tabs::applies_mode(ContentMode::StagePreview, Pane::Model));
    assert!(tabs::applies_mode(ContentMode::StagePreview, Pane::Changes));

    let mut harness = open_harness(&stage_client());
    assert!(harness.state().state.selected.is_none());
    for hidden in ["Text", "Fields", "Hex", "Dependencies", "Table"] {
        assert!(
            harness.query_by_role_and_label(Role::Tab, hidden).is_none(),
            "{hidden} should be hidden when nothing is selected"
        );
    }
    assert!(
        harness
            .query_by_label_contains("No record selected")
            .is_none()
    );
    harness.get_by_role_and_label(Role::Tab, "Changes");

    // Stage 3D preview shows 3D and Changes without empty Text/Fields/Hex tabs.
    choose_first_of(&mut harness, Kind::Stage);
    assert!(harness.state().state.game.stage_shown().is_some());
    assert_eq!(active_tab(&mut harness), Some(Pane::Model));
    for hidden in ["Text", "Fields", "Hex", "Dependencies"] {
        assert!(
            harness.query_by_role_and_label(Role::Tab, hidden).is_none(),
            "{hidden} should be hidden during Stage 3D preview"
        );
    }
}

#[test]
fn activity_log_captures_events_and_toggles_in_status_and_view_menu() {
    let mut harness = open_harness(&stage_client());
    assert!(!harness.state().state.activity.is_empty());
    assert!(harness.state().state.activity.total_unread_alerts() > 0);
    assert!(!harness.state().state.activity.open);

    harness.state_mut().state.edits.last_io_notice = Some(ddon_gui::edit::IoNotice {
        is_error: true,
        message: "Save failed test".to_owned(),
    });
    harness
        .state_mut()
        .state
        .log_activity(ActivitySeverity::Warning, "test", "Synthetic warning");
    harness.run_steps(2);
    assert!(
        harness
            .state()
            .state
            .activity
            .entries()
            .iter()
            .any(|e| e.message == "Save failed test" && e.severity == ActivitySeverity::Error)
    );

    // Clicking status bar badge opens the Activity Log panel and clears unread alerts.
    harness.get_by_label_contains("Log (").click();
    harness.run_steps(2);
    assert!(harness.state().state.activity.open);
    assert_eq!(harness.state().state.activity.total_unread_alerts(), 0);
    harness.get_by_label("Activity Log");

    // Hide closes it; View -> Activity log re-opens it.
    harness.get_by_role_and_label(Role::Button, "Hide").click();
    harness.run_steps(2);
    assert!(!harness.state().state.activity.open);
    harness.get_by_label("View").click();
    harness.run_steps(2);
    harness.get_by_label("Activity log").click();
    harness.run_steps(2);
    assert!(harness.state().state.activity.open);
}

#[test]
fn stage_light_maps_all_four_variants_to_scene_light() {
    let point = StageLight {
        name: "Torch".to_owned(),
        kind: StageLightKind::Point {
            position: [1.0, 2.0, 3.0],
            day_color: [1.0, 0.8, 0.6],
            night_color: [0.5, 0.4, 0.3],
            start: 2.0,
            end: 8.0,
        },
    };
    assert!(matches!(
        stage_light_to_scene_light(&point),
        SceneLight::Point { position, start, end, .. }
            if (position[0] - 1.0).abs() < 1e-6
                && (position[1] - 2.0).abs() < 1e-6
                && (position[2] - 3.0).abs() < 1e-6
                && (start - 2.0).abs() < 1e-6
                && (end - 8.0).abs() < 1e-6
    ));
    let dir = StageLight {
        name: "Sun".to_owned(),
        kind: StageLightKind::Directional {
            direction: [0.0, 1.0, 0.0],
            day_color: [1.0; 3],
            night_color: [0.1; 3],
        },
    };
    assert!(matches!(
        stage_light_to_scene_light(&dir),
        SceneLight::Directional { .. }
    ));
    let hemi = StageLight {
        name: "Sky".to_owned(),
        kind: StageLightKind::Hemisphere {
            sky_day: [0.5; 3],
            ground_day: [0.2; 3],
            sky_night: [0.1; 3],
            ground_night: [0.05; 3],
        },
    };
    assert!(matches!(
        stage_light_to_scene_light(&hemi),
        SceneLight::Hemisphere { .. }
    ));
    let amb = StageLight {
        name: "Amb".to_owned(),
        kind: StageLightKind::Ambient {
            day_color: [0.3; 3],
            night_color: [0.1; 3],
        },
    };
    assert!(matches!(
        stage_light_to_scene_light(&amb),
        SceneLight::Ambient { .. }
    ));
}

fn stage_client_with_sector() -> SyntheticClient {
    let files = ddon_client_test::fixture::stage::files(
        ddon_client_test::fixture::stage::Collision::Scroll,
    );
    let mut client = SyntheticClient::pc(BuildNumber::new(BUILD));
    for (name, bytes) in files.archives {
        client = client.archive_bytes(name, bytes);
    }
    for (name, bytes) in files.loose {
        client = client.loose(name, bytes);
    }
    let light_sdl = Scheduler::V22(Schedule {
        crc: 0x1234_5678,
        frame_max: 60,
        floor_frame: true,
        reserved: 0,
        base_track: 0,
        meta_data: RelOffset(Some(0)),
        tracks: vec![Track {
            track_type: 1,
            prop_type: 0,
            key_num: None,
            parent_index: 0,
            name: Name::Meta(MetaText {
                at: None,
                text: Text::from("Root"),
            }),
            prop_index: 0,
            unit_group: 0,
            key_frame: RelOffset(None),
            key_value: RelOffset(None),
            keys: Vec::new(),
        }],
    })
    .write(Layout::Pc)
    .expect("light scheduler writes");
    client.archive(
        "stage/st0007/st0007_00.arc",
        &[ArchiveEntry {
            path: "scr\\st0007\\sdl\\ma000_l00",
            class: "rScheduler",
            bytes: light_sdl,
        }],
    )
}

#[test]
fn stage_plan_separates_auxiliary_from_missing_and_maps_lights_and_sectors() {
    let client = stage_client_with_sector();
    let (records, tree) = records_of(&client);
    let effect = ddon_gui::model3d::effect(&records).ok();
    let (plan, meta, _, _) = stage_scene::plan_detailed(
        &records,
        &tree,
        effect.as_ref(),
        &STAGE.to_string(),
        ddon_client::index::StageLayouts::Include,
    )
    .expect("stage plans");
    assert_eq!(meta.sectors.len(), 1);
    assert_eq!(meta.sectors[0].index, 0);
    assert!(meta.auxiliary_count > 0);
    assert_ne!(meta.auxiliary_lines.len(), 0);
    assert_ne!(plan.files.len(), 0);

    let mut harness = open_harness(&client);
    harness.get_by_role_and_label(Role::Tab, "Objects").click();
    harness.run_steps(4);
    choose_first_of(&mut harness, Kind::Stage);
    harness.get_by_label("Load High-Res Sectors");
    {
        let stage = harness
            .state()
            .state
            .game
            .stage
            .as_ref()
            .expect("stage view present");
        assert_eq!(stage.sectors.len(), 1);
        assert_eq!(stage.sector_filter, SectorFilter::BaseOnly);
        assert!(stage.auxiliary_count > 0);
        assert_eq!(stage.sector_choice_index(), 0);
        assert_eq!(stage.sector_filter_for_choice(1), Some(SectorFilter::All));
        assert_eq!(
            stage.sector_filter_for_choice(2),
            Some(SectorFilter::One(0))
        );
    }
    if let Some(stage) = harness.state_mut().state.game.stage.as_mut() {
        stage.plan.lines.clear();
        stage.deferred_count = 0;
    }
    harness.run_steps(2);
    let expected_aux = harness
        .state()
        .state
        .game
        .stage
        .as_ref()
        .expect("stage")
        .auxiliary_count;
    harness.get_by_label(&format!(
        "0 parts missing ({expected_aux} auxiliary non-geometry entries)"
    ));
    harness.get_by_label("Load High-Res Sectors").click();
    harness.run_steps(4);
    assert_eq!(
        harness
            .state()
            .state
            .game
            .stage
            .as_ref()
            .expect("stage")
            .sector_filter,
        SectorFilter::All
    );
    harness.get_by_label("Base Stage Only");
    assert!(SectorFilter::BaseOnly.matches(None));
    assert!(!SectorFilter::BaseOnly.matches(Some(0)));
    assert!(SectorFilter::One(0).matches(Some(0)));
    assert!(!SectorFilter::One(1).matches(Some(0)));
    assert!(SectorFilter::All.matches(Some(0)));
    assert!(type_id_of_class("rScenario").is_some());
}
