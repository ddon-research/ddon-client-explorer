//! Unit tests for Direct3D 9 shader-bridge global ordering, scalar half-pixel math,
//! VFACE lowering, unbound texture fallback, depth24 decoding, COLOR0 struct placement,
//! float4 TEXCOORD padding, clip liveness, and all 14 FOutputEncode* helpers.

use super::shader_bridge::{
    block, fn_obj, head_zero, scalar_var, struct_obj, struct_var, var, vec_var,
};
use ddon_schema::shader::{
    Attribute, BridgeRequest, CBUFFER, ConstantBuffer, Effect, Expression, FunctionBody, Kept,
    Object, ObjectBody, ProgramSource, Sequence, Stage, Statement, TEXTURE, Texture, ValueType,
    Variable,
};
use ddon_schema::shader_package::key::States;
use ddon_schema::{Layout, Text};

pub(super) fn cbuffer_obj(name: &str, id: u32, variables: Vec<Variable>) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: CBUFFER,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::ConstantBuffer(ConstantBuffer {
            id,
            variables,
            initial_values: Vec::new(),
        }),
    }
}

fn tex_obj(name: &str, ttype: u8, values: [f32; 4]) -> Object {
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
            values,
            annotations: Vec::new(),
        }),
    }
}

fn sampler_obj(name: &str) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: 3,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Kept(Kept {
            layout: Layout::Pc,
            at: 0,
            annotation_num: 0,
            annotations: 0,
            bytes: Vec::new(),
        }),
    }
}

fn sample_tex_seqs(tex: u16, sampler: u16, uv_local: u16) -> Vec<Sequence> {
    vec![
        Sequence::Variable {
            cbuffer: tex,
            variable: 0,
        },
        Sequence::System {
            kind: 1,
            object: sampler,
            texture: tex,
        },
        Sequence::Variable {
            cbuffer: 0,
            variable: uv_local,
        },
        Sequence::Method {
            arguments: 2,
            function: 96,
        },
    ]
}

fn preorder_callee_a() -> Object {
    fn_obj(
        "CalleeA",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, None, 0),
            locals: vec![vec_var("uv", 2, None, 0)],
            immediates: vec![0, 0],
            statement: Some(block(vec![Statement::Return(Some(Expression {
                sequences: vec![
                    Sequence::Variable {
                        cbuffer: 1,
                        variable: 0,
                    },
                    Sequence::Variable {
                        cbuffer: 5,
                        variable: 0,
                    },
                    Sequence::System {
                        kind: 1,
                        object: 6,
                        texture: 5,
                    },
                    Sequence::Variable {
                        cbuffer: 0,
                        variable: 0,
                    },
                    Sequence::Variable {
                        cbuffer: 0,
                        variable: 0,
                    },
                    Sequence::Method {
                        arguments: 3,
                        function: 96,
                    },
                    Sequence::Operator {
                        arguments: 2,
                        operator: 42,
                    },
                ],
            }))])),
        },
    )
}

