//! Unit and `egui_kittest` window tests covering motion/camera glTF/GLB export & import,
//! GUI screen JSON/YAML document export (`--sprites`) & import, stage import into staged edits,
//! event bundle export (`--stage`, `--audio`), shader package program extract/replace/pack, and
//! command-palette / menu refusals.

mod dispatch;
mod dispatch_extra;
mod fixtures;
mod ui;

use crate::common::stage_client;
use ddon_client::Layout;
use ddon_client::camera_list::CameraList;
use ddon_client::core::Resource;
use ddon_client::motion_list::MotionList;
use ddon_client::shader_package::ShaderPackage;
use ddon_client::stage_layout::{Info, StageLayout};
use ddon_client_test::fixture::stage::STAGE;
use ddon_export::document::TextForm;
use ddon_export::gui::{GuiDocument, export_document as export_gui_doc};
use ddon_gui::edit::key_of_selected;
use ddon_gui::export_io::{
    self, ExportPayload, ImportRequest, ModelContainer, StageImportOutcome, StagedImport,
};
use ddon_gui::model3d::EFFECT_FILE;
use ddon_gui::objects::Kind;
use ddon_gui::ui::{Pane, Request};
use egui_kittest::kittest::Queryable;
use fixtures::{
    EVENT_ID, effect_bytes, event_with_stage_client, expect_folder, gui_screen_client, has_ext,
    minimal_vs30_tokens, motion_and_camera_client, open_explorer, open_state, select_slashed,
    shader_package_client,
};
use serde_json::Value;

#[test]
fn motion_export_gltf_glb_and_import_round_trips_and_refuses_errors() {
    let client = motion_and_camera_client();
    let mut state = open_state(&client);
    select_slashed(&mut state, "obj/pl/pl000/motion/pl000.lmt");

    let gltf_files =
        expect_folder(export_io::export_motion(&state, ModelContainer::Gltf).expect("motion gltf"));
    let doc_bytes = gltf_files.get("pl000.gltf").expect("gltf present");
    let sidecar_bytes = gltf_files
        .get("pl000.ddon-motion.json")
        .expect("motion sidecar present");
    let selected = state.selected.as_ref().expect("selected");
    let key = key_of_selected(selected);

    let staged = export_io::import_motion_files(
        key.clone(),
        Layout::Pc,
        "pl000.gltf",
        doc_bytes,
        sidecar_bytes,
        &|uri| {
            gltf_files
                .get(uri)
                .cloned()
                .ok_or_else(|| format!("missing {uri}"))
        },
    )
    .expect("round-trip imports cleanly");
    assert_eq!(staged.class, "rMotionList");
    assert!(staged.label.contains(".lmt"), "label={}", staged.label);
    let parsed = MotionList::read(&staged.bytes, Layout::Pc).expect("compiled lmt parses");
    assert!(
        matches!(parsed, MotionList::V67(_)),
        "expected MotionList::V67"
    );
    if let MotionList::V67(motions) = parsed {
        assert_eq!(motions.motions.len(), 1);
    }

    let glb_files =
        expect_folder(export_io::export_motion(&state, ModelContainer::Glb).expect("motion glb"));
    assert!(glb_files.contains_key("pl000.glb"));
    assert!(glb_files.contains_key("pl000.ddon-motion.json"));

    let model_idx = state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rModel")
        .expect("model entry present");
    let bound_files = expect_folder(
        export_io::export_motion_with_model(&state, ModelContainer::Gltf, Some(model_idx))
            .expect("model-bound motion gltf"),
    );
    assert!(bound_files.contains_key("pl000.gltf"));

    let bad_sidecar = export_io::import_motion_files(
        key.clone(),
        Layout::Pc,
        "pl000.gltf",
        doc_bytes,
        b"{}",
        &|_| Err("no".to_owned()),
    );
    assert!(bad_sidecar.is_err());

    select_slashed(&mut state, "ev/ev001/cam.lcm");
    assert!(export_io::prepare_motion_import(&state).is_err());
}

