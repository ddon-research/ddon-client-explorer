//! Unit tests for Direct3D 9 shader-bridge pack-before-prune, constructor partial demand,
//! unbound vertex input defaults, and packed S16N/S16 joint decoding.

use super::shader_bridge::{
    HANDLE_ID_SHIFT, array_vec_var, block, fn_obj, head_zero, playout_elem, playout_obj,
    scalar_var, struct_obj, struct_var, var, vec_var,
};
use super::shader_bridge_lowering::{cbuffer_obj, render_program};
use ddon_schema::shader::{
    Attribute, BridgeRequest, Effect, Expression, FunctionBody, Sequence, Stage, Statement,
    ValueType, object_id,
};
use ddon_schema::shader_package::key::{RequestHead, States};
use rstest::rstest;

fn local_seq(variable: u16) -> Sequence {
    Sequence::Variable {
        cbuffer: 0,
        variable,
    }
}

fn expr(sequences: Vec<Sequence>) -> Expression {
    Expression { sequences }
}

#[test]
fn pack_before_prune_keeps_dead_bin_mate_on_vs_and_trims_on_ps() {
    let vs_out = struct_obj(
        "OUT",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            vec_var("a", 2, Some("TEXCOORD"), 0),
            vec_var("b", 2, Some("TEXCOORD"), 1),
            vec_var("dead", 4, Some("TEXCOORD"), 2),
        ],
    );
    let vs_fn = fn_obj(
        "VS_Pack",
        FunctionBody {
            arguments: 0,
            ret: struct_var("ret", 1),
            locals: vec![struct_var("O", 1)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(expr(vec![local_seq(
                0,
            )])))])),
        },
    );
    let ps_fn = fn_obj(
        "PS_Pack",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![struct_var("I", 1)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(expr(vec![
                local_seq(0),
                Sequence::Member {
                    member: 2,
                    hstruct: 1,
                },
            ])))])),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![None, Some(vs_out), Some(vs_fn), Some(ps_fn)],
        string_pool: Vec::new(),
        fill: 0,
    };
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
    assert!(
        vs_src
            .text
            .contains("__out.__tc0 = float4(__o.a.x, __o.a.y, __o.b.x, __o.b.y);"),
        "{}",
        vs_src.text
    );
    assert!(!vs_src.text.contains("__tc1"), "{}", vs_src.text);

    let ps_src = render_program(
        &effect,
        3,
        Stage::Pixel,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: None,
        }),
    );
    assert!(
        ps_src.text.contains("float4 __tc0 : TEXCOORD;"),
        "{}",
        ps_src.text
    );
    assert!(
        ps_src.text.contains("I.b = __in_I.__tc0.zw;"),
        "{}",
        ps_src.text
    );
    assert!(!ps_src.text.contains("I.a = "), "{}", ps_src.text);
    assert!(!ps_src.text.contains("I.dead = "), "{}", ps_src.text);
}

