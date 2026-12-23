//! Unit tests for `ddon_client::shader_reach`: reading the effect file, root shader
//! package, textures, and materials through `ArchiveIndex` and `ByteSource`, computing reached
//! request IDs and per-technique counts, and mapping `SHADER` records via `Package::shader`.
#![expect(clippy::expect_used, reason = "test helpers fail via expect")]

use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client::core::{Resource, Word};
use ddon_client::deps::EFFECT_FILE;
use ddon_client::dti::type_id_of_class;
use ddon_client::material::{
    AnimationList, MaterialInfo, Materials, State, StateBlock, StateKind, TextureData, TextureInfo,
    name_hash,
};
use ddon_client::shader::{
    Attribute, Effect, FUNCTION, FunctionBody, FunctionObject, HANDLE_ID_SHIFT, Object, ObjectBody,
    Pass, Shader as EffectFile, TECHNIQUE, TEXTURE, Technique, TechniquePass, Variable, object_id,
};
use ddon_client::shader_package::key::{
    AlphaTest, AmbientMask, ColorSpace, Dissolve, DrawState, Fog, Instancing, Lambert, Lighting,
    Placement, RequestHead, States, TextureUsage, request_words, shader_id, texture_crc,
};
use ddon_client::shader_package::{
    Package, PackageData, Program, Shader, ShaderInput, ShaderPackage, ShaderTable, TABLE_SIZE,
};
use ddon_client::shader_reach::{
    ReachError, find_root_package, package_shader_refs, reach_package, read_effect,
};
use ddon_client::source::MemorySource;
use ddon_client::{ClientBuild, Layout, Platform, Text};
use ddon_client_api::SourceName;

fn dummy_var() -> Variable {
    Variable {
        name: None,
        attr: 0,
        ctype: 0,
        size: 0,
        type_info: 0,
        sname: None,
        sindex: 0,
        offset: 0,
        svalue: 0,
        annotations: Vec::new(),
        initial_values: None,
    }
}

fn fn_object(name: &str, depends: &[u16]) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: FUNCTION,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Function(Box::new(FunctionObject {
            direct_call: false,
            attribute: Attribute { kind: 0, count: 0 },
            tessellation: 0,
            body: FunctionBody {
                arguments: 0,
                ret: dummy_var(),
                locals: Vec::new(),
                immediates: Vec::new(),
                statement: None,
            },
            objects: Vec::new(),
            depends: depends.to_vec(),
            annotations: Vec::new(),
        })),
    }
}

fn tex_object(name: &str) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: TEXTURE,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Texture(ddon_client::shader::Texture {
            ttype: 2,
            bits: 0,
            values: [0.0; 4],
            annotations: Vec::new(),
        }),
    }
}

fn tech_object(name: &str, passes: Vec<Pass>) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: TECHNIQUE,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Technique(Technique {
            segmentation: false,
            reserved: 0,
            passes: passes
                .into_iter()
                .map(|pass| TechniquePass {
                    pass,
                    name: Some(Text::from("P0")),
                    annotations: Vec::new(),
                })
                .collect(),
            annotations: Vec::new(),
        }),
    }
}

const DRAW_FN_NAMES: [&str; 54] = [
    "FLinearColor",
    "FLinearColorSRGB",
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
    "FDeferredLightingEncodeParameter",
    "FDeferredLightingEncodeParameterHalfLambert",
    "FDeferredLightingEncodeParameterOverlap",
    "FAlphaTest",
    "FAlphaTestNever",
    "FAlphaTestGreater",
    "FAlphaTestGreaterEqual",
    "FAlphaTestLess",
    "FAlphaTestLessEqual",
    "FAlphaTestEqual",
    "FAlphaTestNotEqual",
    "FAlphaToCoverage",
    "FBlendFog",
    "FFogUber",
    "FBlendFogUber",
    "FFog",
    "FFogVTF",
    "FBRDF",
    "FBRDFHalfLambert",
    "FLighting",
    "FDeferredLightingSamplingLight",
    "FLightingDeferredLighting",
    "FLightingDeferredLightingApproximateSpecular",
    "FLightingDeferredLightingSeparateSpecular",
    "FAlbedo",
    "FOcclusion",
    "FBump",
    "FLightMask",
    "FDiffuse",
    "FSpecular",
    "FShininess",
    "FEmission",
    "FDistortion",
    "FDissolve",
    "FDissolveTexture",
    "FColorModifier",
    "FDefaultTransparency",
    "FUseGlobalTransparency",
    "FInstancingMultiply",
    "FInstancingMultiplyEnable",
    "FInstancing",
];

