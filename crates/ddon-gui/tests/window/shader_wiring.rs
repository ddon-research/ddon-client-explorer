mod fixtures;

use crate::common::{BUILD, records_of};
use ddon_client::core::Resource;
use ddon_client::model::ModelFile;
use ddon_client::{BuildNumber, Layout};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::model::{extra, model};
use ddon_gui::handlers::shader::ShaderInspect;
use ddon_gui::handlers::shader_diag::attach_native_shaders;
use ddon_gui::handlers::shader_reverse::decompile_program_hlsl;
use ddon_gui::model3d::EFFECT_FILE;
use ddon_gui::state::Asked;
use ddon_gui::ui::Pane;
use ddon_render::{Input, MatrixRegisterSlots, NativeFrameMatrices, Scene};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use fixtures::{
    build_bc1_srgb_tex_bytes, build_multi_program_spkg, build_rich_effect,
    build_single_enriched_spkg, build_textured_material, compute_textured_shader_id,
    compute_textured_shader_id_with_encode, open_harness,
};
use std::sync::Arc;

fn select_spkg_inspector(harness: &mut egui_kittest::Harness<'static, ddon_gui::ui::Explorer>) {
    let spkg_idx = harness
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rShaderPackage")
        .expect("rShaderPackage");
    harness.state_mut().state.select(spkg_idx);
    harness.run();
    harness
        .get_by_role_and_label(Role::Tab, "Inspector")
        .click();
    harness.step();
    harness.state_mut().handlers.shader.reverse.join_worker();
    harness.run_steps(16);
}

#[test]
fn spkg_inspector_uses_effect_hlsl_enrichment_invalidates_cache_and_shows_reverse_candidates() {
    let (fx, _pass, _tex_slot, fx_bytes) = build_rich_effect();
    let spkg_bytes = build_single_enriched_spkg(fx.shader_version);

    let no_mfx_client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose("sa/DX9/root/sc/DX9/root.spkg", spkg_bytes.clone());
    let mut harness = open_harness(&no_mfx_client);
    select_spkg_inspector(&mut harness);
    harness.get_by_label_contains("No DDOShaderPackage.mfx loaded");

    let with_mfx_client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose("sa/DX9/root/sc/DX9/root.spkg", spkg_bytes)
        .loose(EFFECT_FILE, fx_bytes);
    let mut harness = open_harness(&with_mfx_client);
    select_spkg_inspector(&mut harness);
    harness.get_by_label_contains("Reverse-Map Candidates (.mfx)");
    harness.get_by_label_contains("TMaterialStd");
    harness.get_by_label_contains("pass #0");

    let spkg = match &harness.state().handlers.shader.parsed {
        Some(Ok(ShaderInspect::Package(spkg))) => Some(spkg),
        _ => None,
    }
    .expect("parsed ShaderInspect::Package");
    let hlsl = decompile_program_hlsl(
        &spkg.programs[0].code,
        0,
        spkg.programs[0].stage,
        &spkg.package,
        harness
            .state()
            .state
            .records
            .as_ref()
            .and_then(|r| r.effect()),
    )
    .expect("enriched hlsl");
    assert!(
        hlsl.contains("fRimScale"),
        "missing .mfx annotation: {hlsl}"
    );
    assert!(
        hlsl.contains("// inputs:"),
        "missing input layout annotation: {hlsl}"
    );

    harness.state_mut().handlers.shader.filter = "unrelated".to_owned();
    harness
        .state_mut()
        .handlers
        .shader
        .open_program_in_spkg(None, 1);
    harness.run();
    assert_eq!(harness.state().handlers.shader.selected_program, 1);
    assert_eq!(harness.state().handlers.shader.filter, "");
}

