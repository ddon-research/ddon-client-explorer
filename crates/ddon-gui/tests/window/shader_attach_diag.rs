//! Tests for expanded `DrawState` resolution (`encode_targets`, `Dissolve`, `Lighting`),
//! enhanced `MaterialShaderDiag` readouts, and `egui_kittest` Shader Diagnostics UI panes.

#[path = "shader_attach_diag/fixtures.rs"]
mod fixtures;

use crate::common::{BUILD, at_once, client_of, no_repaint};
use ddon_client::BuildNumber;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::material::{
    Material as ClientMaterial, MaterialInfo, Materials, State as MatState, StateBlock, name_hash,
};
use ddon_client::model::ModelFile;
use ddon_client::shader_package::key::{AmbientMask, DeferredLight, Dissolve, Fog, Lighting};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::model::{MATERIAL, extra, model};
use ddon_export::shader::{
    ResolvedSpkgBinding, SpkgEngineUniformSlots, SpkgMatrixSlots, SpkgOutputEncode, SpkgPassKind,
    SpkgSamplerBinding, SpkgSamplerRole, SpkgTextureDimension,
};
use ddon_gui::handlers::shader_diag::diagnose_scene_material;
use ddon_gui::model3d::{EFFECT_FILE, to_native_shader_binding};
use ddon_gui::state::Asked;
use ddon_gui::ui::Explorer;
use ddon_render::{
    Look, Material, MatrixRegisterSlots, NativeChannelTransform, NativeEngineUniformSlots,
    NativeOutputEncode, NativePassKind, NativeSamplerRole, NativeShaderBinding, NativeShaderStatus,
    NativeVertexChannel, NativeVertexLayout, NativeVertexSlot, Shading, ShadingTier,
};
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use fixtures::{
    attach_on_spkg, base_draw_state, build_expanded_effect, build_spkg_with_dual_passes,
    build_spkg_with_ids, shader_id_for,
};
use std::collections::BTreeMap;
use std::sync::Arc;

