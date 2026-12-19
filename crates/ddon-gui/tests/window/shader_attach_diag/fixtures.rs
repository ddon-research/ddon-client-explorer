//! Synthetic SM3/MFX/SPKG/GLB fixture builders for `shader_attach_diag` tests.

use crate::common::{BUILD, records_of};
use ddon_client::material::NamedMaterial;
use ddon_client::shader::{
    CBUFFER, ConstantBuffer, Effect, HANDLE_ID_SHIFT, Object, ObjectBody, Pass, object_id,
};
use ddon_client::shader_package::key::{DrawState, request_words, shader_id};
use ddon_client::{BuildNumber, Text};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::model::{effect as model_effect, extra};
use ddon_client_test::fixture::shader::{ctab, mfx, package, sm3};
use ddon_gui::handlers::shader_diag::attach_native_shaders;
use ddon_gui::model3d::EFFECT_FILE;
use ddon_render::{Input, NativeShaderBinding, Scene};
use std::collections::BTreeMap;

pub(super) use package::base_draw_state;

const RICH_FN_NAMES: [&str; 36] = [
    "FSkinning",
    "FSkinningNone",
    "FSkinning1Weight",
    "FSkinning2Weight",
    "FSkinning4WeightBranch",
    "FSkinning8WeightBranch",
    "FSkinningPF",
    "FSkinningPF1Weight",
    "FSkinningPF2Weight",
    "FSkinningPF4WeightBranch",
    "FSkinningPF8WeightBranch",
    "FAmbientMask",
    "FAmbientMaskEnable",
    "FFog",
    "FFogVTF",
    "FBlendFog",
    "FDeferredLightingEncodeParameter",
    "FDeferredLightingEncodeParameterHalfLambert",
    "FDeferredLightingEncodeParameterOverlap",
    "FLinearColor",
    "FLinearColorSRGB",
    "FAlphaTest",
    "FBRDF",
    "FBRDFHalfLambert",
    "FDissolve",
    "FDissolveTexture",
    "FDeferredLightingSamplingLight",
    "FLighting",
    "FLightingDeferredLighting",
    "FLightingDeferredLightingApproximateSpecular",
    "FLightingDeferredLightingSeparateSpecular",
    "FDynamicLight0",
    "FDynamicLight1",
    "FDynamicLight2",
    "FDynamicLight3",
    "FDynamicLight4",
];

const EXTRA_TEXTURES: [&str; 5] = [
    "tAlbedoMap",
    "tNoise",
    "tLightAccumulationTexture0",
    "tLightAccumulationTexture1",
    "tAmbientMaskMap",
];

const EXTRA_DYN_LIGHTS: [&str; 13] = [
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
    "FFogUber",
    "FBlendFogUber",
];

use sm3::encode_words as build_sm3_program;

fn ctab_samplers(target: &str, samplers: &[(&str, u16)]) -> Vec<u32> {
    let version = if target.starts_with("vs") {
        sm3::VS_3_0
    } else {
        sm3::PS_3_0
    };
    ctab::ctab_samplers(version, target, samplers)
}

pub(super) fn vs_with_matrix_map() -> Vec<u8> {
    let ctab = ctab_samplers("vs_3_0", &[("SSPoint__tMatrixMap", 0)]);
    let mut tokens = vec![0xfffe_0300];
    tokens.extend(ctab);
    tokens.extend_from_slice(&[
        0x0200_001f,
        0x8000_0000,
        0x900f_0000,
        0x0200_001f,
        0x8000_0000,
        0xe00f_0000,
        0x0200_001f,
        0x9000_0000,
        0xa00f_0800,
        0x0200_0001,
        0xe00f_0000,
        0x90e4_0000,
        0x0000_ffff,
    ]);
    build_sm3_program(&tokens)
}

pub(super) fn ps_with_light_accum() -> Vec<u8> {
    let ctab = ctab_samplers("ps_3_0", &[("SSPoint__tLightAccumulationTexture0", 1)]);
    let mut tokens = vec![0xffff_0300];
    tokens.extend(ctab);
    tokens.extend_from_slice(&[
        0x0200_001f,
        0x9000_0000,
        0xa00f_0801,
        0x0200_0001,
        0x800f_0800,
        0xa0e4_0000,
        0x0000_ffff,
    ]);
    build_sm3_program(&tokens)
}

fn push_effect_textures_and_fns(fx: &mut Effect) -> usize {
    for tex_name in EXTRA_TEXTURES {
        let index = u16::try_from(fx.objects.len()).expect("fits");
        fx.objects
            .push(Some(mfx::texture_object(tex_name, index, 2)));
    }
    let fn_names: Vec<&str> = RICH_FN_NAMES.into_iter().chain(EXTRA_DYN_LIGHTS).collect();
    mfx::append_dummy_functions(fx, &fn_names);
    let dep_indices: Vec<u16> = fx
        .objects
        .iter()
        .enumerate()
        .filter_map(|(i, o)| {
            let s = std::str::from_utf8(o.as_ref()?.name.as_ref()?.as_bytes()).ok()?;
            matches!(
                s,
                "FAmbientMask"
                    | "FFog"
                    | "FFogVTF"
                    | "FBlendFog"
                    | "FDeferredLightingEncodeParameter"
                    | "FLinearColor"
                    | "FAlphaTest"
                    | "FBRDF"
                    | "FDissolve"
                    | "FDeferredLightingSamplingLight"
                    | "FLighting"
                    | "FSkinningPF"
                    | "tNoise"
                    | "tLightAccumulationTexture0"
                    | "tLightAccumulationTexture1"
            )
            .then(|| u16::try_from(i).expect("u16"))
        })
        .collect();
    let skin_idx = fx
        .objects
        .iter()
        .position(|o| {
            o.as_ref()
                .and_then(|obj| obj.name.as_ref())
                .is_some_and(|n| n.as_bytes() == b"FSkinning")
        })
        .expect("FSkinning");
    if let Some(Some(skin_obj)) = fx.objects.get_mut(skin_idx)
        && let ObjectBody::Function(fn_body) = &mut skin_obj.body
    {
        fn_body.depends = dep_indices;
    }
    skin_idx
}

