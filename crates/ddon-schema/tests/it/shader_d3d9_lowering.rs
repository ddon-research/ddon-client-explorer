//! Black-box unit tests for Direct3D 9 shader model 3 lowering in `ddon-schema`:
//! pixel `VPOS` narrowing, vertex input/output wrapping (`TEXCOORD`/`PSIZE`/`POSITION`),
//! 1-arg vector constructors, 1D texel offsets, `switch` to `if/else`, brace returns,
//! uninitialized local structs, and non-finite immediate literals.

use ddon_schema::Text;
use ddon_schema::shader::{
    Attribute, Dialect, Effect, Expression, FUNCTION, FunctionBody, FunctionObject, Object,
    ObjectBody, Pass, STRUCT, Sequence, Stage, Statement, Structure, TEXTURE, Technique,
    TechniquePass, Texture, ValueType, Variable,
};
use ddon_schema::shader_package::key::States;
use rstest::rstest;

fn var(name: &str, ctype: u8, type_info: u32, sname: Option<&str>, sindex: u8) -> Variable {
    Variable {
        name: Some(Text::from(name)),
        attr: 0,
        ctype,
        size: 1,
        type_info,
        sname: sname.map(Text::from),
        sindex,
        offset: 0,
        svalue: 0,
        annotations: Vec::new(),
        initial_values: None,
    }
}

fn scalar_var(name: &str, data: u8, sname: Option<&str>, sindex: u8) -> Variable {
    var(
        name,
        2,
        u32::from(data) | (1 << 4) | (1 << 8) | (1 << 20),
        sname,
        sindex,
    )
}

fn vec_var(name: &str, cols: u8, sname: Option<&str>, sindex: u8) -> Variable {
    var(
        name,
        3,
        1 | (u32::from(cols) << 4) | (1 << 8) | (1 << 20),
        sname,
        sindex,
    )
}

fn array_scalar_var(name: &str, elements: u32, sname: Option<&str>, sindex: u8) -> Variable {
    var(
        name,
        2,
        1 | (1 << 4) | (1 << 8) | (elements << 20),
        sname,
        sindex,
    )
}

fn struct_var(name: &str, slot: u32) -> Variable {
    var(name, 5, slot, None, 0)
}

fn struct_obj(name: &str, members: Vec<Variable>) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: STRUCT,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Structure(Structure {
            size: 4,
            rcount: 1,
            members,
            annotations: Vec::new(),
        }),
    }
}

fn fn_obj(name: &str, body: FunctionBody) -> Object {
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
            attribute: Attribute::default(),
            tessellation: 0,
            body,
            objects: Vec::new(),
            depends: Vec::new(),
            annotations: Vec::new(),
        })),
    }
}

fn block(statements: Vec<Statement>) -> Statement {
    Statement::Block {
        attribute: Attribute::default(),
        statements,
    }
}

#[test]
fn vpos_inputs_narrow_to_float2_and_widen_to_float4() {
    let ps_in = struct_obj(
        "PS_IN",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            vec_var("uv", 2, Some("TEXCOORD"), 0),
        ],
    );
    let ps_fn = fn_obj(
        "PS_Main",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![struct_var("I", 1)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(Expression {
                sequences: vec![Sequence::Variable {
                    cbuffer: 0,
                    variable: 0,
                }],
            }))])),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![None, Some(ps_in), Some(ps_fn)],
        string_pool: Vec::new(),
        fill: 0,
    };
    let states = States::defaults(&effect);
    let src = effect
        .program_writer()
        .program_for_stage(2, Stage::Pixel, &states)
        .expect("writes");
    assert!(src.text.contains("float2 pos : VPOS;"), "{}", src.text);
    assert!(
        src.text.contains("I.pos = float4(__in_I.pos, 0.0, 1.0);"),
        "{}",
        src.text
    );
    assert!(!src.text.contains("float4 pos : VPOS;"), "{}", src.text);
}

