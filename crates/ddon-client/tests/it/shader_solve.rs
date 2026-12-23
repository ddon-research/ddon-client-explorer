//! Unit tests for `ddon_client::shader_solve`: resource-based branch pruning, consistent
//! multi-visit slot and texture resolution, exact cryptographic round-trip, and planted
//! 1-bit-flip negative tests.
#![expect(clippy::expect_used, reason = "test helpers fail via expect")]

use ddon_client::shader::{
    Attribute, Effect, FUNCTION, FunctionBody, FunctionObject, HANDLE_ID_SHIFT, Object, ObjectBody,
    Pass, TECHNIQUE, TEXTURE, Technique, TechniquePass, Variable, object_id,
};
use ddon_client::shader_package::key::{
    RequestHead, States, TextureUsage, request_words, shader_id, texture_crc,
};
use ddon_client::shader_package::{Package, Program, Shader, ShaderInput, ShaderTable, TABLE_SIZE};
use ddon_client::shader_solve::{SolveConfig, solve_package};
use ddon_client::{Text, core::Word};
use std::collections::BTreeSet;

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

fn fn_obj(name: &str, depends: &[u16]) -> Object {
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

fn tex_obj(name: &str) -> Object {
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

fn tech_obj(name: &str, pass: Pass) -> Object {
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
            passes: vec![TechniquePass {
                pass,
                name: Some(Text::from("P0")),
                annotations: Vec::new(),
            }],
            annotations: Vec::new(),
        }),
    }
}

fn id_handle(name: &str, index: usize) -> u32 {
    let idx = u32::try_from(index).expect("index fits u32");
    ((object_id(name.as_bytes()) << HANDLE_ID_SHIFT) & 0xffff_f000) | idx
}

fn synth_scene() -> (Effect, Pass, [u32; 4], u32, u64) {
    // 0: None, 1: tAlbedo, 2: tDetail, 3: FColor (slot), 4: FColorAlt (variant using tDetail),
    // 5: VS_Main (calls FColor + reads tAlbedo), 6: PS_Main (calls FColor + reads tAlbedo),
    // 7: TTest technique.
    let vs_obj = fn_obj("VS_Main", &[3, 1]);
    let ps_obj = fn_obj("PS_Main", &[3, 1]);
    let pass = Pass {
        vs_handle: id_handle("VS_Main", 5),
        ps_handle: id_handle("PS_Main", 6),
        technique: 7,
        ..Pass::default()
    };
    let objects = vec![
        None,
        Some(tex_obj("tAlbedo")),
        Some(tex_obj("tDetail")),
        Some(fn_obj("FColor", &[])),
        Some(fn_obj("FColorAlt", &[2])),
        Some(vs_obj),
        Some(ps_obj),
        Some(tech_obj("TTest", pass)),
    ];
    let effect = Effect {
        shader_version: 1,
        string_pool: vec![Text::from("")],
        objects,
        fill: 0,
    };

    let mut states = States::defaults(&effect);
    // Switch FColor slot (3) to FColorAlt (4), which pulls in tDetail (2), and set both textures.
    let slot_h = object_id(b"FColor") << HANDLE_ID_SHIFT;
    let alt_h = object_id(b"FColorAlt") << HANDLE_ID_SHIFT;
    states.set_function(&effect, slot_h, alt_h).expect("set fn");
    let albedo_crc = texture_crc(20, TextureUsage::DEFAULT); // sRGB 0x80
    let detail_crc = texture_crc(0, TextureUsage::DEFAULT); // linear 0x00
    assert_eq!(albedo_crc, 0x80);
    assert_eq!(detail_crc, 0x00);
    states
        .set(
            1,
            ((object_id(b"tAlbedo") << HANDLE_ID_SHIFT) & 0xffff_f000) | albedo_crc,
        )
        .expect("tAlbedo");
    states
        .set(
            2,
            ((object_id(b"tDetail") << HANDLE_ID_SHIFT) & 0xffff_f000) | detail_crc,
        )
        .expect("tDetail");

    let layouts = [0x1234_5000, 0, 0, 0];
    let encode_targets = 0x6;
    let words = request_words(
        &effect,
        &pass,
        &states,
        &RequestHead {
            layouts,
            encode_targets,
        },
    )
    .expect("words");
    let req_id = shader_id(&words);
    (effect, pass, layouts, encode_targets, req_id)
}