#[test]
fn camera_export_gltf_glb_and_edited_import_round_trips_into_edit_buffer() {
    let client = motion_and_camera_client();
    let mut state = open_state(&client);
    select_slashed(&mut state, "ev/ev001/cam.lcm");

    let gltf_files =
        expect_folder(export_io::export_camera(&state, ModelContainer::Gltf).expect("camera gltf"));
    let doc_bytes = gltf_files.get("cam.gltf").expect("cam.gltf present");
    let sidecar_bytes = gltf_files
        .get("cam.ddon-camera.json")
        .expect("camera sidecar present");

    let mut gltf_json: Value = serde_json::from_slice(doc_bytes).expect("valid camera gltf json");
    let fov_val = gltf_json["animations"][0]["extras"]["yfov"]["radians"][0]
        .as_f64()
        .expect("animation yfov radian value");
    gltf_json["animations"][0]["extras"]["yfov"]["radians"][0] = Value::from(fov_val + 0.1);
    let edited_doc = serde_json::to_vec(&gltf_json).expect("serializes edited gltf");

    let req = export_io::prepare_camera_import(&state).expect("prepares camera import");
    assert!(matches!(req, ImportRequest::Camera { .. }));

    let key = key_of_selected(state.selected.as_ref().expect("selected"));
    let staged = export_io::import_camera_files(
        key.clone(),
        Layout::Pc,
        "cam.gltf",
        &edited_doc,
        sidecar_bytes,
        &|uri| {
            gltf_files
                .get(uri)
                .cloned()
                .ok_or_else(|| format!("missing {uri}"))
        },
    )
    .expect("camera imports cleanly");
    assert_eq!(staged.class, "rCameraList");
    let parsed = CameraList::read(&staged.bytes, Layout::Pc).expect("compiled lcm parses");
    assert!(
        matches!(parsed, CameraList::V5(_)),
        "expected CameraList::V5"
    );
    if let CameraList::V5(cams) = parsed {
        assert_eq!(cams.cameras.len(), 2);
    }

    state
        .stage_raw_edit(staged.key, staged.class, staged.bytes, None)
        .expect("stages compiled rCameraList");
    assert_eq!(state.edits.stack.dirty_count(), 1);

    let glb_files =
        expect_folder(export_io::export_camera(&state, ModelContainer::Glb).expect("camera glb"));
    assert!(glb_files.contains_key("cam.glb"));

    assert!(
        export_io::import_camera_files(key, Layout::Pc, "cam.gltf", &edited_doc, b"bad", &|_| {
            Err("no".to_owned())
        })
        .is_err()
    );
}

#[test]
fn gui_document_json_yaml_sprites_export_and_import_round_trip() {
    let client = gui_screen_client();
    let mut state = open_state(&client);
    select_slashed(&mut state, "ui/custom/panel.gui");
    let key = key_of_selected(state.selected.as_ref().expect("selected"));
    let original = state
        .selected
        .as_ref()
        .expect("selected")
        .bytes
        .as_ref()
        .expect("bytes")
        .clone();

    let json_payload =
        export_io::export_document(&state, TextForm::Json).expect("rGUI json export");
    assert!(
        matches!(json_payload, ExportPayload::SingleFile { .. }),
        "expected SingleFile payload"
    );
    let ExportPayload::SingleFile {
        default_name: json_name,
        bytes: json_bytes,
        ..
    } = json_payload
    else {
        return;
    };
    assert_eq!(json_name, "panel.gui.json");

    let mut json_doc: GuiDocument = serde_json::from_slice(&json_bytes).expect("gui json parses");
    assert_eq!(
        json_doc.animations[0].objects[0].children[0].name,
        Some(ddon_client::Text::from("card"))
    );
    json_doc.animations[0].objects[0].children[0].name =
        Some(ddon_client::Text::from("card_renamed"));
    let edited_json = serde_json::to_vec_pretty(&json_doc).expect("serializes");

    let staged_json = export_io::import_gui_document_bytes(
        key.clone(),
        Layout::Pc,
        &original,
        "panel.gui.json",
        &edited_json,
    )
    .expect("json imports to rGUI");
    assert_eq!(staged_json.class, "rGUI");
    let roundtrip_json =
        export_gui_doc(&staged_json.bytes, Layout::Pc, None).expect("compiled rGUI parses");
    assert_eq!(
        roundtrip_json.animations[0].objects[0].children[0].name,
        Some(ddon_client::Text::from("card_renamed"))
    );

    let yaml_folder = expect_folder(
        export_io::export_gui_document(&state, TextForm::Yaml, true)
            .expect("gui yaml + sprites exports"),
    );
    let yaml_bytes = yaml_folder
        .get("panel.gui.yaml")
        .expect("yaml file written");
    assert!(yaml_folder.contains_key("sprites/sprites.json"));
    assert!(
        yaml_folder
            .keys()
            .any(|k| k.starts_with("sprites/") && has_ext(k, "png")),
        "missing cut sprite pngs: {:?}",
        yaml_folder.keys().collect::<Vec<_>>()
    );

    let yaml_text = String::from_utf8(yaml_bytes.clone()).expect("utf8 yaml");
    let edited_yaml = yaml_text.replace("card", "card_yaml_edit");
    let staged_yaml = export_io::import_gui_document_bytes(
        key.clone(),
        Layout::Pc,
        &original,
        "panel.gui.yaml",
        edited_yaml.as_bytes(),
    )
    .expect("yaml imports cleanly");
    let roundtrip_yaml =
        export_gui_doc(&staged_yaml.bytes, Layout::Pc, None).expect("yaml rGUI parses");
    assert_eq!(
        roundtrip_yaml.animations[0].objects[0].children[0].name,
        Some(ddon_client::Text::from("card_yaml_edit"))
    );

    assert!(
        export_io::import_gui_document_bytes(key, Layout::Pc, &original, "bad.gui.json", b"{")
            .is_err()
    );
}

