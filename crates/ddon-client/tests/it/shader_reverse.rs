//! Unit tests for `ddon_client::shader_reverse`, `Effect::reference_functions`,
//! `shader_enum` `ReferenceFunction` domain expansion, and `shader_reach` `tex_choices` +
//! `ReferenceFunction` fallback retry.
#![expect(clippy::expect_used, reason = "test helpers fail via expect")]

use ddon_client::shader::{
    Attribute, CBUFFER, ConstantBuffer, Effect, Expression, FUNCTION, FunctionBody, FunctionObject,
    HANDLE_ID_SHIFT, INPUTLAYOUT, InputElement, InputLayout, Object, ObjectBody, Pass, SAMPLER,
    STRUCT, Sampler, Sequence, Statement, Structure, TECHNIQUE, TEXTURE, Technique, TechniquePass,
    Variable, object_id, pool_bytes,
};
use ddon_client::shader_enum::{EnumConfig, FilterMode, enumerate_package};
use ddon_client::shader_package::key::{RequestHead, States, request_words, shader_id};
use ddon_client::shader_package::{Package, Program, Shader, ShaderInput, ShaderTable, TABLE_SIZE};
use ddon_client::shader_reverse::{reverse_map, reverse_map_validated};
use ddon_client::{Text, core::Word};

const MOV: u32 = 0x0200_0001;
const END: u32 = 0x0000_ffff;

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

fn fn_object(
    name: &str,
    depends: &[u16],
    stmt: Option<Statement>,
    ret_anns: Vec<Variable>,
) -> Object {
    let mut ret = dummy_var();
    ret.annotations = ret_anns;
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
                ret,
                locals: Vec::new(),
                immediates: Vec::new(),
                statement: stmt,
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

fn sampler_object(name: &str) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: SAMPLER,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Sampler(Sampler {
            filter: 0,
            address_u: 0,
            address_v: 0,
            address_w: 0,
            max_aniso: 0,
            cmp_func: 0,
            reserved: 0,
            lod_bias: 0.0,
            lod_min: 0.0,
            lod_max: 0.0,
            border_color: [0.0; 4],
            annotations: Vec::new(),
        }),
    }
}

fn cbuffer_object(name: &str, vars: Vec<Variable>) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: CBUFFER,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::ConstantBuffer(ConstantBuffer {
            id: 0,
            variables: vars,
            initial_values: Vec::new(),
        }),
    }
}

