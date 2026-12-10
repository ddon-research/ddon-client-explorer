//! Tests for command palette panes, keyboard shortcuts, `Ctrl+S`, map tab auto-focus,
//! `Screenshot3d` availability, and `MaterialStatus` / `ErosionState` UI selectors.

use crate::common::{BUILD, at_once, client_of, no_repaint, stage_client};
use crate::drawn::{type_into, window};
use ddon_client::archive_list::{
    ArchiveList, ArchiveListArray, ArchiveListNode, ArchiveListTag, ListBlock,
};
use ddon_client::core::{RelOffset, Resource};
use ddon_client::dti::{ResPathId, type_id_of_class};
use ddon_client::enemy as client_enemy;
use ddon_client::gui_message::{GuiMessage, Index, Package};
use ddon_client::map::spot::{MapSpotData, Spot, Spots};
use ddon_client::map::{FieldMapData, FieldMapPoints, GuiMapSetting, MapData, MapSetting};
use ddon_client::model::ModelFile;
use ddon_client::montage::parts::{MontageRecord, Part};
use ddon_client::montage_em::{ModelMontageEm, MontageEm};
use ddon_client::shader::Shader;
use ddon_client::tbl2::types::{Array, Bool, F32, List};
use ddon_client::tbl2::{CEnemyGroup, CEnemyGroupCEmList, EnemyGroup, Tbl2Body};
use ddon_client::{BuildNumber, Layout, Text};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::{ArchiveEntry, material_file, texture as sample_tex};
use ddon_client_test::fixture::model::{effect as model_effect, extra as model_extra, model};
use ddon_export::enemy::{DEFAULT_EROSION_ACTIVE_SCALE, ErosionState};
use ddon_export::model::{MaterialStatus, StatusPreset};
use ddon_gui::export_io::{self, ExportPayload, ModelContainer, ModelStatusPreset};
use ddon_gui::model3d::EFFECT_FILE;
use ddon_gui::objects::Kind;
use ddon_gui::palette::{
    self, Action, ClientShown, ExportAction, FileShown, Selection, StageShown,
};
use ddon_gui::state::{Flat, State};
use ddon_gui::ui::{Explorer, Pane, Request};
use ddon_gui::ux::ShortcutsHelp;
use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers};
use egui_dock::DockState;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;
use std::collections::BTreeMap;
use std::sync::Arc;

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

fn open_explorer(client: &SyntheticClient) -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("explorer builds");
    explorer.set_search_debounce(0.0);
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 860.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut Explorer| app.ui(ui), explorer);
    harness.run();
    harness
}

fn select_slashed(state: &mut State, slashed: &str) {
    let idx = state
        .tree
        .entries
        .iter()
        .position(|e| e.slashed() == slashed)
        .expect("entry found in tree");
    state.select(idx);
    state.receive();
}

fn effect_bytes() -> Vec<u8> {
    let mut eff = model_effect(&model_extra(vec![], &[]));
    if let Some(Some(object)) = eff.objects.get_mut(2) {
        object.kind = ddon_client::shader::CBUFFER;
    }
    Shader::V33(eff).write(Layout::Pc).expect("effect writes")
}

fn active_content_tab(dock: &DockState<Pane>) -> Pane {
    let path = dock.find_tab(&Pane::Text).expect("Text tab present");
    let leaf = dock[path.surface][path.node]
        .get_leaf()
        .expect("content leaf");
    leaf.tabs[leaf.active.0]
}

fn expect_folder(payload: ExportPayload) -> BTreeMap<String, Vec<u8>> {
    match payload {
        ExportPayload::Folder { files, .. } => files,
        other => {
            assert!(
                matches!(other, ExportPayload::Folder { .. }),
                "expected Folder, got {other:?}"
            );
            BTreeMap::new()
        }
    }
}

