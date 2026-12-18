//! Unit tests for Direct3D 9 shader-bridge depth24 bias, dead PS return pruning,
//! and array interpolator live-prefix compaction.

use super::shader_bridge::{
    array_vec_var, block, fn_obj, head_zero, scalar_var, struct_obj, struct_var, var, vec_var,
};
use super::shader_bridge_lowering::{cbuffer_obj, render_program};
use ddon_schema::shader::{
    Attribute, BridgeRequest, Effect, Expression, FunctionBody, Sequence, Stage, Statement,
    ValueType,
};
use ddon_schema::shader_package::key::{RequestHead, States};
use rstest::rstest;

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

fn local_seq(variable: u16) -> Sequence {
    Sequence::Variable {
        cbuffer: 0,
        variable,
    }
}

fn expr(sequences: Vec<Sequence>) -> Expression {
    Expression { sequences }
}

fn depth24_ps_fns() -> (ddon_schema::shader::Object, ddon_schema::shader::Object) {
    let ps_no_clip = fn_obj(
        "PS_NoClip",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![struct_var("I", 3)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(expr(vec![
                local_seq(0),
                Sequence::Member {
                    member: 1,
                    hstruct: 3,
                },
            ])))])),
        },
    );
    let ps_with_clip = fn_obj(
        "PS_WithClip",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![struct_var("I", 3)],
            immediates: Vec::new(),
            statement: Some(block(vec![
                Statement::Expression(expr(vec![
                    local_seq(0),
                    Sequence::Member {
                        member: 2,
                        hstruct: 3,
                    },
                    Sequence::Intrinsic {
                        arguments: 1,
                        intrinsic: 14,
                    },
                ])),
                Statement::Return(Some(expr(vec![
                    local_seq(0),
                    Sequence::Member {
                        member: 1,
                        hstruct: 3,
                    },
                ]))),
            ])),
        },
    );
    (ps_no_clip, ps_with_clip)
}

fn depth24_effect() -> Effect {
    let mut f_depth_bias = scalar_var("fDepthBias", None, 0);
    f_depth_bias.attr = 0x8000;
    f_depth_bias.offset = 2;
    let cb_rop = cbuffer_obj("CBROPTest", 1, vec![f_depth_bias]);
    let cb_screen = cbuffer_obj(
        "CBScreen",
        2,
        vec![vec_var("fScreenHalfPixelOffset", 2, None, 0)],
    );
    let vs_out = struct_obj(
        "VS_OUT",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            vec_var("wnormal", 4, Some("NORMAL"), 0),
            scalar_var("alpha", Some("TEXCOORD"), 0),
        ],
    );
    let vs_fn = fn_obj(
        "VS_Depth",
        FunctionBody {
            arguments: 0,
            ret: struct_var("ret", 3),
            locals: vec![struct_var("O", 3)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(expr(vec![local_seq(
                0,
            )])))])),
        },
    );
    let (ps_no_clip, ps_with_clip) = depth24_ps_fns();
    let ps_nonstruct = fn_obj(
        "VS_NonStruct",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Position"), 0),
            locals: vec![vec_var("pos", 4, Some("POSITION"), 0)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(expr(vec![local_seq(
                0,
            )])))])),
        },
    );
    Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(cb_rop),
            Some(cb_screen),
            Some(vs_out),
            Some(vs_fn),
            Some(ps_no_clip),
            Some(ps_with_clip),
            Some(ps_nonstruct),
        ],
        string_pool: Vec::new(),
        fill: 0,
    }
}