fn synth_package(req_id: u64, layouts: [u32; 4], resources: Vec<u32>) -> Package {
    let mut buckets = vec![0u64; TABLE_SIZE];
    let tables = vec![
        ShaderTable {
            id: 0,
            next: 0,
            index: 0,
            conflict: false,
        },
        ShaderTable {
            id: req_id,
            next: 0,
            index: 0,
            conflict: false,
        },
    ];
    let bucket = usize::try_from(req_id & 0xfff).expect("bucket");
    buckets[bucket] = 1;
    let res_num = u32::try_from(resources.len()).expect("res_num");
    Package {
        buckets,
        shaders: vec![Shader {
            desc: 1,
            desc_padding: 0,
            pvs: Word(0),
            pps: Word(0),
            stage_programs: [Word(0); 4],
            playout: Word(0),
            params: Word(0),
            padding: 0,
            param_info: [0, 0],
            stage_param_info: [0; 4],
            resources: Word(0),
            resource_num: res_num,
        }],
        params: Vec::new(),
        resources,
        inputs: vec![ShaderInput { layouts, crc: 0 }],
        vertex: vec![Program {
            reserved: false,
            compiled: false,
            regcount: 0,
            crc: 0,
            code: Vec::new(),
        }],
        pixel: vec![Program {
            reserved: false,
            compiled: false,
            regcount: 0,
            crc: 0,
            code: Vec::new(),
        }],
        geometry: Vec::new(),
        tables,
    }
}

#[test]
fn solves_shared_slot_and_repeated_texture_round_trip() {
    let (effect, pass, layouts, encode_targets, req_id) = synth_scene();
    // Resources include both tAlbedo (1) and tDetail (2).
    let package = synth_package(req_id, layouts, vec![1, 2]);
    let report = solve_package(
        &effect,
        &package,
        &SolveConfig {
            max_candidates_per_shader: 1_000,
            top_k_passes: 4,
            max_texture_slots: 8,
            pre_solved_ids: BTreeSet::new(),
        },
    );
    assert_eq!(report.summary.proven_requests, 1);
    assert_eq!(report.summary.fully_proven_shaders, 1);
    assert_eq!(report.hits.len(), 1);
    let hit = &report.hits[0];
    assert_eq!(hit.request_id, req_id);
    assert_eq!(hit.encode_targets, encode_targets);
    assert_eq!(hit.source, "solve");

    let mut states = States::defaults(&effect);
    for &(slot, crc) in &hit.fn_choices {
        states.set(slot, crc).expect("fn choice");
    }
    for &(tex, word) in &hit.tex_choices {
        states.set(tex, word).expect("tex choice");
    }
    let words = request_words(
        &effect,
        &pass,
        &states,
        &RequestHead {
            layouts: hit.layouts,
            encode_targets: hit.encode_targets,
        },
    )
    .expect("words");
    assert_eq!(shader_id(&words), req_id);
}

#[test]
fn planted_one_bit_flip_produces_zero_hits_and_residual() {
    let (effect, _pass, layouts, _et, req_id) = synth_scene();
    let flipped = req_id ^ 1;
    let package = synth_package(flipped, layouts, vec![1, 2]);
    let report = solve_package(
        &effect,
        &package,
        &SolveConfig {
            max_candidates_per_shader: 1_000,
            top_k_passes: 4,
            max_texture_slots: 8,
            pre_solved_ids: BTreeSet::new(),
        },
    );
    assert_eq!(report.summary.proven_requests, 0);
    assert_eq!(report.hits, []);
    assert_eq!(report.residuals.len(), 1);
    assert_eq!(report.residuals[0].remaining_requests, vec![flipped]);
}

#[test]
fn phase2_recovers_branch_with_missing_resource() {
    let (effect, _pass, layouts, et, req_id) = synth_scene();
    // Omit tDetail (2) from shader resources (mirroring fxc DCE of CBMaterial on TShadowCast:0).
    // Phase 2 relaxes strict resource pruning and still recovers FColorAlt via cryptographic proof.
    let package = synth_package(req_id, layouts, vec![1]);
    let report = solve_package(
        &effect,
        &package,
        &SolveConfig {
            max_candidates_per_shader: 20_000,
            top_k_passes: 4,
            max_texture_slots: 8,
            pre_solved_ids: BTreeSet::new(),
        },
    );
    assert_eq!(report.summary.proven_requests, 1);
    assert_eq!(report.hits.len(), 1);
    assert_eq!(report.hits[0].request_id, req_id);
    assert_eq!(report.hits[0].encode_targets, et);
    assert_eq!(report.hits[0].source, "solve");
}