#[rstest]
#[case::table_pane(Pane::Table, "Alt+T", Some("rGUIMessage"), StageShown::None, false)]
#[case::table_refused_material(Pane::Table, "Alt+T", Some("rMaterial"), StageShown::None, true)]
#[case::inspector_material(Pane::Inspector, "Alt+I", Some("rMaterial"), StageShown::None, false)]
#[case::inspector_refused_texture(
    Pane::Inspector,
    "Alt+I",
    Some("rTexture"),
    StageShown::None,
    true
)]
#[case::changes_always(Pane::Changes, "Alt+C", None, StageShown::None, false)]
fn palette_includes_table_inspector_changes(
    #[case] pane: Pane,
    #[case] shortcut: &str,
    #[case] class: Option<&'static str>,
    #[case] stage: StageShown,
    #[case] refused: bool,
) {
    assert!(palette::PANES.contains(&pane));
    let action = Action::Show(pane);
    assert_eq!(
        action.shortcut().map(palette::Shortcut::text).as_deref(),
        Some(shortcut)
    );
    let selection = Selection {
        client: Some(ClientShown { rom: Some("rom") }),
        file: class.map(|c| FileShown {
            class: c,
            path: "a\\b",
            archive: "a.arc",
        }),
        object: None,
        stage,
        filtered: false,
        text_read: true,
    };
    assert_eq!(action.refusal(&selection).is_some(), refused);
}

#[rstest]
#[case::model(Some("rModel"), StageShown::None, false)]
#[case::collision(Some("rCollision"), StageShown::None, false)]
#[case::obj_collision(Some("rObjCollision"), StageShown::None, false)]
#[case::nav_mesh(Some("rNavigationMesh"), StageShown::None, false)]
#[case::motion_list(Some("rMotionList"), StageShown::None, false)]
#[case::camera_list(Some("rCameraList"), StageShown::None, false)]
#[case::stage_or_preview_shown(None, StageShown::Shown, false)]
#[case::texture_refused(Some("rTexture"), StageShown::None, true)]
#[case::none_refused(None, StageShown::None, true)]
fn screenshot_3d_enabled_for_all_3d_kinds(
    #[case] class: Option<&'static str>,
    #[case] stage: StageShown,
    #[case] refused: bool,
) {
    let selection = Selection {
        client: Some(ClientShown { rom: Some("rom") }),
        file: class.map(|c| FileShown {
            class: c,
            path: "a\\b",
            archive: "a.arc",
        }),
        object: None,
        stage,
        filtered: false,
        text_read: false,
    };
    assert_eq!(
        Action::Export(ExportAction::Screenshot3d)
            .refusal(&selection)
            .is_some(),
        refused
    );
}

#[test]
fn shortcuts_help_and_ctrl_s_and_map_tab_auto_focus_work() {
    assert!(ShortcutsHelp::ENTRIES.iter().any(|e| e.keys == "Ctrl+Z"));
    assert!(
        ShortcutsHelp::ENTRIES
            .iter()
            .any(|e| e.keys.contains("Ctrl+Y") && e.keys.contains("Ctrl+Shift+Z"))
    );
    assert!(ShortcutsHelp::ENTRIES.iter().any(|e| e.keys == "Ctrl+S"));

    let mut harness = window(VersionList::Absent);
    type_into(&mut harness, "Search", "m01");
    harness.get_by_label_contains("m01.mrl").click();
    harness.run();

    // Selecting Map while viewing rMaterial (where Pane::Picture was hidden) auto-focuses 2D.
    harness.state_mut().state.game.flat = Flat::Map;
    harness.run_steps(2);
    assert_eq!(active_content_tab(harness.state().dock()), Pane::Picture);
    harness.state_mut().state.game.flat = Flat::File;
    harness.run();

    harness.key_combination_modifiers(Modifiers::ALT, &[Key::C]);
    harness.run();
    assert_eq!(active_content_tab(harness.state().dock()), Pane::Changes);

    let adjust = ddon_client::tbl2::AdjustParam::V256(ddon_client::tbl2::Tbl2Body {
        head: (),
        records: vec![ddon_client::tbl2::CAdjustParam { param: F32(1.5) }],
    })
    .write(Layout::Pc)
    .expect("adjust writes");
    let client = SyntheticClient::pc(BuildNumber::new(BUILD)).archive(
        "param/test.arc",
        &[ArchiveEntry {
            path: "param\\adjust",
            class: "rAdjustParam",
            bytes: adjust,
        }],
    );
    let mut h = open_explorer(&client);
    select_slashed(&mut h.state_mut().state, "param/adjust.ajp");
    h.run();
    if let Some(tab) = h.state().dock().find_tab(&Pane::Text) {
        let _ = h.state_mut().dock_mut().set_active_tab(tab);
    }
    h.run();
    h.get_by_label("Edit JSON").click();
    h.run();
    if let Some(draft) = h.state_mut().state.edits.draft.as_mut() {
        draft.text = draft.text.replace("1.5", "4.25");
    }
    h.key_combination_modifiers(Modifiers::COMMAND, &[Key::S]);
    h.run();
    assert!(h.state().state.edits.draft.is_none());
    assert_eq!(h.state().state.edits.stack.dirty_count(), 1);

    h.key_combination_modifiers(Modifiers::COMMAND, &[Key::S]);
    h.run();
    assert!(matches!(
        h.state_mut().take_request(),
        Some(Request::SaveMod(_))
    ));
}