fn textured_client_fixture() -> (SyntheticClient, u64, u64) {
    let (fx, pass, tex_slot_idx, fx_bytes) = build_rich_effect();
    let tex_bytes = build_bc1_srgb_tex_bytes();
    let (tex_slot_handle, mat_bytes) = build_textured_material(&fx, tex_slot_idx);
    let mut mdl = model(&extra(vec![], &[]), 0);
    mdl.primitives[0].weight_num = 2;
    let mdl_bytes = ModelFile::V210(mdl).write(Layout::Pc).expect("mod writes");
    let model_shader_id = compute_textured_shader_id(&fx, &pass, tex_slot_idx, tex_slot_handle, 2);
    let mrl_shader_id = compute_textured_shader_id(&fx, &pass, tex_slot_idx, tex_slot_handle, 0);
    let spkg_bytes = build_multi_program_spkg(fx.shader_version, model_shader_id, mrl_shader_id);
    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .archive(
            "obj/m02.arc",
            &[
                ArchiveEntry {
                    path: "obj\\m02\\m02",
                    class: "rModel",
                    bytes: mdl_bytes,
                },
                ArchiveEntry {
                    path: "obj\\m02\\m02",
                    class: "rMaterial",
                    bytes: mat_bytes,
                },
                ArchiveEntry {
                    path: "obj\\m02\\tex\\albedo_BM",
                    class: "rTexture",
                    bytes: tex_bytes,
                },
            ],
        )
        .loose(EFFECT_FILE, fx_bytes)
        .loose("sa/DX9/root/sc/DX9/root.spkg", spkg_bytes);
    (client, model_shader_id, mrl_shader_id)
}

#[test]
fn native_spkg_resolves_texture_crc_weights_half_pixel_and_jumps_from_inspectors() {
    let (client, model_shader_id, mrl_shader_id) = textured_client_fixture();
    let mut harness = open_harness(&client);
    let entry_of = |h: &egui_kittest::Harness<'static, ddon_gui::ui::Explorer>, cls: &str| {
        h.state()
            .state
            .tree
            .entries
            .iter()
            .position(|e| e.class == cls)
            .expect(cls)
    };
    let model_idx = entry_of(&harness, "rModel");
    let mrl_idx = entry_of(&harness, "rMaterial");

    harness.state_mut().state.select(model_idx);
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "3D").click();
    harness.run();
    harness.get_by_label("Native SPKG").click();
    harness.run();

    let mesh = match &harness.state().state.mesh {
        Asked::Built(Some(Ok(mesh))) => Some(Arc::clone(mesh)),
        _ => None,
    }
    .expect("built model mesh");
    let binding = mesh.scene.materials[0]
        .native_shader
        .as_ref()
        .expect("native shader");
    assert_eq!(binding.shader_id, model_shader_id);
    assert!(binding.forward_compatible);
    assert_eq!(binding.matrix_slots.half_pixel_offset, Some(8));
    let packed = binding.pack_float_constants(&NativeFrameMatrices {
        world: ddon_render::glam::Mat4::IDENTITY,
        view: ddon_render::glam::Mat4::IDENTITY,
        proj: ddon_render::glam::Mat4::IDENTITY,
        view_proj: ddon_render::glam::Mat4::IDENTITY,
        world_view_proj: ddon_render::glam::Mat4::IDENTITY,
        world_inverse_transpose: ddon_render::glam::Mat4::IDENTITY,
    });
    assert_eq!(&packed[8 * 16..9 * 16], &[0u8; 16]);
    let _ = MatrixRegisterSlots::default();

    harness
        .get_by_role_and_label(Role::Tab, "Inspector")
        .click();
    harness.run();
    harness.get_by_label_contains("#0 ").click();
    harness.run();
    harness.get_by_label("PS #1").click();
    harness.step();
    harness.state_mut().handlers.shader.reverse.join_worker();
    harness.run_steps(16);
    assert_eq!(
        harness
            .state()
            .state
            .selected
            .as_ref()
            .map(|s| s.entry.class),
        Some("rShaderPackage")
    );
    assert_eq!(harness.state().handlers.shader.selected_program, 3);
    assert!(harness.state().dock().find_tab(&Pane::Inspector).is_some());

    harness.state_mut().state.select(mrl_idx);
    harness.run();
    harness
        .get_by_role_and_label(Role::Tab, "Inspector")
        .click();
    harness.run();
    assert_eq!(harness.state().handlers.shader.mrl_diag_cache.len(), 1);
    harness.get_by_label_contains(&format!("id={mrl_shader_id:#018x}"));
    harness.get_by_label("VS #1").click();
    harness.step();
    harness.state_mut().handlers.shader.reverse.join_worker();
    harness.run_steps(16);
    assert_eq!(
        harness
            .state()
            .state
            .selected
            .as_ref()
            .map(|s| s.entry.class),
        Some("rShaderPackage")
    );
    assert_eq!(harness.state().handlers.shader.selected_program, 1);
}

