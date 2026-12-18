//! Unit tests for switch-arm backward liveness, integer packed cbuffer slot declarations,
//! and paired VS-output filtering of PS struct interpolators.

use super::shader_bridge::{
    block, fn_obj, head_zero, scalar_var, struct_obj, struct_var, var, vec_var,
};
use super::shader_bridge_lowering::{cbuffer_obj, render_program};
use ddon_schema::shader::{
    Attribute, BridgeRequest, Effect, Expression, FunctionBody, Object, Sequence, Stage, Statement,
    ValueType, Variable,
};
use ddon_schema::shader_package::key::{RequestHead, States};
use rstest::rstest;

const PACKED: u32 = 0x8000;

fn expr(sequences: Vec<Sequence>) -> Expression {
    Expression { sequences }
}

fn local(variable: u16) -> Sequence {
    Sequence::Variable {
        cbuffer: 0,
        variable,
    }
}

fn assign_op() -> Sequence {
    Sequence::Operator {
        arguments: 2,
        operator: 61,
    }
}

fn sub_1(comp: u8) -> Sequence {
    Sequence::Subscript {
        count: 1,
        components: [comp, 0, 0, 0],
        cols: 4,
        rows: 1,
    }
}

fn member(local_var: u16, member_idx: u16, hstruct: u16) -> Vec<Sequence> {
    vec![
        local(local_var),
        Sequence::Member {
            member: member_idx,
            hstruct,
        },
    ]
}

fn float_imm(offset: u16) -> Sequence {
    Sequence::Immediate {
        value: ValueType {
            class: 2,
            data: 1,
            cols: 1,
            rows: 1,
        },
        offset,
    }
}

fn vec4_val() -> ValueType {
    ValueType {
        class: 3,
        data: 1,
        cols: 4,
        rows: 1,
    }
}

fn lit_vec4(x: Sequence, y: Sequence, z: Sequence, w: Sequence) -> Vec<Sequence> {
    vec![
        x,
        y,
        z,
        w,
        Sequence::Construct {
            arguments: 4,
            value: vec4_val(),
        },
    ]
}

fn assign_expr(mut lhs: Vec<Sequence>, rhs: Vec<Sequence>) -> Statement {
    lhs.extend(rhs);
    lhs.push(assign_op());
    Statement::Expression(expr(lhs))
}

fn passthrough_vs(name: &str, ret_slot: u32) -> Object {
    fn_obj(
        name,
        FunctionBody {
            arguments: 0,
            ret: struct_var("ret", ret_slot),
            locals: vec![struct_var("O", ret_slot)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(expr(vec![local(0)])))])),
        },
    )
}

fn packed_var(name: &str, ctype: u8, dtype: u32, cols: u32, offset: u16) -> Variable {
    let mut v = var(
        name,
        ctype,
        dtype | (cols << 4) | (1 << 8) | (1 << 20),
        None,
        0,
    );
    v.attr = PACKED;
    v.offset = offset;
    v
}

fn switch_break_effect() -> Effect {
    let out_struct = struct_obj(
        "OUT",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            scalar_var("a", Some("TEXCOORD"), 0),
            scalar_var("b", Some("TEXCOORD"), 1),
            scalar_var("c", Some("TEXCOORD"), 2),
        ],
    );
    let vs_fn = passthrough_vs("VS_Switch", 1);
    let mode_var = var(
        "mode",
        2,
        4 | (1 << 4) | (1 << 8) | (1 << 20),
        Some("TEXCOORD"),
        3,
    );
    let mut init_seqs = member(0, 3, 1);
    init_seqs.extend([
        float_imm(0),
        float_imm(0),
        float_imm(0),
        Sequence::Construct {
            arguments: 4,
            value: vec4_val(),
        },
    ]);
    let sw = Statement::Switch {
        attribute: Attribute::default(),
        selector: expr(vec![local(1)]),
        body: Box::new(block(vec![
            Statement::Case(Some(1)),
            assign_expr(vec![local(2), sub_1(0)], member(0, 1, 1)),
            Statement::Break,
            Statement::Case(Some(2)),
            assign_expr(vec![local(2), sub_1(1)], member(0, 2, 1)),
            Statement::Break,
            Statement::Case(Some(3)),
            assign_expr(
                vec![local(2)],
                lit_vec4(float_imm(0), float_imm(0), float_imm(0), float_imm(1)),
            ),
            Statement::Break,
            Statement::Case(None),
            assign_expr(vec![local(2), sub_1(3)], vec![float_imm(1)]),
            Statement::Break,
        ])),
    };
    let ps_fn = fn_obj(
        "PS_Switch",
        FunctionBody {
            arguments: 2,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![struct_var("I", 1), mode_var, vec_var("pixel", 4, None, 0)],
            immediates: vec![0.0f32.to_bits(), 1.0f32.to_bits()],
            statement: Some(block(vec![
                Statement::Declaration {
                    variable: 2,
                    initializer: Some(expr(init_seqs)),
                },
                sw,
                Statement::Return(Some(expr(vec![local(2)]))),
            ])),
        },
    );
    Effect {
        shader_version: 0,
        objects: vec![None, Some(out_struct), Some(vs_fn), Some(ps_fn)],
        string_pool: Vec::new(),
        fill: 0,
    }
}

