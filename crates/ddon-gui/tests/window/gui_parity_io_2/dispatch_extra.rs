use super::fixtures::{
    effect_bytes, event_with_stage_client, expect_folder, gui_screen_client,
    motion_and_camera_client, open_explorer, open_state, select_slashed, shader_package_client,
};
use crate::common::stage_client;
use crate::drawn::type_into;
use ddon_client_test::fixture::stage::STAGE;
use ddon_gui::export_io::{self, ExportPayload, ImportRequest};
use ddon_gui::model3d::EFFECT_FILE;
use ddon_gui::tree::Row;
use ddon_gui::ui::{Pane, Request};
use eframe::egui::Key;
use egui_kittest::kittest::Queryable;
use serde_json::Value;

fn run_palette(harness: &mut egui_kittest::Harness<'static, ddon_gui::ui::Explorer>, query: &str) {
    harness.get_by_label("Command palette").click();
    harness.run();
    type_into(harness, "Palette query", query);
    harness.key_press(Key::Enter);
    harness.run();
}

fn wrap_glb(json_bytes: &[u8], bin_bytes: &[u8]) -> Vec<u8> {
    let pad = |len: usize| (4 - (len % 4)) % 4;
    let jpad = pad(json_bytes.len());
    let bpad = pad(bin_bytes.len());
    let json_chunk_len = json_bytes.len() + jpad;
    let bin_chunk_len = bin_bytes.len() + bpad;
    let total_len = 12 + 8 + json_chunk_len + 8 + bin_chunk_len;
    let mut glb = Vec::with_capacity(total_len);
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&u32::try_from(total_len).expect("small").to_le_bytes());
    glb.extend_from_slice(&u32::try_from(json_chunk_len).expect("small").to_le_bytes());
    glb.extend_from_slice(b"JSON");
    glb.extend_from_slice(json_bytes);
    glb.extend(std::iter::repeat_n(b' ', jpad));
    glb.extend_from_slice(&u32::try_from(bin_chunk_len).expect("small").to_le_bytes());
    glb.extend_from_slice(b"BIN\0");
    glb.extend_from_slice(bin_bytes);
    glb.extend(std::iter::repeat_n(0u8, bpad));
    glb
}

#[test]
fn palette_dispatches_shader_and_texture_actions() {
    let spkg_client = shader_package_client();
    let mut spkg_harness = open_explorer(&spkg_client);
    select_slashed(
        &mut spkg_harness.state_mut().state,
        "usershader/test_pkg.spkg",
    );
    spkg_harness.run_steps(4);

    for query in [
        ">Export HLSL...",
        ">Export WGSL...",
        ">Extract Shader Programs...",
    ] {
        run_palette(&mut spkg_harness, query);
        assert!(
            matches!(
                spkg_harness.state_mut().take_request(),
                Some(Request::Export(_))
            ),
            "query {query}"
        );
    }
    run_palette(&mut spkg_harness, ">Replace Shader Program...");
    assert!(matches!(
        spkg_harness.state_mut().take_request(),
        Some(Request::Import(ImportRequest::ShaderReplace { .. }))
    ));
    run_palette(&mut spkg_harness, ">Pack Shader Folder...");
    assert!(matches!(
        spkg_harness.state_mut().take_request(),
        Some(Request::Import(ImportRequest::ShaderPack { .. }))
    ));

    let tex_client = gui_screen_client();
    let mut tex_harness = open_explorer(&tex_client);
    select_slashed(
        &mut tex_harness.state_mut().state,
        "ui/custom/sprite_tex.tex",
    );
    tex_harness.run_steps(3);
    for query in [">Export PNG...", ">Export DDS..."] {
        run_palette(&mut tex_harness, query);
        assert!(
            matches!(
                tex_harness.state_mut().take_request(),
                Some(Request::Export(_))
            ),
            "query {query}"
        );
    }
    run_palette(&mut tex_harness, ">Import PNG / DDS...");
    assert!(matches!(
        tex_harness.state_mut().take_request(),
        Some(Request::Import(ImportRequest::Texture { .. }))
    ));
}

