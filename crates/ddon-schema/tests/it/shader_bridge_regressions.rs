//! Regression tests for Direct3D 9 shader-bridge liveness, packing, globals, and inputs.

use super::shader_bridge::{
    array_vec_var, block, fn_obj, head_zero, scalar_var, struct_obj, struct_var, var, vec_var,
};
use ddon_schema::Text;
use ddon_schema::shader::{
    Attribute, BridgeRequest, ConstantBuffer, Effect, Expression, FunctionBody, Object, ObjectBody,
    Sequence, Stage, Statement, ValueType,
};
use ddon_schema::shader_package::key::{RequestHead, States};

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

fn imm_float(offset: u16) -> Sequence {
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

fn local_expr(var_idx: u16) -> Expression {
    Expression {
        sequences: vec![Sequence::Variable {
            cbuffer: 0,
            variable: var_idx,
        }],
    }
}

fn member_expr(var_idx: u16, member: u16, hstruct: u16) -> Expression {
    Expression {
        sequences: vec![
            Sequence::Variable {
                cbuffer: 0,
                variable: var_idx,
            },
            Sequence::Member { member, hstruct },
        ],
    }
}

fn assign_locals(dst: u16, src: u16) -> Statement {
    Statement::Expression(Expression {
        sequences: vec![
            Sequence::Variable {
                cbuffer: 0,
                variable: dst,
            },
            Sequence::Variable {
                cbuffer: 0,
                variable: src,
            },
            Sequence::Operator {
                arguments: 2,
                operator: 61,
            },
        ],
    })
}

#[test]
fn encode_targets_binds_temp_with_discard_and_widens_float3_return() {
    let ps_discard = fn_obj(
        "PS_Discard",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![vec_var("c", 4, Some("TEXCOORD"), 0)],
            immediates: Vec::new(),
            statement: Some(block(vec![
                Statement::Discard,
                Statement::Return(Some(local_expr(0))),
            ])),
        },
    );
    let ps_float3 = fn_obj(
        "PS_Float3",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 3, Some("SV_Target"), 0),
            locals: vec![vec_var("c", 3, Some("TEXCOORD"), 0)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(local_expr(0)))])),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![None, Some(ps_discard), Some(ps_float3)],
        string_pool: Vec::new(),
        fill: 0,
    };
    let states = States::defaults(&effect);
    let head = RequestHead {
        layouts: [0; 4],
        encode_targets: 5,
    };
    let bridge = BridgeRequest {
        head: &head,
        paired_entry: None,
    };
    let discard_src = effect
        .program_writer()
        .program_for_request(1, Stage::Pixel, &states, Some(&bridge))
        .expect("writes discard ps");
    assert!(
        discard_src.text.contains("float4 __c = __impl_PS_Discard("),
        "{}",
        discard_src.text
    );
    assert!(
        discard_src.text.contains("return __ddon_encode_05(__c);"),
        "{}",
        discard_src.text
    );
    assert!(
        !discard_src.text.contains("__ddon_encode_05(__impl_"),
        "{}",
        discard_src.text
    );

    let float3_src = effect
        .program_writer()
        .program_for_request(2, Stage::Pixel, &states, Some(&bridge))
        .expect("writes float3 ps");
    assert!(
        float3_src.text.contains("float4 PS_Float3("),
        "{}",
        float3_src.text
    );
    assert!(
        float3_src.text.contains("float3 __res = __impl_PS_Float3("),
        "{}",
        float3_src.text
    );
    assert!(
        float3_src.text.contains("float4 __c = float4(__res, 1.0);"),
        "{}",
        float3_src.text
    );
    assert!(
        float3_src.text.contains("return __ddon_encode_05(__c);"),
        "{}",
        float3_src.text
    );
}

fn radial_blur_ps_both() -> Object {
    fn_obj(
        "PS_RadialBoth",
        FunctionBody {
            arguments: 3,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![
                vec_var("position", 4, Some("SV_Position"), 0),
                scalar_var("occlusion", Some("OCCLUSION"), 0),
                array_vec_var("texcoord", 4, 8, Some("TexCoord"), 0),
            ],
            immediates: vec![0],
            statement: Some(block(vec![Statement::Return(Some(Expression {
                sequences: vec![
                    Sequence::Variable {
                        cbuffer: 0,
                        variable: 2,
                    },
                    imm_int(0),
                    Sequence::Operator {
                        arguments: 2,
                        operator: 91,
                    },
                    Sequence::Variable {
                        cbuffer: 0,
                        variable: 1,
                    },
                    Sequence::Operator {
                        arguments: 2,
                        operator: 43,
                    },
                ],
            }))])),
        },
    )
}