#[test]
fn native_spkg_resolves_encode_targets_5_srgb_sqrt_with_hdr_output_encode() {
    let (fx, pass, tex_slot_idx, fx_bytes) = build_rich_effect();
    let tex_bytes = build_bc1_srgb_tex_bytes();
    let (tex_slot_handle, mat_bytes) = build_textured_material(&fx, tex_slot_idx);
    let mut mdl = model(&extra(vec![], &[]), 0);
    mdl.primitives[0].weight_num = 2;
    let mdl_bytes = ModelFile::V210(mdl).write(Layout::Pc).expect("mod writes");
    let encode5_model_id =
        compute_textured_shader_id_with_encode(&fx, &pass, tex_slot_idx, tex_slot_handle, 2, 5);
    let encode5_mrl_id =
        compute_textured_shader_id_with_encode(&fx, &pass, tex_slot_idx, tex_slot_handle, 0, 5);
    let spkg_bytes = build_multi_program_spkg(fx.shader_version, encode5_model_id, encode5_mrl_id);
    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .archive(
            "obj/m02.arc",
            &[
                ArchiveEntry {
                    path: "obj\\m02\\m02",
                    class: "rModel",
                    bytes: mdl_bytes,
                },
                ArchiveEntry {
                    path: "obj\\m02\\m02",
                    class: "rMaterial",
                    bytes: mat_bytes,
                },
                ArchiveEntry {
                    path: "obj\\m02\\tex\\albedo_BM",
                    class: "rTexture",
                    bytes: tex_bytes,
                },
            ],
        )
        .loose(EFFECT_FILE, fx_bytes)
        .loose("sa/DX9/root/sc/DX9/root.spkg", spkg_bytes);

    let mut harness = open_harness(&client);
    let model_idx = harness
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rModel")
        .expect("rModel");
    harness.state_mut().state.select(model_idx);
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "3D").click();
    harness.run();
    harness.get_by_label("Native SPKG").click();
    harness.run();

    let mesh = match &harness.state().state.mesh {
        Asked::Built(Some(Ok(mesh))) => Some(Arc::clone(mesh)),
        _ => None,
    }
    .expect("built model mesh");
    let binding = mesh.scene.materials[0]
        .native_shader
        .as_ref()
        .expect("native shader bound for encode_targets=5");
    assert_eq!(binding.shader_id, encode5_model_id);
    assert_eq!(
        binding.output_encode,
        ddon_render::NativeOutputEncode::Srgb0x5
    );
    assert!(binding.forward_compatible);
    assert_eq!(binding.fallback_reason, None);
}

#[test]
fn pending_program_is_scoped_to_target_spkg_and_records_generation_invalidates_caches() {
    let (fx, _pass, _tex_slot, fx_bytes) = build_rich_effect();
    let spkg_bytes = build_single_enriched_spkg(fx.shader_version);
    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose("sa/DX9/root/sc/DX9/root.spkg", spkg_bytes.clone())
        .loose("sa/DX9/other/sc/DX9/other.spkg", spkg_bytes)
        .loose(EFFECT_FILE, fx_bytes);

    let (r1, _) = records_of(&client);
    let (r2, _) = records_of(&client);
    assert!(r2.generation() > r1.generation());
    assert_ne!(r1.effect_id(), r2.effect_id());
    assert_ne!(r1.spkg_id(), r2.spkg_id());

    let mut harness = open_harness(&client);
    let other_idx = harness
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rShaderPackage" && e.path.contains("other"))
        .expect("other spkg");

    // Queue a jump aimed at root.spkg, then switch to other.spkg: must NOT jump into program #1.
    harness.state_mut().handlers.shader.open_program_in_spkg(
        Some((
            "the native folder".to_owned(),
            "sa\\DX9\\root\\sc\\DX9\\root".to_owned(),
        )),
        1,
    );
    harness.state_mut().state.select(other_idx);
    harness.run();
    harness
        .get_by_role_and_label(Role::Tab, "Inspector")
        .click();
    harness.step();
    harness.state_mut().handlers.shader.reverse.join_worker();
    harness.run_steps(16);
    assert_eq!(harness.state().handlers.shader.selected_program, 0);
}