#[test]
fn depth24_emits_bias_between_color0_and_half_pixel_and_prunes_dead_ps_return() {
    let effect = depth24_effect();
    let states = States::defaults(&effect);
    let head = RequestHead {
        layouts: [0; 4],
        encode_targets: 0xa,
    };

    // Dead PS return drops wnormal/alpha on both PS and VS; VS keeps SVPOS_ZW -> bias -> half-pixel.
    let vs_dead = render_program(
        &effect,
        4,
        Stage::Vertex,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: Some(5),
        }),
    );
    assert!(!vs_dead.text.contains("__tc"), "{}", vs_dead.text);
    let c0_pos = vs_dead
        .text
        .find("__out.__svpos_zw = __out.__pos.zw;")
        .expect("svpos_zw");
    let bias_pos = vs_dead
        .text
        .find("__out.__pos.z += CBROPTest__packed0.z;")
        .expect("depth bias");
    let hp_pos = vs_dead
        .text
        .find("__out.__pos.x -= fScreenHalfPixelOffset.x * __out.__pos.w;")
        .expect("half pixel");
    assert!(c0_pos < bias_pos && bias_pos < hp_pos, "{}", vs_dead.text);
    assert!(
        !vs_dead
            .text
            .contains("CBROPTest__packed0.z * __out.__pos.w"),
        "{}",
        vs_dead.text
    );

    let ps_dead = render_program(
        &effect,
        5,
        Stage::Pixel,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: None,
        }),
    );
    assert!(!ps_dead.text.contains("__tc"), "{}", ps_dead.text);

    // PS with clip keeps `alpha` live while dropping `wnormal`.
    let vs_clip = render_program(
        &effect,
        4,
        Stage::Vertex,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: Some(6),
        }),
    );
    assert!(vs_clip.text.contains("__o.alpha"), "{}", vs_clip.text);
    assert!(!vs_clip.text.contains("__o.wnormal"), "{}", vs_clip.text);

    // Non-struct VS also emits svpos_zw -> depth_bias -> half-pixel.
    let vs_ns = render_program(
        &effect,
        7,
        Stage::Vertex,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: None,
        }),
    );
    let ns_c0 = vs_ns
        .text
        .find("__out.__svpos_zw = __out.__pos.zw;")
        .expect("ns svpos_zw");
    let ns_bias = vs_ns
        .text
        .find("__out.__pos.z += CBROPTest__packed0.z;")
        .expect("ns bias");
    let ns_hp = vs_ns
        .text
        .find("__out.__pos.x -= fScreenHalfPixelOffset.x * __out.__pos.w;")
        .expect("ns half pixel");
    assert!(ns_c0 < ns_bias && ns_bias < ns_hp, "{}", vs_ns.text);
}

#[rstest]
#[case::mrt_zero_rt1(0x0d5, true, false)]
#[case::mrt_depth_rt0(0x05a, false, true)]
fn mrt_and_out_param_skip_dead_rt_demands(
    #[case] encode_targets: u32,
    #[case] expect_a: bool,
    #[case] expect_b: bool,
) {
    let ps_in = struct_obj(
        "PS_IN",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            vec_var("a", 4, Some("TEXCOORD"), 0),
            vec_var("b", 4, Some("TEXCOORD"), 1),
        ],
    );
    let mrt_out = struct_obj(
        "MRT_OUT",
        vec![
            vec_var("c0", 4, Some("SV_Target"), 0),
            vec_var("c1", 4, Some("SV_Target"), 1),
        ],
    );
    let ps_mrt = fn_obj(
        "PS_MRT",
        FunctionBody {
            arguments: 1,
            ret: struct_var("ret", 2),
            locals: vec![struct_var("I", 1), struct_var("O", 2)],
            immediates: Vec::new(),
            statement: Some(block(vec![
                Statement::Expression(expr(vec![
                    local_seq(1),
                    Sequence::Member {
                        member: 0,
                        hstruct: 2,
                    },
                    local_seq(0),
                    Sequence::Member {
                        member: 1,
                        hstruct: 1,
                    },
                    Sequence::Operator {
                        arguments: 2,
                        operator: 61,
                    },
                ])),
                Statement::Expression(expr(vec![
                    local_seq(1),
                    Sequence::Member {
                        member: 1,
                        hstruct: 2,
                    },
                    local_seq(0),
                    Sequence::Member {
                        member: 2,
                        hstruct: 1,
                    },
                    Sequence::Operator {
                        arguments: 2,
                        operator: 61,
                    },
                ])),
                Statement::Return(Some(expr(vec![local_seq(1)]))),
            ])),
        },
    );
    let mut out_c0 = vec_var("c0", 4, Some("COLOR"), 0);
    out_c0.attr = 0x400;
    let mut out_c1 = vec_var("c1", 4, Some("COLOR"), 1);
    out_c1.attr = 0x400;
    let ps_void = fn_obj(
        "PS_VoidOut",
        FunctionBody {
            arguments: 3,
            ret: var("ret", 1, 8, None, 0),
            locals: vec![struct_var("I", 1), out_c0, out_c1],
            immediates: Vec::new(),
            statement: Some(block(vec![
                Statement::Expression(expr(vec![
                    local_seq(1),
                    local_seq(0),
                    Sequence::Member {
                        member: 1,
                        hstruct: 1,
                    },
                    Sequence::Operator {
                        arguments: 2,
                        operator: 61,
                    },
                ])),
                Statement::Expression(expr(vec![
                    local_seq(2),
                    local_seq(0),
                    Sequence::Member {
                        member: 2,
                        hstruct: 1,
                    },
                    Sequence::Operator {
                        arguments: 2,
                        operator: 61,
                    },
                ])),
            ])),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(ps_in),
            Some(mrt_out),
            Some(ps_mrt),
            Some(ps_void),
        ],
        string_pool: Vec::new(),
        fill: 0,
    };
    let states = States::defaults(&effect);
    let head = RequestHead {
        layouts: [0; 4],
        encode_targets,
    };

    for entry in [3, 4] {
        let src = render_program(
            &effect,
            entry,
            Stage::Pixel,
            &states,
            Some(&BridgeRequest {
                head: &head,
                paired_entry: None,
            }),
        );
        assert_eq!(src.text.contains("I.a = "), expect_a, "{}", src.text);
        assert_eq!(src.text.contains("I.b = "), expect_b, "{}", src.text);
    }
}

