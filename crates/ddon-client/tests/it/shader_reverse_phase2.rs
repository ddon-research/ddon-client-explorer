//! Unit tests for `shader_reverse` Phase-2 scoring: per-slot `req_res ∪ best_variant`,
//! per-stage VS vs PS `CTAB`, SM3 bytecode semantic/opcode flags, and `encode_target_hints`.
#![expect(clippy::expect_used, reason = "test helpers fail via expect")]

use ddon_client::Text;
use ddon_client::core::Word;
use ddon_client::shader::{
    Attribute, CBUFFER, ConstantBuffer, Effect, Expression, FUNCTION, FunctionBody, FunctionObject,
    HANDLE_ID_SHIFT, Object, ObjectBody, Pass, SAMPLER, STRUCT, Sequence, Statement, Structure,
    TECHNIQUE, TEXTURE, Technique, TechniquePass, Texture, Variable, object_id,
};
use ddon_client::shader_package::{Package, Program, Shader, TABLE_SIZE};
use ddon_client::shader_reverse::reverse_map;

const MOV: u32 = 0x0200_0001;
const DCL: u32 = 0x0200_001f;
const TEXKILL: u32 = 0x0100_0041;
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

fn fn_object(name: &str, depends: &[u16], stmt: Option<Statement>) -> Object {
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
                statement: stmt,
            },
            objects: Vec::new(),
            depends: depends.to_vec(),
            annotations: Vec::new(),
        })),
    }
}

fn tex_object(name: &str, ttype: u8) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: TEXTURE,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Texture(Texture {
            ttype,
            bits: 0,
            values: [0.0; 4],
            annotations: Vec::new(),
        }),
    }
}

fn cbuffer_object(name: &str, var_names: &[&str]) -> Object {
    let vars = var_names
        .iter()
        .enumerate()
        .map(|(i, &vn)| {
            let mut v = dummy_var();
            v.name = Some(Text::from(vn));
            v.ctype = 3;
            v.offset = u16::try_from(i * 4).expect("off");
            v
        })
        .collect();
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

fn push_tech(objects: &mut Vec<Option<Object>>, name: &str, vs: (&str, usize), ps: (&str, usize)) {
    let tech = u16::try_from(objects.len()).expect("tech");
    let vs_h = (object_id(vs.0.as_bytes()) << HANDLE_ID_SHIFT) | u32::try_from(vs.1).expect("vs");
    let ps_h = (object_id(ps.0.as_bytes()) << HANDLE_ID_SHIFT) | u32::try_from(ps.1).expect("ps");
    objects.push(Some(Object {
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
                pass: Pass {
                    vs_handle: vs_h,
                    ps_handle: ps_h,
                    technique: tech,
                    ..Pass::default()
                },
                name: Some(Text::from("P0")),
                annotations: Vec::new(),
            }],
            annotations: Vec::new(),
        }),
    }));
}

fn ctab_comment(version: u32, target: &str, names: &[&str]) -> Vec<u32> {
    let mut table = Vec::new();
    let infos_start = 28usize;
    let type_info_start = infos_start + names.len() * 20;
    let mut cursor = type_info_start + 12;
    let mut name_offsets = Vec::new();
    let mut strings = Vec::new();
    for &name in names {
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
        u32::try_from(names.len()).expect("len"),
        u32::try_from(infos_start).expect("infos"),
        0u32,
        target_offset,
    ] {
        table.extend_from_slice(&word.to_le_bytes());
    }
    for (idx, name_off) in name_offsets.into_iter().enumerate() {
        table.extend_from_slice(&name_off.to_le_bytes());
        for half in [2u16, u16::try_from(idx).expect("reg"), 1, 0] {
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

fn program_with(version: u32, ctab: &[&str], body: &[u32]) -> Program {
    let target = if version >> 16 == 0xfffe {
        "vs_3_0"
    } else {
        "ps_3_0"
    };
    let mut words = vec![version];
    words.extend(ctab_comment(version, target, ctab));
    words.extend_from_slice(body);
    words.push(END);
    Program {
        reserved: false,
        compiled: true,
        regcount: 2,
        crc: 0,
        code: words.into_iter().flat_map(u32::to_le_bytes).collect(),
    }
}

fn single_pkg(desc: u32, resources: Vec<u32>, vs: Program, ps: Program) -> Package {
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
            resource_num: u32::try_from(resources.len()).expect("res_num"),
            padding: 0,
        }],
        params: Vec::new(),
        resources,
        inputs: Vec::new(),
        vertex: vec![vs],
        pixel: vec![ps],
        geometry: Vec::new(),
        tables: Vec::new(),
    }
}