#[rstest]
#[case::w_only(0xa, true, false, true)]
#[case::xyz_only(0x0, false, true, false)]
fn construct_per_component_demand_prunes_unneeded_args(
    #[case] encode_targets: u32,
    #[case] clip_w: bool,
    #[case] expect_rgb: bool,
    #[case] expect_alpha: bool,
) {
    let ps_in = struct_obj(
        "PS_IN",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            vec_var("rgb", 3, Some("TEXCOORD"), 0),
            scalar_var("alpha", Some("TEXCOORD"), 1),
        ],
    );
    let decl_color = Statement::Declaration {
        variable: 1,
        initializer: Some(expr(vec![
            local_seq(0),
            Sequence::Member {
                member: 1,
                hstruct: 1,
            },
            local_seq(0),
            Sequence::Member {
                member: 2,
                hstruct: 1,
            },
            Sequence::Construct {
                arguments: 2,
                value: ValueType {
                    class: 3,
                    data: 1,
                    cols: 4,
                    rows: 1,
                },
            },
        ])),
    };
    let ret_expr = if clip_w {
        expr(vec![local_seq(1)])
    } else {
        expr(vec![
            local_seq(1),
            Sequence::Subscript {
                count: 3,
                components: [0, 1, 2, 0],
                cols: 4,
                rows: 1,
            },
            Sequence::Immediate {
                value: ValueType {
                    class: 2,
                    data: 1,
                    cols: 1,
                    rows: 1,
                },
                offset: 0,
            },
            Sequence::Construct {
                arguments: 2,
                value: ValueType {
                    class: 3,
                    data: 1,
                    cols: 4,
                    rows: 1,
                },
            },
        ])
    };
    let mut stmts = vec![decl_color];
    if clip_w {
        stmts.push(Statement::Expression(expr(vec![
            local_seq(1),
            Sequence::Subscript {
                count: 1,
                components: [3, 0, 0, 0],
                cols: 4,
                rows: 1,
            },
            Sequence::Intrinsic {
                arguments: 1,
                intrinsic: 14,
            },
        ])));
    }
    stmts.push(Statement::Return(Some(ret_expr)));

    let ps_fn = fn_obj(
        "PS_Construct",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![struct_var("I", 1), vec_var("color", 4, None, 0)],
            immediates: vec![0x3f80_0000],
            statement: Some(block(stmts)),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![None, Some(ps_in), Some(ps_fn)],
        string_pool: Vec::new(),
        fill: 0,
    };
    let states = States::defaults(&effect);
    let head = RequestHead {
        layouts: [0; 4],
        encode_targets,
    };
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
    assert_eq!(src.text.contains("I.rgb = "), expect_rgb, "{}", src.text);
    assert_eq!(
        src.text.contains("I.alpha = "),
        expect_alpha,
        "{}",
        src.text
    );
}

fn skin_defaults_effect() -> Effect {
    let layout_packed = playout_obj(
        "IA_Skin1wt",
        8,
        vec![
            playout_elem("Position", 5, 3, 0),
            playout_elem("Joint", 3, 1, 6),
        ],
    );
    let layout_u16 = playout_obj(
        "IA_SkinU16",
        8,
        vec![
            playout_elem("Position", 5, 3, 0),
            playout_elem("Joint", 4, 1, 6),
        ],
    );
    let vs_in = struct_obj(
        "VS_IN",
        vec![
            vec_var("position", 3, Some("POSITION"), 0),
            array_vec_var("joints", 1, 1, Some("JOINT"), 0),
            vec_var("vcolor3", 3, Some("VERTEXCOLOR"), 0),
            vec_var("vcolor4", 4, Some("VERTEXCOLOR"), 1),
            scalar_var("valpha", Some("VERTEXALPHA"), 0),
            vec_var("inst_col", 4, Some("INSTANCE_COLOR"), 0),
        ],
    );
    let vs_fn = fn_obj(
        "VS_InDefaults",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Position"), 0),
            locals: vec![struct_var("I", 3)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(expr(vec![
                local_seq(0),
                Sequence::Member {
                    member: 0,
                    hstruct: 3,
                },
            ])))])),
        },
    );
    Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(layout_packed),
            Some(layout_u16),
            Some(vs_in),
            Some(vs_fn),
        ],
        string_pool: Vec::new(),
        fill: 0,
    }
}