#[test]
fn gui_2d_view_buttons_trigger_gui_doc_export_and_import() {
    let client = gui_screen_client();
    let mut harness = open_explorer(&client);
    select_slashed(&mut harness.state_mut().state, "ui/custom/panel.gui");
    harness.run_steps(4);

    if let Some(tab) = harness.state().dock().find_tab(&Pane::Picture) {
        let _ = harness.state_mut().dock_mut().set_active_tab(tab);
        harness.run();
    }

    harness.get_by_label("Cut Sprites").click();
    harness.run();
    harness.get_by_label("Export GUI JSON...").click();
    harness.run();
    let req_json = harness.state_mut().take_request();
    assert!(
        matches!(
            req_json,
            Some(Request::Export(ExportPayload::Folder { .. }))
        ),
        "expected folder export with sprites enabled, got {req_json:?}",
    );

    harness.get_by_label("Export GUI YAML...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Export(ExportPayload::Folder { .. }))
    ));

    harness.get_by_label("Import GUI Document...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Import(ImportRequest::GuiDocument { .. }))
    ));
}

#[test]
fn stage_import_stages_moved_lot_and_refuses_invalid_changes() {
    let stage = stage_client().loose(EFFECT_FILE, effect_bytes());
    let state = open_state(&stage);
    let exported =
        expect_folder(export_io::export_stage(&state, &STAGE.to_string()).expect("stage exports"));
    let scene_name = format!("st{STAGE:04}.gltf");
    let sidecar_name = format!("st{STAGE:04}.ddon-stage.json");
    let scene_bytes = exported.get(&scene_name).expect("scene gltf");
    let sidecar_bytes = exported.get(&sidecar_name).expect("stage sidecar");

    let mut scene_json: Value = serde_json::from_slice(scene_bytes).expect("scene json");
    let nodes = scene_json["nodes"].as_array_mut().expect("nodes");
    let moved_node = nodes
        .iter_mut()
        .find(|n| n["name"] == "turned")
        .expect("placed node `turned`");
    if let Some(obj) = moved_node.as_object_mut() {
        obj.remove("matrix");
    }
    moved_node["translation"] = Value::Array(vec![
        Value::from(125.0),
        Value::from(12.5),
        Value::from(-8.0),
    ]);
    let edited_scene = serde_json::to_vec(&scene_json).expect("edited scene serializes");

    let req = export_io::prepare_stage_import(&state).expect("prepares");
    assert!(matches!(req, ImportRequest::Stage(_)), "expected Stage");
    let ImportRequest::Stage(ctx) = req else {
        return;
    };
    let reader = |rel: &str| {
        exported
            .get(rel)
            .cloned()
            .ok_or_else(|| format!("missing {rel}"))
    };
    let outcome =
        export_io::import_stage_files(&ctx, &scene_name, &edited_scene, sidecar_bytes, &reader)
            .expect("moved stage placement imports");
    assert_eq!(outcome.staged.len(), 1);
    assert_eq!(outcome.staged[0].class, "rLayout");
    let parsed_lot =
        StageLayout::read(&outcome.staged[0].bytes, Layout::Pc).expect("compiled lot parses");
    assert!(matches!(parsed_lot, StageLayout::V117(_)), "expected V117");
    let StageLayout::V117(set_infos) = parsed_lot else {
        return;
    };
    let moved_record = set_infos
        .records
        .into_iter()
        .find(|info| info.id == 10)
        .expect("record 10 present");
    assert!(
        matches!(moved_record.info, Info::Om(_)),
        "expected Info::Om"
    );
    let Info::Om(om) = moved_record.info else {
        return;
    };
    assert!((om.coord.position.0[0].0 - 125.0).abs() < 1e-3);
    assert!((om.coord.position.0[1].0 - 12.5).abs() < 1e-3);
    assert!((om.coord.position.0[2].0 + 8.0).abs() < 1e-3);

    // Deleting a node from the stage objects root is refused cleanly.
    let mut bad_scene = scene_json.clone();
    let root = bad_scene["nodes"]
        .as_array_mut()
        .expect("nodes")
        .iter_mut()
        .find(|n| n["name"] == format!("st{STAGE:04} objects"))
        .expect("objects node");
    root["children"].as_array_mut().expect("children").pop();
    let bad_bytes = serde_json::to_vec(&bad_scene).expect("bad scene serializes");
    assert!(
        export_io::import_stage_files(&ctx, &scene_name, &bad_bytes, sidecar_bytes, &reader)
            .is_err()
    );

    // Corrupted sidecar JSON is refused.
    assert!(
        export_io::import_stage_files(&ctx, &scene_name, &edited_scene, b"{", &reader).is_err()
    );
}