fn build_skipped_prim_glb() -> Vec<u8> {
    let mut bin = Vec::new();
    for v in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
        for f in v {
            bin.extend_from_slice(&f.to_le_bytes());
        }
    }
    for i in [0u16, 1, 2] {
        bin.extend_from_slice(&i.to_le_bytes());
    }
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    let named_states = ddon_client::material::NamedMaterial {
        class: ddon_client::material::MaterialClass::Named(ddon_client::material::ClassName {
            class: "nDraw::MaterialStd".to_owned(),
            technique: "TMaterialStd".to_owned(),
        }),
        textures: std::collections::BTreeMap::from([(
            "tAlbedoMap".to_owned(),
            ddon_client::material::TextureRef::Path(ddon_client::Text::from(
                "obj\\m02\\tex\\albedo_BM",
            )),
        )]),
        functions: std::collections::BTreeMap::new(),
        samplers: std::collections::BTreeMap::new(),
        constants: std::collections::BTreeMap::new(),
        unnamed: Vec::new(),
        raw: Vec::new(),
    };
    let json = serde_json::json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "buffers": [{ "byteLength": bin.len() }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": 36 },
            { "buffer": 0, "byteOffset": 36, "byteLength": 6 },
            { "buffer": 0, "byteOffset": 36, "byteLength": 4 }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0, 0, 0], "max": [1, 1, 0] },
            { "bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR" },
            { "bufferView": 2, "componentType": 5123, "count": 2, "type": "SCALAR" }
        ],
        "materials": [
            { "name": "SkippedLineMat" },
            {
                "name": "ValidTexturedMat",
                "extras": {
                    "draw": { "draw_pass": 0 },
                    "ddon": { "states": serde_json::to_value(&named_states).expect("states json") }
                }
            }
        ],
        "meshes": [{
            "primitives": [
                { "attributes": { "POSITION": 0 }, "indices": 1, "mode": 1, "material": 0 },
                { "attributes": { "POSITION": 0 }, "indices": 2, "mode": 4, "material": 0 },
                { "attributes": { "POSITION": 0 }, "indices": 1 },
                { "attributes": { "POSITION": 0 }, "indices": 1, "mode": 4, "material": 1 }
            ]
        }]
    });
    let mut json_bytes = serde_json::to_vec(&json).expect("json");
    while json_bytes.len() % 4 != 0 {
        json_bytes.push(b' ');
    }
    let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut glb = Vec::with_capacity(total_len);
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&u32::try_from(total_len).expect("len").to_le_bytes());
    glb.extend_from_slice(&u32::try_from(json_bytes.len()).expect("jlen").to_le_bytes());
    glb.extend_from_slice(b"JSON");
    glb.extend_from_slice(&json_bytes);
    glb.extend_from_slice(&u32::try_from(bin.len()).expect("blen").to_le_bytes());
    glb.extend_from_slice(b"BIN\0");
    glb.extend_from_slice(&bin);
    glb
}

#[test]
fn attach_native_shaders_aligns_materials_past_skipped_primitives_and_default_material() {
    let (fx, pass, tex_slot_idx, fx_bytes) = build_rich_effect();
    let tex_bytes = build_bc1_srgb_tex_bytes();
    let (tex_slot_handle, _) = build_textured_material(&fx, tex_slot_idx);
    let shader_id = compute_textured_shader_id(&fx, &pass, tex_slot_idx, tex_slot_handle, 0);
    let spkg_bytes = build_multi_program_spkg(fx.shader_version, shader_id, shader_id);

    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose("obj/m02/tex/albedo_BM.tex", tex_bytes)
        .loose(EFFECT_FILE, fx_bytes)
        .loose("sa/DX9/root/sc/DX9/root.spkg", spkg_bytes);
    let (records, _) = records_of(&client);
    let glb = build_skipped_prim_glb();

    let mut scene = Scene::read(&Input {
        document: &glb,
        file: &|uri| {
            Err(ddon_render::SceneError::Resource {
                uri: uri.to_owned(),
                reason: "no external buffers".to_owned(),
            })
        },
        decode: &|_| Err(ddon_render::SceneError::ImageDecode("no images".to_owned())),
    })
    .expect("scene reads");
    attach_native_shaders(&mut scene, &glb, &records);

    // Primitives 0 (LINES) & 1 (empty indices) are skipped -> scene.materials has [default, ValidTexturedMat].
    assert_eq!(scene.materials.len(), 2);
    assert!(scene.materials[0].native_shader.is_none());
    let bound = scene.materials[1]
        .native_shader
        .as_ref()
        .expect("ValidTexturedMat must align at index 1");
    assert_eq!(bound.shader_id, shader_id);
    assert!(bound.forward_compatible);
}