#[test]
fn resolve_probe_order_covers_encode_targets_dissolve_and_lighting() {
    let (fx, pass, ia_handle, fx_bytes) = build_expanded_effect();

    // 1. encode_targets priority order: 0x6 -> 0x0 -> 0x5 -> 0x7.
    let id_06 = shader_id_for(
        &fx,
        &pass,
        &base_draw_state(0, Lighting::Forward, Dissolve::Own, 0x6),
    );
    let id_00 = shader_id_for(
        &fx,
        &pass,
        &base_draw_state(0, Lighting::Forward, Dissolve::Own, 0x0),
    );
    let id_05 = shader_id_for(
        &fx,
        &pass,
        &base_draw_state(0, Lighting::Forward, Dissolve::Own, 0x5),
    );
    let id_07 = shader_id_for(
        &fx,
        &pass,
        &base_draw_state(0, Lighting::Forward, Dissolve::Own, 0x7),
    );

    let b_all = attach_on_spkg(
        &fx_bytes,
        &build_spkg_with_ids(fx.shader_version, ia_handle, &[id_07, id_05, id_00, id_06]),
        0,
    );
    assert_eq!(b_all.shader_id, id_06);
    assert_eq!(b_all.output_encode, NativeOutputEncode::SrgbRcRgb0x6);
    assert_eq!(b_all.vertex_layout.as_ref().map(|l| l.slots.len()), Some(1));

    let b_no_6 = attach_on_spkg(
        &fx_bytes,
        &build_spkg_with_ids(fx.shader_version, ia_handle, &[id_07, id_05, id_00]),
        0,
    );
    assert_eq!(b_no_6.shader_id, id_00);
    assert_eq!(b_no_6.output_encode, NativeOutputEncode::Raw);

    let b_no_6_0 = attach_on_spkg(
        &fx_bytes,
        &build_spkg_with_ids(fx.shader_version, ia_handle, &[id_07, id_05]),
        0,
    );
    assert_eq!(b_no_6_0.shader_id, id_05);
    assert_eq!(b_no_6_0.output_encode, NativeOutputEncode::Srgb0x5);

    let b_only_7 = attach_on_spkg(
        &fx_bytes,
        &build_spkg_with_ids(fx.shader_version, ia_handle, &[id_07]),
        0,
    );
    assert_eq!(b_only_7.shader_id, id_07);
    assert_eq!(b_only_7.output_encode, NativeOutputEncode::SrgbRrRgbI0x7);

    // 2. Dissolve priority order: Texture -> Own.
    let id_tex = shader_id_for(
        &fx,
        &pass,
        &base_draw_state(0, Lighting::Forward, Dissolve::Texture, 0x6),
    );
    let b_dissolve = attach_on_spkg(
        &fx_bytes,
        &build_spkg_with_ids(fx.shader_version, ia_handle, &[id_06, id_tex]),
        0,
    );
    assert_eq!(b_dissolve.shader_id, id_tex);

    // 3. Lighting priority order on scene_pass=12: Deferred -> Forward.
    let def_ds = base_draw_state(
        12,
        Lighting::Deferred(DeferredLight::ApproximateSpecular),
        Dissolve::Texture,
        0x6,
    );
    let fwd_ds = base_draw_state(12, Lighting::Forward, Dissolve::Texture, 0x6);
    let id_def = shader_id_for(&fx, &pass, &def_ds);
    let id_fwd = shader_id_for(&fx, &pass, &fwd_ds);
    assert_ne!(id_def, id_fwd);

    let b_both = attach_on_spkg(
        &fx_bytes,
        &build_spkg_with_ids(fx.shader_version, ia_handle, &[id_fwd, id_def]),
        12,
    );
    assert_eq!(b_both.shader_id, id_def);
    assert!(b_both.forward_compatible);

    let b_fwd_only = attach_on_spkg(
        &fx_bytes,
        &build_spkg_with_ids(fx.shader_version, ia_handle, &[id_fwd]),
        12,
    );
    assert_eq!(b_fwd_only.shader_id, id_fwd);
    assert!(b_fwd_only.forward_compatible);
}

#[test]
fn diagnose_scene_material_reports_output_encode_playout_and_sampler_roles() {
    let mat = Material {
        name: Some("SkinnedDeferred".to_owned()),
        technique: Some("TMaterialStd".to_owned()),
        draw_pass: Some(12),
        native_shader: Some(NativeShaderBinding {
            shader_id: 0xdead_beef,
            vs_index: 3,
            ps_index: 7,
            technique_name: Some("TMaterialStd".to_owned()),
            draw_pass: Some(12),
            vs_wgsl: Arc::from(""),
            ps_wgsl: Arc::from(""),
            vs_float_constants: Vec::new(),
            float_constants: Vec::new(),
            int_constants: Vec::new(),
            bool_constants: Vec::new(),
            matrix_slots: MatrixRegisterSlots::default(),
            engine_slots: NativeEngineUniformSlots::default(),
            sampler_slots: BTreeMap::new(),
            sampler_roles: BTreeMap::from([
                (0, NativeSamplerRole::MatrixMap),
                (1, NativeSamplerRole::LightAccumulation0),
            ]),
            output_encode: NativeOutputEncode::SrgbRcRgb0x6,
            vertex_streams: Vec::new(),
            vertex_layout: Some(NativeVertexLayout {
                slots: vec![NativeVertexSlot {
                    location: 0,
                    channels: [(
                        NativeVertexChannel::PositionX,
                        NativeChannelTransform::Identity,
                    ); 4],
                }],
            }),
            pass_kind: ddon_render::NativePassKind::Forward,
            gbuffer_pass: None,
            forward_compatible: false,
            fallback_reason: Some(
                "draw lighting state Deferred targets deferred/tangent pass".to_owned(),
            ),
        }),
        ..Material::default()
    };
    let diag = diagnose_scene_material(
        0,
        &mat,
        Look {
            shading: Shading::Shaded,
            shading_tier: ShadingTier::NativeSpkg,
            ..Look::DEFAULT
        },
        None,
    );
    assert_eq!(diag.output_encode, NativeOutputEncode::SrgbRcRgb0x6);
    assert_eq!(diag.encode_targets, Some(0x6));
    assert_eq!(diag.vertex_layout_slots, Some(1));
    assert!(diag.uses_matrix_map);
    assert!(diag.uses_light_accum);
    assert_eq!(diag.lighting_state.as_deref(), Some("Deferred"));
}