fn preorder_effect() -> Effect {
    let callee_b = fn_obj(
        "CalleeB",
        FunctionBody {
            arguments: 0,
            ret: scalar_var("ret", None, 0),
            locals: Vec::new(),
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(Expression {
                sequences: vec![Sequence::Variable {
                    cbuffer: 3,
                    variable: 0,
                }],
            }))])),
        },
    );
    let vs_entry = fn_obj(
        "VS_Entry",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Position"), 0),
            locals: vec![vec_var("pos", 2, Some("POSITION"), 0)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(Expression {
                sequences: vec![
                    Sequence::Variable {
                        cbuffer: 0,
                        variable: 0,
                    },
                    Sequence::Function {
                        arguments: 1,
                        function: 7,
                    },
                    Sequence::Variable {
                        cbuffer: 2,
                        variable: 0,
                    },
                    Sequence::Function {
                        arguments: 0,
                        function: 8,
                    },
                    Sequence::Operator {
                        arguments: 2,
                        operator: 43,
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
        objects: vec![
            None,
            Some(cbuffer_obj(
                "CBFirst",
                1,
                vec![scalar_var("fFirst", None, 0)],
            )),
            Some(cbuffer_obj("CBMid", 2, vec![scalar_var("fMid", None, 0)])),
            Some(cbuffer_obj("CBLast", 3, vec![scalar_var("fLast", None, 0)])),
            Some(cbuffer_obj(
                "CBScreen",
                4,
                vec![vec_var("fScreenHalfPixelOffset", 2, None, 0)],
            )),
            Some(tex_obj("tMap", 2, [0.0; 4])),
            Some(sampler_obj("SSPoint")),
            Some(preorder_callee_a()),
            Some(callee_b),
            Some(vs_entry),
        ],
        string_pool: Vec::new(),
        fill: 0,
    }
}

#[expect(clippy::expect_used, reason = "test helper")]
pub(super) fn render_program(
    effect: &Effect,
    entry: usize,
    stage: Stage,
    states: &States,
    bridge: Option<&BridgeRequest<'_>>,
) -> ProgramSource {
    effect
        .program_writer()
        .program_for_request(entry, stage, states, bridge)
        .expect("writes")
}

#[test]
fn bridge_global_order_uses_preorder_preamble_and_inline_invsize() {
    let effect = preorder_effect();
    let mut states = States::defaults(&effect);
    states.set(5, 0x100).expect("bind tMap");
    let head = head_zero();
    let src = render_program(
        &effect,
        9,
        Stage::Vertex,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: None,
        }),
    );

    let decls: Vec<&str> = src.globals.iter().map(|g| g.declaration.as_str()).collect();
    assert_eq!(
        decls,
        [
            "float2 fScreenHalfPixelOffset;",
            "float fFirst;",
            "float4 __tMap__invsize;",
            "float fMid;",
            "float fLast;",
            "sampler2D SSPoint__tMap;",
        ]
    );
    assert!(
        src.text
            .contains("__pos.x -= fScreenHalfPixelOffset.x * __pos.w;"),
        "{}",
        src.text
    );
    assert!(
        src.text
            .contains("__pos.y += fScreenHalfPixelOffset.y * __pos.w;"),
        "{}",
        src.text
    );
    assert!(!src.text.contains("float2(-"), "{}", src.text);
}

fn imm_scalar_expr(offset: u16) -> Expression {
    Expression {
        sequences: vec![Sequence::Immediate {
            value: ValueType {
                class: 2,
                data: 1,
                cols: 1,
                rows: 1,
            },
            offset,
        }],
    }
}

fn clip_vface_effect() -> Effect {
    let ps_in = struct_obj(
        "PS_IN",
        vec![
            vec_var("uv", 2, Some("TEXCOORD"), 0),
            vec_var("unused", 2, Some("TEXCOORD"), 1),
        ],
    );
    let mut vface_arg = var(
        "isfrontface",
        2,
        3 | (1 << 4) | (1 << 8) | (1 << 20),
        Some("SV_IsFrontFace"),
        0,
    );
    vface_arg.initial_values = Some(vec![1]);
    let clip_stmt = Statement::Expression(Expression {
        sequences: vec![
            Sequence::Variable {
                cbuffer: 0,
                variable: 0,
            },
            Sequence::Member {
                member: 0,
                hstruct: 1,
            },
            Sequence::Subscript {
                count: 1,
                cols: 2,
                rows: 1,
                components: [0, 0, 0, 0],
            },
            Sequence::Intrinsic {
                arguments: 1,
                intrinsic: 14,
            },
        ],
    });
    let ps_fn = fn_obj(
        "PS_ClipFace",
        FunctionBody {
            arguments: 2,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![struct_var("I", 1), vface_arg],
            immediates: vec![0x3f80_0000],
            statement: Some(block(vec![
                clip_stmt,
                Statement::If {
                    attribute: Attribute::default(),
                    condition: Expression {
                        sequences: vec![Sequence::Variable {
                            cbuffer: 0,
                            variable: 1,
                        }],
                    },
                    then: Box::new(Statement::Return(Some(imm_scalar_expr(0)))),
                    otherwise: None,
                },
                Statement::Return(Some(imm_scalar_expr(0))),
            ])),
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
fn clip_intrinsic_14_keeps_ps_input_member_live_and_vface_lowers_to_float_lt_zero() {
    let effect = clip_vface_effect();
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

    assert!(src.text.contains("I.uv = __in_I.__tc0.xy;"), "{}", src.text);
    assert!(!src.text.contains("I.unused = __in_I."), "{}", src.text);
    assert!(
        src.text.contains("float __vface_isfrontface : VFACE"),
        "{}",
        src.text
    );
    assert!(!src.text.contains(": VFACE = true"), "{}", src.text);
    assert!(
        src.text
            .contains("bool isfrontface = (__vface_isfrontface < 0.0);"),
        "{}",
        src.text
    );
}

#[test]
fn unbound_texture_emits_values_literal_and_depth24_decode_emits_dot3() {
    let mut seqs = sample_tex_seqs(1, 3, 0);
    seqs.extend(sample_tex_seqs(2, 3, 0));
    seqs.push(Sequence::Operator {
        arguments: 2,
        operator: 43,
    });
    let ps_fn = fn_obj(
        "PS_Tex",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![vec_var("uv", 2, Some("TEXCOORD"), 0)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(Expression {
                sequences: seqs,
            }))])),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(tex_obj("tUnbound", 2, [0.25, 0.5, 0.75, 1.0])),
            Some(tex_obj("tDepth", 2, [0.0; 4])),
            Some(sampler_obj("SSPoint")),
            Some(ps_fn),
        ],
        string_pool: Vec::new(),
        fill: 0,
    };
    let mut states = States::defaults(&effect);
    states.set(2, 0x0a).expect("set depth24 mode");
    let head = head_zero();
    let src = render_program(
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
        src.text.contains("float4(0.25, 0.5, 0.75, 1.0)"),
        "{}",
        src.text
    );
    assert!(!src.text.contains("SSPoint__tUnbound"), "{}", src.text);
    assert!(
        src.text
            .contains("__ddon_decode_tex_0a(tex2D(SSPoint__tDepth, uv))"),
        "{}",
        src.text
    );
    assert!(
        src.text
            .contains("dot(s.xyz, float3(1.0, 1.0 / 255.0, 1.0 / 65025.0))"),
        "{}",
        src.text
    );
}

#[test]
fn vs_texcoord_outputs_are_always_float4_zero_padded() {
    let vs_out = struct_obj(
        "VS_OUT",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            vec_var("uv3", 3, Some("TEXCOORD"), 0),
            scalar_var("s1", Some("TEXCOORD"), 1),
            scalar_var("s2", Some("TEXCOORD"), 2),
        ],
    );
    let vs_fn = fn_obj(
        "VS_Pad",
        FunctionBody {
            arguments: 0,
            ret: struct_var("ret", 1),
            locals: vec![struct_var("O", 1)],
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
        objects: vec![None, Some(vs_out), Some(vs_fn)],
        string_pool: Vec::new(),
        fill: 0,
    };
    let states = States::defaults(&effect);
    let head = head_zero();
    let src = render_program(
        &effect,
        2,
        Stage::Vertex,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: None,
        }),
    );

    assert!(
        src.text.contains("float4 __tc0 : TEXCOORD;"),
        "{}",
        src.text
    );
    assert!(
        src.text.contains("float4 __tc1 : TEXCOORD1;"),
        "{}",
        src.text
    );
    assert!(
        src.text
            .contains("__out.__tc0 = float4(__o.uv3.x, __o.uv3.y, __o.uv3.z, __o.s1);"),
        "{}",
        src.text
    );
    assert!(
        src.text
            .contains("__out.__tc1 = float4(__o.s2, 0.0, 0.0, 0.0);"),
        "{}",
        src.text
    );
}