#[test]
fn palette_dispatches_sound_tsv_and_screenshot_actions() {
    let ev_client = event_with_stage_client();
    let mut harness = open_explorer(&ev_client);
    select_slashed(
        &mut harness.state_mut().state,
        "sound/stream/ev001_tone.xsew",
    );
    harness.run_steps(3);

    for query in [
        ">Export WAV...",
        ">Export FLAC...",
        ">Export Names TSV...",
        ">Export Catalogue TSV...",
    ] {
        run_palette(&mut harness, query);
        assert!(
            matches!(harness.state_mut().take_request(), Some(Request::Export(_))),
            "query {query}"
        );
    }
    run_palette(&mut harness, ">Import WAV / FLAC / OGG...");
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Import(ImportRequest::Sound { .. }))
    ));

    let model_client = motion_and_camera_client();
    let mut model_harness = open_explorer(&model_client);
    select_slashed(
        &mut model_harness.state_mut().state,
        "obj/pl/pl000/model/pl000.mod",
    );
    model_harness.run_steps(6);
    if let Some(tab) = model_harness.state().dock().find_tab(&Pane::Model) {
        let _ = model_harness.state_mut().dock_mut().set_active_tab(tab);
        model_harness.run_steps(3);
    }
    run_palette(&mut model_harness, ">Save 3D Screenshot PNG...");
    let got_shot = model_harness.state_mut().take_request();
    assert!(
        matches!(
            got_shot,
            Some(Request::Export(ExportPayload::Screenshot3d { .. }))
        ) || model_harness
            .state()
            .state
            .edits
            .last_io_notice
            .as_ref()
            .is_some_and(|n| n.is_error),
        "got neither screenshot request nor error notice: {got_shot:?}"
    );
}

#[test]
fn stage_import_glb_container_and_node_validation_errors() {
    let stage = stage_client().loose(EFFECT_FILE, effect_bytes());
    let state = open_state(&stage);
    let gltf_folder =
        expect_folder(export_io::export_stage(&state, &STAGE.to_string()).expect("stage gltf"));
    let gltf_name = format!("st{STAGE:04}.gltf");
    let sidecar_name = format!("st{STAGE:04}.ddon-stage.json");
    let sidecar = gltf_folder.get(&sidecar_name).expect("sidecar");
    let glb_bytes = wrap_glb(gltf_folder.get(&gltf_name).expect("gltf"), &[0u8; 8]);
    let ImportRequest::Stage(ctx) =
        export_io::prepare_stage_import(&state).expect("prepare stage import")
    else {
        return;
    };

    let outcome = export_io::import_stage_files(&ctx, "st0007.glb", &glb_bytes, sidecar, &|p| {
        gltf_folder
            .get(p)
            .cloned()
            .ok_or_else(|| format!("missing {p}"))
    })
    .expect("GLB stage imports cleanly");
    assert_eq!(outcome.staged.len(), 0);

    // Truncated, unsupported-version, and missing-JSON GLB containers are refused cleanly
    let bad_ver = [
        b"glTF".as_slice(),
        &1u32.to_le_bytes(),
        &20u32.to_le_bytes(),
        &[0u8; 8],
    ]
    .concat();
    let no_json = [
        b"glTF".as_slice(),
        &2u32.to_le_bytes(),
        &24u32.to_le_bytes(),
        &4u32.to_le_bytes(),
        b"BIN\0",
        &[0u8; 4],
    ]
    .concat();
    for bad in [
        b"glTF\x02\x00\x00\x00".as_slice(),
        bad_ver.as_slice(),
        no_json.as_slice(),
    ] {
        assert!(
            export_io::import_stage_files(&ctx, "bad.glb", bad, sidecar, &|_| Err("no".to_owned()))
                .is_err()
        );
    }

    // Node missing extras and duplicate placement node are refused cleanly
    let mut doc: Value =
        serde_json::from_slice(gltf_folder.get(&gltf_name).expect("gltf")).expect("json");
    let obj_layer = doc["nodes"]
        .as_array_mut()
        .expect("nodes")
        .iter_mut()
        .find(|n| n["name"] == format!("st{STAGE:04} objects"))
        .expect("objects node");
    let first_child = obj_layer["children"].as_array().expect("children")[0].clone();
    obj_layer["children"]
        .as_array_mut()
        .expect("children")
        .push(first_child.clone());
    if let Some(child_idx) = first_child.as_u64().and_then(|v| usize::try_from(v).ok())
        && let Some(child_obj) = doc["nodes"][child_idx].as_object_mut()
    {
        child_obj.remove("extras");
    }
    let bad_doc = serde_json::to_vec(&doc).expect("encode doc");
    assert!(
        export_io::import_stage_files(&ctx, &gltf_name, &bad_doc, sidecar, &|p| {
            gltf_folder
                .get(p)
                .cloned()
                .ok_or_else(|| format!("missing {p}"))
        })
        .is_err()
    );
}