fn build_deferred_diag_client() -> SyntheticClient {
    let (fx, pass, ia_handle, fx_bytes) = build_expanded_effect();
    let ds = base_draw_state(
        12,
        Lighting::Deferred(DeferredLight::ApproximateSpecular),
        Dissolve::Texture,
        0x6,
    );
    let target_id = shader_id_for(&fx, &pass, &ds);
    let spkg_bytes = build_spkg_with_ids(fx.shader_version, ia_handle, &[target_id]);
    let mat_bytes = ClientMaterial::V34(Materials {
        shader_version: fx.shader_version,
        textures: Vec::new(),
        materials: vec![MaterialInfo {
            name: name_hash(MATERIAL.as_bytes()),
            id: 0,
            dti: name_hash(b"nDraw::MaterialStd"),
            draw_pass: 12,
            layer_id: 0,
            fog: false,
            tangent: false,
            half_lambert: false,
            alphatest: false,
            alphatest_ref: 0,
            alphatest_func: 0,
            deferred_lighting: true,
            polygon_offset: 0,
            bsstate: 0,
            rsstate: 0,
            dsstate: 0,
            reserved1: false,
            stencil_ref: 0,
            blend_factor: [1.0; 4],
            states: StateBlock {
                states: Vec::<MatState>::new(),
                constants: Vec::new(),
            },
            animation: None,
        }],
    })
    .write(Layout::Pc)
    .expect("mrl writes");
    let mdl_bytes = ModelFile::V210(model(&extra(vec![], &[]), 0))
        .write(Layout::Pc)
        .expect("mod writes");
    SyntheticClient::pc(BuildNumber::new(BUILD))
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
            ],
        )
        .loose(EFFECT_FILE, fx_bytes)
        .loose("sa/DX9/root/sc/DX9/root.spkg", spkg_bytes)
}

#[test]
fn inspector_ui_displays_output_encode_playout_and_sampler_roles() {
    let client = build_deferred_diag_client();
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("cipher keys");
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    harness.run();

    let mrl_idx = harness
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rMaterial")
        .expect("rMaterial");
    harness.state_mut().state.select(mrl_idx);
    harness.run();
    harness
        .get_by_role_and_label(Role::Tab, "Inspector")
        .click();
    harness.run();

    harness.get_by_label_contains("Output Encode");
    harness.get_by_label_contains(".spkg Shader");
    assert!(harness.query_by_label_contains("G-Buffer (pass=").is_none());
    harness.get_by_label_contains("encode_targets=0x6");
    harness.get_by_label_contains("playout active (1 slots)");
    harness.get_by_label_contains("tMatrixMap");
    harness.get_by_label_contains("tLightAccumulationTexture0");

    let mdl_idx = harness
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rModel")
        .expect("rModel");
    harness.state_mut().state.select(mdl_idx);
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "3D").click();
    harness.run();
    let mesh = match &harness.state().state.mesh {
        Asked::Built(Some(Ok(mesh))) => Some(Arc::clone(mesh)),
        _ => None,
    }
    .expect("built model mesh");
    let model_diag = diagnose_scene_material(
        0,
        &mesh.scene.materials[0],
        Look {
            shading: Shading::Shaded,
            shading_tier: ShadingTier::NativeSpkg,
            ..Look::DEFAULT
        },
        None,
    );
    assert_eq!(model_diag.active_tier, ShadingTier::NativeSpkg);
    assert_eq!(model_diag.output_encode, NativeOutputEncode::SrgbRcRgb0x6);
    assert_eq!(model_diag.encode_targets, Some(0x6));
    assert_eq!(model_diag.vertex_layout_slots, Some(1));
    assert!(model_diag.uses_matrix_map);
    assert!(model_diag.uses_light_accum);
    assert!(matches!(
        model_diag.status,
        NativeShaderStatus::Ready { .. }
    ));
    harness
        .get_by_role_and_label(Role::Tab, "Inspector")
        .click();
    harness.run();
    harness.get_by_label_contains("#0 ").click();
    harness.run();
    harness.get_by_label_contains("encode_targets=0x6");
    harness.get_by_label_contains("playout active (1 slots)");
    harness.get_by_label_contains("tMatrixMap");
    harness.get_by_label_contains("tLightAccumulationTexture0");
}