#[test]
fn vertex_output_above_eleven_slots_trims_unreferenced_members() {
    let mut members = vec![vec_var("position", 4, Some("SV_Position"), 0)];
    for i in 0..11 {
        members.push(vec_var(&format!("m{i}"), 3, Some("TEXCOORD"), i));
    }
    let out_struct = struct_obj("BIG_OUT", members);
    let vs_fn = fn_obj(
        "VS_Trim",
        FunctionBody {
            arguments: 1,
            ret: struct_var("ret", 1),
            locals: vec![
                vec_var("in_pos", 4, Some("POSITION"), 0),
                struct_var("O", 1),
            ],
            immediates: Vec::new(),
            statement: Some(block(vec![
                Statement::Declaration {
                    variable: 1,
                    initializer: None,
                },
                Statement::Expression(Expression {
                    sequences: vec![
                        Sequence::Variable {
                            cbuffer: 0,
                            variable: 1,
                        },
                        Sequence::Member {
                            member: 0,
                            hstruct: 1,
                        },
                        Sequence::Variable {
                            cbuffer: 0,
                            variable: 0,
                        },
                        Sequence::Operator {
                            arguments: 2,
                            operator: 61,
                        },
                    ],
                }),
                Statement::Return(Some(Expression {
                    sequences: vec![Sequence::Variable {
                        cbuffer: 0,
                        variable: 1,
                    }],
                })),
            ])),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![None, Some(out_struct), Some(vs_fn)],
        string_pool: Vec::new(),
        fill: 0,
    };
    let states = States::defaults(&effect);
    let src = effect
        .program_writer()
        .program_for_stage(2, Stage::Vertex, &states)
        .expect("writes");
    let out_pos = src
        .text
        .find("struct __OUT_BIG_OUT")
        .expect("wrapper struct");
    let wrapper_part = &src.text[out_pos..];
    assert!(
        wrapper_part.contains("float4 position : POSITION;"),
        "{wrapper_part}"
    );
    assert!(!wrapper_part.contains("TEXCOORD10"), "{wrapper_part}");
    assert!(!wrapper_part.contains("m10"), "{wrapper_part}");
}

#[test]
fn vertex_output_forty_one_live_scalars_packs_into_texcoord_and_psize() {
    // 1 POSITION + 11 referenced members totaling 41 non-position scalars (10*4 + 1 PSIZE).
    let mut members = vec![vec_var("position", 4, Some("SV_Position"), 0)];
    for i in 0..10 {
        members.push(vec_var(&format!("v{i}"), 4, Some("TEXCOORD"), i));
    }
    members.push(scalar_var("extra", 1, Some("TEXCOORD"), 10));
    let out_struct = struct_obj("FULL_OUT", members);
    let mut stmts = vec![Statement::Declaration {
        variable: 1,
        initializer: None,
    }];
    for member_idx in 0..12u16 {
        stmts.push(Statement::Expression(Expression {
            sequences: vec![
                Sequence::Variable {
                    cbuffer: 0,
                    variable: 1,
                },
                Sequence::Member {
                    member: member_idx,
                    hstruct: 1,
                },
                Sequence::Variable {
                    cbuffer: 0,
                    variable: 1,
                },
                Sequence::Member {
                    member: member_idx,
                    hstruct: 1,
                },
                Sequence::Operator {
                    arguments: 2,
                    operator: 61,
                },
            ],
        }));
    }
    stmts.push(Statement::Return(Some(Expression {
        sequences: vec![Sequence::Variable {
            cbuffer: 0,
            variable: 1,
        }],
    })));
    let vs_fn = fn_obj(
        "VS_Pack",
        FunctionBody {
            arguments: 1,
            ret: struct_var("ret", 1),
            locals: vec![
                vec_var("in_pos", 4, Some("POSITION"), 0),
                struct_var("O", 1),
            ],
            immediates: Vec::new(),
            statement: Some(block(stmts)),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![None, Some(out_struct), Some(vs_fn)],
        string_pool: Vec::new(),
        fill: 0,
    };
    let states = States::defaults(&effect);
    let src = effect
        .program_writer()
        .program_for_stage(2, Stage::Vertex, &states)
        .expect("writes");
    let out_pos = src
        .text
        .find("struct __OUT_FULL_OUT")
        .expect("wrapper struct");
    let wrapper_part = &src.text[out_pos..];
    assert!(
        wrapper_part.contains("float4 __pos : POSITION;"),
        "{wrapper_part}"
    );
    assert!(
        wrapper_part.contains("float4 __tc9 : TEXCOORD9;"),
        "{wrapper_part}"
    );
    assert!(
        wrapper_part.contains("float __psize : PSIZE;"),
        "{wrapper_part}"
    );
    assert!(!wrapper_part.contains("TEXCOORD10"), "{wrapper_part}");
}

#[test]
fn vertex_short_position_and_wide_scalar_array_inputs_wrap_cleanly() {
    let vs_in = struct_obj(
        "VS_IN",
        vec![
            vec_var("pos", 3, Some("POSITION"), 0),
            array_scalar_var("weights", 8, Some("BLENDWEIGHT"), 0),
            array_scalar_var("joints", 8, Some("BLENDINDICES"), 0),
        ],
    );
    let vs_fn = fn_obj(
        "VS_ShortPos",
        FunctionBody {
            arguments: 1,
            ret: struct_var("ret", 1),
            locals: vec![struct_var("I", 1)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(Expression {
                sequences: vec![Sequence::Variable {
                    cbuffer: 0,
                    variable: 0,
                }],
            }))])),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![None, Some(vs_in), Some(vs_fn)],
        string_pool: Vec::new(),
        fill: 0,
    };
    let states = States::defaults(&effect);
    let src = effect
        .program_writer()
        .program_for_stage(2, Stage::Vertex, &states)
        .expect("writes");
    assert!(src.text.contains("struct __IN_VS_IN"), "{}", src.text);
    assert!(
        src.text.contains("float4 weights__0 : BLENDWEIGHT;"),
        "{}",
        src.text
    );
    assert!(
        src.text.contains("float4 weights__1 : BLENDWEIGHT1;"),
        "{}",
        src.text
    );
    assert!(src.text.contains("struct __OUT_VS_IN"), "{}", src.text);
    assert!(
        src.text.contains("__out.__pos = float4(__o.pos, 1.0);"),
        "{}",
        src.text
    );
}