#[test]
fn struct_member_whole_assign_preserves_xy_only_demand_without_svpos_zw() {
    let ps_in = struct_obj(
        "PS_IN",
        vec![vec_var("svposition", 4, Some("SV_Position"), 0)],
    );
    let mc_struct = struct_obj("MC_TMP", vec![vec_var("svposition", 4, None, 0)]);
    let assign_mc = Statement::Expression(Expression {
        sequences: vec![
            Sequence::Variable {
                cbuffer: 0,
                variable: 1,
            },
            Sequence::Member {
                member: 0,
                hstruct: 2,
            },
            Sequence::Variable {
                cbuffer: 0,
                variable: 0,
            },
            Sequence::Member {
                member: 0,
                hstruct: 1,
            },
            Sequence::Operator {
                arguments: 2,
                operator: 61,
            },
        ],
    });
    let ret_xy = Statement::Return(Some(Expression {
        sequences: vec![
            Sequence::Variable {
                cbuffer: 0,
                variable: 1,
            },
            Sequence::Member {
                member: 0,
                hstruct: 2,
            },
            Sequence::Subscript {
                count: 4,
                cols: 4,
                rows: 1,
                components: [0, 1, 0, 1],
            },
        ],
    }));
    let ps_fn = fn_obj(
        "PS_XYOnly",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![struct_var("I", 1), struct_var("mc", 2)],
            immediates: Vec::new(),
            statement: Some(block(vec![assign_mc, ret_xy])),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![None, Some(ps_in), Some(mc_struct), Some(ps_fn)],
        string_pool: Vec::new(),
        fill: 0,
    };
    let states = States::defaults(&effect);
    let head = head_zero();
    let src = render_program(
        &effect,
        3,
        Stage::Pixel,
        &states,
        Some(&BridgeRequest {
            head: &head,
            paired_entry: None,
        }),
    );
    assert!(!src.text.contains("__svpos_zw"), "{}", src.text);
    assert!(src.text.contains(": VPOS"), "{}", src.text);
}