#[test]
fn deferred_lighting_with_light_accum_resolves_as_active_and_finds_uber_fog_ambient_mask() {
    let (fx, pass, ia_handle, fx_bytes) = build_expanded_effect();
    let def_ds = base_draw_state(
        12,
        Lighting::Deferred(DeferredLight::ApproximateSpecular),
        Dissolve::Texture,
        0x6,
    );
    let def_id = shader_id_for(&fx, &pass, &def_ds);
    let b_def = attach_on_spkg(
        &fx_bytes,
        &build_spkg_with_ids(fx.shader_version, ia_handle, &[def_id]),
        12,
    );
    assert_eq!(b_def.shader_id, def_id);
    assert_eq!(b_def.fallback_reason, None);
    assert!(b_def.forward_compatible);
    assert!(
        b_def
            .sampler_roles
            .values()
            .any(|r| matches!(r, NativeSamplerRole::LightAccumulation0))
    );
    let mat = Material {
        name: Some("DeferredLightAccum".to_owned()),
        technique: Some(MATERIAL.to_owned()),
        draw_pass: Some(12),
        native_shader: Some(b_def),
        ..Material::default()
    };
    let diag = diagnose_scene_material(
        0,
        &mat,
        Look {
            shading: Shading::Shaded,
            shading_tier: ShadingTier::NativeSpkg,
            ..Look::DEFAULT
        },
        None,
    );
    assert_eq!(diag.active_tier, ShadingTier::NativeSpkg);
    assert_eq!(
        diag.status,
        NativeShaderStatus::Ready {
            shader_id: def_id,
            vs_index: 0,
            ps_index: 0,
        }
    );
    assert!(diag.uses_light_accum);

    let uber_ds = ddon_client::shader_package::key::DrawState {
        fog: Fog::Uber,
        ambient_mask: AmbientMask::On,
        ..def_ds
    };
    let uber_id = shader_id_for(&fx, &pass, &uber_ds);
    let b_uber = attach_on_spkg(
        &fx_bytes,
        &build_spkg_with_ids(fx.shader_version, ia_handle, &[uber_id]),
        12,
    );
    assert_eq!(b_uber.shader_id, uber_id);
    assert_eq!(b_uber.fallback_reason, None);
    assert!(b_uber.forward_compatible);
}