fn input_layout_object(name: &str, semantics: &[(&str, u8)]) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: INPUTLAYOUT,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::InputLayout(InputLayout {
            stride: 32,
            elements: semantics
                .iter()
                .enumerate()
                .map(|(i, &(sname, sindex))| InputElement {
                    sname: Some(Text::from(sname)),
                    sindex,
                    format: 1,
                    count: 3,
                    start: 0,
                    offset: u16::try_from(i * 12).expect("offset"),
                    instance: false,
                })
                .collect(),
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

fn handle_of(name: &str, idx: usize) -> u32 {
    (object_id(name.as_bytes()) << HANDLE_ID_SHIFT) | u32::try_from(idx).expect("idx")
}

fn ctab_comment(version: u32, target: &str, entries: &[(&str, u16, u16, u16)]) -> Vec<u32> {
    let mut table = Vec::new();
    let infos_start = 28usize;
    let type_info_start = infos_start + entries.len() * 20;
    let mut cursor = type_info_start + 12;
    let mut name_offsets = Vec::new();
    let mut strings = Vec::new();
    for &(name, _, _, _) in entries {
        name_offsets.push(u32::try_from(cursor).expect("off"));
        strings.extend_from_slice(name.as_bytes());
        strings.push(0);
        cursor += name.len() + 1;
    }
    let creator_offset = u32::try_from(cursor).expect("creator");
    strings.extend_from_slice(b"test-fxc\0");
    cursor += 9;
    let target_offset = u32::try_from(cursor).expect("target");
    strings.extend_from_slice(target.as_bytes());
    strings.push(0);

    for word in [
        28u32,
        creator_offset,
        version,
        u32::try_from(entries.len()).expect("len"),
        u32::try_from(infos_start).expect("infos"),
        0u32,
        target_offset,
    ] {
        table.extend_from_slice(&word.to_le_bytes());
    }
    for (&(_, reg_set, index, count), name_off) in entries.iter().zip(name_offsets) {
        table.extend_from_slice(&name_off.to_le_bytes());
        for half in [reg_set, index, count, 0u16] {
            table.extend_from_slice(&half.to_le_bytes());
        }
        table.extend_from_slice(&u32::try_from(type_info_start).expect("ti").to_le_bytes());
        table.extend_from_slice(&0u32.to_le_bytes());
    }
    for half in [1u16, 3, 1, 4, 1, 0] {
        table.extend_from_slice(&half.to_le_bytes());
    }
    table.extend_from_slice(&strings);
    while table.len() % 4 != 0 {
        table.push(0);
    }
    let length = u32::try_from(table.len() / 4 + 1).expect("len");
    let mut out = vec![0xfffe | (length << 16), u32::from_le_bytes(*b"CTAB")];
    for chunk in table.as_chunks::<4>().0 {
        out.push(u32::from_le_bytes(*chunk));
    }
    out
}

fn assemble_program(version: u32, entries: &[(&str, u16, u16, u16)]) -> Program {
    let mut words = vec![version];
    words.extend(ctab_comment(
        version,
        if version >> 16 == 0xfffe {
            "vs_3_0"
        } else {
            "ps_3_0"
        },
        entries,
    ));
    words.extend([MOV, 0xe00f_0000, 0xa0e4_0000, END]);
    Program {
        reserved: false,
        compiled: true,
        regcount: 2,
        crc: 0,
        code: words.into_iter().flat_map(u32::to_le_bytes).collect(),
    }
}

struct FixtureIds {
    cb_idx: u16,
    tex_albedo: u16,
    tex_null: u16,
    layout_handle: u32,
    tech_alpha: u16,
    flighting_idx: usize,
    ref_fn_idx: usize,
}

fn build_reverse_effect() -> (Effect, FixtureIds) {
    let string_pool = vec![Text::from(""), Text::from("FLighting")];
    let pool = pool_bytes(&string_pool);
    let fl_offset = pool
        .windows(b"FLighting\0".len())
        .position(|w| w == b"FLighting\0")
        .expect("pool offset");

    let mut objects: Vec<Option<Object>> = vec![None];
    let mut packed_var = dummy_var();
    packed_var.name = Some(Text::from("fTint"));
    packed_var.attr = 0x8000;
    packed_var.ctype = 3;
    packed_var.type_info = 1 << 20;

    let cb_idx = u16::try_from(objects.len()).expect("cb");
    objects.push(Some(cbuffer_object("CBMaterial", vec![packed_var])));
    let tex_albedo = u16::try_from(objects.len()).expect("tex");
    objects.push(Some(tex_object("tAlbedoMap")));
    let tex_null = u16::try_from(objects.len()).expect("tex");
    objects.push(Some(tex_object("tNullLightTex")));
    let ss_linear = u16::try_from(objects.len()).expect("samp");
    objects.push(Some(sampler_object("SSLinear")));

    let layout_idx = objects.len();
    objects.push(Some(input_layout_object(
        "IA_PosNorm",
        &[("POSITION", 0), ("NORMAL", 0)],
    )));
    let layout_handle = handle_of("IA_PosNorm", layout_idx);

    let flighting_idx = u16::try_from(objects.len()).expect("fl");
    objects.push(Some(fn_object("FLighting", &[], None, Vec::new())));

    let mut ref_ann = dummy_var();
    ref_ann.name = Some(Text::from("ReferenceFunction"));
    ref_ann.size = 1;
    ref_ann.initial_values = Some(vec![u32::try_from(fl_offset).expect("u32")]);
    let ref_fn_idx = objects.len();
    objects.push(Some(fn_object(
        "FBruteForceLightingNullLightTexture",
        &[tex_null],
        None,
        vec![ref_ann],
    )));

    let (vs_alpha, ps_alpha) =
        add_alpha_stages(&mut objects, cb_idx, tex_albedo, ss_linear, flighting_idx);
    let tech_alpha = add_reverse_techniques(&mut objects, vs_alpha, ps_alpha);

    (
        Effect {
            shader_version: 1,
            objects,
            string_pool,
            fill: 0,
        },
        FixtureIds {
            cb_idx,
            tex_albedo,
            tex_null,
            layout_handle,
            tech_alpha,
            flighting_idx: usize::from(flighting_idx),
            ref_fn_idx,
        },
    )
}

fn add_alpha_stages(
    objects: &mut Vec<Option<Object>>,
    cb_idx: u16,
    tex_albedo: u16,
    ss_linear: u16,
    flighting_idx: u16,
) -> (usize, usize) {
    let vs_alpha = objects.len();
    objects.push(Some(fn_object(
        "VSAlpha",
        &[cb_idx],
        Some(Statement::Expression(Expression {
            sequences: vec![Sequence::Variable {
                cbuffer: cb_idx,
                variable: 0,
            }],
        })),
        Vec::new(),
    )));
    let ps_alpha = objects.len();
    objects.push(Some(fn_object(
        "PSAlpha",
        &[tex_albedo, flighting_idx],
        Some(Statement::Expression(Expression {
            sequences: vec![
                Sequence::Variable {
                    cbuffer: tex_albedo,
                    variable: 0,
                },
                Sequence::Variable {
                    cbuffer: ss_linear,
                    variable: 0,
                },
                Sequence::Method {
                    arguments: 1,
                    function: 96,
                },
            ],
        })),
        Vec::new(),
    )));
    (vs_alpha, ps_alpha)
}

fn add_reverse_techniques(
    objects: &mut Vec<Option<Object>>,
    vs_alpha: usize,
    ps_alpha: usize,
) -> u16 {
    let vs_beta = objects.len();
    objects.push(Some(fn_object("VSBeta", &[], None, Vec::new())));
    let ps_beta = objects.len();
    objects.push(Some(fn_object("PSBeta", &[], None, Vec::new())));

    let tech_alpha = u16::try_from(objects.len()).expect("t0");
    objects.push(Some(tech_object(
        "TAlpha",
        vec![Pass {
            vs_handle: handle_of("VSAlpha", vs_alpha),
            ps_handle: handle_of("PSAlpha", ps_alpha),
            technique: tech_alpha,
            ..Pass::default()
        }],
    )));
    let tech_beta = u16::try_from(objects.len()).expect("t1");
    objects.push(Some(tech_object(
        "TBeta",
        vec![Pass {
            vs_handle: handle_of("VSBeta", vs_beta),
            ps_handle: handle_of("PSBeta", ps_beta),
            technique: tech_beta,
            ..Pass::default()
        }],
    )));
    tech_alpha
}

fn sample_shaders() -> Vec<Shader> {
    vec![
        Shader {
            desc: 3,
            desc_padding: 0,
            params: Word(0),
            param_info: [0, 0],
            stage_param_info: [0; 4],
            pvs: Word(0),
            pps: Word(0),
            stage_programs: [Word(0); 4],
            playout: Word(0),
            resources: Word(0),
            resource_num: 3,
            padding: 0,
        },
        Shader {
            desc: 0,
            desc_padding: 0,
            params: Word(0),
            param_info: [0, 0],
            stage_param_info: [0; 4],
            pvs: Word(0xffff_ffff),
            pps: Word(0xffff_ffff),
            stage_programs: [Word(0); 4],
            playout: Word(0xffff_ffff),
            resources: Word(999),
            resource_num: 10,
            padding: 0,
        },
    ]
}

fn build_reverse_fixture() -> (Effect, Package, usize, usize) {
    let (effect, ids) = build_reverse_effect();
    let mut states = States::defaults(&effect);
    states
        .set_function(
            &effect,
            object_id(b"FLighting") << HANDLE_ID_SHIFT,
            object_id(b"FBruteForceLightingNullLightTexture") << HANDLE_ID_SHIFT,
        )
        .expect("set ref fn");
    let pass0 = effect
        .object(usize::from(ids.tech_alpha))
        .expect("tech")
        .passes()
        .expect("passes")[0];
    let head = RequestHead {
        layouts: [ids.layout_handle, 0, 0, 0],
        encode_targets: 6,
    };
    let req_id = shader_id(&request_words(&effect, &pass0, &states, &head).expect("words"));

    let mut buckets = vec![0u64; TABLE_SIZE];
    buckets[usize::try_from(req_id & 0xfff).expect("bucket")] = 1;
    let package = Package {
        buckets,
        shaders: sample_shaders(),
        params: Vec::new(),
        resources: vec![
            u32::from(ids.cb_idx),
            handle_of("tAlbedoMap", usize::from(ids.tex_albedo)),
            u32::from(ids.tex_null),
        ],
        inputs: vec![ShaderInput {
            layouts: [ids.layout_handle, 0, 0, 0],
            crc: 0,
        }],
        vertex: vec![assemble_program(
            0xfffe_0300,
            &[("CBMaterial__packed0", 2, 0, 1)],
        )],
        pixel: vec![assemble_program(
            0xffff_0300,
            &[
                ("SSLinear__tAlbedoMap", 3, 0, 1),
                ("fHDRCompressEncode", 2, 1, 1),
            ],
        )],
        geometry: Vec::new(),
        tables: vec![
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
        ],
    };

    (effect, package, ids.flighting_idx, ids.ref_fn_idx)
}

#[test]
fn reference_functions_and_enum_domain_include_annotated_overrides() {
    let (effect, package, slot_idx, ref_fn_idx) = build_reverse_fixture();
    assert_eq!(effect.reference_functions(), vec![(slot_idx, ref_fn_idx)]);

    let enum_report = enumerate_package(
        &effect,
        &package,
        &EnumConfig {
            mode: FilterMode::PlayoutBloom,
            tier: None,
            techniques: vec!["TAlpha".to_owned()],
            passes: None,
        },
    )
    .expect("enum succeeds");
    assert_eq!(enum_report.hits.len(), 1);
    assert_eq!(enum_report.hits[0].shader_index, 0);
}

#[test]
fn reverse_map_resolves_direct_resources_ctab_hints_and_validates_top1() {
    let (effect, package, _, _) = build_reverse_fixture();
    let plain = reverse_map(&effect, &package, 3);
    assert!(plain.validation.is_none());
    let known_hits = vec![(0usize, "TAlpha".to_owned(), 0usize)];
    let report = reverse_map_validated(&effect, &package, 3, &known_hits);

    assert_eq!(report.summary.total_shaders, 2);
    assert_eq!(report.summary.total_programs, 2);
    assert_eq!(report.summary.resources_total, 3);
    assert_eq!(report.summary.resources_resolved, 3);
    assert_eq!(report.summary.ctab_parsed, 2);

    let sh0 = &report.shaders[0];
    assert_eq!(sh0.resources.len(), 3);
    assert!(sh0.resources.iter().all(|r| r.object_index.is_some()));
    assert!(sh0.encode_target_hints.iter().any(|h| h.contains("0x6")));
    assert!(sh0.encode_target_hints.iter().any(|h| h.contains("MRT")));
    assert_eq!(sh0.candidates[0].technique, "TAlpha");
    assert_eq!(sh0.candidates[0].pass, 0);
    assert_eq!(
        sh0.candidates[0]
            .inferred_slots
            .get("FLighting")
            .map(String::as_str),
        Some("FBruteForceLightingNullLightTexture")
    );

    // Sentinel bounds case does not panic and yields clean None fields
    let sh1 = &report.shaders[1];
    assert_eq!(sh1.pvs, None);
    assert_eq!(sh1.pps, None);
    assert_eq!(sh1.playout, None);
    assert_eq!(sh1.resources, Vec::new());

    let val = report.validation.expect("validation present");
    assert_eq!(val.ground_truth_hits, 1);
    assert_eq!(val.top1_hits, 1);
    assert_eq!(val.top3_hits, 1);
    assert!((val.top1_rate - 1.0).abs() < 1e-9);
    assert!((val.mrr - 1.0).abs() < 1e-9);
}

fn sample_albedo_stmt(tex_albedo: u16, ss_linear: u16) -> Statement {
    Statement::Expression(Expression {
        sequences: vec![
            Sequence::Variable {
                cbuffer: tex_albedo,
                variable: 0,
            },
            Sequence::Variable {
                cbuffer: ss_linear,
                variable: 0,
            },
            Sequence::Method {
                arguments: 1,
                function: 96,
            },
        ],
    })
}

fn push_tech(objects: &mut Vec<Option<Object>>, name: &str, vs: (&str, usize), ps: (&str, usize)) {
    let tech = u16::try_from(objects.len()).expect("tech");
    objects.push(Some(tech_object(
        name,
        vec![Pass {
            vs_handle: handle_of(vs.0, vs.1),
            ps_handle: handle_of(ps.0, ps.1),
            technique: tech,
            ..Pass::default()
        }],
    )));
}

fn single_shader_package(
    desc: u32,
    resources: Vec<u32>,
    ps_ctab: &[(&str, u16, u16, u16)],
) -> Package {
    Package {
        buckets: vec![0u64; TABLE_SIZE],
        shaders: vec![Shader {
            desc,
            desc_padding: 0,
            params: Word(0),
            param_info: [0, 0],
            stage_param_info: [0; 4],
            pvs: Word(0),
            pps: Word(0),
            stage_programs: [Word(0); 4],
            playout: Word(0xffff_ffff),
            resources: Word(0),
            resource_num: u32::try_from(resources.len()).expect("res num"),
            padding: 0,
        }],
        params: Vec::new(),
        resources,
        inputs: Vec::new(),
        vertex: vec![assemble_program(0xfffe_0300, &[])],
        pixel: vec![assemble_program(0xffff_0300, ps_ctab)],
        geometry: Vec::new(),
        tables: Vec::new(),
    }
}

#[test]
fn reverse_map_ignores_injected_cbuffers_in_strict_containment() {
    let mut objects: Vec<Option<Object>> = vec![None];
    let cb_screen = u16::try_from(objects.len()).expect("cb_screen");
    objects.push(Some(cbuffer_object("CBScreen", Vec::new())));
    let cb_hdr = u16::try_from(objects.len()).expect("cb_hdr");
    objects.push(Some(cbuffer_object("CBHDRFactor", Vec::new())));
    let tex_albedo = u16::try_from(objects.len()).expect("tex");
    objects.push(Some(tex_object("tAlbedoMap")));
    let ss_linear = u16::try_from(objects.len()).expect("samp");
    objects.push(Some(sampler_object("SSLinear")));

    let vs_a = objects.len();
    objects.push(Some(fn_object("VSA", &[], None, Vec::new())));
    let ps_a = objects.len();
    objects.push(Some(fn_object(
        "PSA",
        &[tex_albedo],
        Some(sample_albedo_stmt(tex_albedo, ss_linear)),
        Vec::new(),
    )));
    let vs_b = objects.len();
    objects.push(Some(fn_object("VSB", &[], None, Vec::new())));
    let ps_b = objects.len();
    objects.push(Some(fn_object("PSB", &[cb_screen], None, Vec::new())));

    push_tech(&mut objects, "TPassA", ("VSA", vs_a), ("PSA", ps_a));
    push_tech(&mut objects, "TPassB", ("VSB", vs_b), ("PSB", ps_b));

    let effect = Effect {
        shader_version: 1,
        objects,
        string_pool: vec![Text::from("")],
        fill: 0,
    };
    let package = single_shader_package(
        1,
        vec![
            u32::from(tex_albedo),
            u32::from(cb_screen),
            u32::from(cb_hdr),
        ],
        &[("SSLinear__tAlbedoMap", 3, 0, 1)],
    );

    let report = reverse_map(&effect, &package, 3);
    let top = &report.shaders[0].candidates[0];
    assert_eq!(top.technique, "TPassA");
    assert!(top.strict_compatible);
}

#[test]
fn reverse_map_mrt_shader_prefers_mrt_pass_over_single_rt_pass() {
    let mut objects: Vec<Option<Object>> = vec![None];
    let tex_albedo = u16::try_from(objects.len()).expect("tex");
    objects.push(Some(tex_object("tAlbedoMap")));
    let ss_linear = u16::try_from(objects.len()).expect("samp");
    objects.push(Some(sampler_object("SSLinear")));

    let mrt_members = (0..3u8)
        .map(|sindex| {
            let mut var = dummy_var();
            var.sname = Some(Text::from("COLOR"));
            var.sindex = sindex;
            var
        })
        .collect();
    let mrt_struct_idx = u32::try_from(objects.len()).expect("struct");
    objects.push(Some(Object {
        name: Some(Text::from("PS_MRT_OUT")),
        sname: None,
        kind: STRUCT,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Structure(Structure {
            size: 12,
            rcount: 0,
            members: mrt_members,
            annotations: Vec::new(),
        }),
    }));

    let vs_idx = objects.len();
    objects.push(Some(fn_object("VSShared", &[], None, Vec::new())));

    let ps_single_idx = objects.len();
    let mut ps_single = fn_object(
        "PSSingle",
        &[tex_albedo],
        Some(sample_albedo_stmt(tex_albedo, ss_linear)),
        Vec::new(),
    );
    if let ObjectBody::Function(ref mut f) = ps_single.body {
        f.body.ret.sname = Some(Text::from("COLOR"));
    }
    objects.push(Some(ps_single));

    let ps_mrt_idx = objects.len();
    let mut ps_mrt = fn_object(
        "PSMrt",
        &[tex_albedo],
        Some(sample_albedo_stmt(tex_albedo, ss_linear)),
        Vec::new(),
    );
    if let ObjectBody::Function(ref mut f) = ps_mrt.body {
        f.body.ret.ctype = 5;
        f.body.ret.type_info = mrt_struct_idx;
    }
    objects.push(Some(ps_mrt));

    push_tech(
        &mut objects,
        "TSingleRT",
        ("VSShared", vs_idx),
        ("PSSingle", ps_single_idx),
    );
    push_tech(
        &mut objects,
        "TMrt",
        ("VSShared", vs_idx),
        ("PSMrt", ps_mrt_idx),
    );

    let effect = Effect {
        shader_version: 1,
        objects,
        string_pool: vec![Text::from("")],
        fill: 0,
    };
    let package = single_shader_package(
        3,
        vec![u32::from(tex_albedo)],
        &[("SSLinear__tAlbedoMap", 3, 0, 1)],
    );

    let report = reverse_map(&effect, &package, 3);
    let cands = &report.shaders[0].candidates;
    assert_eq!(cands.len(), 2);
    assert_eq!(cands[0].technique, "TMrt");
    assert_eq!(cands[1].technique, "TSingleRT");
    assert!(cands[0].desc_score > cands[1].desc_score);
}