fn radial_blur_effect() -> Effect {
    let vs_out = struct_obj(
        "RADIAL_OUT",
        vec![
            vec_var("position", 4, Some("SV_Position"), 0),
            array_vec_var("texcoord", 4, 8, Some("TexCoord"), 0),
            scalar_var("occlusion", Some("OCCLUSION"), 0),
        ],
    );
    let vs_fn = fn_obj(
        "VS_Radial",
        FunctionBody {
            arguments: 0,
            ret: struct_var("ret", 1),
            locals: vec![struct_var("O", 1)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(local_expr(0)))])),
        },
    );
    let ps_no_occ = fn_obj(
        "PS_RadialNoOcc",
        FunctionBody {
            arguments: 2,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![
                vec_var("position", 4, Some("SV_Position"), 0),
                array_vec_var("texcoord", 4, 8, Some("TexCoord"), 0),
            ],
            immediates: vec![0],
            statement: Some(block(vec![Statement::Return(Some(Expression {
                sequences: vec![
                    Sequence::Variable {
                        cbuffer: 0,
                        variable: 1,
                    },
                    imm_int(0),
                    Sequence::Operator {
                        arguments: 2,
                        operator: 91,
                    },
                ],
            }))])),
        },
    );
    Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(vs_out),
            Some(vs_fn),
            Some(radial_blur_ps_both()),
            Some(ps_no_occ),
        ],
        string_pool: Vec::new(),
        fill: 0,
    }
}

#[test]
fn struct_vs_paired_with_bare_ps_matches_and_prunes_omitted_params() {
    let effect = radial_blur_effect();
    let states = States::defaults(&effect);
    let head = head_zero();
    let writer = effect.program_writer();

    let vs_both = writer
        .program_for_request(
            2,
            Stage::Vertex,
            &states,
            Some(&BridgeRequest {
                head: &head,
                paired_entry: Some(3),
            }),
        )
        .expect("vs_both");
    assert!(
        vs_both.text.contains("float4 __tc_arr0[1] : TEXCOORD;"),
        "{}",
        vs_both.text
    );
    assert!(
        vs_both.text.contains("float4 __tc1 : TEXCOORD1;"),
        "{}",
        vs_both.text
    );

    let ps_both = writer
        .program_for_request(
            3,
            Stage::Pixel,
            &states,
            Some(&BridgeRequest {
                head: &head,
                paired_entry: None,
            }),
        )
        .expect("ps_both");
    assert!(
        ps_both.text.contains("float4 __tc_arr0[1] : TEXCOORD;"),
        "{}",
        ps_both.text
    );
    assert!(
        ps_both.text.contains("float __tc1 : TEXCOORD1;"),
        "{}",
        ps_both.text
    );
    assert!(
        ps_both.text.contains("float4 texcoord[8] = (float4[8])0;"),
        "{}",
        ps_both.text
    );

    let vs_pruned = writer
        .program_for_request(
            2,
            Stage::Vertex,
            &states,
            Some(&BridgeRequest {
                head: &head,
                paired_entry: Some(4),
            }),
        )
        .expect("vs_pruned");
    assert!(
        vs_pruned.text.contains("float4 __tc_arr0[1] : TEXCOORD;"),
        "{}",
        vs_pruned.text
    );
    assert!(!vs_pruned.text.contains("__tc1"), "{}", vs_pruned.text);
}

fn while_loop_ps_fn() -> Object {
    let load_extra = Statement::Expression(Expression {
        sequences: vec![
            Sequence::Variable {
                cbuffer: 0,
                variable: 1,
            },
            Sequence::Variable {
                cbuffer: 0,
                variable: 0,
            },
            Sequence::Member {
                member: 1,
                hstruct: 1,
            },
            Sequence::Operator {
                arguments: 2,
                operator: 61,
            },
        ],
    });
    let write_indexed = Statement::Expression(Expression {
        sequences: vec![
            Sequence::Variable {
                cbuffer: 0,
                variable: 7,
            },
            Sequence::Variable {
                cbuffer: 0,
                variable: 0,
            },
            Sequence::Member {
                member: 2,
                hstruct: 1,
            },
            Sequence::Operator {
                arguments: 2,
                operator: 91,
            },
            imm_float(1),
            Sequence::Operator {
                arguments: 2,
                operator: 61,
            },
        ],
    });
    fn_obj(
        "PS_Loop",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![
                struct_var("I", 1),
                vec_var("a0", 4, None, 0),
                vec_var("a1", 4, None, 0),
                vec_var("a2", 4, None, 0),
                vec_var("a3", 4, None, 0),
                vec_var("a4", 4, None, 0),
                scalar_var("cond", None, 0),
                array_vec_var("arr", 4, 4, None, 0),
            ],
            immediates: vec![0, 0x3f80_0000],
            statement: Some(block(vec![
                Statement::While {
                    attribute: Attribute::default(),
                    condition: local_expr(6),
                    body: Box::new(block(vec![
                        load_extra,
                        assign_locals(2, 1),
                        assign_locals(3, 2),
                        assign_locals(4, 3),
                        assign_locals(5, 4),
                    ])),
                },
                write_indexed,
                Statement::Return(Some(local_expr(5))),
            ])),
        },
    )
}