fn build_poly_filter_effect() -> (Effect, u16, u16, u16) {
    let mut objects: Vec<Option<Object>> = vec![None];
    let tex_base = u16::try_from(objects.len()).expect("tex");
    objects.push(Some(tex_object("tBaseMap", 2)));
    let mut variant_texs = Vec::new();
    let mut variant_cbs = Vec::new();
    for i in 0..6u8 {
        let t = u16::try_from(objects.len()).expect("tex");
        objects.push(Some(tex_object(&format!("tFilterVar{i}"), 2)));
        let cb = u16::try_from(objects.len()).expect("cb");
        objects.push(Some(cbuffer_object(
            &format!("CBFilterVar{i}"),
            &[&format!("fFilterParam{i}")],
        )));
        variant_texs.push(t);
        variant_cbs.push(cb);
    }
    let tex_noise = u16::try_from(objects.len()).expect("tex");
    objects.push(Some(tex_object("tExtraNoise", 2)));
    let tex_blur = u16::try_from(objects.len()).expect("tex");
    objects.push(Some(tex_object("tExtraBlur", 2)));

    let slot_idx = u16::try_from(objects.len()).expect("slot");
    for i in 0..6usize {
        let name = if i == 0 {
            "FFilterMode".to_owned()
        } else {
            format!("FFilterMode{i}")
        };
        objects.push(Some(fn_object(
            &name,
            &[variant_texs[i], variant_cbs[i]],
            Some(Statement::Expression(Expression {
                sequences: vec![Sequence::Variable {
                    cbuffer: variant_cbs[i],
                    variable: 0,
                }],
            })),
        )));
    }

    let vs_shared = objects.len();
    objects.push(Some(fn_object("VSShared", &[], None)));
    let ps_poly = objects.len();
    objects.push(Some(fn_object("PSPolyFilter", &[tex_base, slot_idx], None)));
    let ps_other = objects.len();
    objects.push(Some(fn_object(
        "PSOther",
        &[tex_base, variant_texs[3], tex_noise, tex_blur],
        None,
    )));

    push_tech(
        &mut objects,
        "TFilterPoly",
        ("VSShared", vs_shared),
        ("PSPolyFilter", ps_poly),
    );
    push_tech(
        &mut objects,
        "TOther",
        ("VSShared", vs_shared),
        ("PSOther", ps_other),
    );

    let effect = Effect {
        shader_version: 1,
        objects,
        string_pool: vec![Text::from("")],
        fill: 0,
    };
    (effect, tex_base, variant_texs[3], variant_cbs[3])
}

#[test]
fn best_variant_disambiguates_polymorphic_filter_pass_and_emits_consistent_slot() {
    let (effect, tex_base, var_tex3, var_cb3) = build_poly_filter_effect();
    let pkg = single_pkg(
        1,
        vec![u32::from(tex_base), u32::from(var_tex3), u32::from(var_cb3)],
        program_with(0xfffe_0300, &[], &[MOV, 0xe00f_0000, 0xa0e4_0000]),
        program_with(
            0xffff_0300,
            &["fFilterParam3"],
            &[MOV, 0xe00f_0000, 0xa0e4_0000],
        ),
    );

    let report = reverse_map(&effect, &pkg, 3);
    let top = &report.shaders[0].candidates[0];
    assert_eq!(top.technique, "TFilterPoly");
    assert!(top.strict_compatible);
    assert_eq!(
        top.inferred_slots.get("FFilterMode").map(String::as_str),
        Some("FFilterMode3")
    );
}

