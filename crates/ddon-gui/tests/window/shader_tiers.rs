//! Tests for Wave 8 GUI shading-tier selector visibility & wiring, lazy `.spkg` shader
//! attachment, 3D/model Inspector shader diagnostics, and stage vs standalone collision roles.

use crate::common::{BUILD, at_once, client_of, no_repaint};
use ddon_client::core::{Resource, Word};
use ddon_client::material::{
    Material as ClientMaterial, MaterialInfo, Materials, State as MatState, StateBlock, name_hash,
};
use ddon_client::model::ModelFile;
use ddon_client::shader::{
    FUNCTION, FunctionObject, Object, ObjectBody, Pass, Shader, TECHNIQUE, Technique,
    TechniquePass, object_id,
};
use ddon_client::shader_package::key::{
    AlphaTest, AmbientMask, ColorSpace, Dissolve, DrawState, Fog, Instancing, Lambert, Lighting,
    Placement, States, request_words, shader_id,
};
use ddon_client::shader_package::{
    Package, PackageData, Program, Shader as PkgShader, ShaderInput, ShaderPackage, ShaderTable,
    TABLE_SIZE,
};
use ddon_client::{BuildNumber, Layout, Text};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::collision::{PartSpec, sbc};
use ddon_client_test::fixture::model::{MATERIAL, effect as model_effect, extra, model};
use ddon_gui::handlers::shader_diag::diagnose_scene_material;
use ddon_gui::model3d::{self, EFFECT_FILE};
use ddon_gui::state::{Asked, State};
use ddon_gui::tabs::{self, ContentMode};
use ddon_gui::ui::{Explorer, Pane};
use ddon_render::plan::{CullMode, TechniqueShaderKind};
use ddon_render::{
    BlendMode, DepthState, Look, Material, MaterialRole, NativeShaderBinding, NativeShaderStatus,
    Shading, ShadingTier, TechniqueFamily, TechniqueKind,
};
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::collections::BTreeMap;
use std::sync::Arc;