#[test]
fn backward_switch_joins_break_arms_without_killing_preceding_cases() {
    let effect = switch_break_effect();
    let states = States::defaults(&effect);
    let head = head_zero();
    let vs_src = render_program(
        &effect,
        2,
        Stage::Vertex,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: Some(3),
        }),
    );
    assert!(vs_src.text.contains("__o.a"), "{}", vs_src.text);
    assert!(vs_src.text.contains("__o.b"), "{}", vs_src.text);
    assert!(vs_src.text.contains("__o.c"), "{}", vs_src.text);
}

fn decl_expr(variable: u16, sequences: Vec<Sequence>) -> Statement {
    Statement::Declaration {
        variable,
        initializer: Some(expr(sequences)),
    }
}

fn switch_fallthrough_effect() -> Effect {
    let out_struct = struct_obj(
        "OUT",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            scalar_var("a", Some("TEXCOORD"), 0),
            scalar_var("b", Some("TEXCOORD"), 1),
        ],
    );
    let mode_var = var(
        "mode",
        2,
        4 | (1 << 4) | (1 << 8) | (1 << 20),
        Some("TEXCOORD"),
        2,
    );
    let mut case4_rhs = vec![float_imm(0)];
    case4_rhs.extend(member(0, 2, 1));
    case4_rhs.extend([
        float_imm(0),
        float_imm(1),
        Sequence::Construct {
            arguments: 4,
            value: vec4_val(),
        },
    ]);
    let zero4 = lit_vec4(float_imm(0), float_imm(0), float_imm(0), float_imm(0));
    let lit0001 = lit_vec4(float_imm(0), float_imm(0), float_imm(0), float_imm(1));
    let sw = Statement::Switch {
        attribute: Attribute::default(),
        selector: expr(vec![local(1)]),
        body: Box::new(block(vec![
            Statement::Case(Some(1)),
            assign_expr(vec![local(2)], member(0, 1, 1)),
            Statement::Case(Some(2)),
            assign_expr(
                vec![local(3)],
                lit_vec4(local(2), float_imm(0), float_imm(0), float_imm(1)),
            ),
            Statement::Break,
            Statement::Case(Some(3)),
            Statement::Case(Some(4)),
            assign_expr(vec![local(3)], case4_rhs),
            Statement::Break,
            Statement::Case(None),
            assign_expr(vec![local(3)], lit0001),
            Statement::Break,
        ])),
    };
    let ps_fn = fn_obj(
        "PS_Fall",
        FunctionBody {
            arguments: 2,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![
                struct_var("I", 1),
                mode_var,
                scalar_var("tmp", None, 0),
                vec_var("pixel", 4, None, 0),
            ],
            immediates: vec![0.0f32.to_bits(), 1.0f32.to_bits()],
            statement: Some(block(vec![
                decl_expr(2, vec![float_imm(0)]),
                decl_expr(3, zero4),
                sw,
                Statement::Return(Some(expr(vec![local(3)]))),
            ])),
        },
    );
    Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(out_struct),
            Some(passthrough_vs("VS_Fall", 1)),
            Some(ps_fn),
        ],
        string_pool: Vec::new(),
        fill: 0,
    }
}