fn synthetic_resolved_binding(
    shader_id: u64,
    vs_index: u32,
    ps_index: u32,
    vs_float_constants: Vec<(u16, [f32; 4])>,
    pass_kind: SpkgPassKind,
    gbuffer_pass: Option<Box<ResolvedSpkgBinding>>,
) -> ResolvedSpkgBinding {
    ResolvedSpkgBinding {
        shader_id,
        vs_index,
        ps_index,
        technique_name: "TMaterialStd".to_owned(),
        draw_pass: 12,
        vs_wgsl: Arc::from("vs"),
        ps_wgsl: Arc::from("ps"),
        vs_float_constants,
        float_constants: vec![(4, [0.5, 0.25, 0.125, 1.0])],
        int_constants: Vec::new(),
        bool_constants: Vec::new(),
        matrix_slots: SpkgMatrixSlots::default(),
        engine_slots: SpkgEngineUniformSlots::default(),
        samplers: vec![
            SpkgSamplerBinding {
                sampler_index: 2,
                sampler_name: "tDepthMap".to_owned(),
                texture_slot: None,
                texture_ref: None,
                dimension: SpkgTextureDimension::D2,
                role: SpkgSamplerRole::DepthMap,
            },
            SpkgSamplerBinding {
                sampler_index: 0,
                sampler_name: "tAlbedoMap".to_owned(),
                texture_slot: Some("tAlbedoMap".to_owned()),
                texture_ref: None,
                dimension: SpkgTextureDimension::D2,
                role: SpkgSamplerRole::SceneTexture(()),
            },
        ],
        output_encode: SpkgOutputEncode::SrgbRcRgb0x6,
        vertex_streams: Vec::new(),
        vertex_layout: None,
        pass_kind,
        gbuffer_pass,
        forward_compatible: true,
        fallback_reason: None,
    }
}

#[test]
fn to_native_shader_binding_converts_vs_constants_depth_map_and_recursive_gbuffer() {
    let gb_resolved = synthetic_resolved_binding(
        0x1122_3344_5566_7788,
        5,
        9,
        vec![(1, [1.0, 2.0, 3.0, 4.0])],
        SpkgPassKind::Forward,
        None,
    );
    let main_resolved = synthetic_resolved_binding(
        0x8877_6655_4433_2211,
        2,
        6,
        vec![(0, [9.0, 8.0, 7.0, 6.0])],
        SpkgPassKind::LightPrePass {
            gbuffer_pass: 2,
            mrt: true,
        },
        Some(Box::new(gb_resolved)),
    );
    let slot_images = BTreeMap::from([("tAlbedoMap".to_owned(), 7usize)]);
    let native = to_native_shader_binding(&main_resolved, &slot_images);

    assert_eq!(native.vs_float_constants, vec![(0, [9.0, 8.0, 7.0, 6.0])]);
    assert_eq!(
        native.pass_kind,
        NativePassKind::LightPrePass {
            gbuffer_pass: 2,
            mrt: true,
        }
    );
    assert_eq!(
        native.sampler_roles.get(&2),
        Some(&NativeSamplerRole::DepthMap)
    );
    assert_eq!(native.sampler_slots.get(&0), Some(&7));
    assert_eq!(
        native.sampler_roles.get(&0),
        Some(&NativeSamplerRole::SceneTexture(7))
    );

    let gb = native.gbuffer_pass.as_deref().expect("gbuffer pass");
    assert_eq!(gb.shader_id, 0x1122_3344_5566_7788);
    assert_eq!(gb.vs_index, 5);
    assert_eq!(gb.ps_index, 9);
    assert_eq!(gb.vs_float_constants, vec![(1, [1.0, 2.0, 3.0, 4.0])]);
    assert_eq!(gb.pass_kind, NativePassKind::Forward);
    assert_eq!(gb.gbuffer_pass, None);
    assert_eq!(gb.sampler_roles.get(&2), Some(&NativeSamplerRole::DepthMap));
}