#[rstest]
#[case::six_with_mask(6, true, 4, 4)]
#[case::two_no_mask(2, false, 1, 1)]
#[case::zero_no_mask(0, false, 0, 0)]
fn array_interpolator_live_prefix_compacts_from_counted_for_and_helper_call(
    #[case] sample_count: u32,
    #[case] use_mask: bool,
    #[case] expected_elems: usize,
    #[case] expected_occ_reg: usize,
) {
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
            statement: Some(block(vec![Statement::Return(Some(expr(vec![local_seq(
                0,
            )])))])),
        },
    );
    let sample_count_fn = fn_obj(
        "FSampleCount",
        FunctionBody {
            arguments: 0,
            ret: var("ret", 2, 4 | (1 << 4) | (1 << 8) | (1 << 20), None, 0),
            locals: Vec::new(),
            immediates: vec![sample_count],
            statement: Some(block(vec![Statement::Return(Some(expr(vec![imm_int(0)])))])),
        },
    );
    // `tc[i / 2]` in `for (int i = 0; i < FSampleCount(); i++)`
    let loop_stmt = Statement::For {
        attribute: Attribute::default(),
        initializers: vec![Statement::Declaration {
            variable: 4,
            initializer: Some(expr(vec![imm_int(0)])),
        }],
        condition: Some(expr(vec![
            local_seq(4),
            Sequence::Function {
                arguments: 0,
                function: 3,
            },
            Sequence::Operator {
                arguments: 2,
                operator: 60,
            },
        ])),
        iterators: vec![Statement::Expression(expr(vec![
            local_seq(4),
            Sequence::Operator {
                arguments: 1,
                operator: 143,
            },
        ]))],
        body: Box::new(block(vec![Statement::Expression(expr(vec![
            local_seq(5),
            local_seq(3),
            local_seq(4),
            imm_int(1),
            Sequence::Operator {
                arguments: 2,
                operator: 47,
            },
            Sequence::Operator {
                arguments: 2,
                operator: 91,
            },
            Sequence::Operator {
                arguments: 2,
                operator: 131,
            },
        ]))])),
    };
    let mut ps_stmts = vec![Statement::Declaration {
        variable: 3,
        initializer: Some(expr(vec![local_seq(2)])),
    }];
    if use_mask {
        // Extra read at `tc[FSampleCount() / 2]` + `occlusion`
        ps_stmts.push(Statement::Expression(expr(vec![
            local_seq(5),
            local_seq(3),
            Sequence::Function {
                arguments: 0,
                function: 3,
            },
            imm_int(1),
            Sequence::Operator {
                arguments: 2,
                operator: 47,
            },
            Sequence::Operator {
                arguments: 2,
                operator: 91,
            },
            local_seq(1),
            Sequence::Operator {
                arguments: 2,
                operator: 42,
            },
            Sequence::Operator {
                arguments: 2,
                operator: 131,
            },
        ])));
    }
    ps_stmts.push(loop_stmt);
    ps_stmts.push(Statement::Return(Some(expr(vec![local_seq(5)]))));

    let ps_fn = fn_obj(
        "PS_Radial",
        FunctionBody {
            arguments: 3,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![
                vec_var("position", 4, Some("SV_Position"), 0),
                scalar_var("occlusion", Some("OCCLUSION"), 0),
                array_vec_var("texcoord", 4, 8, Some("TexCoord"), 0),
                array_vec_var("tc", 4, 8, None, 0),
                var("i", 2, 4 | (1 << 4) | (1 << 8) | (1 << 20), None, 0),
                vec_var("acc", 4, None, 0),
            ],
            immediates: vec![0, 2],
            statement: Some(block(ps_stmts)),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(vs_out),
            Some(vs_fn),
            Some(sample_count_fn),
            Some(ps_fn),
        ],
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
            paired_entry: Some(4),
        }),
    );
    let ps_src = render_program(
        &effect,
        4,
        Stage::Pixel,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: None,
        }),
    );

    if expected_elems == 0 {
        assert!(!vs_src.text.contains("__tc_arr0"), "{}", vs_src.text);
        assert!(!ps_src.text.contains("__tc_arr0"), "{}", ps_src.text);
    } else {
        assert!(
            vs_src
                .text
                .contains(&format!("float4 __tc_arr0[{expected_elems}] : TEXCOORD;")),
            "{}",
            vs_src.text
        );
        assert!(
            ps_src
                .text
                .contains(&format!("float4 __tc_arr0[{expected_elems}] : TEXCOORD;")),
            "{}",
            ps_src.text
        );
        assert!(
            ps_src.text.contains("float4 texcoord[8] = (float4[8])0;"),
            "{}",
            ps_src.text
        );
    }
    if use_mask {
        let occ_sem = if expected_occ_reg == 0 {
            "TEXCOORD".to_owned()
        } else {
            format!("TEXCOORD{expected_occ_reg}")
        };
        assert!(
            vs_src
                .text
                .contains(&format!("float4 __tc{expected_occ_reg} : {occ_sem};")),
            "{}",
            vs_src.text
        );
        assert!(
            ps_src
                .text
                .contains(&format!("float __tc{expected_occ_reg} : {occ_sem};")),
            "{}",
            ps_src.text
        );
    } else {
        assert!(!vs_src.text.contains("__o.occlusion"), "{}", vs_src.text);
    }
}

