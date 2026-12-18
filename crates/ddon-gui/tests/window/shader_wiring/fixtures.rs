use crate::common::{at_once, client_of, no_repaint};
use ddon_client::core::{Resource, Word};
use ddon_client::material::{
    Material as ClientMaterial, MaterialInfo, Materials, State as MatState, StateBlock, StateKind,
    TextureData, TextureInfo, name_hash,
};
use ddon_client::shader::{CBUFFER, ConstantBuffer, Effect, Object, ObjectBody, Pass, object_id};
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
use ddon_client_test::fixture::shader::{ctab, mfx, sm3};
use ddon_gui::ui::Explorer;
use egui_kittest::Harness;
use std::sync::Arc;

use mfx::make_variable as make_var;
use sm3::encode_words as build_sm3_program;

struct CtabEntry<'a> {
    name: &'a str,
    register_set: u16,
    index: u16,
    count: u16,
    default: Option<[f32; 4]>,
}

fn ctab_comment(version: u32, target: &str, entries: &[CtabEntry<'_>]) -> Vec<u32> {
    let specs: Vec<ctab::CtabEntry<'_>> = entries
        .iter()
        .map(|e| {
            let entry = ctab::CtabEntry::vector(e.name, e.register_set, e.index, e.count);
            match e.default {
                Some(def) => entry.with_default(def),
                None => entry,
            }
        })
        .collect();
    ctab::ctab_comment(version, target, &specs)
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

fn append_effect_functions(fx: &mut Effect) {
    mfx::append_dummy_functions(fx, &FN_NAMES);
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
    fx.objects.push(Some(mfx::texture_object(
        "tAlbedoMap",
        u16::try_from(tex_slot_idx).expect("fits"),
        2,
    )));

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
    fx.objects.push(Some(mfx::technique_object(
        "TMaterialStd",
        u16::try_from(tech_idx).expect("fits"),
        vec![("P0", pass)],
    )));

    let fx_bytes = mfx::write_effect(fx.clone());
    (fx, pass, tex_slot_idx, fx_bytes)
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