#[test]
fn diagnose_scene_material_reports_gbuffer_fields_for_lpp_and_none_for_forward() {
    let look = Look {
        shading: Shading::Shaded,
        shading_tier: ShadingTier::NativeSpkg,
        ..Look::DEFAULT
    };
    let gb_native = to_native_shader_binding(
        &synthetic_resolved_binding(
            0xaa55_0000_0000_0001,
            4,
            8,
            vec![],
            SpkgPassKind::Forward,
            None,
        ),
        &BTreeMap::new(),
    );
    let lpp_native = to_native_shader_binding(
        &synthetic_resolved_binding(
            0xaa55_0000_0000_0002,
            1,
            3,
            vec![],
            SpkgPassKind::LightPrePass {
                gbuffer_pass: 2,
                mrt: true,
            },
            None,
        ),
        &BTreeMap::new(),
    );
    let mut lpp_binding = lpp_native;
    lpp_binding.gbuffer_pass = Some(Box::new(gb_native));

    let lpp_mat = Material {
        name: Some("LppMat".to_owned()),
        technique: Some("TMaterialStd".to_owned()),
        draw_pass: Some(12),
        native_shader: Some(lpp_binding),
        ..Material::default()
    };
    let lpp_diag = diagnose_scene_material(0, &lpp_mat, look, None);
    assert_eq!(lpp_diag.gbuffer_shader_id, Some(0xaa55_0000_0000_0001));
    assert_eq!(lpp_diag.gbuffer_vs_index, Some(4));
    assert_eq!(lpp_diag.gbuffer_ps_index, Some(8));
    assert_eq!(lpp_diag.gbuffer_pass, Some(2));

    let fwd_mat = Material {
        name: Some("FwdMat".to_owned()),
        technique: Some("TMaterialStd".to_owned()),
        draw_pass: Some(0),
        native_shader: Some(to_native_shader_binding(
            &synthetic_resolved_binding(
                0xbb66_0000_0000_0003,
                0,
                0,
                vec![],
                SpkgPassKind::Forward,
                None,
            ),
            &BTreeMap::new(),
        )),
        ..Material::default()
    };
    let fwd_diag = diagnose_scene_material(1, &fwd_mat, look, None);
    assert_eq!(fwd_diag.gbuffer_shader_id, None);
    assert_eq!(fwd_diag.gbuffer_vs_index, None);
    assert_eq!(fwd_diag.gbuffer_ps_index, None);
    assert_eq!(fwd_diag.gbuffer_pass, None);
    assert_eq!(fwd_diag.lighting_state.as_deref(), Some("Forward"));

    // LPP binding without tLightAccumulationTexture0 still reports Deferred lighting state.
    assert!(!lpp_diag.uses_light_accum);
    assert_eq!(lpp_diag.lighting_state.as_deref(), Some("Deferred"));
}

fn build_lpp_dual_pass_client() -> (SyntheticClient, u64, u64) {
    let (fx, pass, ia_handle, fx_bytes) = build_expanded_effect();
    let shading_ds = base_draw_state(
        12,
        Lighting::Deferred(DeferredLight::ApproximateSpecular),
        Dissolve::Texture,
        0x6,
    );
    let gbuffer_ds = ddon_client::shader_package::key::DrawState {
        encode_targets: 0x0,
        ..shading_ds
    };
    let shading_id = shader_id_for(&fx, &pass, &shading_ds);
    let gbuffer_id = shader_id_for(&fx, &pass, &gbuffer_ds);
    assert_ne!(shading_id, gbuffer_id);
    let spkg_bytes =
        build_spkg_with_dual_passes(fx.shader_version, ia_handle, shading_id, gbuffer_id);
    let mat_bytes = ClientMaterial::V34(Materials {
        shader_version: fx.shader_version,
        textures: Vec::new(),
        materials: vec![MaterialInfo {
            name: name_hash(MATERIAL.as_bytes()),
            id: 0,
            dti: name_hash(b"nDraw::MaterialStd"),
            draw_pass: 12,
            layer_id: 0,
            fog: false,
            tangent: false,
            half_lambert: false,
            alphatest: false,
            alphatest_ref: 0,
            alphatest_func: 0,
            deferred_lighting: true,
            polygon_offset: 0,
            bsstate: 0,
            rsstate: 0,
            dsstate: 0,
            reserved1: false,
            stencil_ref: 0,
            blend_factor: [1.0; 4],
            states: StateBlock {
                states: Vec::<MatState>::new(),
                constants: Vec::new(),
            },
            animation: None,
        }],
    })
    .write(Layout::Pc)
    .expect("mrl writes");
    let mdl_bytes = ModelFile::V210(model(&extra(vec![], &[]), 0))
        .write(Layout::Pc)
        .expect("mod writes");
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
            ],
        )
        .loose(EFFECT_FILE, fx_bytes)
        .loose("sa/DX9/root/sc/DX9/root.spkg", spkg_bytes);
    (client, shading_id, gbuffer_id)
}