/// Builds a minimal PC `Effect` containing all slots touched by `DrawState::apply`,
/// plus a material texture `tAlbedoMap` and technique `TMaterialStd`.
fn minimal_effect() -> Effect {
    let mut objects: Vec<Option<Object>> = vec![None];
    for name in DRAW_FN_NAMES {
        objects.push(Some(fn_object(name, &[])));
    }
    for k in 0..8 {
        objects.push(Some(fn_object(&format!("FDynamicLight{k}"), &[])));
        objects.push(Some(fn_object(&format!("FDynamicLightDL{k}"), &[])));
    }
    objects.push(Some(fn_object("FInstancingEnable", &[])));
    objects.push(Some(fn_object("FAmbientMask", &[])));
    objects.push(Some(fn_object("FAmbientMaskEnable", &[])));
    objects.push(Some(fn_object("FTangentModifier", &[])));

    for tex in [
        "tLightAccumulationTexture0",
        "tLightAccumulationTexture1",
        "tNoise",
        "tAmbientMaskMap",
    ] {
        objects.push(Some(tex_object(tex)));
    }

    let albedo_tex_idx = u16::try_from(objects.len()).expect("idx");
    objects.push(Some(tex_object("tAlbedoMap")));
    let vs_idx = objects.len();
    objects.push(Some(fn_object("VSEntry", &[albedo_tex_idx])));
    let ps_idx = objects.len();
    objects.push(Some(fn_object("PSEntry", &[])));

    let vs_handle =
        (object_id(b"VSEntry") << HANDLE_ID_SHIFT) | u32::try_from(vs_idx).expect("u32");
    let ps_handle =
        (object_id(b"PSEntry") << HANDLE_ID_SHIFT) | u32::try_from(ps_idx).expect("u32");
    let tech_idx = u16::try_from(objects.len()).expect("tech");
    let pass = Pass {
        vs_handle,
        ps_handle,
        gs_handle: 0,
        hs_handle: 0,
        ds_handle: 0,
        cs_handle: 0,
        states: 0,
        technique: tech_idx,
    };
    objects.push(Some(tech_object("TMaterialStd", vec![pass])));

    Effect {
        shader_version: 1,
        objects,
        string_pool: vec![Text::from("")],
        fill: 0,
    }
}

fn minimal_tex_bytes(version: u16, format: u8) -> Vec<u8> {
    let mut bytes = vec![0u8; 0x20];
    bytes[..4].copy_from_slice(b"TEX\0");
    bytes[4..6].copy_from_slice(&version.to_le_bytes());
    bytes[0xd] = format;
    bytes
}

fn minimal_mrl_bytes(effect: &Effect) -> Vec<u8> {
    let albedo_handle = (object_id(b"tAlbedoMap") << HANDLE_ID_SHIFT)
        | u32::try_from(
            effect
                .object_index_by_handle(object_id(b"tAlbedoMap") << HANDLE_ID_SHIFT)
                .expect("tAlbedoMap"),
        )
        .expect("u32");
    let mrl = ddon_client::material::Material::V34(Materials {
        shader_version: 1,
        textures: vec![TextureInfo {
            dti: type_id_of_class("rTexture").expect("rTexture"),
            data: TextureData::Path {
                path: Text::from("model\\albedo"),
            },
        }],
        materials: vec![MaterialInfo {
            dti: name_hash(b"nDraw::MaterialStd") & 0x7fff_ffff,
            name: name_hash(b"mat0"),
            bsstate: 0,
            dsstate: 0,
            rsstate: 0,
            reserved1: false,
            id: 0,
            fog: true,
            tangent: false,
            half_lambert: false,
            stencil_ref: 0,
            alphatest_ref: 0,
            polygon_offset: 0,
            alphatest: false,
            alphatest_func: 7,
            draw_pass: 12,
            layer_id: 0,
            deferred_lighting: false,
            blend_factor: [1.0; 4],
            states: StateBlock {
                states: vec![State {
                    kind: StateKind::Texture,
                    group: 0,
                    index: 0,
                    handle: albedo_handle,
                    value: 1,
                }],
                constants: Vec::new(),
            },
            animation: Some(AnimationList {
                animations: Vec::new(),
            }),
        }],
    });
    mrl.write(Layout::Pc).expect("mrl writes")
}