fn imm(data: u8, offset: u16) -> Sequence {
    Sequence::Immediate {
        value: ValueType {
            class: 2,
            data,
            cols: 1,
            rows: 1,
        },
        offset,
    }
}

fn brace_vec4_return(first_offset: u16) -> Statement {
    Statement::Return(Some(Expression {
        sequences: vec![
            imm(1, first_offset),
            imm(1, 0),
            imm(1, 0),
            imm(1, 0),
            Sequence::ImmediateConstruct {
                arguments: 4,
                array: 1,
                value: ValueType {
                    class: 3,
                    data: 1,
                    cols: 4,
                    rows: 1,
                },
            },
        ],
    }))
}

fn sample_1d_level_stmt() -> Statement {
    Statement::Expression(Expression {
        sequences: vec![
            Sequence::Variable {
                cbuffer: 2,
                variable: 0,
            },
            Sequence::Variable {
                cbuffer: 3,
                variable: 0,
            },
            imm(1, 0),
            imm(1, 0),
            imm(4, 0),
            Sequence::Method {
                arguments: 4,
                function: 101,
            },
        ],
    })
}

fn d3d9_lowered_body() -> FunctionBody {
    FunctionBody {
        arguments: 1,
        ret: vec_var("ret", 4, None, 0),
        locals: vec![
            scalar_var("sel", 4, None, 0),
            struct_var("p", 1),
            vec_var("c", 2, None, 0),
        ],
        immediates: vec![0, 0x3f80_0000, f32::NAN.to_bits()],
        statement: Some(block(vec![
            Statement::Declaration {
                variable: 1,
                initializer: None,
            },
            Statement::Declaration {
                variable: 2,
                initializer: Some(Expression {
                    sequences: vec![
                        imm(1, 0),
                        Sequence::Construct {
                            arguments: 1,
                            value: ValueType {
                                class: 3,
                                data: 1,
                                cols: 2,
                                rows: 1,
                            },
                        },
                    ],
                }),
            },
            sample_1d_level_stmt(),
            Statement::Switch {
                attribute: Attribute { kind: 4, count: 0 },
                selector: Expression {
                    sequences: vec![Sequence::Variable {
                        cbuffer: 0,
                        variable: 0,
                    }],
                },
                body: Box::new(block(vec![
                    Statement::Case(Some(0)),
                    Statement::Case(Some(1)),
                    brace_vec4_return(2),
                    Statement::Break,
                    Statement::Case(None),
                    brace_vec4_return(0),
                    Statement::Break,
                ])),
            },
        ])),
    }
}