#[test]
fn stage_import_modal_commits_and_cancels_edits_in_window() {
    let stage = stage_client().loose(EFFECT_FILE, effect_bytes());
    let mut harness = open_explorer(&stage);
    let lot_idx = harness
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rLayout")
        .expect("rLayout in tree");
    harness.state_mut().state.select(lot_idx);
    harness.state_mut().state.receive();
    let sel = harness.state().state.selected.clone().expect("selected");
    let raw_lot = sel.bytes.as_ref().expect("bytes").as_ref();
    let parsed_edit = StageLayout::read(raw_lot, Layout::Pc).expect("lot");
    assert!(matches!(parsed_edit, StageLayout::V117(_)), "expected V117");
    let StageLayout::V117(mut edited_infos) = parsed_edit else {
        return;
    };
    if let Info::Om(om) = &mut edited_infos.records[0].info {
        om.coord.position.0[0].0 += 10.0;
    }
    let edited_lot_bytes = StageLayout::V117(edited_infos)
        .write(Layout::Pc)
        .expect("lot writes");
    let outcome = StageImportOutcome {
        stage: STAGE,
        scene_name: format!("st{STAGE:04}.gltf"),
        staged: vec![StagedImport {
            key: key_of_selected(&sel),
            class: "rLayout",
            label: "edited placement".to_owned(),
            bytes: edited_lot_bytes,
        }],
        summary_lines: vec!["st0007_00m00n.lot: 1 record updated".to_owned()],
        unchanged_count: 3,
    };

    harness.state_mut().state.edits.pending_stage_import = Some(outcome.clone());
    harness.run();
    harness.get_by_label("Cancel").click();
    harness.run();
    assert!(harness.state().state.edits.pending_stage_import.is_none());
    assert_eq!(harness.state().state.edits.stack.dirty_count(), 0);

    harness.state_mut().state.edits.pending_stage_import = Some(outcome);
    harness.run();
    harness.get_by_label("Stage 1 Edit(s)").click();
    harness.run();
    assert!(harness.state().state.edits.pending_stage_import.is_none());
    assert_eq!(harness.state().state.edits.stack.dirty_count(), 1);
}

