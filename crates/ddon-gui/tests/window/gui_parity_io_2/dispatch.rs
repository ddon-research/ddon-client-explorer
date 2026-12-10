use super::fixtures::{
    effect_bytes, expect_folder, gui_screen_client, motion_and_camera_client, open_explorer,
    open_state, select_slashed,
};
use crate::common::stage_client;
use crate::drawn::type_into;
use ddon_client::Layout;
use ddon_client_test::fixture::stage::STAGE;
use ddon_gui::edit::key_of_selected;
use ddon_gui::export_io::{self, ExportPayload, ImportRequest};
use ddon_gui::model3d::EFFECT_FILE;
use ddon_gui::ui::{Pane, Request};
use eframe::egui::Key;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

fn run_palette(harness: &mut egui_kittest::Harness<'static, ddon_gui::ui::Explorer>, query: &str) {
    harness.get_by_label("Command palette").click();
    harness.run();
    type_into(harness, "Palette query", query);
    harness.key_press(Key::Enter);
    harness.run();
}

#[test]
fn palette_dispatches_motion_camera_model_and_document_requests() {
    let client = motion_and_camera_client();
    let mut harness = open_explorer(&client);

    select_slashed(
        &mut harness.state_mut().state,
        "obj/pl/pl000/motion/pl000.lmt",
    );
    harness.run_steps(4);

    for (query, expected_export) in [
        (">Extract Raw...", true),
        (">Export JSON...", true),
        (">Export YAML...", true),
        (">Export Motion glTF + Sidecar...", true),
        (">Export Motion GLB + Sidecar...", true),
    ] {
        run_palette(&mut harness, query);
        let req = harness.state_mut().take_request();
        assert!(
            matches!(req, Some(Request::Export(_))) == expected_export,
            "query {query} -> {req:?}"
        );
    }

    run_palette(&mut harness, ">Import Motion glTF / GLB...");
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Import(ImportRequest::Motion { .. }))
    ));

    run_palette(&mut harness, ">Import JSON / YAML into Edit Buffer...");
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::ImportEditFile { .. })
    ));

    select_slashed(&mut harness.state_mut().state, "ev/ev001/cam.lcm");
    harness.run_steps(3);
    run_palette(&mut harness, ">Export Camera glTF + Sidecar...");
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Export(ExportPayload::Folder { .. }))
    ));
    run_palette(&mut harness, ">Export Camera GLB + Sidecar...");
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Export(ExportPayload::Folder { .. }))
    ));
    run_palette(&mut harness, ">Import Camera glTF / GLB...");
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Import(ImportRequest::Camera { .. }))
    ));
}

#[test]
fn palette_dispatches_gui_screen_requests() {
    let client = gui_screen_client();
    let mut harness = open_explorer(&client);
    select_slashed(&mut harness.state_mut().state, "ui/custom/panel.gui");
    harness.run_steps(4);

    run_palette(&mut harness, ">Export Screen PNG...");
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Export(_))
    ));

    run_palette(&mut harness, ">Export GUI Document + Sprites...");
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Export(ExportPayload::Folder { .. }))
    ));

    run_palette(&mut harness, ">Import GUI Document...");
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Import(ImportRequest::GuiDocument { .. }))
    ));
}

#[test]
fn export_bar_3d_drives_motion_camera_and_model_actions() {
    let client = motion_and_camera_client();
    let mut harness = open_explorer(&client);

    select_slashed(
        &mut harness.state_mut().state,
        "obj/pl/pl000/motion/pl000.lmt",
    );
    harness.run_steps(5);
    if let Some(tab) = harness.state().dock().find_tab(&Pane::Model) {
        let _ = harness.state_mut().dock_mut().set_active_tab(tab);
        harness.run();
    }
    harness.get_by_label("Export glTF + Sidecar...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Export(ExportPayload::Folder { .. }))
    ));
    harness.get_by_label("Export GLB + Sidecar...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Export(ExportPayload::Folder { .. }))
    ));
    harness.get_by_label("Import Motion glTF / GLB...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Import(ImportRequest::Motion { .. }))
    ));

    select_slashed(&mut harness.state_mut().state, "ev/ev001/cam.lcm");
    harness.run_steps(4);
    harness.get_by_label("Export glTF + Sidecar...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Export(_))
    ));
    harness.get_by_label("Import Camera glTF / GLB...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Import(ImportRequest::Camera { .. }))
    ));

    select_slashed(
        &mut harness.state_mut().state,
        "obj/pl/pl000/model/pl000.mod",
    );
    harness.run_steps(5);
    harness.get_by_label("Export glTF + Sidecar...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Export(_))
    ));
    harness.get_by_label("Import glTF + Sidecar...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Import(ImportRequest::Model { .. }))
    ));
}