fn build_sm3_program(tokens: &[u32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(tokens.len() * 4);
    for t in tokens {
        bytes.extend_from_slice(&t.to_le_bytes());
    }
    bytes
}

fn minimal_vs_code() -> Vec<u8> {
    // vs_3_0: dcl_position v0; dcl_position o0; mov o0, v0; end
    build_sm3_program(&[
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
    ])
}

fn minimal_ps_code(mrt: bool) -> Vec<u8> {
    // ps_3_0: mov oC0, c0; (optional mov oC1, c0); end
    let mut tokens = vec![0xffff_0300, 0x0200_0001, 0x800f_0800, 0xa0e4_0000];
    if mrt {
        tokens.extend_from_slice(&[0x0200_0001, 0x800f_0801, 0xa0e4_0000]);
    }
    tokens.push(0x0000_ffff);
    build_sm3_program(&tokens)
}

fn build_fixture_effect() -> (ddon_client::shader::Effect, Pass, Vec<u8>) {
    let mut fx = model_effect(&extra(vec![], &[]));
    if let Some(Some(obj)) = fx.objects.get_mut(2) {
        obj.kind = ddon_client::shader::CBUFFER;
    }
    let tech_idx = fx.objects.len();
    let tech_name = Text::from("TMaterialStd");
    let pass = Pass::default();
    fx.objects.push(Some(Object {
        name: Some(tech_name.clone()),
        sname: None,
        hash: object_id(tech_name.as_bytes()),
        kind: TECHNIQUE,
        attr: 0,
        sindex: 0,
        index: u16::try_from(tech_idx).expect("fits"),
        body: ObjectBody::Technique(Technique {
            segmentation: false,
            reserved: 0,
            annotations: Vec::new(),
            passes: vec![TechniquePass {
                name: Some(Text::from("P0")),
                pass,
                annotations: Vec::new(),
            }],
        }),
    }));
    let dummy_fn: FunctionObject = serde_json::from_str(
        r#"{"direct_call":false,"attribute":{"kind":0,"count":0},"tessellation":0,"body":{"arguments":0,"ret":{"name":null,"attr":0,"ctype":0,"size":0,"type_info":0,"sname":null,"sindex":0,"offset":0,"svalue":0,"annotations":[],"initial_values":null},"locals":[],"immediates":[],"statement":null},"objects":[],"depends":[],"annotations":[]}"#,
    )
    .expect("fn json");
    for name in DUMMY_FN_NAMES {
        let index = u16::try_from(fx.objects.len()).expect("fits");
        fx.objects.push(Some(Object {
            name: Some(Text::from(name)),
            sname: None,
            kind: FUNCTION,
            attr: 0,
            sindex: 0,
            index,
            hash: object_id(name.as_bytes()),
            body: ObjectBody::Function(Box::new(dummy_fn.clone())),
        }));
    }
    let fx_bytes = Shader::V33(fx.clone())
        .write(Layout::Pc)
        .expect("effect writes");
    (fx, pass, fx_bytes)
}

const DUMMY_FN_NAMES: [&str; 27] = [
    "FSkinning",
    "FSkinningNone",
    "FAmbientMask",
    "FFog",
    "FFogVTF",
    "FBlendFog",
    "FDeferredLightingEncodeParameter",
    "FLinearColor",
    "FLinearColorSRGB",
    "FAlphaTest",
    "FBRDF",
    "FDynamicLight0",
    "FDynamicLight1",
    "FDynamicLight2",
    "FDynamicLight3",
    "FDynamicLight4",
    "FDynamicLight5",
    "FDynamicLight6",
    "FDynamicLight7",
    "FDynamicLightDL0",
    "FDynamicLightDL1",
    "FDynamicLightDL2",
    "FDynamicLightDL3",
    "FDynamicLightDL4",
    "FDynamicLightDL5",
    "FDynamicLightDL6",
    "FDynamicLightDL7",
];

fn shader_fixture(mrt: bool) -> (Vec<u8>, Vec<u8>, u64) {
    let (fx, pass, fx_bytes) = build_fixture_effect();
    let draw_state = DrawState {
        weights: 0,
        inputlayout: 0,
        placement: Placement::World,
        scene_pass: 0,
        lambert: Lambert::Full,
        color: ColorSpace::Srgb,
        lighting: Lighting::Forward,
        alpha_test: AlphaTest::Off,
        fog: Fog::Default,
        ambient_mask: AmbientMask::Off,
        instancing: Instancing::Off,
        dissolve: Dissolve::Own,
        encode_targets: 0,
    };
    let mut states = States::defaults(&fx);
    draw_state.apply(&fx, &mut states).expect("apply");
    let words = request_words(&fx, &pass, &states, &draw_state.head()).expect("words");
    let id = shader_id(&words);
    let mut buckets = vec![0u64; TABLE_SIZE];
    let bucket = usize::try_from(id & 0xfff).expect("bucket");
    buckets[bucket] = 0;
    let pkg = ShaderPackage {
        shader_version: fx.shader_version,
        data: PackageData::V36(Package {
            buckets,
            shaders: vec![PkgShader {
                desc: 1,
                desc_padding: 0,
                params: Word(0),
                param_info: [0, 0],
                stage_param_info: [0; 4],
                pvs: Word(0),
                pps: Word(0),
                stage_programs: [Word(0); 4],
                playout: Word(0),
                resources: Word(0),
                resource_num: 0,
                padding: 0,
            }],
            params: Vec::new(),
            resources: Vec::new(),
            inputs: vec![ShaderInput {
                layouts: [0; 4],
                crc: 0,
            }],
            vertex: vec![Program {
                reserved: false,
                compiled: true,
                regcount: 0,
                crc: 0,
                code: minimal_vs_code(),
            }],
            pixel: vec![Program {
                reserved: false,
                compiled: true,
                regcount: 0,
                crc: 0,
                code: minimal_ps_code(mrt),
            }],
            geometry: Vec::new(),
            tables: vec![ShaderTable {
                id,
                next: 0,
                index: 0,
                conflict: false,
            }],
        }),
    };
    let spkg_bytes = pkg.write(Layout::Pc).expect("spkg writes");
    (fx_bytes, spkg_bytes, id)
}

fn model_with_std_material(fx: &ddon_client::shader::Effect) -> (Vec<u8>, Vec<u8>) {
    let mat_bytes = ClientMaterial::V34(Materials {
        shader_version: fx.shader_version,
        textures: Vec::new(),
        materials: vec![MaterialInfo {
            name: name_hash(MATERIAL.as_bytes()),
            id: 0,
            dti: name_hash(b"nDraw::MaterialStd"),
            draw_pass: 0,
            layer_id: 0,
            fog: false,
            tangent: false,
            half_lambert: false,
            alphatest: false,
            alphatest_ref: 0,
            alphatest_func: 0,
            deferred_lighting: false,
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
    (mdl_bytes, mat_bytes)
}

fn synthetic_spkg_client(with_spkg: bool, mrt: bool) -> (SyntheticClient, u64) {
    let (fx_bytes, spkg_bytes, id) = shader_fixture(mrt);
    let shader = Shader::read(&fx_bytes, Layout::Pc).expect("fx reads");
    let fx = shader.effect().expect("effect");
    let (mdl_bytes, mrl_bytes) = model_with_std_material(fx);
    let mut client = SyntheticClient::pc(BuildNumber::new(BUILD))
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
                    bytes: mrl_bytes,
                },
            ],
        )
        .loose(EFFECT_FILE, fx_bytes);
    if with_spkg {
        client = client.loose("sa/DX9/root/sc/DX9/root.spkg", spkg_bytes);
    }
    (client, id)
}

fn open_harness(client: &SyntheticClient) -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("cipher keys");
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 840.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    harness.run();
    harness
}

#[test]
fn shading_tier_selector_is_only_visible_in_shaded_mode_and_updates_look() {
    let (client, _) = synthetic_spkg_client(false, false);
    let mut harness = open_harness(&client);
    let idx = harness
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rModel")
        .expect("rModel");
    harness.state_mut().state.select(idx);
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "3D").click();
    harness.run();

    // Default shading is Shaded + Technique-Mapped.
    assert_eq!(harness.state().state.look.shading, Shading::Shaded);
    assert_eq!(
        harness.state().state.look.shading_tier,
        ShadingTier::TechniqueMapped
    );
    harness.get_by_label("Standard");
    harness.get_by_label("Technique-Mapped");
    harness.get_by_label("Native SPKG");

    harness.get_by_label("Native SPKG").click();
    harness.run();
    assert_eq!(
        harness.state().state.look.shading_tier,
        ShadingTier::NativeSpkg
    );

    harness.get_by_label("Standard").click();
    harness.run();
    assert_eq!(
        harness.state().state.look.shading_tier,
        ShadingTier::Standard
    );

    // Switching to Unlit / Lit / Normals hides ShadingTier selector.
    for mode in ["Unlit", "Lit", "Normals"] {
        harness.get_by_label(mode).click();
        harness.run();
        assert!(harness.query_by_label("Native SPKG").is_none(), "{mode}");
        assert!(
            harness.query_by_label("Technique-Mapped").is_none(),
            "{mode}"
        );
    }
}

