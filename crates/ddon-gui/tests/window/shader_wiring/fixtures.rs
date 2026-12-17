use crate::common::{at_once, client_of, no_repaint};
use ddon_client::core::{Resource, Word};
use ddon_client::material::{
    Material as ClientMaterial, MaterialInfo, Materials, State as MatState, StateBlock, StateKind,
    TextureData, TextureInfo, name_hash,
};
use ddon_client::shader::{
    CBUFFER, ConstantBuffer, Effect, FUNCTION, FunctionObject, Object, ObjectBody, Pass, Shader,
    TECHNIQUE, TEXTURE, Technique, TechniquePass, Texture as ShaderTexture, Variable, object_id,
};
use ddon_client::shader_package::key::{
    AlphaTest, AmbientMask, ColorSpace, Dissolve, DrawState, Fog, Instancing, Lambert, Lighting,
    Placement, States, TextureUsage, request_words, shader_id, texture_crc,
};
use ddon_client::shader_package::{
    Package, PackageData, Program, Shader as PkgShader, ShaderInput, ShaderPackage, ShaderTable,
    TABLE_SIZE,
};
use ddon_client::texture::{Header as TexHeader, Image as TexImage, Texture as ClientTexture};
use ddon_client::{Layout, Text};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::model::{MATERIAL, effect as model_effect, extra};
use ddon_gui::ui::Explorer;
use egui_kittest::Harness;
use std::sync::Arc;

fn build_sm3_program(tokens: &[u32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(tokens.len() * 4);
    for t in tokens {
        bytes.extend_from_slice(&t.to_le_bytes());
    }
    bytes
}

struct CtabEntry<'a> {
    name: &'a str,
    register_set: u16,
    index: u16,
    count: u16,
    default: Option<[f32; 4]>,
}