fn while_loop_effect() -> Effect {
    let vs_out = struct_obj(
        "LOOP_OUT",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            vec_var("extra", 4, Some("TEXCOORD"), 0),
            scalar_var("idx", Some("TEXCOORD"), 1),
            vec_var("dead", 4, Some("TEXCOORD"), 2),
        ],
    );
    let vs_fn = fn_obj(
        "VS_Loop",
        FunctionBody {
            arguments: 0,
            ret: struct_var("ret", 1),
            locals: vec![struct_var("O", 1)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(local_expr(0)))])),
        },
    );
    Effect {
        shader_version: 0,
        objects: vec![None, Some(vs_out), Some(vs_fn), Some(while_loop_ps_fn())],
        string_pool: Vec::new(),
        fill: 0,
    }
}

#[test]
fn liveness_while_loop_converges_past_four_iterations_and_tracks_indexed_lhs() {
    let effect = while_loop_effect();
    let states = States::defaults(&effect);
    let head = head_zero();
    let writer = effect.program_writer();

    let ps_src = writer
        .program_for_request(
            3,
            Stage::Pixel,
            &states,
            Some(&BridgeRequest {
                head: &head,
                paired_entry: None,
            }),
        )
        .expect("ps writes");
    assert!(ps_src.text.contains("I.extra = "), "{}", ps_src.text);
    assert!(ps_src.text.contains("I.idx = "), "{}", ps_src.text);
    assert!(!ps_src.text.contains("I.dead = "), "{}", ps_src.text);

    let vs_src = writer
        .program_for_request(
            2,
            Stage::Vertex,
            &states,
            Some(&BridgeRequest {
                head: &head,
                paired_entry: Some(3),
            }),
        )
        .expect("vs writes");
    assert!(vs_src.text.contains("__o.extra"), "{}", vs_src.text);
    assert!(vs_src.text.contains("__o.idx"), "{}", vs_src.text);
    assert!(!vs_src.text.contains("__o.dead"), "{}", vs_src.text);
}

#[test]
fn packed_fscreen_half_pixel_offset_avoids_duplicate_global() {
    let mut half_pixel = vec_var("fScreenHalfPixelOffset", 2, None, 0);
    half_pixel.attr = 0x8000;
    half_pixel.offset = 4;
    let cbuffer = Object {
        name: Some(Text::from("CBScreen")),
        sname: None,
        kind: 0,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::ConstantBuffer(ConstantBuffer {
            id: 1,
            variables: vec![half_pixel],
            initial_values: Vec::new(),
        }),
    };
    let vs_fn = fn_obj(
        "VS_PackedHalf",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Position"), 0),
            locals: vec![vec_var("pos", 4, Some("POSITION"), 0)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(local_expr(0)))])),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![None, Some(cbuffer), Some(vs_fn)],
        string_pool: Vec::new(),
        fill: 0,
    };
    let states = States::defaults(&effect);
    let head = head_zero();
    let src = effect
        .program_writer()
        .program_for_request(
            2,
            Stage::Vertex,
            &states,
            Some(&BridgeRequest {
                head: &head,
                paired_entry: None,
            }),
        )
        .expect("writes");
    assert!(
        src.text.contains("float4 CBScreen__packed1;"),
        "{}",
        src.text
    );
    assert!(
        !src.text.contains("float2 fScreenHalfPixelOffset;"),
        "{}",
        src.text
    );
    assert!(
        src.text
            .contains("__pos.x -= CBScreen__packed1.x * __pos.w;"),
        "{}",
        src.text
    );
    assert!(
        src.text
            .contains("__pos.y += CBScreen__packed1.y * __pos.w;"),
        "{}",
        src.text
    );
}