const SHADOW_REACH_FNS: &[&str] = &[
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
    "FLightMaskEnable",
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
    "FInstancingEnable",
    "FAmbientMask",
    "FAmbientMaskEnable",
    "FTangentModifier",
];

fn find_obj_idx(objects: &[Option<Object>], name: &str) -> usize {
    objects
        .iter()
        .position(|o| {
            o.as_ref()
                .and_then(|x| x.name.as_ref())
                .is_some_and(|n| n.as_bytes() == name.as_bytes())
        })
        .expect("object exists")
}

fn build_shadow_reach_effect() -> (Effect, Pass, Pass, usize, usize, usize) {
    let mut objects = vec![None];
    for name in SHADOW_REACH_FNS {
        objects.push(Some(fn_obj(name, &[])));
    }
    for k in 0..8 {
        objects.push(Some(fn_obj(&format!("FDynamicLight{k}"), &[])));
        objects.push(Some(fn_obj(&format!("FDynamicLightDL{k}"), &[])));
    }
    let t_lm = objects.len();
    objects.push(Some(tex_obj("tLightMaskMap")));
    let t_depth = objects.len();
    objects.push(Some(tex_obj("tDepthMap")));
    let t_albedo = objects.len();
    objects.push(Some(tex_obj("tAlbedo")));
    for name in [
        "tLightAccumulationTexture0",
        "tLightAccumulationTexture1",
        "tNoise",
        "tAmbientMaskMap",
    ] {
        objects.push(Some(tex_obj(name)));
    }
    let f_brdf = find_obj_idx(&objects, "FBRDF");
    let f_lm = find_obj_idx(&objects, "FLightMask");
    let f_skin = find_obj_idx(&objects, "FSkinning");
    let vs_main = objects.len();
    objects.push(Some(fn_obj(
        "VS_Main",
        &[
            u16::try_from(f_brdf).expect("u16"),
            u16::try_from(f_skin).expect("u16"),
            u16::try_from(f_lm).expect("u16"),
            u16::try_from(t_lm).expect("u16"),
            u16::try_from(t_depth).expect("u16"),
        ],
    )));
    let vs_sc = objects.len();
    objects.push(Some(fn_obj(
        "VS_ShadowCast",
        &[
            u16::try_from(f_skin).expect("u16"),
            u16::try_from(t_albedo).expect("u16"),
        ],
    )));
    let pass_main = Pass {
        vs_handle: id_handle("VS_Main", vs_main),
        ..Pass::default()
    };
    let pass_sc = Pass {
        vs_handle: id_handle("VS_ShadowCast", vs_sc),
        ..Pass::default()
    };
    objects.push(Some(tech_obj("TMaterialStd", pass_main)));
    objects.push(Some(tech_obj("TShadowCast", pass_sc)));
    let effect = Effect {
        shader_version: 1,
        string_pool: vec![Text::from("")],
        objects,
        fill: 0,
    };
    (effect, pass_main, pass_sc, t_lm, t_depth, t_albedo)
}

fn build_shadow_reach_package(layouts: [u32; 4], ids: &[(u32, u64)]) -> Package {
    let mut buckets = vec![0u64; TABLE_SIZE];
    let mut tables = vec![ShaderTable {
        id: 0,
        next: 0,
        index: 0,
        conflict: false,
    }];
    for &(shader_idx, id) in ids {
        let bucket = usize::try_from(id & 0xfff).expect("bucket");
        let prev = buckets[bucket];
        buckets[bucket] = u64::try_from(tables.len()).expect("len");
        tables.push(ShaderTable {
            id,
            next: u32::try_from(prev).expect("prev"),
            index: shader_idx,
            conflict: false,
        });
    }
    let sh = Shader {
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
    };
    let vs = Program {
        reserved: false,
        compiled: true,
        regcount: 1,
        crc: 0,
        code: vec![0x00, 0x03, 0xfe, 0xff, 0xff, 0xff, 0x00, 0x00],
    };
    Package {
        buckets,
        shaders: vec![sh, sh],
        params: Vec::new(),
        resources: Vec::new(),
        inputs: vec![ShaderInput { layouts, crc: 0 }],
        vertex: vec![vs],
        pixel: Vec::new(),
        geometry: Vec::new(),
        tables,
    }
}

fn build_shadow_reach_mrl(t_albedo: usize) -> Vec<u8> {
    use ddon_client::Layout;
    use ddon_client::core::Resource;
    use ddon_client::dti::type_id_of_class;
    use ddon_client::material::{
        AnimationList, Material, MaterialInfo, Materials, State, StateBlock, StateKind,
        TextureData, TextureInfo, name_hash,
    };

    Material::V34(Materials {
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
                    handle: id_handle("tAlbedo", t_albedo),
                    value: 1,
                }],
                constants: Vec::new(),
            },
            animation: Some(AnimationList {
                animations: Vec::new(),
            }),
        }],
    })
    .write(Layout::Pc)
    .expect("write mrl")
}

