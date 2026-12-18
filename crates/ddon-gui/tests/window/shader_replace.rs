//! Headless `egui_kittest` and verification tests for the `ddon-gui` **Replace with HLSL...**
//! workflow (`handlers::shader_replace`).

use crate::common::{BUILD, at_once, client_of, no_repaint};
use ddon_client::core::Resource;
use ddon_client::shader_package::{self as spkg};
use ddon_client::{BuildNumber, Layout};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::shader::sm3::encode_words;
use ddon_gui::handlers::SelectionKey;
use ddon_gui::handlers::shader_replace::{
    CompileTargetTag, VerificationPreview, apply_replacement, compile_and_verify_hlsl,
};
use ddon_gui::ui::Explorer;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tempfile::TempDir;

fn vs_orig_code() -> Vec<u8> {
    // vs_3_0 with CTAB flags 0x108 (/Zpr; NO_PRESHADER /Op omitted), dcl_position v0, o0, mov o0, v0
    ddon_client_test::fixture::shader::ctab::with_ctab_flags(
        0x108,
        &[
            0xfffe_0300,
            0x0200_001f,
            0x8000_0000,
            0x900f_0000,
            0x0200_001f,
            0x8000_0000,
            0xe00f_0000,
            0x0200_0001,
            0xe00f_0000,
            0x90e4_0000,
            0x0000_ffff,
        ],
    )
}

fn sample_spkg() -> Vec<u8> {
    let prog = spkg::Program {
        reserved: false,
        compiled: true,
        regcount: 2,
        crc: 0x1234_5678,
        code: vs_orig_code(),
    };
    spkg::ShaderPackage {
        shader_version: 0x0001_0021,
        data: spkg::PackageData::V36(spkg::Package {
            buckets: vec![0; spkg::TABLE_SIZE],
            vertex: vec![prog],
            ..serde_json::from_str(r#"{"buckets":[],"shaders":[],"params":[],"resources":[],"inputs":[],"vertex":[],"pixel":[],"geometry":[],"tables":[]}"#).expect("pkg")
        }),
    }
    .write(Layout::Pc)
    .expect("spkg")
}

fn write_mock_fxc(dir: &Path, compiled_file: &Path) -> PathBuf {
    ddon_client_test::fixture::shader::mock_fxc::write_fo_mock_fxc(
        dir,
        "mock_fxc",
        compiled_file,
        None,
    )
}

fn open_spkg_and_material_harness(spkg_bytes: Vec<u8>) -> Harness<'static, Explorer> {
    let client = SyntheticClient::pc(BuildNumber::new(BUILD)).archive(
        "sa/shader.arc",
        &[
            ArchiveEntry {
                path: "sc\\DX9\\root",
                class: "rShaderPackage",
                bytes: spkg_bytes,
            },
            ArchiveEntry {
                path: "mat\\dummy",
                class: "rMaterial",
                bytes: vec![0; 16],
            },
        ],
    );
    let mut app = Explorer::new(at_once(), no_repaint()).expect("window");
    app.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Absent,
        None,
    ));
    let mut h = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 840.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut Explorer| app.ui(ui), app);
    h.run();
    let idx = h
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rShaderPackage")
        .expect("entry");
    h.state_mut().state.select(idx);
    h.run();
    h.get_by_role_and_label(Role::Tab, "Inspector").click();
    h.run();
    h
}

fn open_spkg_harness(spkg_bytes: Vec<u8>) -> Harness<'static, Explorer> {
    open_spkg_and_material_harness(spkg_bytes)
}

fn write_delayed_mock_fxc(dir: &Path, compiled_file: &Path, gate_file: &Path) -> PathBuf {
    ddon_client_test::fixture::shader::mock_fxc::write_delayed_mock_fxc(
        dir,
        "delayed_fxc",
        compiled_file,
        gate_file,
    )
}

#[test]
fn compile_and_verify_hlsl_maps_ctab_flags_and_verifies_abi_and_semantics() {
    let dir = TempDir::new().expect("temp");
    let equiv = encode_words(&[
        0xfffe_0300,
        0x0200_001f,
        0x8000_0000,
        0x900f_0000,
        0x0200_001f,
        0x8000_0000,
        0xe00f_0000,
        0x0200_0001,
        0xe00f_0000,
        0x90e4_0000,
        0x0000_ffff,
    ]);
    let out_file = dir.path().join("equiv.vso");
    std::fs::write(&out_file, &equiv).expect("vso");
    let fxc = write_mock_fxc(dir.path(), &out_file);

    let preview: VerificationPreview = compile_and_verify_hlsl(
        0,
        &vs_orig_code(),
        "float4 main(float4 p : POSITION) : POSITION { return p; }",
        "main",
        Some(&fxc),
    )
    .expect("compile_and_verify_hlsl");
    assert_eq!(preview.target, "vs_3_0");
    assert_eq!(preview.flags_used, vec!["/Zpr"]);
    assert!(preview.report.l1_passed());
}