#[test]
fn unbound_instance_color_and_vertexcolor_defaults_and_packed_s16n_s16_joint() {
    let effect = skin_defaults_effect();
    let states = States::defaults(&effect);

    let handle_packed = (object_id(b"IA_Skin1wt") << HANDLE_ID_SHIFT) | 1;
    let src_packed = render_program(
        &effect,
        4,
        Stage::Vertex,
        &states,
        Some(&BridgeRequest {
            head: &RequestHead {
                layouts: [handle_packed, 0, 0, 0],
                encode_targets: 0,
            },
            paired_entry: None,
        }),
    );
    assert!(
        src_packed.text.contains("float4 __v0 : POSITION0;"),
        "{}",
        src_packed.text
    );
    assert!(!src_packed.text.contains("__v1"), "{}", src_packed.text);
    assert!(
        src_packed
            .text
            .contains("I.position = float3(__in.__v0.x, __in.__v0.y, __in.__v0.z);")
            || src_packed.text.contains("I.position = __in.__v0.xyz;"),
        "{}",
        src_packed.text
    );
    assert!(
        src_packed
            .text
            .contains("I.joints = floor(__in.__v0.w * 32768.0);"),
        "{}",
        src_packed.text
    );
    assert!(
        src_packed
            .text
            .contains("I.vcolor3 = float3(0.0, 0.0, 0.0);"),
        "{}",
        src_packed.text
    );
    assert!(
        src_packed
            .text
            .contains("I.vcolor4 = float4(0.0, 0.0, 0.0, 1.0);"),
        "{}",
        src_packed.text
    );
    assert!(
        src_packed.text.contains("I.valpha = 1.0;"),
        "{}",
        src_packed.text
    );
    assert!(
        src_packed
            .text
            .contains("I.inst_col = float4(1.0, 1.0, 1.0, 1.0);"),
        "{}",
        src_packed.text
    );
}

#[test]
fn u16_joint_does_not_merge_into_shortn_position() {
    let effect = skin_defaults_effect();
    let states = States::defaults(&effect);
    let handle_u16 = (object_id(b"IA_SkinU16") << HANDLE_ID_SHIFT) | 2;
    let src_u16 = render_program(
        &effect,
        4,
        Stage::Vertex,
        &states,
        Some(&BridgeRequest {
            head: &RequestHead {
                layouts: [handle_u16, 0, 0, 0],
                encode_targets: 0,
            },
            paired_entry: None,
        }),
    );
    assert!(
        src_u16.text.contains("float3 __v0 : POSITION0;"),
        "{}",
        src_u16.text
    );
    assert!(
        src_u16.text.contains("float __v1 : NORMAL0;"),
        "{}",
        src_u16.text
    );
    assert!(
        src_u16.text.contains("(__in.__v1.x + 32768.0)"),
        "{}",
        src_u16.text
    );
}

fn imm_int(offset: u16) -> Sequence {
    Sequence::Immediate {
        value: ValueType {
            class: 2,
            data: 4,
            cols: 1,
            rows: 1,
        },
        offset,
    }
}

fn make_array_construct_ps(arr_seqs: Vec<Sequence>) -> ddon_schema::shader::Object {
    let vec4_val = ValueType {
        class: 3,
        data: 1,
        cols: 4,
        rows: 1,
    };
    let mut init = arr_seqs;
    init.extend([
        imm_int(0),
        Sequence::Operator {
            arguments: 2,
            operator: 91,
        },
        local_seq(0),
        Sequence::Member {
            member: 1,
            hstruct: 3,
        },
        local_seq(0),
        Sequence::Member {
            member: 2,
            hstruct: 3,
        },
        Sequence::Construct {
            arguments: 3,
            value: vec4_val,
        },
    ]);
    fn_obj(
        "PS_Arr",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![struct_var("I", 3), vec_var("color", 4, None, 0)],
            immediates: vec![0],
            statement: Some(block(vec![
                Statement::Declaration {
                    variable: 1,
                    initializer: Some(expr(init)),
                },
                Statement::Expression(expr(vec![
                    local_seq(1),
                    Sequence::Subscript {
                        count: 1,
                        components: [3, 0, 0, 0],
                        cols: 4,
                        rows: 1,
                    },
                    Sequence::Intrinsic {
                        arguments: 1,
                        intrinsic: 14,
                    },
                ])),
            ])),
        },
    )
}