fn nested_struct_effect() -> Effect {
    let inner = struct_obj(
        "INNER",
        vec![vec_var("a", 2, None, 0), scalar_var("b", None, 0)],
    );
    let int2_var = var(
        "iv",
        3,
        4 | (2 << 4) | (1 << 8) | (1 << 20),
        Some("TEXCOORD"),
        0,
    );
    let vs_out = struct_obj(
        "NESTED_OUT",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            int2_var,
            struct_var("sub", 1),
        ],
    );
    let vs_fn = fn_obj(
        "VS_Nested",
        FunctionBody {
            arguments: 0,
            ret: struct_var("ret", 2),
            locals: vec![struct_var("O", 2)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(local_expr(0)))])),
        },
    );
    let ps_fn = fn_obj(
        "PS_Nested",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![struct_var("I", 2)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(Expression {
                sequences: vec![
                    Sequence::Variable {
                        cbuffer: 0,
                        variable: 0,
                    },
                    Sequence::Member {
                        member: 1,
                        hstruct: 2,
                    },
                    Sequence::Variable {
                        cbuffer: 0,
                        variable: 0,
                    },
                    Sequence::Member {
                        member: 2,
                        hstruct: 2,
                    },
                    Sequence::Member {
                        member: 0,
                        hstruct: 1,
                    },
                    Sequence::Operator {
                        arguments: 2,
                        operator: 43,
                    },
                ],
            }))])),
        },
    );
    Effect {
        shader_version: 0,
        objects: vec![None, Some(inner), Some(vs_out), Some(vs_fn), Some(ps_fn)],
        string_pool: Vec::new(),
        fill: 0,
    }
}

#[test]
fn nested_struct_interpolator_flattens_and_packs_with_int2() {
    let effect = nested_struct_effect();
    let states = States::defaults(&effect);
    let head = head_zero();
    let writer = effect.program_writer();

    let vs_src = writer
        .program_for_request(
            3,
            Stage::Vertex,
            &states,
            Some(&BridgeRequest {
                head: &head,
                paired_entry: Some(4),
            }),
        )
        .expect("vs writes");
    assert!(
        vs_src
            .text
            .contains("float4((float)__o.iv.x, (float)__o.iv.y, __o.sub.a.x, __o.sub.a.y)"),
        "{}",
        vs_src.text
    );
    assert!(
        vs_src.text.contains("float4 __tc1 : TEXCOORD1;"),
        "{}",
        vs_src.text
    );
    assert!(
        vs_src
            .text
            .contains("__out.__tc1 = float4(__o.sub.b, 0.0, 0.0, 0.0);"),
        "{}",
        vs_src.text
    );
    assert!(!vs_src.text.contains("__o.sub;"), "{}", vs_src.text);

    let ps_src = writer
        .program_for_request(
            4,
            Stage::Pixel,
            &states,
            Some(&BridgeRequest {
                head: &head,
                paired_entry: None,
            }),
        )
        .expect("ps writes");
    assert!(
        ps_src.text.contains("I.iv = (int2)__in_I.__tc0.xy;"),
        "{}",
        ps_src.text
    );
    assert!(
        ps_src.text.contains("I.sub.a = __in_I.__tc0.zw;"),
        "{}",
        ps_src.text
    );
    assert!(
        ps_src.text.contains("I.sub.b = __in_I.__tc1;"),
        "{}",
        ps_src.text
    );
}

#[test]
fn solo_int2_interpolator_preserves_vector_width() {
    let solo_out = struct_obj(
        "SOLO_INT2",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            var(
                "iv",
                3,
                4 | (2 << 4) | (1 << 8) | (1 << 20),
                Some("TEXCOORD"),
                0,
            ),
        ],
    );
    let solo_vs = fn_obj(
        "VS_Solo",
        FunctionBody {
            arguments: 0,
            ret: struct_var("ret", 1),
            locals: vec![struct_var("O", 1)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(local_expr(0)))])),
        },
    );
    let solo_ps = fn_obj(
        "PS_Solo",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![struct_var("I", 1)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(member_expr(0, 1, 1)))])),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![None, Some(solo_out), Some(solo_vs), Some(solo_ps)],
        string_pool: Vec::new(),
        fill: 0,
    };
    let states = States::defaults(&effect);
    let head = head_zero();
    let writer = effect.program_writer();

    let vs_src = writer
        .program_for_request(
            2,
            Stage::Vertex,
            &states,
            Some(&BridgeRequest {
                head: &head,
                paired_entry: Some(3),
            }),
        )
        .expect("solo vs");
    assert!(
        vs_src
            .text
            .contains("__out.__tc0 = float4((float2)__o.iv, 0.0, 0.0);"),
        "{}",
        vs_src.text
    );

    let ps_src = writer
        .program_for_request(
            3,
            Stage::Pixel,
            &states,
            Some(&BridgeRequest {
                head: &head,
                paired_entry: None,
            }),
        )
        .expect("solo ps");
    assert!(
        ps_src.text.contains("I.iv = (int2)__in_I.__tc0;"),
        "{}",
        ps_src.text
    );
}