#[test]
fn gui_replace_with_hlsl_panel_gates_abi_mismatch_and_stages_valid_replacement() {
    let dir = TempDir::new().expect("temp");
    let bad_abi = encode_words(&[
        0xfffe_0300,
        0x0200_0001,
        0xe00f_0000,
        0x90e4_0000,
        0x0000_ffff,
    ]);
    let bad_file = dir.path().join("bad.vso");
    std::fs::write(&bad_file, &bad_abi).expect("bad");
    let bad_fxc = write_mock_fxc(dir.path(), &bad_file);

    let mut h = open_spkg_harness(sample_spkg());
    h.get_by_label("Replace with HLSL...").click();
    h.run();
    assert!(h.state().handlers.shader.replace.open);

    let selected_key = SelectionKey::of(h.state().state.selected.as_ref().expect("selected"));
    let orig_len = vs_orig_code().len();

    // Inject an ABI-failing preview and verify Apply is disabled until Force is ticked.
    let mut bad_preview = compile_and_verify_hlsl(
        0,
        &vs_orig_code(),
        "float4 main() : POSITION { return 0; }",
        "main",
        Some(&bad_fxc),
    )
    .expect("bad preview");
    bad_preview.tag = CompileTargetTag {
        compile_gen: h.state().handlers.shader.replace.compile_gen(),
        selection: Some(selected_key.clone()),
        program_index: 0,
        original_crc: 0x1234_5678,
        original_len: orig_len,
    };
    assert!(!bad_preview.report.l1_passed());
    h.state_mut().handlers.shader.replace.preview = Some(Ok(bad_preview));
    h.run();

    h.get_by_label("Apply Replacement").click();
    h.run();
    assert_eq!(h.state().state.edits.stack.dirty_count(), 0);

    // Now test a passing preview and apply it cleanly into the edit buffer.
    let good = encode_words(&[
        0xfffe_0300,
        0x0200_001f,
        0x8000_0000,
        0x900f_0000,
        0x0200_001f,
        0x8000_0000,
        0xe00f_0000,
        0x0200_0001,
        0xe00f_0000,
        0x90e4_0000,
        0x0000_ffff,
    ]);
    let good_file = dir.path().join("good.vso");
    std::fs::write(&good_file, &good).expect("good");
    let good_fxc = write_mock_fxc(dir.path(), &good_file);
    let mut good_preview = compile_and_verify_hlsl(
        0,
        &vs_orig_code(),
        "float4 main(float4 p : POSITION) : POSITION { return p; }",
        "main",
        Some(&good_fxc),
    )
    .expect("good preview");
    good_preview.tag = CompileTargetTag {
        compile_gen: h.state().handlers.shader.replace.compile_gen(),
        selection: Some(selected_key),
        program_index: 0,
        original_crc: 0x1234_5678,
        original_len: orig_len,
    };
    assert!(good_preview.report.l1_passed());
    h.state_mut().handlers.shader.replace.preview = Some(Ok(good_preview));
    h.run();

    h.get_by_label("Apply Replacement").click();
    h.run();
    assert_eq!(h.state().state.edits.stack.dirty_count(), 1);
    assert!(!h.state().handlers.shader.replace.open);
}

#[test]
fn repro2_reset_to_decompiled_during_slow_compile_discards_stale_completion() {
    let dir = TempDir::new().expect("temp");
    let good = encode_words(&[
        0xfffe_0300,
        0x0200_001f,
        0x8000_0000,
        0x900f_0000,
        0x0200_001f,
        0x8000_0000,
        0xe00f_0000,
        0x0200_0001,
        0xe00f_0000,
        0x90e4_0000,
        0x0000_ffff,
    ]);
    let good_file = dir.path().join("good.vso");
    std::fs::write(&good_file, &good).expect("good");
    let gate_file = dir.path().join("go.flag");
    let delayed_fxc = write_delayed_mock_fxc(dir.path(), &good_file, &gate_file);

    let mut h = open_spkg_harness(sample_spkg());
    h.get_by_label("Replace with HLSL...").click();
    h.run();
    assert!(h.state().handlers.shader.replace.open);
    h.state_mut().handlers.shader.replace.fxc_path = delayed_fxc.display().to_string();
    h.state_mut().handlers.shader.replace.hlsl_source =
        "float4 main(float4 p : POSITION) : POSITION { return p * 2.0; }".to_owned();
    h.run();

    h.get_by_label("Compile & Verify").click();
    h.step();
    assert!(
        h.state().handlers.shader.replace.is_compiling(),
        "background compile must still be running before gate_file exists"
    );

    // Click Reset to Decompiled while the slow compile is in flight.
    h.get_by_label("Reset to Decompiled").click();
    h.run();
    assert!(!h.state().handlers.shader.replace.is_compiling());
    assert!(h.state().handlers.shader.replace.preview.is_none());

    // Unblock the slow worker thread, join it to guarantee completion, then step the UI.
    std::fs::write(&gate_file, b"go").expect("gate");
    h.state_mut().handlers.shader.replace.join_worker();
    h.run();

    assert!(
        h.state().handlers.shader.replace.preview.is_none(),
        "stale background compile must not populate preview after Reset to Decompiled"
    );
    assert!(h.query_by_label("Apply Replacement").is_none());
    assert_eq!(h.state().state.edits.stack.dirty_count(), 0);
}