fn d3d9_lowered_fixture() -> (Effect, FunctionBody) {
    let s = struct_obj("PAIR", vec![scalar_var("a", 1, None, 0)]);
    let tex = Object {
        name: Some(Text::from("tLut")),
        sname: None,
        kind: TEXTURE,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Texture(Texture {
            ttype: 1,
            bits: 0,
            values: [0.0; 4],
            annotations: Vec::new(),
        }),
    };
    let samp = Object {
        name: Some(Text::from("sLut")),
        sname: None,
        kind: 3,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Kept(ddon_schema::shader::Kept {
            layout: ddon_schema::Layout::Pc,
            at: 0,
            annotation_num: 0,
            annotations: 0,
            bytes: Vec::new(),
        }),
    };
    let body = d3d9_lowered_body();
    let func = fn_obj("FTest", body.clone());
    let effect = Effect {
        shader_version: 0,
        objects: vec![None, Some(s), Some(tex), Some(samp), Some(func)],
        string_pool: Vec::new(),
        fill: 0,
    };
    (effect, body)
}

#[test]
fn d3d9_lowers_ctor_tex1d_offset_switch_brace_return_and_struct_init() {
    let (effect, body) = d3d9_lowered_fixture();
    let d3d9 = effect
        .function_source(4, &body, Dialect::Direct3D9)
        .expect("d3d9");
    assert!(d3d9.text.contains("PAIR p = (PAIR)0;"), "{}", d3d9.text);
    assert!(
        d3d9.text.contains("float2 c = (float2)0.0;"),
        "{}",
        d3d9.text
    );
    assert!(
        d3d9.text.contains("__tLut__invsize.x, 0, 0, 0.0)"),
        "{}",
        d3d9.text
    );
    assert!(
        d3d9.text.contains("if (__sw == 0 || __sw == 1)"),
        "{}",
        d3d9.text
    );
    assert!(!d3d9.text.contains("[branch]"), "{}", d3d9.text);
    assert!(!d3d9.text.contains("switch ("), "{}", d3d9.text);
    assert!(d3d9.text.contains("asfloat(0x"), "{}", d3d9.text);
    assert!(d3d9.text.contains("return float4("), "{}", d3d9.text);
    assert!(!d3d9.text.contains("return {"), "{}", d3d9.text);

    // Dialect::Tree stays unchanged.
    let tree = effect
        .function_source(4, &body, Dialect::Tree)
        .expect("tree");
    assert!(tree.text.contains("PAIR p;\n"), "{}", tree.text);
    assert!(
        tree.text.contains("float2 c = float2(0.0);"),
        "{}",
        tree.text
    );
    assert!(tree.text.contains("switch (sel)"), "{}", tree.text);
    assert!(
        tree.text.contains("return {0.0, 0.0, 0.0, 0.0};"),
        "{}",
        tree.text
    );
}

#[rstest]
#[case::nan(f32::NAN)]
#[case::inf(f32::INFINITY)]
fn non_finite_immediate_writes_asfloat_in_program(#[case] value: f32) {
    let fn_obj_val = fn_obj(
        "PS_Lit",
        FunctionBody {
            arguments: 0,
            ret: scalar_var("ret", 1, Some("SV_Target"), 0),
            locals: Vec::new(),
            immediates: vec![value.to_bits()],
            statement: Some(block(vec![Statement::Return(Some(Expression {
                sequences: vec![Sequence::Immediate {
                    value: ValueType {
                        class: 2,
                        data: 1,
                        cols: 1,
                        rows: 1,
                    },
                    offset: 0,
                }],
            }))])),
        },
    );
    let tech = Object {
        name: Some(Text::from("T")),
        sname: None,
        kind: 7,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Technique(Technique {
            segmentation: false,
            reserved: 0,
            passes: vec![TechniquePass {
                name: Some(Text::from("P0")),
                pass: Pass {
                    ps_handle: 1,
                    ..Pass::default()
                },
                annotations: Vec::new(),
            }],
            annotations: Vec::new(),
        }),
    };
    let mut effect = Effect {
        shader_version: 0,
        objects: vec![None, Some(fn_obj_val), Some(tech)],
        string_pool: Vec::new(),
        fill: 0,
    };
    if let Some(Some(obj)) = effect.objects.get_mut(1) {
        obj.hash = 1;
    }
    let _ = effect.pass_stages();
    let states = States::defaults(&effect);
    let prog = effect
        .program_writer()
        .program_for_stage(1, Stage::Pixel, &states)
        .expect("writes");
    assert!(prog.text.contains("asfloat(0x"), "{}", prog.text);
}