#[test]
fn backward_switch_propagates_fallthrough_and_grouped_label_demands() {
    let effect = switch_fallthrough_effect();
    let states = States::defaults(&effect);
    let head = head_zero();
    let vs_src = render_program(
        &effect,
        2,
        Stage::Vertex,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: Some(3),
        }),
    );
    assert!(vs_src.text.contains("__o.a"), "{}", vs_src.text);
    assert!(vs_src.text.contains("__o.b"), "{}", vs_src.text);
}

#[rstest]
#[case::all_int(&[4, 4, 4], "int4 CBFlags__packed0;")]
#[case::all_uint(&[5, 5], "uint4 CBFlags__packed0;")]
#[case::mixed_int_float(&[4, 1], "float4 CBFlags__packed0;")]
#[case::mixed_int_uint(&[4, 5], "float4 CBFlags__packed0;")]
#[case::mixed_int_bool(&[4, 3], "float4 CBFlags__packed0;")]
#[case::all_float(&[1, 1], "float4 CBFlags__packed0;")]
fn packed_cbuffer_slot_uses_integer_vector_when_homogeneous(
    #[case] dtypes: &[u32],
    #[case] expected_decl: &str,
) {
    let vars: Vec<Variable> = dtypes
        .iter()
        .enumerate()
        .map(|(i, &dt)| packed_var(&format!("flag{i}"), 2, dt, 1, u16::try_from(i).unwrap_or(0)))
        .collect();
    let cb = cbuffer_obj("CBFlags", 0x1234, vars);
    let ps_fn = fn_obj(
        "PS_Flags",
        FunctionBody {
            arguments: 0,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: Vec::new(),
            immediates: vec![0.0f32.to_bits(), 1.0f32.to_bits()],
            statement: Some(block(vec![Statement::Return(Some(expr(lit_vec4(
                Sequence::Variable {
                    cbuffer: 1,
                    variable: 0,
                },
                float_imm(0),
                float_imm(0),
                float_imm(1),
            ))))])),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![None, Some(cb), Some(ps_fn)],
        string_pool: Vec::new(),
        fill: 0,
    };
    let states = States::defaults(&effect);
    let head = head_zero();
    let src = render_program(
        &effect,
        2,
        Stage::Pixel,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: None,
        }),
    );
    assert!(src.text.contains(expected_decl), "{}", src.text);
}

fn paired_vs_ps_effect() -> Effect {
    let vs_out = struct_obj(
        "VS_OUT",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            vec_var("uv_primary", 2, Some("UV_Primary"), 0),
        ],
    );
    let dd_out = struct_obj(
        "DD_OUT",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            vec_var("uv_primary", 2, Some("UV_Primary"), 0),
            vec_var("lposition", 3, Some("LocalPosition"), 0),
        ],
    );
    let vs_fn = passthrough_vs("VS_Mat", 1);
    let mut ret_seqs = Vec::new();
    ret_seqs.extend(member(0, 1, 2));
    ret_seqs.push(sub_1(0));
    ret_seqs.extend(member(0, 1, 2));
    ret_seqs.push(sub_1(1));
    ret_seqs.extend(member(0, 2, 2));
    ret_seqs.extend([
        sub_1(0),
        float_imm(0),
        Sequence::Construct {
            arguments: 4,
            value: vec4_val(),
        },
    ]);
    let ps_fn = fn_obj(
        "PS_Mat",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![struct_var("I", 2)],
            immediates: vec![1.0f32.to_bits()],
            statement: Some(block(vec![Statement::Return(Some(expr(ret_seqs)))])),
        },
    );
    Effect {
        shader_version: 0,
        objects: vec![None, Some(vs_out), Some(dd_out), Some(vs_fn), Some(ps_fn)],
        string_pool: Vec::new(),
        fill: 0,
    }
}