fn assert_dual_pass_rows(harness: &Harness<'_, Explorer>, shading_id: u64, gbuffer_id: u64) {
    harness.get_by_label_contains("G-Buffer (pass=1)");
    harness.get_by_label_contains(&format!("id={gbuffer_id:#018x}"));
    harness.get_by_role_and_label(Role::Button, "VS #1");
    harness.get_by_role_and_label(Role::Button, "PS #1");
    harness.get_by_label_contains("Shading (pass=0)");
    harness.get_by_label_contains(&format!("id={shading_id:#018x}"));
    harness.get_by_role_and_label(Role::Button, "VS #0");
    harness.get_by_role_and_label(Role::Button, "PS #0");
    assert!(harness.query_by_label(".spkg Shader").is_none());
}

fn select_first_class(harness: &mut Harness<'_, Explorer>, class: &str) {
    let idx = harness
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == class)
        .expect("entry class present");
    harness.state_mut().state.select(idx);
    harness.run();
}

#[test]
fn inspector_ui_renders_dual_pass_gbuffer_and_shading_jump_rows_for_lpp() {
    let (client, shading_id, gbuffer_id) = build_lpp_dual_pass_client();
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("cipher keys");
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    harness.run();

    // rMaterial Inspector diagnostic path.
    select_first_class(&mut harness, "rMaterial");
    harness
        .get_by_role_and_label(Role::Tab, "Inspector")
        .click();
    harness.run();
    assert_dual_pass_rows(&harness, shading_id, gbuffer_id);

    // Model 3D scene diagnostic path.
    select_first_class(&mut harness, "rModel");
    harness.get_by_role_and_label(Role::Tab, "3D").click();
    harness.run();
    let mesh = match &harness.state().state.mesh {
        Asked::Built(Some(Ok(mesh))) => Some(Arc::clone(mesh)),
        _ => None,
    }
    .expect("built model mesh");
    let model_diag = diagnose_scene_material(
        0,
        &mesh.scene.materials[0],
        Look {
            shading: Shading::Shaded,
            shading_tier: ShadingTier::NativeSpkg,
            ..Look::DEFAULT
        },
        None,
    );
    assert_eq!(model_diag.gbuffer_shader_id, Some(gbuffer_id));
    assert_eq!(model_diag.gbuffer_vs_index, Some(1));
    assert_eq!(model_diag.gbuffer_ps_index, Some(1));
    assert_eq!(model_diag.gbuffer_pass, Some(1));
    assert_eq!(model_diag.shader_id, Some(shading_id));
    assert_eq!(model_diag.vs_index, Some(0));
    assert_eq!(model_diag.ps_index, Some(0));

    harness
        .get_by_role_and_label(Role::Tab, "Inspector")
        .click();
    harness.run();
    harness.get_by_label_contains("#0 ").click();
    harness.run();
    assert_dual_pass_rows(&harness, shading_id, gbuffer_id);
    harness.get_by_role_and_label(Role::Button, "VS #1").click();
    harness.run_steps(8);
    let selected = harness
        .state()
        .state
        .selected
        .as_ref()
        .map(|s| s.entry.class);
    assert_eq!(selected, Some("rShaderPackage"));
}