#[test]
fn event_export_and_objects_events_controls_honour_stage_and_audio_toggles() {
    let client = event_with_stage_client();
    let state = open_state(&client);

    let base = expect_folder(
        export_io::export_event(&state, EVENT_ID, false, false).expect("event base export"),
    );
    assert!(base.contains_key("st0007ev001.timeline.json"));
    assert!(base.contains_key("st0007ev001.audio.json"));
    assert!(!base.keys().any(|k| has_ext(k, "wav")));

    let with_media = expect_folder(
        export_io::export_event(&state, EVENT_ID, true, true).expect("event media export"),
    );
    assert!(with_media.contains_key("st0007ev001.gltf"));
    assert!(
        with_media.keys().any(|k| has_ext(k, "wav")),
        "expected decoded WAV in {:?}",
        with_media.keys().collect::<Vec<_>>()
    );
    assert!(export_io::export_event(&state, "not_an_event", false, false).is_err());

    let mut harness = open_explorer(&client);
    if let Some(tab) = harness.state().dock().find_tab(&Pane::Objects) {
        let _ = harness.state_mut().dock_mut().set_active_tab(tab);
        harness.run();
    }
    let idx = harness
        .state()
        .state
        .game
        .catalogue
        .as_ref()
        .expect("catalogue")
        .objects
        .iter()
        .position(|obj| obj.kind == Kind::Event && obj.id == EVENT_ID)
        .expect("event in catalogue");
    harness.state_mut().state.choose(idx);
    harness.run_steps(3);

    harness.get_by_label("Include stage geometry").click();
    harness.get_by_label("Decode audio to WAV").click();
    harness.run();
    assert!(harness.state().state.game.event_stage);
    assert!(harness.state().state.game.event_audio);

    harness.get_by_label("Export Event...").click();
    harness.run();
    let req = harness.state_mut().take_request();
    assert!(matches!(req, Some(Request::Export(_))), "got {req:?}");
    let Some(Request::Export(payload)) = req else {
        return;
    };
    let folder = expect_folder(payload);
    assert!(folder.keys().any(|k| has_ext(k, "wav")));
}

#[test]
fn shader_package_extract_replace_and_pack_work_and_refuse_invalid() {
    let client = shader_package_client();
    let mut state = open_state(&client);
    select_slashed(&mut state, "usershader/test_pkg.spkg");
    let key = key_of_selected(state.selected.as_ref().expect("selected"));
    let original = state
        .selected
        .as_ref()
        .expect("selected")
        .bytes
        .as_ref()
        .expect("bytes")
        .clone();

    let extracted =
        expect_folder(export_io::export_shader_package_programs(&state).expect("extract"));
    let listing_bytes = extracted.get("programs.json").expect("programs.json");
    assert!(extracted.keys().any(|k| has_ext(k, "vso")));

    let replacement = minimal_vs30_tokens(2);
    let replaced = export_io::import_shader_replace_bytes(
        key.clone(),
        Layout::Pc,
        &original,
        0,
        "slot0.vso",
        &replacement,
    )
    .expect("replaces shader slot 0");
    assert_eq!(replaced.class, "rShaderPackage");
    let reparsed = ShaderPackage::read(&replaced.bytes, Layout::Pc).expect("rebuilt spkg");
    assert_eq!(
        reparsed.package().expect("core").vertex[0].code,
        replacement
    );

    let mut pack_files = extracted.clone();
    let vso_name = pack_files
        .keys()
        .find(|k| has_ext(k, "vso"))
        .expect("vso file")
        .clone();
    pack_files.insert(vso_name, minimal_vs30_tokens(3));
    let packed = export_io::import_shader_pack_files(
        key.clone(),
        Layout::Pc,
        &original,
        listing_bytes,
        &|f| {
            pack_files
                .get(f)
                .cloned()
                .ok_or_else(|| format!("missing {f}"))
        },
    )
    .expect("packs modified shader folder");
    let packed_pkg = ShaderPackage::read(&packed.bytes, Layout::Pc).expect("packed spkg parses");
    assert_eq!(
        packed_pkg.package().expect("core").vertex[0].code,
        minimal_vs30_tokens(3)
    );

    assert!(export_io::prepare_shader_replace(&state, 99).is_err());
    assert!(
        export_io::import_shader_replace_bytes(
            key.clone(),
            Layout::Pc,
            &original,
            0,
            "bad.bin",
            b"not-tokens",
        )
        .is_err()
    );
    assert!(
        export_io::import_shader_pack_files(key, Layout::Pc, &original, b"{}", &|_| Err(
            "none".to_owned()
        ))
        .is_err()
    );

    select_slashed(&mut state, "usershader/test_fx.mfx");
    assert!(export_io::export_shader_package_programs(&state).is_err());
    assert!(export_io::prepare_shader_replace(&state, 0).is_err());
    assert!(export_io::prepare_shader_pack(&state).is_err());
}