#[test]
fn cbuffer_and_nested_member_array_index_preserve_element_width_in_construct() {
    let cb = cbuffer_obj("CBTest", 1, vec![array_vec_var("cb_arr", 2, 4, None, 0)]);
    let nested_st = struct_obj("NEST", vec![array_vec_var("arr", 2, 4, None, 0)]);
    let ps_in = struct_obj(
        "CB_IN",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            scalar_var("a", Some("TEXCOORD"), 0),
            scalar_var("b", Some("TEXCOORD"), 1),
            struct_var("nested", 2),
        ],
    );
    let ps_cb = make_array_construct_ps(vec![Sequence::Variable {
        cbuffer: 1,
        variable: 0,
    }]);
    let ps_nested = make_array_construct_ps(vec![
        local_seq(0),
        Sequence::Member {
            member: 3,
            hstruct: 3,
        },
        Sequence::Member {
            member: 0,
            hstruct: 2,
        },
    ]);
    let effect = Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(cb),
            Some(nested_st),
            Some(ps_in),
            Some(ps_cb),
            Some(ps_nested),
        ],
        string_pool: Vec::new(),
        fill: 0,
    };
    let states = States::defaults(&effect);
    let head = head_zero();
    for entry in [4, 5] {
        let ps_src = render_program(
            &effect,
            entry,
            Stage::Pixel,
            &states,
            Some(&BridgeRequest {
                head: &head,
                paired_entry: None,
            }),
        );
        assert!(ps_src.text.contains("I.b = "), "{entry}: {}", ps_src.text);
        assert!(!ps_src.text.contains("I.a = "), "{entry}: {}", ps_src.text);
    }
}

fn for_break_body() -> Statement {
    let vec4_val = ValueType {
        class: 3,
        data: 1,
        cols: 4,
        rows: 1,
    };
    block(vec![
        Statement::If {
            attribute: Attribute::default(),
            condition: expr(vec![local_seq(0)]),
            then: Box::new(block(vec![Statement::Break])),
            otherwise: None,
        },
        Statement::Expression(expr(vec![
            local_seq(2),
            Sequence::Immediate {
                value: ValueType {
                    class: 2,
                    data: 1,
                    cols: 1,
                    rows: 1,
                },
                offset: 2,
            },
            Sequence::Construct {
                arguments: 1,
                value: vec4_val,
            },
            Sequence::Operator {
                arguments: 2,
                operator: 61,
            },
        ])),
    ])
}

fn for_break_effect() -> Effect {
    let body = for_break_body();
    let ps_fn = fn_obj(
        "PS_ForBreak",
        FunctionBody {
            arguments: 2,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![
                scalar_var("flag", Some("TEXCOORD"), 8),
                array_vec_var("texcoord", 4, 8, Some("TexCoord"), 0),
                vec_var("acc", 4, None, 0),
                var("i", 2, 4 | (1 << 4) | (1 << 8) | (1 << 20), None, 0),
            ],
            immediates: vec![0, 4, 1.0f32.to_bits()],
            statement: Some(block(vec![
                Statement::Declaration {
                    variable: 2,
                    initializer: Some(expr(vec![
                        local_seq(1),
                        imm_int(0),
                        Sequence::Operator {
                            arguments: 2,
                            operator: 91,
                        },
                    ])),
                },
                Statement::For {
                    attribute: Attribute::default(),
                    initializers: vec![Statement::Declaration {
                        variable: 3,
                        initializer: Some(expr(vec![imm_int(0)])),
                    }],
                    condition: Some(expr(vec![
                        local_seq(3),
                        imm_int(1),
                        Sequence::Operator {
                            arguments: 2,
                            operator: 60,
                        },
                    ])),
                    iterators: vec![Statement::Expression(expr(vec![
                        local_seq(3),
                        Sequence::Operator {
                            arguments: 1,
                            operator: 143,
                        },
                    ]))],
                    body: Box::new(body),
                },
                Statement::Return(Some(expr(vec![local_seq(2)]))),
            ])),
        },
    );
    Effect {
        shader_version: 0,
        objects: vec![None, Some(ps_fn)],
        string_pool: Vec::new(),
        fill: 0,
    }
}

#[test]
fn counted_for_with_break_falls_back_and_retains_preloop_array_elem() {
    let effect = for_break_effect();
    let states = States::defaults(&effect);
    let head = head_zero();
    let ps_src = render_program(
        &effect,
        1,
        Stage::Pixel,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: None,
        }),
    );
    assert!(
        ps_src.text.contains("float4 __tc_arr0[1] : TEXCOORD;"),
        "{}",
        ps_src.text
    );
}