#[test]
fn spkg_binding_wires_into_model_and_reports_inspector_diagnostics() {
    let (client, expected_id) = synthetic_spkg_client(true, false);
    let mut harness = open_harness(&client);
    let idx = harness
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rModel")
        .expect("rModel");
    harness.state_mut().state.select(idx);
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "3D").click();
    harness.run();
    harness.get_by_label("Native SPKG").click();
    harness.run();

    let mesh = match &harness.state().state.mesh {
        Asked::Built(Some(Ok(mesh))) => Some(Arc::clone(mesh)),
        _ => None,
    }
    .expect("expected built model mesh");
    let binding = mesh.scene.materials[0]
        .native_shader
        .as_ref()
        .expect("native shader attached");
    assert_eq!(
        binding.shader_id, expected_id,
        "fallback: {:?}",
        binding.fallback_reason
    );
    assert!(binding.forward_compatible);

    // Open Inspector tab for rModel and verify shader readout appears.
    assert!(tabs::applies_class(Some("rModel"), Pane::Inspector));
    assert!(tabs::applies_mode(
        ContentMode::StagePreview,
        Pane::Inspector
    ));
    harness
        .get_by_role_and_label(Role::Tab, "Inspector")
        .click();
    harness.run();
    harness.get_by_label_contains("3D Material & Shader Diagnostics");
    harness.get_by_label_contains("root.spkg loaded");
}