#[test]
fn ps_struct_interpolators_filter_fields_absent_from_paired_vs() {
    let effect = paired_vs_ps_effect();
    let states = States::defaults(&effect);
    let head = head_zero();

    let paired_ps = render_program(
        &effect,
        4,
        Stage::Pixel,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: Some(3),
        }),
    );
    assert!(
        paired_ps.text.contains("float2 __tc0 : TEXCOORD;"),
        "{}",
        paired_ps.text
    );
    assert!(!paired_ps.text.contains("__tc1"), "{}", paired_ps.text);
    assert!(
        paired_ps.text.contains("I.uv_primary = __in_I.__tc0;"),
        "{}",
        paired_ps.text
    );
    assert!(
        !paired_ps.text.contains("I.lposition = "),
        "{}",
        paired_ps.text
    );

    let standalone_ps = render_program(
        &effect,
        4,
        Stage::Pixel,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: None,
        }),
    );
    assert!(
        standalone_ps.text.contains("I.lposition = __in_I.__tc0;"),
        "{}",
        standalone_ps.text
    );
    assert!(
        standalone_ps.text.contains("I.uv_primary = __in_I.__tc1;"),
        "{}",
        standalone_ps.text
    );
}

fn int_imm(val: i32) -> Sequence {
    Sequence::Immediate {
        value: ValueType {
            class: 2,
            data: 4,
            cols: 1,
            rows: 1,
        },
        offset: u16::try_from(val).unwrap_or(0),
    }
}

fn gt_op() -> Sequence {
    Sequence::Operator {
        arguments: 2,
        operator: 62,
    }
}

fn sw_ret_ps_obj() -> Object {
    fn_obj(
        "PS_SwRet",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![struct_var("I", 1)],
            immediates: vec![0.0f32.to_bits(), 1.0f32.to_bits()],
            statement: Some(block(vec![Statement::Switch {
                attribute: Attribute::default(),
                selector: expr(member(0, 1, 1)),
                body: Box::new(block(vec![
                    Statement::Case(Some(1)),
                    Statement::Return(Some(expr(lit_vec4(
                        float_imm(1),
                        float_imm(0),
                        float_imm(0),
                        float_imm(1),
                    )))),
                    Statement::Case(None),
                    Statement::Return(Some(expr(lit_vec4(
                        float_imm(0),
                        float_imm(1),
                        float_imm(0),
                        float_imm(1),
                    )))),
                ])),
            }])),
        },
    )
}

fn sw_same_ps_obj() -> Object {
    fn_obj(
        "PS_SwSame",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![struct_var("I", 1), vec_var("x", 4, None, 0)],
            immediates: Vec::new(),
            statement: Some(block(vec![
                decl_expr(1, member(0, 2, 1)),
                Statement::Switch {
                    attribute: Attribute::default(),
                    selector: expr(member(0, 1, 1)),
                    body: Box::new(block(vec![
                        Statement::Case(Some(1)),
                        Statement::Return(Some(expr(vec![local(1)]))),
                        Statement::Case(None),
                        Statement::Break,
                    ])),
                },
                Statement::Return(Some(expr(vec![local(1)]))),
            ])),
        },
    )
}

fn cond_ret_ps_obj() -> Object {
    fn_obj(
        "PS_CondRet",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![struct_var("I", 1), vec_var("x", 4, None, 0)],
            immediates: vec![0.0f32.to_bits(), 1.0f32.to_bits()],
            statement: Some(block(vec![
                decl_expr(1, member(0, 2, 1)),
                Statement::Switch {
                    attribute: Attribute::default(),
                    selector: expr(member(0, 1, 1)),
                    body: Box::new(block(vec![
                        Statement::Case(Some(1)),
                        Statement::If {
                            attribute: Attribute::default(),
                            condition: expr(vec![
                                member(0, 3, 1)[0],
                                member(0, 3, 1)[1],
                                int_imm(0),
                                gt_op(),
                            ]),
                            then: Box::new(Statement::Return(Some(expr(lit_vec4(
                                float_imm(1),
                                float_imm(0),
                                float_imm(0),
                                float_imm(1),
                            ))))),
                            otherwise: None,
                        },
                        Statement::Break,
                        Statement::Case(None),
                        Statement::Break,
                    ])),
                },
                Statement::Return(Some(expr(vec![local(1)]))),
            ])),
        },
    )
}

fn sw_ret_effect() -> Effect {
    let out_struct = struct_obj(
        "SW_RET_IO",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            var(
                "mode",
                2,
                4 | (1 << 4) | (1 << 8) | (1 << 20),
                Some("TEXCOORD"),
                0,
            ),
            vec_var("a", 4, Some("TEXCOORD"), 1),
            scalar_var("cond", Some("TEXCOORD"), 2),
        ],
    );
    Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(out_struct),
            Some(passthrough_vs("VS_SwRet", 1)),
            Some(sw_ret_ps_obj()),
            Some(sw_same_ps_obj()),
            Some(cond_ret_ps_obj()),
        ],
        string_pool: Vec::new(),
        fill: 0,
    }
}

