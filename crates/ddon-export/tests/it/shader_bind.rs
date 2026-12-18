//! Pure-CPU tests for `.mfx` + `.spkg` shader resolution (`resolve_spkg_binding`),
//! `CTAB` + `Effect` `CBUFFER` constant extraction, matrix register slots, DX9 sampler
//! mappings, and deferred `oC1+` / version fallback diagnostics.

use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::core::Word;
use ddon_client::material::{ClassName, MaterialClass, NamedMaterial, TextureRef};
use ddon_client::shader::{
    CBUFFER, ConstantBuffer, Effect, FUNCTION, Kept, Object, ObjectBody, Pass, TECHNIQUE,
    Technique, TechniquePass, Variable, object_id,
};
use ddon_client::shader_package::key::{
    AlphaTest, AmbientMask, ColorSpace, Dissolve, DrawState, Fog, Instancing, Lambert, Lighting,
    Placement, request_words, shader_id,
};
use ddon_client::shader_package::{
    Package, PackageData, Program, Shader as PackageShader, ShaderInput, ShaderPackage,
    ShaderTable, TABLE_SIZE,
};
use ddon_export::shader::{
    ResolveSpkgError, SpkgTextureDimension, SpkgVertexAttrKind, TechniqueSelector,
    resolve_spkg_binding,
};
use std::collections::BTreeMap;

const TEMP: u32 = 0;
pub(super) const INPUT: u32 = 1;
pub(super) const CONST: u32 = 2;
pub(super) const OUTPUT: u32 = 6;
pub(super) const COLOROUT: u32 = 8;
const SAMPLER: u32 = 10;
const XYZW: u32 = 0xe4;

const fn kind(kind: u32) -> u32 {
    ((kind & 7) << 28) | (((kind >> 3) & 3) << 11)
}

pub(super) const fn dst(register: u32, number: u32, mask: u32) -> u32 {
    0x8000_0000 | kind(register) | (mask << 16) | number
}

pub(super) const fn src(register: u32, number: u32) -> u32 {
    0x8000_0000 | kind(register) | (XYZW << 16) | number
}

pub(super) fn op(opcode: u32, control: u32, params: &[u32]) -> Vec<u32> {
    let length = u32::try_from(params.len()).expect("small");
    let mut tokens = vec![opcode | (control << 16) | (length << 24)];
    tokens.extend_from_slice(params);
    tokens
}

pub(super) fn dcl(usage: u32, index: u32, register: u32, number: u32) -> Vec<u32> {
    op(
        31,
        0,
        &[
            0x8000_0000 | usage | (index << 16),
            dst(register, number, 0xf),
        ],
    )
}

pub(super) fn dcl_sampler(texture: u32, number: u32) -> Vec<u32> {
    op(
        31,
        0,
        &[0x8000_0000 | (texture << 27), dst(SAMPLER, number, 0xf)],
    )
}

pub(super) struct CtabEntry<'a> {
    pub(super) name: &'a str,
    pub(super) register_set: u16,
    pub(super) index: u16,
    pub(super) count: u16,
    pub(super) default: Option<[f32; 4]>,
}