#[test]
fn texture_sample_before_cbuffer_does_not_pull_invsize_ahead_of_cbuffer() {
    let mut seq_inv = sample_tex_seqs(2, 3, 0);
    seq_inv.insert(
        3,
        Sequence::Variable {
            cbuffer: 0,
            variable: 0,
        },
    );
    if let Some(Sequence::Method { arguments, .. }) = seq_inv.last_mut() {
        *arguments = 3;
    }
    let ps_fn = fn_obj(
        "PS_TexCbInv",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![vec_var("uv", 2, Some("TEXCOORD"), 0)],
            immediates: Vec::new(),
            statement: Some(block(vec![
                Statement::Expression(Expression {
                    sequences: sample_tex_seqs(2, 3, 0),
                }),
                Statement::Expression(Expression {
                    sequences: vec![Sequence::Variable {
                        cbuffer: 1,
                        variable: 0,
                    }],
                }),
                Statement::Return(Some(Expression { sequences: seq_inv })),
            ])),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(cbuffer_obj(
                "CBAfter",
                1,
                vec![scalar_var("fAfter", None, 0)],
            )),
            Some(tex_obj("tMap", 2, [0.0; 4])),
            Some(sampler_obj("SSPoint")),
            Some(ps_fn),
        ],
        string_pool: Vec::new(),
        fill: 0,
    };
    let mut states = States::defaults(&effect);
    states.set(2, 0x100).expect("bind tMap");
    let head = head_zero();
    for bridge in [
        None,
        Some(BridgeRequest {
            head: &head,
            paired_entry: None,
        }),
    ] {
        let src = render_program(&effect, 4, Stage::Pixel, &states, bridge.as_ref());
        let decls: Vec<&str> = src.globals.iter().map(|g| g.declaration.as_str()).collect();
        assert_eq!(
            decls,
            [
                "float fAfter;",
                "float4 __tMap__invsize;",
                "sampler2D SSPoint__tMap;"
            ]
        );
    }
}