fn build_shadow_reach_source(
    t_albedo: usize,
    cipher: &ddon_client::container::Cipher,
) -> ddon_client::source::MemorySource {
    use ddon_client::container::{Archive, Ciphering, Entry, EntryName, ResourceArchive};
    use ddon_client::dti::type_id_of_class;
    use ddon_client::source::MemorySource;
    use ddon_client::{ClientBuild, Platform};
    use ddon_client_api::SourceName;

    let mut tex_bytes = vec![0u8; 0x20];
    tex_bytes[..4].copy_from_slice(b"TEX\0");
    tex_bytes[4..6].copy_from_slice(&0x209du16.to_le_bytes());
    tex_bytes[0xd] = 47;
    let mrl_bytes = build_shadow_reach_mrl(t_albedo);
    let mut arc = ResourceArchive::new(Ciphering::Plain);
    for (path, tid, data) in [
        (
            "model\\albedo",
            type_id_of_class("rTexture").expect("rTexture"),
            tex_bytes,
        ),
        (
            "model\\mat",
            type_id_of_class("rMaterial").expect("rMaterial"),
            mrl_bytes,
        ),
    ] {
        arc.entries.push(
            Entry::new(
                EntryName {
                    path,
                    type_id: tid,
                    quality: 2,
                },
                &data,
            )
            .expect("entry"),
        );
    }
    arc.relayout().expect("relayout");
    let arc_bytes = Archive::Resources(arc).write(cipher).expect("arc write");
    MemorySource::new(
        ClientBuild {
            platform: Platform::Pc,
            number: None,
        },
        [(SourceName::Archive("model.arc".to_owned()), arc_bytes)],
    )
}

#[test]
fn shadow_cast_projection_and_depth24_joint_variant_reach_requests() {
    use ddon_client::container::Cipher;
    use ddon_client::shader_package::key::{
        AlphaTest, AmbientMask, ColorSpace, Dissolve, DrawState, Fog, Instancing, Lambert,
        Lighting, Placement,
    };
    use ddon_client::shader_reach::reach_package;

    let (effect, pass_main, pass_sc, t_lm, t_depth, t_albedo) = build_shadow_reach_effect();
    let draw = DrawState {
        weights: 0,
        inputlayout: 0,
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
        encode_targets: 0,
    };
    let mut states = States::defaults(&effect);
    draw.apply(&effect, &mut states).expect("draw applies");
    let albedo_crc = texture_crc(47, TextureUsage::DEFAULT);
    states
        .set(t_albedo, id_handle("tAlbedo", 0) | albedo_crc)
        .expect("set albedo");
    let head = RequestHead {
        layouts: [0x1111_0000, 0, 0, 0],
        encode_targets: 0,
    };
    let req_sc = shader_id(&request_words(&effect, &pass_sc, &states, &head).expect("sc words"));
    states
        .set_function(
            &effect,
            object_id(b"FLightMask") << HANDLE_ID_SHIFT,
            object_id(b"FLightMaskEnable") << HANDLE_ID_SHIFT,
        )
        .expect("set lm");
    states
        .set(t_lm, id_handle("tLightMaskMap", 0))
        .expect("set t_lm");
    states
        .set(t_depth, id_handle("tDepthMap", 0) | 0x0a)
        .expect("set t_depth");
    let req_main = shader_id(&request_words(&effect, &pass_main, &states, &head).expect("main"));

    let pkg = build_shadow_reach_package(head.layouts, &[(0, req_main), (1, req_sc)]);
    let cipher = Cipher::pc().expect("cipher");
    let source = build_shadow_reach_source(t_albedo, &cipher);
    let index = source.index(&cipher);
    let report = reach_package(&effect, &pkg, &index, &source, &cipher).expect("reach");
    assert!(
        report.reached_requests.contains(&req_main),
        "expected joint FLightMask+tLightMaskMap+tDepthMap(0x0a) hit"
    );
    assert!(
        report.reached_requests.contains(&req_sc),
        "expected TShadowCast projection hit"
    );
    for hit in &report.hits {
        assert!(
            !hit.function_slots.values().any(String::is_empty),
            "hit {} has empty function slot target: {:?}",
            hit.technique,
            hit.function_slots
        );
    }
}