#[test]
fn missing_spkg_reports_clear_fallback_reason() {
    let (no_spkg_client, _) = synthetic_spkg_client(false, false);
    let mut state = State::new(at_once(), no_repaint()).expect("cipher");
    state.open(client_of(
        Arc::new(no_spkg_client.source()),
        VersionList::Absent,
        None,
    ));
    state.receive();
    let pkg_err = state
        .records
        .as_ref()
        .expect("records")
        .shader_package()
        .expect_err("missing spkg")
        .to_owned();
    let mat = Material {
        name: Some("mat0".to_owned()),
        technique: Some("TMaterialStd".to_owned()),
        technique_kind: TechniqueKind::Standard,
        technique_family: TechniqueFamily::Character,
        draw_pass: Some(0),
        blend_mode: BlendMode::Opaque,
        depth: DepthState::default(),
        double_sided: false,
        ..Material::default()
    };
    let diag_missing = diagnose_scene_material(
        0,
        &mat,
        Look {
            shading: Shading::Shaded,
            shading_tier: ShadingTier::NativeSpkg,
            ..Look::DEFAULT
        },
        Some(&pkg_err),
    );
    assert_eq!(diag_missing.technique.as_deref(), Some("TMaterialStd"));
    assert_eq!(diag_missing.technique_family, TechniqueFamily::Character);
    assert_eq!(diag_missing.technique_shader, TechniqueShaderKind::Standard);
    assert_eq!(diag_missing.blend_mode, BlendMode::Opaque);
    assert!(diag_missing.depth.test);
    assert!(diag_missing.depth.write);
    assert_eq!(diag_missing.cull_mode, CullMode::Back);
    assert_eq!(diag_missing.status, NativeShaderStatus::Unbound);
    assert_eq!(diag_missing.status_label(), "Unbound");
    assert!(
        diag_missing
            .fallback_reason
            .as_deref()
            .is_some_and(|r| r.contains("root.spkg")),
        "{:?}",
        diag_missing.fallback_reason
    );
}

#[test]
fn mrt_pixel_shader_falls_back_to_tier1_with_diagnostic_reason() {
    let (mrt_client, expected_id) = synthetic_spkg_client(true, true);
    let mut mrt_harness = open_harness(&mrt_client);
    let idx = mrt_harness
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rModel")
        .expect("rModel");
    mrt_harness.state_mut().state.select(idx);
    mrt_harness.run();
    mrt_harness.get_by_role_and_label(Role::Tab, "3D").click();
    mrt_harness.run();
    mrt_harness.get_by_label("Native SPKG").click();
    mrt_harness.run();
    let mesh = match &mrt_harness.state().state.mesh {
        Asked::Built(Some(Ok(mesh))) => Some(Arc::clone(mesh)),
        _ => None,
    }
    .expect("expected built model mesh");
    let diag_mrt = diagnose_scene_material(
        0,
        &mesh.scene.materials[0],
        mrt_harness.state().state.look,
        None,
    );
    assert_eq!(diag_mrt.shader_id, Some(expected_id));
    assert_eq!(diag_mrt.vs_index, Some(0));
    assert_eq!(diag_mrt.ps_index, Some(0));
    assert!(matches!(
        diag_mrt.status,
        NativeShaderStatus::Fallback { .. }
    ));
    assert_eq!(diag_mrt.status_label(), "Fallback");
    assert!(
        diag_mrt
            .fallback_reason
            .as_deref()
            .is_some_and(|r| r.contains("oC1")),
        "{:?}",
        diag_mrt.fallback_reason
    );
}

#[test]
fn standalone_collision_is_visible_while_stage_collision_stays_proxy() {
    let bytes = sbc(&[PartSpec {
        vertices: 3,
        triangles: &[([0, 1, 2], 0, 0)],
    }]);
    let (standalone, _) =
        model3d::collision_scene(&bytes, "st02_h00", ddon_export::collision::Kind::Mesh)
            .expect("standalone collision");
    assert_eq!(standalone.materials[0].role, MaterialRole::Standard);
    assert_ne!(
        standalone.materials[0].technique_kind,
        TechniqueKind::Collision
    );
    let _ = NativeShaderBinding {
        shader_id: 0,
        vs_index: 0,
        ps_index: 0,
        technique_name: None,
        draw_pass: None,
        vs_wgsl: Arc::from(""),
        ps_wgsl: Arc::from(""),
        float_constants: Vec::new(),
        int_constants: Vec::new(),
        bool_constants: Vec::new(),
        matrix_slots: ddon_render::MatrixRegisterSlots::default(),
        engine_slots: ddon_render::NativeEngineUniformSlots::default(),
        sampler_slots: BTreeMap::new(),
        sampler_roles: BTreeMap::new(),
        output_encode: ddon_render::NativeOutputEncode::Raw,
        vertex_streams: Vec::new(),
        vertex_layout: None,
        forward_compatible: false,
        fallback_reason: None,
    };
}