#[rstest]
#[case::own(ModelStatusPreset::Own, MaterialStatus::MaterialOwn)]
#[case::erosion(ModelStatusPreset::Erosion, MaterialStatus::Preset { preset: StatusPreset::Erosion, intensity: 1.0 })]
#[case::stone(ModelStatusPreset::Stone, MaterialStatus::Preset { preset: StatusPreset::Stone, intensity: 1.0 })]
#[case::freeze(ModelStatusPreset::Freeze, MaterialStatus::Preset { preset: StatusPreset::Freeze, intensity: 1.0 })]
#[case::fire(ModelStatusPreset::FireDamage, MaterialStatus::Preset { preset: StatusPreset::FireDamage, intensity: 1.0 })]
#[case::blood(ModelStatusPreset::BloodStain, MaterialStatus::Preset { preset: StatusPreset::BloodStain, intensity: 1.0 })]
fn model_status_presets_map_and_export(
    #[case] preset: ModelStatusPreset,
    #[case] expected: MaterialStatus,
) {
    assert_eq!(MaterialStatus::from(preset), expected);
    let mod_bytes = ModelFile::V210(model(&model_extra(vec![], &[]), 0))
        .write(Layout::Pc)
        .expect("model writes");
    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose(EFFECT_FILE, effect_bytes())
        .archive(
            "obj/m02.arc",
            &[
                ArchiveEntry {
                    path: "obj\\m02\\m02",
                    class: "rModel",
                    bytes: mod_bytes,
                },
                ArchiveEntry {
                    path: "obj\\m02\\m02",
                    class: "rMaterial",
                    bytes: material_file(&[]),
                },
            ],
        );
    let mut state = open_state(&client);
    select_slashed(&mut state, "obj/m02/m02.mod");
    state.model_status = preset;
    let files = expect_folder(export_io::export_model(&state, ModelContainer::Gltf).expect("gltf"));
    assert!(files.contains_key("m02.gltf"));
}

fn enemy_name_gmd() -> Vec<u8> {
    let key = |name: &str, index| Index {
        index,
        same_hash_different_name: None,
        hash_a: None,
        hash_b: None,
        name: Text::from(name),
        link: None,
    };
    GuiMessage::V10302(Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("enemy_name"),
        hash_table: None,
        indices: vec![key("ENEMY_NAME_010100", 0)],
        messages: vec![Text::from("Goblin")],
    })
    .write(Layout::Pc)
    .expect("enemy name gmd")
}