pub(super) fn ctab_comment(version: u32, target: &str, entries: &[CtabEntry<'_>]) -> Vec<u32> {
    let mut table = Vec::new();
    let header_size = 28usize;
    let info_size = 20usize;
    let infos_start = header_size;
    let type_info_start = infos_start + entries.len() * info_size;
    // One shared 12-byte D3DXSHADER_TYPEINFO block (class=1, kind=3, rows=1, cols=4, elem=1, members=0).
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

pub(super) fn assemble(version: u32, ctab: Option<Vec<u32>>, body: &[Vec<u32>]) -> Vec<u8> {
    std::iter::once(version)
        .chain(ctab.into_iter().flatten())
        .chain(body.iter().flatten().copied())
        .chain(std::iter::once(0x0000_ffff))
        .flat_map(u32::to_le_bytes)
        .collect()
}

pub(super) fn make_variable(name: &str, offset: u16, size: u16, packed: bool) -> Variable {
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

fn dummy_function_objects(start: usize) -> Vec<Option<Object>> {
    let mut objects = Vec::new();
    for name in [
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
    ] {
        let index = u16::try_from(start + objects.len()).expect("small");
        objects.push(Some(Object {
            name: Some(Text::from(name)),
            sname: None,
            kind: FUNCTION,
            attr: 0,
            sindex: 0,
            index,
            hash: object_id(name.as_bytes()),
            body: ObjectBody::Kept(Kept {
                layout: Layout::Pc,
                at: 0,
                annotation_num: 0,
                annotations: 0,
                bytes: vec![0; 32],
            }),
        }));
    }
    objects
}

pub(super) fn build_test_effect(tech_name: &str) -> Effect {
    let globals_cb = Object {
        name: Some(Text::from("$Globals")),
        sname: None,
        kind: CBUFFER,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::ConstantBuffer(ConstantBuffer {
            id: 1,
            variables: vec![
                make_variable("fAlphaRef", 0, 1, true),
                make_variable("fRimScale", 1, 1, true),
            ],
            initial_values: vec![0.5_f32.to_bits(), 0.75_f32.to_bits(), 0, 0],
        }),
    };
    let mat_cb = Object {
        name: Some(Text::from("CBMaterial")),
        sname: None,
        kind: CBUFFER,
        attr: 0,
        sindex: 0,
        index: 1,
        hash: 1,
        body: ObjectBody::ConstantBuffer(ConstantBuffer {
            id: 2,
            variables: vec![make_variable("fColor", 0, 4, false)],
            initial_values: vec![
                1.0_f32.to_bits(),
                1.0_f32.to_bits(),
                1.0_f32.to_bits(),
                1.0_f32.to_bits(),
            ],
        }),
    };
    let tech = Object {
        name: Some(Text::from(tech_name.as_bytes())),
        sname: None,
        kind: TECHNIQUE,
        attr: 0,
        sindex: 0,
        index: 2,
        hash: object_id(tech_name.as_bytes()),
        body: ObjectBody::Technique(Technique {
            segmentation: false,
            reserved: 0,
            passes: vec![TechniquePass {
                pass: Pass::default(),
                name: Some(Text::from("P0")),
                annotations: Vec::new(),
            }],
            annotations: Vec::new(),
        }),
    };
    let mut objects = vec![Some(globals_cb), Some(mat_cb), Some(tech)];
    objects.extend(dummy_function_objects(objects.len()));
    Effect {
        shader_version: 33,
        objects,
        string_pool: Vec::new(),
        fill: 0,
    }
}

pub(super) fn forward_draw_state() -> DrawState {
    DrawState {
        weights: 0,
        inputlayout: 0x1234_5000,
        placement: Placement::World,
        scene_pass: 17,
        lambert: Lambert::Full,
        color: ColorSpace::Srgb,
        lighting: Lighting::Forward,
        alpha_test: AlphaTest::Off,
        fog: Fog::Default,
        ambient_mask: AmbientMask::Off,
        instancing: Instancing::Off,
        dissolve: Dissolve::Own,
        encode_targets: 1,
    }
}

pub(super) fn named_material(technique: &str) -> NamedMaterial {
    NamedMaterial {
        class: MaterialClass::Named(ClassName {
            class: format!("nDraw::{}", technique.trim_start_matches('T')),
            technique: technique.to_owned(),
        }),
        functions: BTreeMap::new(),
        textures: BTreeMap::from([(
            "tAlbedoMap".to_owned(),
            TextureRef::Path(Text::from("obj\\pl\\pl000\\tex\\albedo_BM")),
        )]),
        samplers: BTreeMap::new(),
        constants: BTreeMap::from([
            ("$Globals.fRimScale".to_owned(), vec![2.25]),
            ("CBMaterial.fColor".to_owned(), vec![0.8, 0.4, 0.2, 1.0]),
        ]),
        unnamed: Vec::new(),
        raw: Vec::new(),
    }
}

pub(super) fn package_with_shader(id: u64, vs_code: Vec<u8>, ps_code: Vec<u8>) -> ShaderPackage {
    let mut buckets = vec![0u64; TABLE_SIZE];
    let bucket = usize::try_from(id & 0xfff).expect("bucket");
    buckets[bucket] = 0;
    let pkg = Package {
        buckets,
        shaders: vec![PackageShader {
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
            layouts: [0x1234_5000, 0, 0, 0],
            crc: 0,
        }],
        vertex: vec![Program {
            reserved: false,
            compiled: true,
            regcount: 4,
            crc: 0,
            code: vs_code,
        }],
        pixel: vec![Program {
            reserved: false,
            compiled: true,
            regcount: 4,
            crc: 0,
            code: ps_code,
        }],
        geometry: Vec::new(),
        tables: vec![ShaderTable {
            id,
            next: 0,
            index: 0,
            conflict: false,
        }],
    };
    ShaderPackage {
        shader_version: 33,
        data: PackageData::V36(pkg),
    }
}

fn sample_vs_code() -> Vec<u8> {
    let ctab = ctab_comment(
        0xfffe_0300,
        "vs_3_0",
        &[
            CtabEntry {
                name: "fWorldViewProj",
                register_set: 2,
                index: 0,
                count: 4,
                default: None,
            },
            CtabEntry {
                name: "fWorld",
                register_set: 2,
                index: 4,
                count: 3,
                default: None,
            },
            CtabEntry {
                name: "fViewProj",
                register_set: 2,
                index: 8,
                count: 4,
                default: None,
            },
        ],
    );
    assemble(
        0xfffe_0300,
        Some(ctab),
        &[
            dcl(0, 0, INPUT, 0),
            dcl(5, 0, INPUT, 1),
            dcl(0, 0, OUTPUT, 0),
            dcl(5, 0, OUTPUT, 1),
            op(20, 0, &[dst(OUTPUT, 0, 0xf), src(INPUT, 0), src(CONST, 0)]),
            op(1, 0, &[dst(OUTPUT, 1, 0xf), src(INPUT, 1)]),
        ],
    )
}

pub(super) fn sample_ps_code(mrt: bool) -> Vec<u8> {
    let ctab = ctab_comment(
        0xffff_0300,
        "ps_3_0",
        &[
            CtabEntry {
                name: "Globals__packed0",
                register_set: 2,
                index: 0,
                count: 1,
                default: None,
            },
            CtabEntry {
                name: "fColor",
                register_set: 2,
                index: 1,
                count: 1,
                default: None,
            },
            CtabEntry {
                name: "SSLinear__tAlbedoMap",
                register_set: 3,
                index: 0,
                count: 1,
                default: None,
            },
        ],
    );
    let mut body = vec![
        dcl(5, 0, INPUT, 0),
        dcl_sampler(2, 0),
        op(66, 0, &[dst(TEMP, 0, 0xf), src(INPUT, 0), src(SAMPLER, 0)]),
        op(5, 0, &[dst(TEMP, 0, 0xf), src(TEMP, 0), src(CONST, 1)]),
        op(1, 0, &[dst(COLOROUT, 0, 0xf), src(TEMP, 0)]),
    ];
    if mrt {
        body.push(op(1, 0, &[dst(COLOROUT, 1, 0xf), src(CONST, 0)]));
    }
    assemble(0xffff_0300, Some(ctab), &body)
}

pub(super) fn compute_id(effect: &Effect, draw: &DrawState) -> u64 {
    let pass = effect.objects[2]
        .as_ref()
        .expect("tech")
        .passes()
        .expect("passes")[0];
    let mut states = ddon_client::shader_package::key::States::defaults(effect);
    draw.apply(effect, &mut states).expect("apply draw state");
    let words = request_words(effect, &pass, &states, &draw.head()).expect("words");
    shader_id(&words)
}

#[test]
fn resolves_forward_spkg_binding_with_constants_matrices_and_samplers() {
    let effect = build_test_effect("TMaterialStd");
    let draw = forward_draw_state();
    let id = compute_id(&effect, &draw);
    let package = package_with_shader(id, sample_vs_code(), sample_ps_code(false));
    let mat = named_material("TMaterialStd");

    let resolved = resolve_spkg_binding(
        &effect,
        &package,
        TechniqueSelector::Name("TMaterialStd"),
        &mat,
        &draw,
    )
    .expect("resolves");

    assert_eq!(resolved.shader_id, id);
    assert_eq!(resolved.vs_index, 0);
    assert_eq!(resolved.ps_index, 0);
    assert!(resolved.forward_compatible);
    assert_eq!(resolved.fallback_reason, None);
    assert!(resolved.vs_wgsl.contains("fn main("));
    assert!(resolved.ps_wgsl.contains("textureSample("));

    assert_eq!(resolved.matrix_slots.world_view_proj, Some(0));
    assert_eq!(resolved.matrix_slots.world, Some(4));
    assert_eq!(
        resolved.matrix_slots.world_rows,
        ddon_export::shader::SpkgMatrixRows::Three
    );
    assert_eq!(resolved.matrix_slots.view_proj, Some(8));

    // Packed Globals__packed0: fAlphaRef=0.5 (default) + fRimScale=2.25 (NamedMaterial override).
    let c0 = resolved
        .float_constants
        .iter()
        .find(|(reg, _)| *reg == 0)
        .map(|(_, val)| *val)
        .expect("c0");
    assert_eq!(c0, [0.5, 2.25, 0.0, 0.0]);
    let c1 = resolved
        .float_constants
        .iter()
        .find(|(reg, _)| *reg == 1)
        .map(|(_, val)| *val)
        .expect("c1");
    assert_eq!(c1, [0.8, 0.4, 0.2, 1.0]);

    assert_eq!(resolved.samplers.len(), 1);
    assert_eq!(resolved.samplers[0].sampler_index, 0);
    assert_eq!(
        resolved.samplers[0].texture_slot.as_deref(),
        Some("tAlbedoMap")
    );
    assert_eq!(resolved.samplers[0].dimension, SpkgTextureDimension::D2);
    assert!(matches!(
        resolved.samplers[0].texture_ref,
        Some(TextureRef::Path(_))
    ));
    assert_eq!(resolved.vertex_streams.len(), 2);
    assert_eq!(
        resolved.vertex_streams[0].kind,
        SpkgVertexAttrKind::Position
    );
    assert_eq!(resolved.vertex_streams[1].kind, SpkgVertexAttrKind::Uv0);
}

#[test]
fn detects_mrt_deferred_technique_and_unsupported_version_fallback_reasons() {
    let effect = build_test_effect("TMaterialStd");
    let draw = forward_draw_state();
    let id = compute_id(&effect, &draw);
    let mrt_pkg = package_with_shader(id, sample_vs_code(), sample_ps_code(true));
    let mrt = resolve_spkg_binding(
        &effect,
        &mrt_pkg,
        TechniqueSelector::Name("TMaterialStd"),
        &named_material("TMaterialStd"),
        &draw,
    )
    .expect("resolves mrt");
    assert!(!mrt.forward_compatible);
    assert!(
        mrt.fallback_reason
            .as_deref()
            .is_some_and(|r| r.contains("oC1")),
        "{:?}",
        mrt.fallback_reason
    );

    let def_effect = build_test_effect("TDeferredLighting");
    let def_id = compute_id(&def_effect, &draw);
    let def_pkg = package_with_shader(def_id, sample_vs_code(), sample_ps_code(false));
    let def = resolve_spkg_binding(
        &def_effect,
        &def_pkg,
        TechniqueSelector::Name("TDeferredLighting"),
        &named_material("TDeferredLighting"),
        &draw,
    )
    .expect("resolves deferred");
    assert!(!def.forward_compatible);
    assert!(def.fallback_reason.is_some());

    // Unsupported ps_2_0 version is marked incompatible without panicking.
    let ps20 = assemble(0xffff_0200, None, &[]);
    let bad_pkg = package_with_shader(id, sample_vs_code(), ps20);
    let bad = resolve_spkg_binding(
        &effect,
        &bad_pkg,
        TechniqueSelector::Name("TMaterialStd"),
        &named_material("TMaterialStd"),
        &draw,
    )
    .expect("reports fallback for ps_2_0");
    assert!(!bad.forward_compatible);
    assert!(
        bad.fallback_reason
            .as_deref()
            .is_some_and(|r| r.contains("ps_2_0")),
        "{:?}",
        bad.fallback_reason
    );

    let err = resolve_spkg_binding(
        &effect,
        &bad_pkg,
        TechniqueSelector::Name("TNoSuchTechnique"),
        &named_material("TMaterialStd"),
        &draw,
    )
    .expect_err("unknown technique refused");
    assert!(matches!(err, ResolveSpkgError::UnknownTechnique(_)));
}

#[test]
fn zeros_screen_half_pixel_offset_in_vs_ctab() {
    let mut effect = build_test_effect("TMaterialStd");
    let screen_cb = Object {
        name: Some(Text::from("CBScreen")),
        sname: None,
        kind: CBUFFER,
        attr: 0,
        sindex: 0,
        index: u16::try_from(effect.objects.len()).expect("small"),
        hash: 2,
        body: ObjectBody::ConstantBuffer(ConstantBuffer {
            id: 3,
            variables: vec![make_variable("fScreenHalfPixelOffset", 0, 2, false)],
            initial_values: vec![
                (0.5_f32 / 1280.0).to_bits(),
                (0.5_f32 / 720.0).to_bits(),
                0,
                0,
            ],
        }),
    };
    effect.objects.push(Some(screen_cb));

    let ctab = ctab_comment(
        0xfffe_0300,
        "vs_3_0",
        &[
            CtabEntry {
                name: "fWorldViewProj",
                register_set: 2,
                index: 0,
                count: 4,
                default: None,
            },
            CtabEntry {
                name: "fScreenHalfPixelOffset",
                register_set: 2,
                index: 12,
                count: 1,
                default: Some([0.000390625, 0.000694444, 0.0, 0.0]),
            },
        ],
    );
    let vs = assemble(
        0xfffe_0300,
        Some(ctab),
        &[
            dcl(0, 0, INPUT, 0),
            dcl(0, 0, OUTPUT, 0),
            op(20, 0, &[dst(OUTPUT, 0, 0xf), src(INPUT, 0), src(CONST, 0)]),
        ],
    );
    let draw = forward_draw_state();
    let id = compute_id(&effect, &draw);
    let package = package_with_shader(id, vs, sample_ps_code(false));

    let resolved = resolve_spkg_binding(
        &effect,
        &package,
        TechniqueSelector::Name("TMaterialStd"),
        &named_material("TMaterialStd"),
        &draw,
    )
    .expect("resolves");

    assert_eq!(resolved.matrix_slots.half_pixel_offset, Some(12));
    let c12 = resolved
        .float_constants
        .iter()
        .find(|(reg, _)| *reg == 12)
        .map(|(_, val)| *val)
        .expect("c12");
    assert_eq!(c12, [0.0, 0.0, 0.0, 0.0]);
}

#[test]
fn collect_ordered_materials_terminates_on_cyclic_nodes() {
    let gltf_json = serde_json::json!({
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [
            { "mesh": 0, "children": [1] },
            { "mesh": 1, "children": [0] }
        ],
        "meshes": [
            { "primitives": [{ "attributes": { "POSITION": 0 }, "material": 0 }] },
            { "primitives": [{ "attributes": { "POSITION": 0 }, "material": 1 }] }
        ],
        "accessors": [{ "count": 3 }]
    });
    let ordered = ddon_export::shader::collect_ordered_materials(&gltf_json, 2);
    let mats: Vec<Option<usize>> = ordered.into_iter().map(|m| m.gltf_idx).collect();
    assert_eq!(mats, vec![Some(0), Some(1)]);
}