fn packed_var(name: &str, cols: u8, sem: Option<&str>, offset: u16) -> Variable {
    let mut v = if cols == 1 {
        scalar_var(name, 1, sem, 0)
    } else {
        vec_var(name, cols, sem, 0)
    };
    v.attr = 0x8000;
    v.offset = offset;
    v
}

fn packed_struct_object() -> Object {
    let mut mat_row = vec_var("range", 4, None, 0);
    mat_row.offset = 4;
    struct_obj(
        "PackedParam",
        vec![
            packed_var("pos", 3, None, 0),
            packed_var("inv", 1, None, 3),
            mat_row,
        ],
    )
}

fn packed_effect(st: Object, sequences: Vec<Sequence>) -> (Effect, FunctionBody) {
    let mut param_local = scalar_var("p", 1, None, 0);
    param_local.ctype = 5;
    param_local.type_info = 1;
    let body = FunctionBody {
        arguments: 1,
        ret: vec_var("ret", 4, Some("SV_Target"), 0),
        locals: vec![param_local],
        immediates: Vec::new(),
        statement: Some(block(vec![Statement::Return(Some(Expression {
            sequences,
        }))])),
    };
    let effect = Effect {
        shader_version: 0,
        objects: vec![None, Some(st), Some(fn_obj("PS", body.clone()))],
        string_pool: Vec::new(),
        fill: 0,
    };
    (effect, body)
}

#[test]
fn packed_struct_members_emit_packed_vectors_in_d3d9_only() {
    let seqs = vec![
        Sequence::Variable {
            cbuffer: 0,
            variable: 0,
        },
        Sequence::Member {
            member: 0,
            hstruct: 1,
        },
        Sequence::Variable {
            cbuffer: 0,
            variable: 0,
        },
        Sequence::Member {
            member: 1,
            hstruct: 1,
        },
        Sequence::ImmediateConstruct {
            value: ValueType {
                class: 3,
                data: 1,
                cols: 4,
                rows: 1,
            },
            array: 0,
            arguments: 2,
        },
    ];
    let (effect, fn_body) = packed_effect(packed_struct_object(), seqs);
    let tree = effect
        .function_source(2, &fn_body, Dialect::Tree)
        .expect("tree writes");
    assert!(tree.text.contains("p.pos"), "{}", tree.text);
    assert!(tree.text.contains("p.inv"), "{}", tree.text);

    let d3d9 = effect
        .program_writer()
        .program_for_stage(2, Stage::Pixel, &States::defaults(&effect))
        .expect("d3d9 writes");
    assert!(d3d9.text.contains("float4 __packed0;"), "{}", d3d9.text);
    assert!(
        !d3d9.text.contains("float3 pos;") && !d3d9.text.contains("float inv;"),
        "{}",
        d3d9.text
    );
    assert!(d3d9.text.contains("float4 range;"), "{}", d3d9.text);
    assert!(
        d3d9.text.contains("p.__packed0.xyz") && d3d9.text.contains("p.__packed0.w"),
        "{}",
        d3d9.text
    );
}

#[test]
fn semantic_struct_with_packed_attr_stays_unpacked() {
    let st = struct_obj(
        "SemIn",
        vec![
            packed_var("vpos", 3, Some("SV_Position"), 0),
            packed_var("inv", 1, None, 3),
        ],
    );
    let seqs = vec![
        Sequence::Variable {
            cbuffer: 0,
            variable: 0,
        },
        Sequence::Member {
            member: 1,
            hstruct: 1,
        },
    ];
    let (effect, _) = packed_effect(st, seqs);
    let d3d9 = effect
        .program_writer()
        .program_for_stage(2, Stage::Pixel, &States::defaults(&effect))
        .expect("d3d9 writes");
    assert!(!d3d9.text.contains("__packed0"), "{}", d3d9.text);
    assert!(d3d9.text.contains("float inv;"), "{}", d3d9.text);
    assert!(d3d9.text.contains("p.inv"), "{}", d3d9.text);
}