#[expect(
    clippy::too_many_lines,
    reason = "synthetic enemy client fixture constructing archive list, model, montage, and erosion tables"
)]
fn enemy_client() -> SyntheticClient {
    let em = "obj\\em\\em010100\\model\\em010100";
    let mdl = ModelFile::V210(model(&model_extra(vec![], &[]), 0))
        .write(Layout::Pc)
        .expect("model writes");
    let mnt = ModelMontageEm::V2(MontageEm {
        color_num: 0,
        material_num: 0,
        parts: vec![Part {
            no: 0,
            part_type: 1,
            group: 1,
            flg: 0,
        }],
        mindex: vec![Some(0)],
        montages: vec![MontageRecord {
            kind: [0; 32],
            id: 0,
            model_color: -1,
        }],
        cindex: Vec::new(),
    })
    .write(Layout::Pc)
    .expect("montage writes");
    let nd = |res_id: &str, class: &str, path: &str| ArchiveListNode {
        search_id: ddon_client::core::JAMCRC.checksum(res_id.as_bytes()),
        tag_id: client_enemy::tag(0x01_0100),
        res_id: ResPathId::of(
            type_id_of_class(class).expect("class exists"),
            path.as_bytes(),
        )
        .0,
        dbg_res_data: 0,
    };
    let ala = ArchiveListArray::V11(ArchiveList {
        magic_no: 0,
        conv_hash: 0,
        target_tag_no: 0x7f,
        tags: vec![ArchiveListTag {
            arc_path: RelOffset(Some(0)),
            tag_id: client_enemy::tag(0x01_0100),
            group: 0,
            kind: 0,
            node_num: 2,
            node_array: RelOffset(Some(12)),
        }],
        data: vec![
            ListBlock::Path(Text::from("EM\\EM010100")),
            ListBlock::Nodes(vec![
                nd("RES_ID_MODEL", "rModel", em),
                nd("RES_ID_MONTAGE", "rDDOModelMontageEm", em),
            ]),
        ],
    })
    .write(Layout::Pc)
    .expect("ala writes");
    let pal = client_enemy::list_path(client_enemy::tag(0x01_0100));
    let emg = EnemyGroup::V1(Tbl2Body {
        head: (),
        records: vec![CEnemyGroup {
            enemy_group_id: 1,
            msg_index: 0,
            em_list: List(vec![CEnemyGroupCEmList { em_id: 0x01_0100 }]),
        }],
    })
    .write(Layout::Pc)
    .expect("emg writes");
    SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose(EFFECT_FILE, effect_bytes())
        .archive(
            "ui/gui_cmn.arc",
            &[
                ArchiveEntry {
                    path: "param\\enemy_group",
                    class: "rEnemyGroup",
                    bytes: emg,
                },
                ArchiveEntry {
                    path: "ui\\00_message\\enemy\\enemy_name",
                    class: "rGUIMessage",
                    bytes: enemy_name_gmd(),
                },
            ],
        )
        .archive(
            "ala.arc",
            &[ArchiveEntry {
                path: &pal,
                class: "rArchiveListArray",
                bytes: ala,
            }],
        )
        .archive(
            "EM/EM010100.arc",
            &[
                ArchiveEntry {
                    path: em,
                    class: "rModel",
                    bytes: mdl,
                },
                ArchiveEntry {
                    path: em,
                    class: "rDDOModelMontageEm",
                    bytes: mnt,
                },
            ],
        )
}

