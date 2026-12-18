//! Synthetic SM3/MFX/SPKG/GLB fixture builders for `shader_attach_diag` tests.

use crate::common::{BUILD, records_of};
use ddon_client::core::{Resource, Word};
use ddon_client::material::NamedMaterial;
use ddon_client::shader::{
    CBUFFER, ConstantBuffer, Effect, FUNCTION, FunctionObject, HANDLE_ID_SHIFT, Object, ObjectBody,
    Pass, Shader, TECHNIQUE, TEXTURE, Technique, TechniquePass, Texture as ShaderTexture,
    object_id,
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
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::model::{effect as model_effect, extra};
use ddon_gui::handlers::shader_diag::attach_native_shaders;
use ddon_gui::model3d::EFFECT_FILE;
use ddon_render::{Input, NativeShaderBinding, Scene};
use std::collections::BTreeMap;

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

fn build_sm3_program(tokens: &[u32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(tokens.len() * 4);
    for t in tokens {
        bytes.extend_from_slice(&t.to_le_bytes());
    }
    bytes
}

fn ctab_samplers(target: &str, samplers: &[(&str, u16)]) -> Vec<u32> {
    let header_size = 28usize;
    let info_size = 20usize;
    let infos_start = header_size;
    let type_info_start = infos_start + samplers.len() * info_size;
    let mut cursor = type_info_start + 12;
    let mut name_offsets = Vec::new();
    let mut strings = Vec::new();
    for &(name, _) in samplers {
        name_offsets.push(u32::try_from(cursor).expect("small"));
        strings.extend_from_slice(name.as_bytes());
        strings.push(0);
        cursor += name.len() + 1;
    }
    let creator_offset = u32::try_from(cursor).expect("small");
    strings.extend_from_slice(b"test-fxc\0");
    cursor += 9;
    let target_offset = u32::try_from(cursor).expect("small");
    strings.extend_from_slice(target.as_bytes());
    strings.push(0);
    while strings.len() % 4 != 0 {
        strings.push(0);
    }
    let mut table = Vec::new();
    for w in [
        28u32,
        creator_offset,
        0xfffe_0300,
        u32::try_from(samplers.len()).expect("small"),
        u32::try_from(infos_start).expect("small"),
        0u32,
        target_offset,
    ] {
        table.extend_from_slice(&w.to_le_bytes());
    }
    for (&(_, reg), &name_off) in samplers.iter().zip(&name_offsets) {
        table.extend_from_slice(&name_off.to_le_bytes());
        for half in [3u16, reg, 1, 0] {
            table.extend_from_slice(&half.to_le_bytes());
        }
        table.extend_from_slice(&u32::try_from(type_info_start).expect("small").to_le_bytes());
        table.extend_from_slice(&0u32.to_le_bytes());
    }
    for half in [4u16, 0, 1, 1, 0, 0] {
        table.extend_from_slice(&half.to_le_bytes());
    }
    table.extend_from_slice(&strings);
    while table.len() % 4 != 0 {
        table.push(0);
    }
    let length = u32::try_from(table.len() / 4 + 1).expect("small");
    let mut out = vec![0xfffe | (length << 16), u32::from_le_bytes(*b"CTAB")];
    for chunk in table.as_chunks::<4>().0 {
        out.push(u32::from_le_bytes(*chunk));
    }
    out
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
        fx.objects.push(Some(Object {
            name: Some(Text::from(tex_name)),
            sname: None,
            hash: object_id(tex_name.as_bytes()),
            kind: TEXTURE,
            attr: 0,
            sindex: 0,
            index,
            body: ObjectBody::Texture(ShaderTexture {
                ttype: 2,
                bits: 0,
                values: [0.0; 4],
                annotations: Vec::new(),
            }),
        }));
    }
    let dummy_fn: FunctionObject = serde_json::from_str(
        r#"{"direct_call":false,"attribute":{"kind":0,"count":0},"tessellation":0,"body":{"arguments":0,"ret":{"name":null,"attr":0,"ctype":0,"size":0,"type_info":0,"sname":null,"sindex":0,"offset":0,"svalue":0,"annotations":[],"initial_values":null},"locals":[],"immediates":[],"statement":null},"objects":[],"depends":[],"annotations":[]}"#,
    )
    .expect("fn json");
    for name in RICH_FN_NAMES.into_iter().chain(EXTRA_DYN_LIGHTS) {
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
    let tech_name = Text::from("TMaterialStd");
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
    let fx_bytes = Shader::V33(fx.clone())
        .write(Layout::Pc)
        .expect("effect writes");
    (fx, pass, ia_handle, fx_bytes)
}

pub(super) fn shader_id_for(fx: &Effect, pass: &Pass, ds: &DrawState) -> u64 {
    let mut states = States::defaults(fx);
    ds.apply(fx, &mut states).expect("apply draw state");
    let words = request_words(fx, pass, &states, &ds.head()).expect("words");
    shader_id(&words)
}

pub(super) fn build_spkg_with_ids(shader_version: u32, ia_handle: u32, ids: &[u64]) -> Vec<u8> {
    let mut pkg = Package {
        buckets: vec![0u64; TABLE_SIZE],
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
            layouts: [ia_handle, 0, 0, 0],
            crc: 0,
        }],
        vertex: vec![Program {
            reserved: false,
            compiled: true,
            regcount: 0,
            crc: 0,
            code: vs_with_matrix_map(),
        }],
        pixel: vec![Program {
            reserved: false,
            compiled: true,
            regcount: 0,
            crc: 0,
            code: ps_with_light_accum(),
        }],
        geometry: Vec::new(),
        tables: vec![ShaderTable {
            id: 0,
            next: 0,
            index: 0,
            conflict: false,
        }],
    };
    for &id in ids {
        pkg.upsert_request(id, 0).expect("upsert_request");
    }
    ShaderPackage {
        shader_version,
        data: PackageData::V36(pkg),
    }
    .write(Layout::Pc)
    .expect("spkg writes")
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

pub(super) fn base_draw_state(
    scene_pass: u32,
    lighting: Lighting,
    dissolve: Dissolve,
    encode_targets: u32,
) -> DrawState {
    DrawState {
        weights: 0,
        inputlayout: 0,
        placement: Placement::World,
        scene_pass,
        lambert: Lambert::Full,
        color: ColorSpace::Srgb,
        lighting,
        alpha_test: AlphaTest::Off,
        fog: Fog::Default,
        ambient_mask: AmbientMask::Off,
        instancing: Instancing::Off,
        dissolve,
        encode_targets,
    }
}