fn build_package_with_id(target_id: u64, layout: u32) -> Package {
    let mut buckets = vec![0u64; TABLE_SIZE];
    let bucket = usize::try_from(target_id & 0xfff).expect("bucket");
    buckets[bucket] = 1;
    let tables = vec![
        ShaderTable {
            id: 0,
            next: 0,
            index: 0,
            conflict: false,
        },
        ShaderTable {
            id: target_id,
            next: 0,
            index: 0,
            conflict: false,
        },
    ];
    let prog = |code: Vec<u8>| Program {
        reserved: false,
        compiled: true,
        regcount: 1,
        crc: 0,
        code,
    };
    Package {
        buckets,
        shaders: vec![Shader {
            desc: 0x11,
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
            layouts: [layout, 0, 0, 0],
            crc: 0,
        }],
        vertex: vec![prog(vec![0x00, 0x03, 0xfe, 0xff, 0xff, 0xff, 0x00, 0x00])],
        pixel: vec![prog(vec![0x00, 0x03, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00])],
        geometry: Vec::new(),
        tables,
    }
}

fn pack_archive(entries: Vec<(&str, u32, Vec<u8>)>, cipher: &Cipher) -> Vec<u8> {
    let mut archive = ResourceArchive::new(Ciphering::Plain);
    for (path, type_id, data) in entries {
        archive.entries.push(
            Entry::new(
                EntryName {
                    path,
                    type_id,
                    quality: 2,
                },
                &data,
            )
            .expect("entry compresses"),
        );
    }
    archive.relayout().expect("relayout");
    Archive::Resources(archive)
        .write(cipher)
        .expect("archive writes")
}

fn compute_expected_request(effect: &Effect, layout: u32, encode_targets: u32) -> u64 {
    let draw = DrawState {
        weights: 0,
        inputlayout: layout,
        placement: Placement::World,
        scene_pass: 12,
        lambert: Lambert::Full,
        color: ColorSpace::Linear,
        lighting: Lighting::Forward,
        alpha_test: AlphaTest::Off,
        fog: Fog::Default,
        ambient_mask: AmbientMask::Off,
        instancing: Instancing::Off,
        dissolve: Dissolve::Own,
        encode_targets,
    };
    let mut states = States::defaults(effect);
    draw.apply(effect, &mut states).expect("draw applies");
    let albedo_slot = effect
        .object_index_by_handle(object_id(b"tAlbedoMap") << HANDLE_ID_SHIFT)
        .expect("tAlbedoMap");
    let albedo_crc = texture_crc(47, TextureUsage::DEFAULT);
    states
        .set(
            albedo_slot,
            ((object_id(b"tAlbedoMap") << HANDLE_ID_SHIFT) & 0xffff_f000) | albedo_crc,
        )
        .expect("sets texture crc");
    let tech = effect
        .object_by_handle(object_id(b"TMaterialStd") << HANDLE_ID_SHIFT)
        .expect("technique");
    let pass = tech.passes().expect("passes")[0];
    let head = RequestHead {
        layouts: [layout, 0, 0, 0],
        encode_targets,
    };
    let words = request_words(effect, &pass, &states, &head).expect("words");
    shader_id(&words)
}

fn build_reach_source(effect: &Effect, package: &Package, cipher: &Cipher) -> MemorySource {
    let effect_bytes = EffectFile::V33(effect.clone())
        .write(Layout::Pc)
        .expect("effect writes");
    let spkg_bytes = ShaderPackage {
        shader_version: 1,
        data: PackageData::V36(package.clone()),
    }
    .write(Layout::Pc)
    .expect("spkg writes");
    let rom_arc = pack_archive(
        vec![
            (
                "model\\albedo",
                type_id_of_class("rTexture").expect("rTexture"),
                minimal_tex_bytes(0x209d, 47),
            ),
            (
                "model\\mat",
                type_id_of_class("rMaterial").expect("rMaterial"),
                minimal_mrl_bytes(effect),
            ),
        ],
        cipher,
    );
    let root_arc = pack_archive(
        vec![(
            "sc\\DX9\\root",
            type_id_of_class("rShaderPackage").expect("rShaderPackage"),
            spkg_bytes,
        )],
        cipher,
    );
    MemorySource::new(
        ClientBuild {
            platform: Platform::Pc,
            number: None,
        },
        [
            (SourceName::Loose(EFFECT_FILE.to_owned()), effect_bytes),
            (SourceName::Archive("model.arc".to_owned()), rom_arc),
            (
                SourceName::NativeArchive("sa/DX9/root.arc".to_owned()),
                root_arc,
            ),
        ],
    )
}