#[test]
fn per_stage_ctab_scoring_separates_swapped_vs_and_ps_candidates() {
    let mut objects: Vec<Option<Object>> = vec![None];
    let cb_vs = u16::try_from(objects.len()).expect("cb");
    objects.push(Some(cbuffer_object("CBVs", &["fVsMatrix"])));
    let cb_ps = u16::try_from(objects.len()).expect("cb");
    objects.push(Some(cbuffer_object("CBPs", &["fPsColor"])));

    let vs_a = objects.len();
    objects.push(Some(fn_object(
        "VSA",
        &[cb_vs],
        Some(Statement::Expression(Expression {
            sequences: vec![Sequence::Variable {
                cbuffer: cb_vs,
                variable: 0,
            }],
        })),
    )));
    let ps_a = objects.len();
    objects.push(Some(fn_object(
        "PSA",
        &[cb_ps],
        Some(Statement::Expression(Expression {
            sequences: vec![Sequence::Variable {
                cbuffer: cb_ps,
                variable: 0,
            }],
        })),
    )));
    let vs_b = objects.len();
    objects.push(Some(fn_object(
        "VSB",
        &[cb_ps],
        Some(Statement::Expression(Expression {
            sequences: vec![Sequence::Variable {
                cbuffer: cb_ps,
                variable: 0,
            }],
        })),
    )));
    let ps_b = objects.len();
    objects.push(Some(fn_object(
        "PSB",
        &[cb_vs],
        Some(Statement::Expression(Expression {
            sequences: vec![Sequence::Variable {
                cbuffer: cb_vs,
                variable: 0,
            }],
        })),
    )));

    push_tech(
        &mut objects,
        "TExpectedStages",
        ("VSA", vs_a),
        ("PSA", ps_a),
    );
    push_tech(&mut objects, "TSwappedStages", ("VSB", vs_b), ("PSB", ps_b));

    let effect = Effect {
        shader_version: 1,
        objects,
        string_pool: vec![Text::from("")],
        fill: 0,
    };
    let pkg = single_pkg(
        1,
        vec![u32::from(cb_vs), u32::from(cb_ps)],
        program_with(
            0xfffe_0300,
            &["fVsMatrix"],
            &[MOV, 0xe00f_0000, 0xa0e4_0000],
        ),
        program_with(0xffff_0300, &["fPsColor"], &[MOV, 0xe00f_0000, 0xa0e4_0000]),
    );

    let report = reverse_map(&effect, &pkg, 3);
    let cands = &report.shaders[0].candidates;
    assert_eq!(cands.len(), 2);
    assert_eq!(cands[0].technique, "TExpectedStages");
    assert_eq!(cands[0].ctab_overlap, 2);
    assert_eq!(cands[1].technique, "TSwappedStages");
    assert_eq!(cands[1].ctab_overlap, 0);
    assert!(cands[0].score > cands[1].score);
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
        body: ObjectBody::Sampler(ddon_client::shader::Sampler {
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

fn mrt_struct_object(name: &str, count: u8) -> Object {
    let members = (0..count)
        .map(|sindex| {
            let mut v = dummy_var();
            v.sname = Some(Text::from("COLOR"));
            v.sindex = sindex;
            v
        })
        .collect();
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: STRUCT,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Structure(Structure {
            size: u16::from(count) * 4,
            rcount: 0,
            members,
            annotations: Vec::new(),
        }),
    }
}

fn build_sm3_effect() -> (Effect, u16, u16) {
    let mut objects: Vec<Option<Object>> = vec![None];
    let tex_cube = u16::try_from(objects.len()).expect("cube");
    objects.push(Some(tex_object("tEnvCube", 6)));
    let tex_2d = u16::try_from(objects.len()).expect("2d");
    objects.push(Some(tex_object("tPlain2D", 2)));
    let samp = u16::try_from(objects.len()).expect("samp");
    objects.push(Some(sampler_object("SSEnv")));
    let mrt_struct = u32::try_from(objects.len()).expect("struct");
    objects.push(Some(mrt_struct_object("PS_MRT_OUT", 3)));

    let vs_idx = objects.len();
    objects.push(Some(fn_object("VSShared", &[], None)));

    let ps_rich_idx = objects.len();
    let mut ps_rich = fn_object(
        "PSRich",
        &[tex_cube, tex_2d, samp],
        Some(Statement::Expression(Expression {
            sequences: vec![Sequence::Intrinsic {
                arguments: 1,
                intrinsic: 14,
            }],
        })),
    );
    if let ObjectBody::Function(ref mut f) = ps_rich.body {
        let mut face_arg = dummy_var();
        face_arg.sname = Some(Text::from("VFACE"));
        f.body.arguments = 1;
        f.body.locals = vec![face_arg];
        f.body.ret.sname = Some(Text::from("DEPTH"));
    }
    objects.push(Some(ps_rich));

    let ps_plain_idx = objects.len();
    let mut ps_plain = fn_object("PSPlain", &[tex_2d, samp], None);
    if let ObjectBody::Function(ref mut f) = ps_plain.body {
        f.body.ret.ctype = 5;
        f.body.ret.type_info = mrt_struct;
    }
    objects.push(Some(ps_plain));

    push_tech(
        &mut objects,
        "TRichMatch",
        ("VSShared", vs_idx),
        ("PSRich", ps_rich_idx),
    );
    push_tech(
        &mut objects,
        "TPlainMismatch",
        ("VSShared", vs_idx),
        ("PSPlain", ps_plain_idx),
    );

    (
        Effect {
            shader_version: 1,
            objects,
            string_pool: vec![Text::from("")],
            fill: 0,
        },
        tex_cube,
        tex_2d,
    )
}

#[test]
fn sm3_vface_texkill_depth_cube_and_depth24_hints_score_correctly() {
    let (effect, tex_cube, tex_2d) = build_sm3_effect();
    // SM3 body: dcl vFace (MISCTYPE=1), dcl_cube s0 (SAMPLER=10, dim=3), texkill, mov oDepth, r0
    let dcl_vface_tok = 0x800f_0001u32 | (1u32 << 28) | (1u32 << 11);
    let dcl_cube_usage = 3u32 << 27;
    let dcl_s0_tok = 0x800f_0000u32 | (2u32 << 28) | (1u32 << 11);
    let odepth_tok = 0x800f_0000u32 | (1u32 << 28) | (1u32 << 11);
    let pkg = single_pkg(
        (1 << 9) | (1 << 8),
        vec![u32::from(tex_cube), u32::from(tex_2d)],
        program_with(0xfffe_0300, &[], &[MOV, 0xe00f_0000, 0xa0e4_0000]),
        program_with(
            0xffff_0300,
            &[],
            &[
                DCL,
                0,
                dcl_vface_tok,
                DCL,
                dcl_cube_usage,
                dcl_s0_tok,
                TEXKILL,
                0x800f_0000,
                MOV,
                odepth_tok,
                0x80e4_0000,
            ],
        ),
    );
    let report = reverse_map(&effect, &pkg, 3);
    let cands = &report.shaders[0].candidates;
    assert_eq!(cands.len(), 1);
    assert_eq!(cands[0].technique, "TRichMatch");
    assert!(cands[0].strict_compatible);
    assert!((cands[0].desc_score - 1.0).abs() < 1e-9);

    // Without tex_cube in shader resources, both share tex_2d strictly; SM3 flags still separate them.
    let pkg_2d = single_pkg(
        (1 << 9) | (1 << 8),
        vec![u32::from(tex_2d)],
        program_with(0xfffe_0300, &[], &[MOV, 0xe00f_0000, 0xa0e4_0000]),
        program_with(
            0xffff_0300,
            &[],
            &[
                DCL,
                0,
                dcl_vface_tok,
                TEXKILL,
                0x800f_0000,
                MOV,
                odepth_tok,
                0x80e4_0000,
            ],
        ),
    );
    let rep_2d = reverse_map(&effect, &pkg_2d, 3);
    let c2 = &rep_2d.shaders[0].candidates;
    assert_eq!(c2.len(), 2);
    assert_eq!(c2[0].technique, "TRichMatch");
    assert!(c2[0].desc_score > c2[1].desc_score);

    // Depth24 (`0xa` = fStencilRef + COLOR0) keeps MRT pass compatible (`desc_score == 1.0`).
    let pkg_0xa = single_pkg(
        1,
        vec![u32::from(tex_2d)],
        program_with(0xfffe_0300, &[], &[MOV, 0xe00f_0000, 0xa0e4_0000]),
        program_with(
            0xffff_0300,
            &["fStencilRef"],
            &[MOV, 0xe00f_0000, 0xa0e4_0000],
        ),
    );
    let rep_0xa = reverse_map(&effect, &pkg_0xa, 3);
    let mrt_cand = rep_0xa.shaders[0]
        .candidates
        .iter()
        .find(|c| c.technique == "TPlainMismatch")
        .expect("mrt candidate");
    assert!((mrt_cand.desc_score - 1.0).abs() < 1e-9);
}

#[test]
fn negative_net_slot_is_rejected_and_nested_slot_activates_parent() {
    let mut objects: Vec<Option<Object>> = vec![None];
    let t_shared = u16::try_from(objects.len()).expect("t");
    objects.push(Some(tex_object("tSharedNeg", 2)));
    let mut extra_texs = Vec::new();
    for i in 0..8u8 {
        let t = u16::try_from(objects.len()).expect("t");
        objects.push(Some(tex_object(&format!("tUnmatched{i}"), 2)));
        extra_texs.push(t);
    }
    let t_child = u16::try_from(objects.len()).expect("t");
    objects.push(Some(tex_object("tNestedChild", 2)));
    let cb_child = u16::try_from(objects.len()).expect("cb");
    objects.push(Some(cbuffer_object("CBChild", &["fNestedParam"])));

    let child_slot = u16::try_from(objects.len()).expect("slot");
    objects.push(Some(fn_object("FChild", &[], None)));
    objects.push(Some(fn_object(
        "FChildMatch",
        &[t_child, cb_child],
        Some(Statement::Expression(Expression {
            sequences: vec![Sequence::Variable {
                cbuffer: cb_child,
                variable: 0,
            }],
        })),
    )));

    let parent_slot = u16::try_from(objects.len()).expect("slot");
    objects.push(Some(fn_object("FParent", &[], None)));
    objects.push(Some(fn_object("FParentActive", &[child_slot], None)));

    let neg_slot = u16::try_from(objects.len()).expect("slot");
    objects.push(Some(fn_object("FNeg", &[], None)));
    let mut heavy_deps = vec![t_shared];
    heavy_deps.extend(extra_texs);
    objects.push(Some(fn_object("FNegHeavy", &heavy_deps, None)));

    let vs_idx = objects.len();
    objects.push(Some(fn_object("VSShared", &[], None)));
    let ps_idx = objects.len();
    objects.push(Some(fn_object(
        "PSNested",
        &[t_shared, neg_slot, parent_slot],
        None,
    )));
    push_tech(
        &mut objects,
        "TNested",
        ("VSShared", vs_idx),
        ("PSNested", ps_idx),
    );
    let effect = Effect {
        shader_version: 1,
        objects,
        string_pool: vec![Text::from("")],
        fill: 0,
    };
    let pkg = single_pkg(
        1,
        vec![u32::from(t_shared), u32::from(t_child), u32::from(cb_child)],
        program_with(0xfffe_0300, &[], &[MOV, 0xe00f_0000, 0xa0e4_0000]),
        program_with(
            0xffff_0300,
            &["fNestedParam"],
            &[MOV, 0x800f_0800, 0xa0e4_0000],
        ),
    );
    let report = reverse_map(&effect, &pkg, 3);
    let top = &report.shaders[0].candidates[0];
    assert_eq!(top.technique, "TNested");
    assert!(!top.inferred_slots.contains_key("FNeg"));
    assert_eq!(
        top.inferred_slots.get("FParent").map(String::as_str),
        Some("FParentActive")
    );
    assert_eq!(
        top.inferred_slots.get("FChild").map(String::as_str),
        Some("FChildMatch")
    );
}

#[test]
fn package_encode_hints_gate_sqrt_and_0xa_on_color_and_depth_outputs() {
    let effect = Effect {
        shader_version: 1,
        objects: vec![None],
        string_pool: vec![Text::from("")],
        fill: 0,
    };
    let vs = program_with(0xfffe_0300, &[], &[MOV, 0xe00f_0000, 0xa0e4_0000]);
    let ps_sqrt_out = |out_reg: u32| {
        program_with(
            0xffff_0300,
            &["fStencilRef"],
            &[
                0x0200_0007,
                0x800f_0000,
                0x80e4_0000,
                0x0200_0006,
                0x800f_0000,
                0x80e4_0000,
                MOV,
                out_reg,
                0x80e4_0000,
            ],
        )
    };
    let has_hint = |hints: &[String], pfx: &str| hints.iter().any(|h| h.starts_with(pfx));

    // Depth-out pixel shader with RSQ+RCP + fStencilRef (no COLOR0, writes oDepth): no 0x5 or 0xa.
    let rep_depth = reverse_map(
        &effect,
        &single_pkg(1 << 8, vec![], vs.clone(), ps_sqrt_out(0x900f_0800)),
        3,
    );
    assert_eq!(
        rep_depth.programs[1].encode_target_hints,
        Vec::<String>::new()
    );
    assert_eq!(
        rep_depth.shaders[0].encode_target_hints,
        Vec::<String>::new()
    );

    // Color pixel shader writing oC0, but shader desc.depth_out=true:
    // program gets 0x5 and 0xa, while shader drops 0x5 because desc.depth_out is set.
    let ps_color = ps_sqrt_out(0x800f_0800);
    let rep_mixed = reverse_map(
        &effect,
        &single_pkg((1 << 8) | 1, vec![], vs.clone(), ps_color.clone()),
        3,
    );
    assert!(has_hint(&rep_mixed.programs[1].encode_target_hints, "0x5"));
    assert!(!has_hint(&rep_mixed.shaders[0].encode_target_hints, "0x5"));

    // Pure color shader (desc.color_outs == 1, !desc.depth_out): both 0x5 and 0xa are present.
    let rep_color = reverse_map(&effect, &single_pkg(1, vec![], vs, ps_color), 3);
    assert!(has_hint(&rep_color.shaders[0].encode_target_hints, "0x5"));
    assert!(has_hint(&rep_color.shaders[0].encode_target_hints, "0xa"));
}