#[test]
fn material_status_and_enemy_erosion_ui_selectors_drive_exports() {
    let client = enemy_client();
    let mut harness = open_explorer(&client);

    select_slashed(
        &mut harness.state_mut().state,
        "obj/em/em010100/model/em010100.mod",
    );
    if let Some(tab) = harness.state().dock().find_tab(&Pane::Model) {
        let _ = harness.state_mut().dock_mut().set_active_tab(tab);
    }
    harness.run();
    harness.get_by_label("Material status").click();
    harness.run();
    harness.get_by_label("Stone").click();
    harness.run();
    assert_eq!(harness.state().state.model_status, ModelStatusPreset::Stone);

    harness.get_by_role_and_label(Role::Tab, "Objects").click();
    harness.run_steps(4);
    harness.get_by_label_contains("Enemies").click();
    harness.run_steps(4);
    harness.get_by_label_contains("0x010100").click();
    harness.run_steps(6);
    harness.get_by_label("Erosion").click();
    harness.run();
    harness.get_by_label("Active").click();
    harness.run_steps(6);
    assert_eq!(
        harness.state().state.game.enemy_erosion,
        ErosionState::Active
    );

    harness.get_by_label("Export Enemy glTF...").click();
    harness.run();
    let req = harness.state_mut().take_request();
    let Some(Request::Export(ExportPayload::Folder { files, .. })) = req else {
        assert!(
            matches!(req, Some(Request::Export(ExportPayload::Folder { .. }))),
            "expected Folder, got {req:?}"
        );
        return;
    };
    let scene_json: serde_json::Value =
        serde_json::from_slice(files.get("em010100.gltf").expect("enemy gltf"))
            .expect("valid gltf json");
    let has_erosion_scale = scene_json["nodes"].as_array().is_some_and(|nodes| {
        nodes.iter().any(|n| {
            n["scale"].as_array().is_some_and(|s| {
                s.len() == 3
                    && s.iter().all(|v| {
                        v.as_f64().is_some_and(|x| {
                            (x - f64::from(DEFAULT_EROSION_ACTIVE_SCALE)).abs() < 1e-4
                        })
                    })
            })
        })
    });
    assert!(
        has_erosion_scale,
        "active erosion root scale missing: {scene_json}"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "end-to-end synthetic map client fixture and window harness assertion"
)]
fn map_choice_from_objects_auto_focuses_picture_tab() {
    let folder = "ui\\02_map\\map\\m00";
    let gmp = GuiMapSetting::V6(MapSetting {
        center: Array([F32(512.0), F32(256.0)]),
        floor_base_id: 0,
        floor_base_size_id: 0,
        texture_num_x: 1,
        texture_num_y: 1,
        rect: [0; 4],
        foundation_scale: F32(0.0),
        offset_pos_x: F32(0.0),
        offset_pos_y: F32(0.0),
        use_id_tex: Bool(false),
        data: List(vec![MapData {
            shape: None,
            floor_id: 0,
        }]),
    })
    .write(Layout::Pc)
    .expect("gmp writes");
    let spots = MapSpotData::V0(Spots {
        data: List(vec![Spot {
            pos: Array([F32(0.0), F32(0.0), F32(0.0)]),
            mess_id: 0,
            floor_no: 0,
            group_no: 0,
            floor_check: Bool(false),
        }]),
    })
    .write(Layout::Pc)
    .expect("spots write");
    let points = FieldMapData::V18(FieldMapPoints { data: List(vec![]) })
        .write(Layout::Pc)
        .expect("points write");
    let client = stage_client()
        .archive(
            "ui/02_map/map/m00/m00.arc",
            &[ArchiveEntry {
                path: &format!("{folder}\\m00"),
                class: "rGUIMapSetting",
                bytes: gmp,
            }],
        )
        .archive(
            "ui/02_map/map/m00/m00_0000_0000.arc",
            &[
                ArchiveEntry {
                    path: &format!("{folder}\\m00_0000_0000"),
                    class: "rTexture",
                    bytes: sample_tex(),
                },
                ArchiveEntry {
                    path: &format!("{folder}\\m00_0000_0000"),
                    class: "rFieldMapData",
                    bytes: points,
                },
            ],
        )
        .archive(
            "ui/gui_cmn/msd/st0001_msd.arc",
            &[ArchiveEntry {
                path: "ui\\gui_cmn\\msd\\st0001",
                class: "rMapSpotData",
                bytes: spots,
            }],
        );
    let mut harness = open_explorer(&client);
    let mrl_idx = harness
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rStageInfo");
    if let Some(idx) = mrl_idx {
        harness.state_mut().state.select(idx);
        harness.run();
    }
    let map_idx = harness
        .state()
        .state
        .game
        .catalogue
        .as_ref()
        .and_then(|c| c.objects.iter().position(|o| o.kind == Kind::Map))
        .expect("map object in catalogue");
    harness.state_mut().state.choose(map_idx);
    harness.run_steps(4);
    assert_eq!(active_content_tab(harness.state().dock()), Pane::Picture);
}