#[test]
fn reach_package_finds_material_request_and_maps_shader_records() {
    let effect = minimal_effect();
    let layout = 0x1234_5000u32;
    let expected_id = compute_expected_request(&effect, layout, 3);
    let package = build_package_with_id(expected_id, layout);
    let cipher = Cipher::pc().expect("cipher");
    let source = build_reach_source(&effect, &package, &cipher);
    let index = source.index(&cipher);

    let read_eff = read_effect(&source).expect("reads effect");
    assert_eq!(read_eff.objects.len(), effect.objects.len());
    let root_spkg = find_root_package(&index, &source, &cipher).expect("finds root.spkg");
    let root_pkg = root_spkg.package().expect("v36");

    let report = reach_package(&read_eff, root_pkg, &index, &source, &cipher).expect("reaches");
    assert_eq!(report.total_requests, 1, "{report:?}");
    assert!(report.reached_requests.contains(&expected_id));
    assert_eq!(report.by_technique.get("TMaterialStd"), Some(&1));
    assert_eq!(report.reached_shaders.len(), 1);
    assert_eq!(report.reached_vertex.len(), 1);
    assert_eq!(report.reached_pixel.len(), 1);
    assert_eq!(report.hits.len(), 1);
    let hit = &report.hits[0];
    assert_eq!(hit.request_id, expected_id);
    assert_eq!(hit.technique, "TMaterialStd");
    assert_eq!(hit.pass, 0);
    assert_eq!(hit.encode_targets, 3);
    assert_eq!(hit.layouts, [layout, 0, 0, 0]);
    assert_eq!(hit.draw.scene_pass, 12);

    let refs = package_shader_refs(&package);
    assert_eq!(
        refs.get(&0).expect("vs 0")[0].request_ids,
        vec![expected_id]
    );
    assert_eq!(
        refs.get(&1).expect("ps 0")[0].request_ids,
        vec![expected_id]
    );
}

#[test]
fn missing_effect_or_root_package_returns_typed_error() {
    let cipher = Cipher::pc().expect("cipher");
    let source = MemorySource::new(
        ClientBuild {
            platform: Platform::Pc,
            number: None,
        },
        [],
    );
    let index = source.index(&cipher);
    assert!(matches!(
        read_effect(&source),
        Err(ReachError::EffectIo { .. })
    ));
    assert!(matches!(
        find_root_package(&index, &source, &cipher),
        Err(ReachError::MissingRootPackage)
    ));
}

fn setup_ref_effect() -> (Effect, Pass, usize, u32) {
    let mut effect = minimal_effect();
    effect.string_pool = vec![Text::from(""), Text::from("FLighting")];
    let pool = ddon_client::shader::pool_bytes(&effect.string_pool);
    let fl_offset = pool
        .windows(b"FLighting\0".len())
        .position(|w| w == b"FLighting\0")
        .expect("pool offset");

    let mut ref_ann = dummy_var();
    ref_ann.name = Some(Text::from("ReferenceFunction"));
    ref_ann.size = 1;
    ref_ann.initial_values = Some(vec![u32::try_from(fl_offset).expect("u32")]);
    let mut ref_obj = fn_object("FBruteForceLightingNullLightTexture", &[]);
    if let ObjectBody::Function(ref mut f) = ref_obj.body {
        f.body.ret.annotations = vec![ref_ann];
    }
    effect.objects.push(Some(ref_obj));

    let fl_slot = u16::try_from(
        effect
            .object_index_by_handle(object_id(b"FLighting") << HANDLE_ID_SHIFT)
            .expect("FLighting"),
    )
    .expect("u16");
    let vs_idx = effect
        .object_index_by_handle(object_id(b"VSEntry") << HANDLE_ID_SHIFT)
        .expect("VSEntry");
    if let Some(Some(vs_obj)) = effect.objects.get_mut(vs_idx)
        && let ObjectBody::Function(ref mut f) = vs_obj.body
    {
        f.depends.push(fl_slot);
    }

    let pass = effect
        .object_by_handle(object_id(b"TMaterialStd") << HANDLE_ID_SHIFT)
        .expect("technique")
        .passes()
        .expect("passes")[0];
    let albedo = effect
        .object_index_by_handle(object_id(b"tAlbedoMap") << HANDLE_ID_SHIFT)
        .expect("tAlbedoMap");
    let albedo_word = ((object_id(b"tAlbedoMap") << HANDLE_ID_SHIFT) & 0xffff_f000)
        | texture_crc(47, TextureUsage::DEFAULT);
    (effect, pass, albedo, albedo_word)
}