#[test]
fn stale_preview_target_mismatch_refuses_apply() {
    let dir = TempDir::new().expect("temp");
    let good = encode_words(&[
        0xfffe_0300,
        0x0200_001f,
        0x8000_0000,
        0x900f_0000,
        0x0200_001f,
        0x8000_0000,
        0xe00f_0000,
        0x0200_0001,
        0xe00f_0000,
        0x90e4_0000,
        0x0000_ffff,
    ]);
    let good_file = dir.path().join("good.vso");
    std::fs::write(&good_file, &good).expect("good");
    let good_fxc = write_mock_fxc(dir.path(), &good_file);

    let mut h = open_spkg_and_material_harness(sample_spkg());
    h.get_by_label("Replace with HLSL...").click();
    h.run();

    let mut stale_preview = compile_and_verify_hlsl(
        0,
        &vs_orig_code(),
        "float4 main(float4 p : POSITION) : POSITION { return p; }",
        "main",
        Some(&good_fxc),
    )
    .expect("preview");
    let selected_key = SelectionKey::of(h.state().state.selected.as_ref().expect("selected"));
    stale_preview.tag = CompileTargetTag {
        compile_gen: h
            .state()
            .handlers
            .shader
            .replace
            .compile_gen()
            .wrapping_add(99),
        selection: Some(selected_key),
        program_index: 0,
        original_crc: 0x1234_5678,
        original_len: vs_orig_code().len(),
    };
    let row = match &h.state().handlers.shader.parsed {
        Some(Ok(ddon_gui::handlers::shader::ShaderInspect::Package(pkg))) => {
            Some(pkg.programs[0].clone())
        }
        _ => None,
    }
    .expect("parsed spkg");
    let (applied, dirty_count) = {
        let app = h.state_mut();
        let applied = apply_replacement(
            &mut app.state,
            &row,
            &app.handlers.shader.replace,
            &stale_preview,
        );
        (applied, app.state.edits.stack.dirty_count())
    };
    assert!(!applied);
    assert_eq!(dirty_count, 0);
}

#[test]
fn non_shader_record_switch_clears_in_flight_replace_state() {
    let dir = TempDir::new().expect("temp");
    let good = encode_words(&[
        0xfffe_0300,
        0x0200_001f,
        0x8000_0000,
        0x900f_0000,
        0x0200_001f,
        0x8000_0000,
        0xe00f_0000,
        0x0200_0001,
        0xe00f_0000,
        0x90e4_0000,
        0x0000_ffff,
    ]);
    let good_file = dir.path().join("good.vso");
    std::fs::write(&good_file, &good).expect("good");
    let gate_file = dir.path().join("go2.flag");
    let delayed_fxc = write_delayed_mock_fxc(dir.path(), &good_file, &gate_file);

    let mut h = open_spkg_and_material_harness(sample_spkg());
    h.get_by_label("Replace with HLSL...").click();
    h.run();
    h.state_mut().handlers.shader.replace.fxc_path = delayed_fxc.display().to_string();
    h.get_by_label("Compile & Verify").click();
    h.step();
    assert!(h.state().handlers.shader.replace.is_compiling());

    let mat_idx = h
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rMaterial")
        .expect("material entry");
    h.state_mut().state.select(mat_idx);
    h.run();

    assert!(!h.state().handlers.shader.replace.open);
    assert!(!h.state().handlers.shader.replace.is_compiling());
    assert!(h.state().handlers.shader.replace.preview.is_none());

    std::fs::write(&gate_file, b"go").expect("gate");
    h.state_mut().handlers.shader.replace.join_worker();
    h.run();
    assert!(h.state().handlers.shader.replace.preview.is_none());
    assert_eq!(h.state().state.edits.stack.dirty_count(), 0);
}