#[test]
fn dynamic_index_falls_back_to_full_declared_array_size() {
    let ps_fn = fn_obj(
        "PS_DynArr",
        FunctionBody {
            arguments: 2,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![
                var(
                    "idx",
                    2,
                    4 | (1 << 4) | (1 << 8) | (1 << 20),
                    Some("TEXCOORD"),
                    8,
                ),
                array_vec_var("texcoord", 4, 8, Some("TexCoord"), 0),
            ],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(expr(vec![
                local_seq(1),
                local_seq(0),
                Sequence::Operator {
                    arguments: 2,
                    operator: 91,
                },
            ])))])),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![None, Some(ps_fn)],
        string_pool: Vec::new(),
        fill: 0,
    };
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
        ps_src.text.contains("float4 __tc_arr0[8] : TEXCOORD;"),
        "{}",
        ps_src.text
    );
}

fn tbn_construct_effect() -> Effect {
    let ps_in = struct_obj(
        "TBN_IN",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            vec_var("t", 3, Some("TEXCOORD"), 0),
            vec_var("b", 3, Some("TEXCOORD"), 1),
            vec_var("n", 3, Some("TEXCOORD"), 2),
        ],
    );
    let tbn_val = ValueType {
        class: 4,
        data: 1,
        cols: 3,
        rows: 3,
    };
    let vec4_val = ValueType {
        class: 3,
        data: 1,
        cols: 4,
        rows: 1,
    };
    let imm_f = Sequence::Immediate {
        value: ValueType {
            class: 2,
            data: 1,
            cols: 1,
            rows: 1,
        },
        offset: 0,
    };
    let mem = |m| Sequence::Member {
        member: m,
        hstruct: 1,
    };
    let ps_fn = fn_obj(
        "PS_Tbn",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![struct_var("I", 1)],
            immediates: vec![1.0f32.to_bits()],
            statement: Some(block(vec![Statement::Return(Some(expr(vec![
                local_seq(0),
                mem(1),
                local_seq(0),
                mem(1),
                local_seq(0),
                mem(2),
                local_seq(0),
                mem(3),
                Sequence::Construct {
                    arguments: 3,
                    value: tbn_val,
                },
                Sequence::Intrinsic {
                    arguments: 2,
                    intrinsic: 48,
                },
                imm_f,
                Sequence::Construct {
                    arguments: 2,
                    value: vec4_val,
                },
            ])))])),
        },
    );
    Effect {
        shader_version: 0,
        objects: vec![None, Some(ps_in), Some(ps_fn)],
        string_pool: Vec::new(),
        fill: 0,
    }
}

#[test]
fn matrix_construct_keeps_all_row_members_live() {
    let effect = tbn_construct_effect();
    let states = States::defaults(&effect);
    let head = head_zero();
    let ps_src = render_program(
        &effect,
        2,
        Stage::Pixel,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: None,
        }),
    );
    for field in ["I.t = ", "I.b = ", "I.n = "] {
        assert!(ps_src.text.contains(field), "{field}: {}", ps_src.text);
    }
}