#[test]
fn reach_package_populates_tex_choices_and_retries_reference_function_fallback() {
    let (effect, pass, albedo, albedo_word) = setup_ref_effect();
    let layout = 0x1234_5000u32;
    let draw = DrawState {
        weights: 0,
        inputlayout: layout,
        placement: Placement::World,
        scene_pass: 12,
        lambert: Lambert::Full,
        color: ColorSpace::Linear,
        lighting: Lighting::Forward,
        alpha_test: AlphaTest::Off,
        fog: Fog::Default,
        ambient_mask: AmbientMask::Off,
        instancing: Instancing::Off,
        dissolve: Dissolve::Own,
        encode_targets: 3,
    };
    let mut states = States::defaults(&effect);
    draw.apply(&effect, &mut states).expect("draw applies");
    states
        .set_function(
            &effect,
            object_id(b"FLighting") << HANDLE_ID_SHIFT,
            object_id(b"FBruteForceLightingNullLightTexture") << HANDLE_ID_SHIFT,
        )
        .expect("ref fn");
    states.set(albedo, albedo_word).expect("tex state");
    let req_id = shader_id(
        &request_words(
            &effect,
            &pass,
            &states,
            &RequestHead {
                layouts: [layout, 0, 0, 0],
                encode_targets: 3,
            },
        )
        .expect("words"),
    );

    let package = build_package_with_id(req_id, layout);
    let cipher = Cipher::pc().expect("cipher");
    let source = build_reach_source(&effect, &package, &cipher);
    let index = source.index(&cipher);
    let report = reach_package(&effect, &package, &index, &source, &cipher).expect("reaches");
    assert!(report.reached_requests.contains(&req_id));
    assert_eq!(report.hits.len(), 1);
    assert_eq!(report.hits[0].tex_choices, vec![(albedo, albedo_word)]);
    assert_eq!(
        report.hits[0]
            .function_slots
            .get("FLighting")
            .map(String::as_str),
        Some("FBruteForceLightingNullLightTexture")
    );
}

fn push_ref_override(effect: &mut Effect, name: &str, target_offset: usize) {
    let mut ann = dummy_var();
    ann.name = Some(Text::from("ReferenceFunction"));
    ann.size = 1;
    ann.initial_values = Some(vec![u32::try_from(target_offset).expect("u32")]);
    let mut obj = fn_object(name, &[]);
    if let ObjectBody::Function(ref mut f) = obj.body {
        f.body.ret.annotations = vec![ann];
    }
    effect.objects.push(Some(obj));
}

#[test]
fn reference_function_fallback_scopes_to_reachable_slot_and_distinguishes_same_slot_refs() {
    let (mut effect, pass, albedo, albedo_word) = setup_ref_effect();
    effect.string_pool.push(Text::from("FUnusedSlot"));
    let pool = ddon_client::shader::pool_bytes(&effect.string_pool);
    let fl_offset = pool
        .windows(b"FLighting\0".len())
        .position(|w| w == b"FLighting\0")
        .expect("fl offset");
    let unused_offset = pool
        .windows(b"FUnusedSlot\0".len())
        .position(|w| w == b"FUnusedSlot\0")
        .expect("unused offset");

    effect.objects.push(Some(fn_object("FUnusedSlot", &[])));
    push_ref_override(&mut effect, "FUnusedOverride", unused_offset);
    push_ref_override(&mut effect, "FAltLightingOverride", fl_offset);

    let layout = 0x1234_5000u32;
    let draw = DrawState {
        weights: 0,
        inputlayout: layout,
        placement: Placement::World,
        scene_pass: 12,
        lambert: Lambert::Full,
        color: ColorSpace::Linear,
        lighting: Lighting::Forward,
        alpha_test: AlphaTest::Off,
        fog: Fog::Default,
        ambient_mask: AmbientMask::Off,
        instancing: Instancing::Off,
        dissolve: Dissolve::Own,
        encode_targets: 3,
    };

    for expected_fn in [
        "FBruteForceLightingNullLightTexture",
        "FAltLightingOverride",
    ] {
        let mut states = States::defaults(&effect);
        draw.apply(&effect, &mut states).expect("draw applies");
        states
            .set_function(
                &effect,
                object_id(b"FLighting") << HANDLE_ID_SHIFT,
                object_id(expected_fn.as_bytes()) << HANDLE_ID_SHIFT,
            )
            .expect("ref fn");
        states.set(albedo, albedo_word).expect("tex state");
        let req_id = shader_id(
            &request_words(
                &effect,
                &pass,
                &states,
                &RequestHead {
                    layouts: [layout, 0, 0, 0],
                    encode_targets: 3,
                },
            )
            .expect("words"),
        );

        let package = build_package_with_id(req_id, layout);
        let cipher = Cipher::pc().expect("cipher");
        let source = build_reach_source(&effect, &package, &cipher);
        let index = source.index(&cipher);
        let report = reach_package(&effect, &package, &index, &source, &cipher).expect("reaches");
        assert!(report.reached_requests.contains(&req_id));
        assert_eq!(report.hits.len(), 1);
        assert_eq!(
            report.hits[0]
                .function_slots
                .get("FLighting")
                .map(String::as_str),
            Some(expected_fn)
        );
        assert!(!report.hits[0].function_slots.contains_key("FUnusedSlot"));
    }
}