pub(super) fn build_expanded_effect() -> (Effect, Pass, u32, Vec<u8>) {
    let mut fx = model_effect(&extra(vec![], &[]));
    fx.string_pool = vec![Text::from("_")];
    let ia_idx = 1usize;
    let ia_handle = (object_id(b"IATest") << HANDLE_ID_SHIFT) | u32::try_from(ia_idx).expect("u32");
    if let Some(Some(ia)) = fx.objects.get_mut(ia_idx) {
        ia.hash = object_id(b"IATest");
    }
    fx.objects[2] = Some(Object {
        name: Some(Text::from("$Globals")),
        sname: None,
        kind: CBUFFER,
        attr: 0,
        sindex: 0,
        index: 2,
        hash: object_id(b"$Globals"),
        body: ObjectBody::ConstantBuffer(ConstantBuffer {
            id: 1,
            variables: Vec::new(),
            initial_values: Vec::new(),
        }),
    });
    let skin_idx = push_effect_textures_and_fns(&mut fx);
    let pass = Pass {
        vs_handle: (object_id(b"FSkinning") << HANDLE_ID_SHIFT)
            | u32::try_from(skin_idx).expect("fits"),
        ..Pass::default()
    };
    let tech_idx = fx.objects.len();
    fx.objects.push(Some(mfx::technique_object(
        "TMaterialStd",
        u16::try_from(tech_idx).expect("fits"),
        vec![("P0", pass)],
    )));
    let fx_bytes = mfx::write_effect(fx.clone());
    (fx, pass, ia_handle, fx_bytes)
}

pub(super) fn shader_id_for(fx: &Effect, pass: &Pass, ds: &DrawState) -> u64 {
    let mut states = ddon_client::shader_package::key::States::defaults(fx);
    ds.apply(fx, &mut states).expect("apply draw state");
    let words = request_words(fx, pass, &states, &ds.head()).expect("words");
    shader_id(&words)
}

pub(super) fn build_spkg_with_ids(shader_version: u32, ia_handle: u32, ids: &[u64]) -> Vec<u8> {
    package::spkg_with_ids(
        shader_version,
        ia_handle,
        vs_with_matrix_map(),
        ps_with_light_accum(),
        ids,
    )
}

pub(super) fn build_spkg_with_dual_passes(
    shader_version: u32,
    ia_handle: u32,
    shading_id: u64,
    gbuffer_id: u64,
) -> Vec<u8> {
    let mut pkg = package::empty_package();
    pkg.shaders.push(package::shader_entry(0, 0, 0, 0, 0));
    pkg.shaders.push(package::shader_entry(1, 1, 0, 0, 0));
    pkg.inputs.push(ddon_client::shader_package::ShaderInput {
        layouts: [ia_handle, 0, 0, 0],
        crc: 0,
    });
    pkg.vertex
        .push(package::program(vs_with_matrix_map(), 0, 0));
    pkg.vertex
        .push(package::program(vs_with_matrix_map(), 0, 1));
    pkg.pixel
        .push(package::program(ps_with_light_accum(), 0, 0));
    pkg.pixel
        .push(package::program(ps_with_light_accum(), 0, 1));
    pkg.tables.push(ddon_client::shader_package::ShaderTable {
        id: 0,
        next: 0,
        index: 0,
        conflict: false,
    });
    pkg.upsert_request(shading_id, 0)
        .expect("upsert shading shader");
    pkg.upsert_request(gbuffer_id, 1)
        .expect("upsert gbuffer shader");
    package::write_spkg(&ddon_client::shader_package::ShaderPackage {
        shader_version,
        data: ddon_client::shader_package::PackageData::V36(pkg),
    })
}

fn minimal_glb_with_pass(draw_pass: u8) -> Vec<u8> {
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
    let named_states = NamedMaterial {
        class: ddon_client::material::MaterialClass::Named(ddon_client::material::ClassName {
            class: "nDraw::MaterialStd".to_owned(),
            technique: "TMaterialStd".to_owned(),
        }),
        textures: BTreeMap::new(),
        functions: BTreeMap::new(),
        samplers: BTreeMap::new(),
        constants: BTreeMap::new(),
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
            { "buffer": 0, "byteOffset": 36, "byteLength": 6 }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0, 0, 0], "max": [1, 1, 0] },
            { "bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR" }
        ],
        "materials": [{
            "name": "Mat0",
            "extras": {
                "draw": { "draw_pass": draw_pass },
                "ddon": { "states": serde_json::to_value(&named_states).expect("states json") }
            }
        }],
        "meshes": [{
            "primitives": [{ "attributes": { "POSITION": 0 }, "indices": 1, "mode": 4, "material": 0 }]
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

pub(super) fn attach_on_spkg(
    fx_bytes: &[u8],
    spkg_bytes: &[u8],
    draw_pass: u8,
) -> NativeShaderBinding {
    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose(EFFECT_FILE, fx_bytes.to_vec())
        .loose("sa/DX9/root/sc/DX9/root.spkg", spkg_bytes.to_vec());
    let (records, _) = records_of(&client);
    let glb = minimal_glb_with_pass(draw_pass);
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
    scene.materials[0]
        .native_shader
        .clone()
        .expect("native shader")
}