#[test]
fn stage_import_noop_and_invalid_inputs() {
    let stage = stage_client().loose(EFFECT_FILE, effect_bytes());
    let state = open_state(&stage);
    let gltf_folder =
        expect_folder(export_io::export_stage(&state, &STAGE.to_string()).expect("stage gltf"));
    let req = export_io::prepare_stage_import(&state).expect("prepare stage import");
    let ImportRequest::Stage(ctx) = req else {
        return;
    };
    let gltf_name = format!("st{STAGE:04}.gltf");
    let sidecar_name = format!("st{STAGE:04}.ddon-stage.json");
    let gltf_bytes = gltf_folder.get(&gltf_name).expect("gltf bytes");
    let sidecar_bytes = gltf_folder.get(&sidecar_name).expect("sidecar bytes");
    let outcome =
        export_io::import_stage_files(&ctx, &gltf_name, gltf_bytes, sidecar_bytes, &|p| {
            gltf_folder
                .get(p)
                .cloned()
                .ok_or_else(|| format!("missing {p}"))
        })
        .expect("unedited gltf imports cleanly");
    assert_eq!(outcome.staged.len(), 0);

    // Refuse invalid scene JSON / GLB errors cleanly
    assert!(
        export_io::import_stage_files(&ctx, "st0001.gltf", b"{not json", sidecar_bytes, &|_| Err(
            "none".to_owned()
        ))
        .is_err()
    );
    assert!(
        export_io::import_stage_files(&ctx, "st0001.glb", b"not glb", sidecar_bytes, &|_| Err(
            "none".to_owned()
        ))
        .is_err()
    );
}

#[test]
fn stage_import_refuses_foreign_mesh_edits() {
    let stage = stage_client().loose(EFFECT_FILE, effect_bytes());
    let state = open_state(&stage);
    let req = export_io::prepare_stage_import(&state).expect("prepare stage import");
    let ImportRequest::Stage(ctx) = req else {
        return;
    };
    let sidecar_name = format!("st{STAGE:04}.ddon-stage.json");
    let gltf_folder =
        expect_folder(export_io::export_stage(&state, &STAGE.to_string()).expect("stage gltf"));
    let gltf_name = format!("st{STAGE:04}.gltf");
    let mut doc: Value =
        serde_json::from_slice(gltf_folder.get(&gltf_name).expect("gltf bytes")).expect("json");
    let node = doc["nodes"]
        .as_array_mut()
        .expect("nodes")
        .iter_mut()
        .find(|n| n["name"] == "turned")
        .expect("turned node");
    if let Some(obj) = node.as_object_mut() {
        obj.remove("matrix");
    }
    node["rotation"] = json!([0.0, 0.707_106_77, 0.0, 0.707_106_77]);
    node["scale"] = json!([1.5, 2.0, 2.5]);
    let edited_doc = serde_json::to_vec(&doc).expect("encode doc");
    let sidecar = gltf_folder.get(&sidecar_name).expect("sidecar");
    let outcome = export_io::import_stage_files(&ctx, &gltf_name, &edited_doc, sidecar, &|p| {
        gltf_folder
            .get(p)
            .cloned()
            .ok_or_else(|| format!("missing {p}"))
    })
    .expect("rotation and scale import cleanly");
    assert_eq!(outcome.staged.len(), 1);
    assert_ne!(outcome.summary_lines.len(), 0);

    // Missing placement nodes root is refused cleanly
    assert!(
        export_io::import_stage_files(&ctx, &gltf_name, b"{}", sidecar, &|_| Err(
            "missing".to_owned()
        ))
        .is_err()
    );
}

#[test]
fn gui_yaml_invalid_inputs_are_refused_cleanly() {
    let client = gui_screen_client();
    let mut state = open_state(&client);
    select_slashed(&mut state, "ui/custom/panel.gui");
    let key = key_of_selected(state.selected.as_ref().expect("selected"));
    let orig = state
        .selected
        .as_ref()
        .expect("selected")
        .bytes
        .as_ref()
        .expect("bytes")
        .clone();
    for bad_yaml in [
        "::not:yaml::[",
        "format_version: 999\nview_size: [1280, 720]\ninstances: []\nanimations: []\n",
        "format_version: 1\nview_size: bad\ninstances: []\nanimations: []\n",
    ] {
        assert!(
            export_io::import_gui_document_bytes(
                key.clone(),
                Layout::Pc,
                &orig,
                "bad.gui.yaml",
                bad_yaml.as_bytes(),
            )
            .is_err()
        );
    }
}