#[test]
fn draw_extras_and_morph_layouts_emit_expected_slot_choices() {
    use ddon_client::shader_package::key::{
        BRIDGE_LAYOUT, BruteForceLight, CoverageMode, DeferredLight, DeferredSampling, DrawExtras,
        FrontFaceNormal, LightMask, MorphMode, NONSKIN_MORPH_LAYOUT, PASS_TRANSPARENT,
    };

    let base = DrawState {
        weights: 0,
        inputlayout: NONSKIN_MORPH_LAYOUT,
        placement: Placement::World,
        scene_pass: PASS_TRANSPARENT,
        lambert: Lambert::Full,
        color: ColorSpace::Srgb,
        lighting: Lighting::Forward,
        alpha_test: AlphaTest::Coverage,
        fog: Fog::Default,
        ambient_mask: AmbientMask::Off,
        instancing: Instancing::Off,
        dissolve: Dissolve::Own,
        encode_targets: 0,
    };
    let extras = DrawExtras {
        light_mask: LightMask::ShadowMultiRt01,
        deferred_sampling: DeferredSampling::ComformanceFiltering,
        front_face: FrontFaceNormal::TwoSidedLh,
        brute_force: BruteForceLight::Approximate,
        coverage_mode: CoverageMode::Rop,
        morph_mode: MorphMode::FromLayout,
    };
    let choices = base.choices_with_extras(extras);
    assert!(
        choices
            .iter()
            .any(|c| c.slot == "FLightMask" && c.function == "FLightMaskShadowMultiRT01")
    );
    assert!(
        choices
            .iter()
            .any(|c| c.slot == "FMorph" && c.function == "FMorphPosition")
    );
    assert!(
        choices
            .iter()
            .any(|c| c.slot == "FFrontFaceNormal" && c.function == "FFrontFaceNormalTwoSidedLH")
    );
    assert!(
        choices
            .iter()
            .any(|c| c.slot == "FLighting" && c.function == "FBruteForceApproximateLighting")
    );
    assert!(
        choices
            .iter()
            .any(|c| c.slot == "FAlphaTest" && c.function == "FAlphaToCoverageROP")
    );

    let bridge_choices = DrawState {
        inputlayout: BRIDGE_LAYOUT,
        lighting: Lighting::Deferred(DeferredLight::ApproximateSpecular),
        ..base
    };
    let def = bridge_choices.deferred_choices_with_extras(extras);
    assert!(
        def.iter()
            .any(|c| c.slot == "FDeferredLightingSamplingLight"
                && c.function == "FDeferredLightingSamplingLightComformanceFiltering")
    );
    let default_choices = bridge_choices.choices_with_extras(DrawExtras::default());
    assert!(!default_choices.iter().any(|c| c.slot == "FMorph"));
    let morph_choices = bridge_choices.choices_with_extras(DrawExtras {
        morph_mode: MorphMode::FromLayout,
        ..DrawExtras::default()
    });
    assert!(
        morph_choices
            .iter()
            .any(|c| c.slot == "FMorph" && c.function == "FMorphPosition")
    );
}