#[test]
fn backward_switch_and_if_keep_selector_and_condition_live_on_return() {
    let effect = sw_ret_effect();
    let states = States::defaults(&effect);
    let head = head_zero();

    // PS_SwRet: literal returns in switch arms keep selector `mode` live.
    let vs_sw_ret = render_program(
        &effect,
        2,
        Stage::Vertex,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: Some(3),
        }),
    );
    assert!(vs_sw_ret.text.contains("__o.mode"), "{}", vs_sw_ret.text);
    // Dead PS return (encode_targets = 0xa) must NOT force `mode` live on literal returns.
    let dead_head = RequestHead {
        layouts: [0; 4],
        encode_targets: 0xa,
    };
    let vs_sw_ret_dead = render_program(
        &effect,
        2,
        Stage::Vertex,
        &states,
        Some(&BridgeRequest {
            head: &dead_head,
            paired_entry: Some(3),
        }),
    );
    assert!(
        !vs_sw_ret_dead.text.contains("__o.mode"),
        "{}",
        vs_sw_ret_dead.text
    );
    // PS_SwSame: returning same local `x` keeps both `mode` and `a` live.
    let vs_sw_same = render_program(
        &effect,
        2,
        Stage::Vertex,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: Some(4),
        }),
    );
    assert!(vs_sw_same.text.contains("__o.mode"), "{}", vs_sw_same.text);
    assert!(vs_sw_same.text.contains("__o.a"), "{}", vs_sw_same.text);
    // PS_CondRet: `if (I.cond > 0) return ...;` inside switch arm keeps `mode`, `cond`, and `a` live.
    let vs_cond_ret = render_program(
        &effect,
        2,
        Stage::Vertex,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: Some(5),
        }),
    );
    assert!(
        vs_cond_ret.text.contains("__o.mode"),
        "{}",
        vs_cond_ret.text
    );
    assert!(
        vs_cond_ret.text.contains("__o.cond"),
        "{}",
        vs_cond_ret.text
    );
    assert!(vs_cond_ret.text.contains("__o.a"), "{}", vs_cond_ret.text);
}

#[test]
fn ps_struct_interpolators_align_to_paired_vs_bin_lanes() {
    let vs_out = struct_obj(
        "VS_OUT",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            vec_var("extra", 3, Some("Extra"), 0),
            scalar_var("val", Some("Val"), 0),
        ],
    );
    let ps_in = struct_obj(
        "PS_IN",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            scalar_var("val", Some("Val"), 0),
            vec_var("ps_only", 3, Some("PSOnly"), 0),
        ],
    );
    let mut ret_seqs = Vec::new();
    ret_seqs.extend(member(0, 1, 2));
    ret_seqs.extend(member(0, 2, 2));
    ret_seqs.push(Sequence::Construct {
        arguments: 2,
        value: vec4_val(),
    });
    let ps_fn = fn_obj(
        "PS_LaneAlign",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![struct_var("I", 2)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(expr(ret_seqs)))])),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(vs_out),
            Some(ps_in),
            Some(passthrough_vs("VS_LaneAlign", 1)),
            Some(ps_fn),
        ],
        string_pool: Vec::new(),
        fill: 0,
    };
    let states = States::defaults(&effect);
    let head = head_zero();

    let vs_src = render_program(
        &effect,
        3,
        Stage::Vertex,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: Some(4),
        }),
    );
    assert!(
        vs_src
            .text
            .contains("__out.__tc0 = float4(__o.extra.x, __o.extra.y, __o.extra.z, __o.val);"),
        "{}",
        vs_src.text
    );

    let ps_src = render_program(
        &effect,
        4,
        Stage::Pixel,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: Some(3),
        }),
    );
    assert!(
        ps_src.text.contains("float4 __tc0 : TEXCOORD;"),
        "{}",
        ps_src.text
    );
    assert!(
        ps_src.text.contains("I.val = __in_I.__tc0.w;"),
        "{}",
        ps_src.text
    );
    assert!(!ps_src.text.contains("I.ps_only = "), "{}", ps_src.text);
}