fn ctab_comment(version: u32, target: &str, entries: &[CtabEntry<'_>]) -> Vec<u32> {
    let mut table = Vec::new();
    let header_size = 28usize;
    let info_size = 20usize;
    let infos_start = header_size;
    let type_info_start = infos_start + entries.len() * info_size;
    let mut string_cursor = type_info_start + 12;
    let mut name_offsets = Vec::new();
    let mut default_offsets = Vec::new();
    let mut strings_and_defaults = Vec::new();

    for entry in entries {
        name_offsets.push(u32::try_from(string_cursor).expect("small"));
        let bytes = entry.name.as_bytes();
        strings_and_defaults.extend_from_slice(bytes);
        strings_and_defaults.push(0);
        string_cursor += bytes.len() + 1;
    }
    let creator_offset = u32::try_from(string_cursor).expect("small");
    strings_and_defaults.extend_from_slice(b"test-fxc\0");
    string_cursor += 9;
    let target_offset = u32::try_from(string_cursor).expect("small");
    strings_and_defaults.extend_from_slice(target.as_bytes());
    strings_and_defaults.push(0);
    string_cursor += target.len() + 1;
    while string_cursor % 4 != 0 {
        strings_and_defaults.push(0);
        string_cursor += 1;
    }
    for entry in entries {
        if let Some(val) = entry.default {
            default_offsets.push(u32::try_from(string_cursor).expect("small"));
            for f in val {
                strings_and_defaults.extend_from_slice(&f.to_le_bytes());
            }
            string_cursor += 16;
        } else {
            default_offsets.push(0);
        }
    }

    for word in [
        28u32,
        creator_offset,
        version,
        u32::try_from(entries.len()).expect("small"),
        u32::try_from(infos_start).expect("small"),
        0u32,
        target_offset,
    ] {
        table.extend_from_slice(&word.to_le_bytes());
    }
    for ((entry, name_off), def_off) in entries.iter().zip(name_offsets).zip(default_offsets) {
        table.extend_from_slice(&name_off.to_le_bytes());
        for half in [entry.register_set, entry.index, entry.count, 0u16] {
            table.extend_from_slice(&half.to_le_bytes());
        }
        table.extend_from_slice(&u32::try_from(type_info_start).expect("small").to_le_bytes());
        table.extend_from_slice(&def_off.to_le_bytes());
    }
    for half in [1u16, 3, 1, 4, 1, 0] {
        table.extend_from_slice(&half.to_le_bytes());
    }
    table.extend_from_slice(&strings_and_defaults);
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

pub(super) fn minimal_vs_code() -> Vec<u8> {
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

pub(super) fn enriched_vs_code() -> Vec<u8> {
    let ctab = ctab_comment(
        0xfffe_0300,
        "vs_3_0",
        &[
            CtabEntry {
                name: "Globals__packed0",
                register_set: 2,
                index: 0,
                count: 1,
                default: None,
            },
            CtabEntry {
                name: "fScreenHalfPixelOffset",
                register_set: 2,
                index: 8,
                count: 1,
                default: Some([0.0005, 0.0008, 0.0, 0.0]),
            },
        ],
    );
    let mut tokens = vec![0xfffe_0300];
    tokens.extend(ctab);
    tokens.extend_from_slice(&[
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
    build_sm3_program(&tokens)
}

pub(super) fn minimal_ps_code() -> Vec<u8> {
    build_sm3_program(&[
        0xffff_0300,
        0x0200_0001,
        0x800f_0800,
        0xa0e4_0000,
        0x0000_ffff,
    ])
}

const FN_NAMES: [&str; 31] = [
    "FSkinning",
    "FSkinningNone",
    "FSkinning2Weight",
    "FSkinningPF",
    "FSkinningPF2Weight",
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
    "FBRDFHalfLambert",
];

fn make_var(name: &str, offset: u16, size: u16, packed: bool) -> Variable {
    Variable {
        name: Some(Text::from(name.as_bytes())),
        attr: if packed { 0x8000 } else { 0 },
        ctype: if size == 1 { 2 } else { 3 },
        size,
        type_info: if size == 1 {
            0
        } else {
            (u32::from(size) << 4) | (1 << 20)
        },
        sname: None,
        sindex: 0,
        offset,
        svalue: 0,
        annotations: Vec::new(),
        initial_values: None,
    }
}

pub(super) fn build_rich_effect() -> (Effect, Pass, usize, Vec<u8>) {
    let mut fx = model_effect(&extra(vec![], &[]));
    fx.string_pool = vec![Text::from("_")];
    if let Some(Some(ia)) = fx.objects.get_mut(1) {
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
            variables: vec![make_var("fRimScale", 0, 1, true)],
            initial_values: vec![0.5_f32.to_bits(), 0, 0, 0],
        }),
    });

    let tex_slot_idx = fx.objects.len();
    let tex_slot_name = Text::from("tAlbedoMap");
    fx.objects.push(Some(Object {
        name: Some(tex_slot_name.clone()),
        sname: None,
        hash: object_id(tex_slot_name.as_bytes()),
        kind: TEXTURE,
        attr: 0,
        sindex: 0,
        index: u16::try_from(tex_slot_idx).expect("fits"),
        body: ObjectBody::Texture(ShaderTexture {
            ttype: 2,
            bits: 0,
            values: [0.0; 4],
            annotations: Vec::new(),
        }),
    }));

    append_effect_functions(&mut fx);
    let skin_idx = fx
        .objects
        .iter()
        .position(|o| {
            o.as_ref()
                .and_then(|obj| obj.name.as_ref())
                .is_some_and(|n| n.as_bytes() == b"FSkinning")
        })
        .expect("FSkinning");
    let skin_fn_handle = (object_id(b"FSkinning") << 12) | u32::try_from(skin_idx).expect("fits");
    let pass = Pass {
        vs_handle: skin_fn_handle,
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
    (fx, pass, tex_slot_idx, fx_bytes)
}

fn append_effect_functions(fx: &mut Effect) {
    let dummy_fn: FunctionObject = serde_json::from_str(
        r#"{"direct_call":false,"attribute":{"kind":0,"count":0},"tessellation":0,"body":{"arguments":0,"ret":{"name":null,"attr":0,"ctype":0,"size":0,"type_info":0,"sname":null,"sindex":0,"offset":0,"svalue":0,"annotations":[],"initial_values":null},"locals":[],"immediates":[],"statement":null},"objects":[],"depends":[],"annotations":[]}"#,
    )
    .expect("fn json");
    for name in FN_NAMES {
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
}

pub(super) fn build_textured_material(fx: &Effect, tex_slot_idx: usize) -> (u32, Vec<u8>) {
    let tex_slot_handle =
        (object_id(b"tAlbedoMap") << 12) | u32::try_from(tex_slot_idx).expect("fits");
    let tex_dti = ddon_client::dti::type_id_of_class("rTexture").expect("rTexture dti");
    let bytes = ClientMaterial::V34(Materials {
        shader_version: fx.shader_version,
        textures: vec![TextureInfo {
            dti: tex_dti,
            data: TextureData::Path {
                path: Text::from("obj\\m02\\tex\\albedo_BM"),
            },
        }],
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
                states: vec![MatState {
                    kind: StateKind::Texture,
                    handle: tex_slot_handle,
                    value: 1,
                    group: 0,
                    index: 0,
                }],
                constants: Vec::new(),
            },
            animation: None,
        }],
    })
    .write(Layout::Pc)
    .expect("mrl writes");
    (tex_slot_handle, bytes)
}

pub(super) fn compute_textured_shader_id(
    fx: &Effect,
    pass: &Pass,
    tex_slot_idx: usize,
    tex_slot_handle: u32,
    weights: u8,
) -> u64 {
    compute_textured_shader_id_with_encode(fx, pass, tex_slot_idx, tex_slot_handle, weights, 0)
}

pub(super) fn compute_textured_shader_id_with_encode(
    fx: &Effect,
    pass: &Pass,
    tex_slot_idx: usize,
    tex_slot_handle: u32,
    weights: u8,
    encode_targets: u32,
) -> u64 {
    let ds = DrawState {
        weights,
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
        encode_targets,
    };
    let mut states = States::defaults(fx);
    let crc = texture_crc(22, TextureUsage::DEFAULT);
    assert_ne!(crc, 0);
    states
        .set(tex_slot_idx, (tex_slot_handle & 0xffff_f000) | crc)
        .expect("tex state");
    ds.apply(fx, &mut states).expect("apply");
    let words = request_words(fx, pass, &states, &ds.head()).expect("words");
    shader_id(&words)
}

pub(super) fn build_multi_program_spkg(
    shader_version: u32,
    model_shader_id: u64,
    mrl_shader_id: u64,
) -> Vec<u8> {
    let mut buckets = vec![0u64; TABLE_SIZE];
    buckets[usize::try_from(model_shader_id & 0xfff).expect("b")] = 0;
    buckets[usize::try_from(mrl_shader_id & 0xfff).expect("b")] = 1;
    let shader = PkgShader {
        desc: 1,
        desc_padding: 0,
        params: Word(0),
        param_info: [0, 0],
        stage_param_info: [0; 4],
        pvs: Word(1),
        pps: Word(1),
        stage_programs: [Word(0); 4],
        playout: Word(0),
        resources: Word(0),
        resource_num: 0,
        padding: 0,
    };
    ShaderPackage {
        shader_version,
        data: PackageData::V36(Package {
            buckets,
            shaders: vec![shader, shader],
            params: Vec::new(),
            resources: Vec::new(),
            inputs: vec![ShaderInput {
                layouts: [0; 4],
                crc: 0,
            }],
            vertex: vec![
                Program {
                    reserved: false,
                    compiled: true,
                    regcount: 0,
                    crc: 0,
                    code: minimal_vs_code(),
                },
                Program {
                    reserved: false,
                    compiled: true,
                    regcount: 1,
                    crc: 0,
                    code: enriched_vs_code(),
                },
            ],
            pixel: vec![
                Program {
                    reserved: false,
                    compiled: true,
                    regcount: 0,
                    crc: 0,
                    code: minimal_ps_code(),
                },
                Program {
                    reserved: false,
                    compiled: true,
                    regcount: 0,
                    crc: 0,
                    code: minimal_ps_code(),
                },
            ],
            geometry: Vec::new(),
            tables: vec![
                ShaderTable {
                    id: model_shader_id,
                    next: 0,
                    index: 0,
                    conflict: false,
                },
                ShaderTable {
                    id: mrl_shader_id,
                    next: 0,
                    index: 1,
                    conflict: false,
                },
            ],
        }),
    }
    .write(Layout::Pc)
    .expect("spkg writes")
}

pub(super) fn build_single_enriched_spkg(shader_version: u32) -> Vec<u8> {
    let input_handle = (object_id(b"IATest") << 12) | 1;
    let globals_handle = (object_id(b"$Globals") << 12) | 2;
    ShaderPackage {
        shader_version,
        data: PackageData::V36(Package {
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
                resource_num: 1,
                padding: 0,
            }],
            params: Vec::new(),
            resources: vec![globals_handle],
            inputs: vec![ShaderInput {
                layouts: [input_handle, 0, 0, 0],
                crc: 0,
            }],
            vertex: vec![Program {
                reserved: false,
                compiled: true,
                regcount: 1,
                crc: 0,
                code: enriched_vs_code(),
            }],
            pixel: vec![Program {
                reserved: false,
                compiled: true,
                regcount: 1,
                crc: 0,
                code: minimal_ps_code(),
            }],
            geometry: Vec::new(),
            tables: Vec::new(),
        }),
    }
    .write(Layout::Pc)
    .expect("spkg writes")
}

pub(super) fn build_bc1_srgb_tex_bytes() -> Vec<u8> {
    let header = TexHeader {
        attr: 0,
        prebias: 0,
        kind: 2,
        level_count: 1,
        width: 4,
        height: 4,
        array_count: 1,
        format: 22,
        depth: 1,
        auto_resize: false,
        render_target: false,
        use_vtf: false,
    };
    ClientTexture::V209d(TexImage {
        header,
        sh_factor: None,
        subresources: vec![vec![0u8; 8]],
    })
    .write(Layout::Pc)
    .expect("tex writes")
}

pub(super) fn open_harness(client: &SyntheticClient) -> Harness<'static, Explorer> {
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
    harness
}