#[test]
fn stage_import_recompiles_modified_drawn_files_and_refuses_parts_layout() {
    let stage = stage_client().loose(EFFECT_FILE, effect_bytes());
    let state = open_state(&stage);
    let mut files =
        expect_folder(export_io::export_stage(&state, &STAGE.to_string()).expect("stage gltf"));
    let gltf_name = format!("st{STAGE:04}.gltf");
    let sidecar_name = format!("st{STAGE:04}.ddon-stage.json");
    let gltf_bytes = files.get(&gltf_name).expect("gltf").clone();
    let sidecar_val: Value =
        serde_json::from_slice(files.get(&sidecar_name).expect("sidecar")).expect("sidecar json");
    let ImportRequest::Stage(ctx) =
        export_io::prepare_stage_import(&state).expect("prepare stage import")
    else {
        return;
    };

    for drawn in sidecar_val["drawn"].as_array().expect("drawn array") {
        let layer = drawn["layer"].as_str().unwrap_or_default();
        if matches!(
            layer,
            "scenery" | "objects" | "object collision" | "scroll collision"
        ) {
            let folder = drawn["folder"].as_str().expect("folder");
            let name = drawn["name"].as_str().expect("name");
            let rel = format!("{folder}/{name}.gltf");
            if let Some(bytes) = files.get_mut(&rel) {
                bytes.push(b'\n');
            }
        }
    }
    let sidecar_bytes = files.get(&sidecar_name).expect("sidecar bytes");
    let outcome =
        export_io::import_stage_files(&ctx, &gltf_name, &gltf_bytes, sidecar_bytes, &|p| {
            files.get(p).cloned().ok_or_else(|| format!("missing {p}"))
        })
        .expect("modified drawn files recompile cleanly");
    assert_ne!(outcome.staged.len(), 0);
    assert!(
        outcome
            .summary_lines
            .iter()
            .any(|l| l.starts_with("model ") || l.starts_with("collision "))
    );

    // Moving a record listed in `parts_layouts` is refused cleanly
    let mut parts_sidecar = sidecar_val;
    let first_file = parts_sidecar["layouts"][0]["file"]
        .as_str()
        .expect("layout file")
        .to_owned();
    parts_sidecar["parts_layouts"] = Value::Array(vec![Value::String(first_file)]);
    let mut moved_doc: Value = serde_json::from_slice(&gltf_bytes).expect("doc");
    let node = moved_doc["nodes"]
        .as_array_mut()
        .expect("nodes")
        .iter_mut()
        .find(|n| n["name"] == "turned")
        .expect("turned");
    if let Some(obj) = node.as_object_mut() {
        obj.remove("matrix");
    }
    node["translation"] = Value::Array(vec![1.0.into(), 2.0.into(), 3.0.into()]);
    let parts_err = export_io::import_stage_files(
        &ctx,
        &gltf_name,
        &serde_json::to_vec(&moved_doc).expect("doc"),
        &serde_json::to_vec(&parts_sidecar).expect("sidecar"),
        &|p| files.get(p).cloned().ok_or_else(|| format!("missing {p}")),
    );
    assert!(parts_err.is_err());
}

#[test]
fn tree_context_menus_render_and_dispatch_for_all_classes() {
    let cases = [
        (
            motion_and_camera_client(),
            "pl000.mod",
            "Export glTF + Sidecar...",
        ),
        (
            motion_and_camera_client(),
            "pl000.lmt",
            "Export Motion glTF + Sidecar...",
        ),
        (
            motion_and_camera_client(),
            "cam.lcm",
            "Export Camera glTF + Sidecar...",
        ),
        (
            gui_screen_client(),
            "panel.gui",
            "Export GUI Document + Sprites...",
        ),
        (gui_screen_client(), "sprite_tex.tex", "Export PNG..."),
        (
            shader_package_client(),
            "test_pkg.spkg",
            "Extract Shader Programs...",
        ),
        (
            event_with_stage_client(),
            "ev001_tone.xsew",
            "Export WAV...",
        ),
    ];
    for (client, filter, menu_label) in cases {
        let mut harness = open_explorer(&client);
        harness.run_steps(3);
        let stem = filter.split('.').next().unwrap_or(filter);
        type_into(&mut harness, "Search", stem);
        harness.run_steps(2);
        for _ in 0..10 {
            let Some(path) = harness.state().state.rows.iter().find_map(|row| match row {
                Row::Folder {
                    path, open: false, ..
                } => Some(path.clone()),
                _ => None,
            }) else {
                break;
            };
            harness.state_mut().state.toggle(&path);
        }
        harness.run();
        harness.get_by_label_contains(filter).click_secondary();
        harness.run();
        harness.get_by_label(menu_label).click();
        harness.run();
        assert!(
            matches!(harness.state_mut().take_request(), Some(Request::Export(_))),
            "context menu `{menu_label}` for `{filter}` did not emit Export"
        );
    }
}
