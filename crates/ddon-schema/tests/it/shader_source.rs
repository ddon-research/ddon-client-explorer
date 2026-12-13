//! Transitive structure closure in Direct3D 9 pass programs (`ProgramWriter::program`)
//! compared against the full effect source (`Effect::effect_source`).

use ddon_schema::Text;
use ddon_schema::shader::{
    Attribute, CBUFFER, ConstantBuffer, Dialect, Effect, Expression, FUNCTION, FunctionBody,
    FunctionObject, Object, ObjectBody, RESERVED_C0, STRUCT, Sequence, Stage, Statement, Structure,
    Variable,
};
use ddon_schema::shader_package::key::States;
use rstest::rstest;

fn float_var(name: &str) -> Variable {
    Variable {
        name: Some(Text::from(name)),
        attr: 0,
        ctype: 2,
        size: 1,
        type_info: 1 | (1 << 4) | (1 << 8) | (1 << 20),
        sname: None,
        sindex: 0,
        offset: 0,
        svalue: 0,
        annotations: Vec::new(),
        initial_values: None,
    }
}

fn struct_var(name: &str, hstruct: u32) -> Variable {
    Variable {
        name: Some(Text::from(name)),
        attr: 0,
        ctype: 5,
        size: 4,
        type_info: hstruct,
        sname: None,
        sindex: 0,
        offset: 0,
        svalue: 0,
        annotations: Vec::new(),
        initial_values: None,
    }
}

fn struct_object(name: &str, members: Vec<Variable>) -> Object {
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

fn function_object(name: &str, body: FunctionBody) -> Object {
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

fn cbuffer_object(name: &str, variables: Vec<Variable>) -> Object {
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
            variables,
            initial_values: vec![0; 4],
        }),
    }
}

fn expr_stmt(sequences: Vec<Sequence>) -> Statement {
    Statement::Return(Some(Expression { sequences }))
}

fn block(statements: Vec<Statement>) -> Statement {
    Statement::Block {
        attribute: Attribute::default(),
        statements,
    }
}

/// Builds a synthetic effect with structs at indices 1..=4, a cbuffer at 5, and functions at
/// 6..=9:
/// - 1: `Leaf { float x; }`
/// - 2: `Inner { Leaf inner; }`
/// - 3: `Outer { Inner outer; }`
/// - 4: `Unused { float z; }`
/// - 5: `CBData { Unused cb_unused; Inner cb_inner; }`
/// - 6: `Helper(Inner arg) -> float` (returns `arg.inner.x` or simple scalar)
/// - 7: `Unrelated(Unused u) -> Unused`
fn nested_effect() -> Effect {
    let helper = function_object(
        "Helper",
        FunctionBody {
            arguments: 1,
            ret: float_var("ret"),
            locals: vec![struct_var("arg", 2)],
            immediates: Vec::new(),
            statement: Some(block(vec![expr_stmt(vec![Sequence::Variable {
                cbuffer: 0,
                variable: 0,
            }])])),
        },
    );
    let unrelated = function_object(
        "Unrelated",
        FunctionBody {
            arguments: 1,
            ret: struct_var("ret", 4),
            locals: vec![struct_var("u", 4)],
            immediates: Vec::new(),
            statement: Some(block(vec![expr_stmt(vec![Sequence::Variable {
                cbuffer: 0,
                variable: 0,
            }])])),
        },
    );
    Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(struct_object("Leaf", vec![float_var("x")])),
            Some(struct_object("Inner", vec![struct_var("inner", 1)])),
            Some(struct_object("Outer", vec![struct_var("outer", 2)])),
            Some(struct_object("Unused", vec![float_var("z")])),
            Some(cbuffer_object(
                "CBData",
                vec![struct_var("cb_unused", 4), struct_var("cb_inner", 2)],
            )),
            Some(helper),
            Some(unrelated),
        ],
        string_pool: Vec::new(),
        fill: 0,
    }
}

#[derive(Clone, Copy)]
enum ReachMode {
    ReturnType,
    Argument,
    LocalVariable,
    CalleeArgument,
    StructCastExpr,
    MemberExpr,
    CBufferGlobal,
    NoStructs,
}

#[rstest]
#[case::return_type(
    ReachMode::ReturnType,
    &["struct Leaf", "struct Inner", "struct Outer"],
    &["struct Unused"]
)]
#[case::argument(
    ReachMode::Argument,
    &["struct Leaf", "struct Inner", "struct Outer"],
    &["struct Unused"]
)]
#[case::local_variable(
    ReachMode::LocalVariable,
    &["struct Leaf", "struct Inner"],
    &["struct Outer", "struct Unused"]
)]
#[case::callee_argument(
    ReachMode::CalleeArgument,
    &["struct Leaf", "struct Inner"],
    &["struct Outer", "struct Unused"]
)]
#[case::struct_cast_expression(
    ReachMode::StructCastExpr,
    &["struct Leaf", "struct Inner", "struct Outer"],
    &["struct Unused"]
)]
#[case::member_expression(
    ReachMode::MemberExpr,
    &["struct Leaf", "struct Inner"],
    &["struct Outer", "struct Unused"]
)]
#[case::cbuffer_global(
    ReachMode::CBufferGlobal,
    &["struct Leaf", "struct Inner"],
    &["struct Outer", "struct Unused"]
)]
#[case::no_structs_reached(
    ReachMode::NoStructs,
    &[],
    &["struct Leaf", "struct Inner", "struct Outer", "struct Unused"]
)]
fn program_emits_only_transitive_struct_closure(
    #[case] mode: ReachMode,
    #[case] expected_present: &[&str],
    #[case] expected_absent: &[&str],
) {
    let mut effect = nested_effect();
    let entry_body = match mode {
        ReachMode::ReturnType => FunctionBody {
            arguments: 1,
            ret: struct_var("ret", 3),
            locals: vec![float_var("a")],
            immediates: Vec::new(),
            statement: Some(block(vec![expr_stmt(vec![Sequence::Variable {
                cbuffer: 0,
                variable: 0,
            }])])),
        },
        ReachMode::Argument => FunctionBody {
            arguments: 1,
            ret: float_var("ret"),
            locals: vec![struct_var("a", 3)],
            immediates: Vec::new(),
            statement: Some(block(vec![expr_stmt(vec![Sequence::Variable {
                cbuffer: 0,
                variable: 0,
            }])])),
        },
        ReachMode::LocalVariable => FunctionBody {
            arguments: 1,
            ret: float_var("ret"),
            locals: vec![float_var("a"), struct_var("tmp", 2)],
            immediates: Vec::new(),
            statement: Some(block(vec![
                Statement::Declaration {
                    variable: 1,
                    initializer: None,
                },
                expr_stmt(vec![Sequence::Variable {
                    cbuffer: 0,
                    variable: 0,
                }]),
            ])),
        },
        ReachMode::CalleeArgument => FunctionBody {
            arguments: 1,
            ret: float_var("ret"),
            locals: vec![float_var("a")],
            immediates: Vec::new(),
            statement: Some(block(vec![expr_stmt(vec![
                Sequence::Variable {
                    cbuffer: 0,
                    variable: 0,
                },
                Sequence::Function {
                    arguments: 1,
                    function: 6,
                },
            ])])),
        },
        ReachMode::StructCastExpr => FunctionBody {
            arguments: 1,
            ret: float_var("ret"),
            locals: vec![float_var("a")],
            immediates: Vec::new(),
            statement: Some(block(vec![expr_stmt(vec![
                Sequence::Variable {
                    cbuffer: 0,
                    variable: 0,
                },
                Sequence::StructCast {
                    class: 5,
                    hstruct: 3,
                },
            ])])),
        },
        ReachMode::MemberExpr => FunctionBody {
            arguments: 1,
            ret: float_var("ret"),
            locals: vec![float_var("a")],
            immediates: Vec::new(),
            statement: Some(block(vec![expr_stmt(vec![
                Sequence::Variable {
                    cbuffer: 0,
                    variable: 0,
                },
                Sequence::Member {
                    member: 0,
                    hstruct: 2,
                },
            ])])),
        },
        ReachMode::CBufferGlobal => FunctionBody {
            arguments: 1,
            ret: float_var("ret"),
            locals: vec![float_var("a")],
            immediates: Vec::new(),
            statement: Some(block(vec![expr_stmt(vec![Sequence::Variable {
                cbuffer: 5,
                variable: 1,
            }])])),
        },
        ReachMode::NoStructs => FunctionBody {
            arguments: 1,
            ret: float_var("ret"),
            locals: vec![float_var("a")],
            immediates: Vec::new(),
            statement: Some(block(vec![expr_stmt(vec![Sequence::Variable {
                cbuffer: 0,
                variable: 0,
            }])])),
        },
    };
    let entry_index = effect.objects.len();
    effect
        .objects
        .push(Some(function_object("Entry", entry_body)));

    let states = States::defaults(&effect);
    let program = effect
        .program_writer()
        .program(entry_index, &states)
        .expect("program writes");

    assert!(program.text.starts_with(RESERVED_C0), "{}", program.text);
    for decl in expected_present {
        assert!(
            program.text.contains(decl),
            "expected {decl} in:\n{}",
            program.text
        );
    }
    for decl in expected_absent {
        assert!(
            !program.text.contains(decl),
            "did not expect {decl} in:\n{}",
            program.text
        );
    }

    // Topological order: each dependency precedes the struct that embeds it.
    let mut last_pos = None;
    for decl in expected_present {
        let pos = program
            .text
            .find(decl)
            .expect("present struct declaration found");
        if let Some(prev) = last_pos {
            assert!(
                prev < pos,
                "expected {decl} after earlier dependency in:\n{}",
                program.text
            );
        }
        last_pos = Some(pos);
    }

    // `effect_source` keeps every struct in the full effect file.
    let full = effect.effect_source(Dialect::Direct3D9);
    for decl in [
        "struct Leaf",
        "struct Inner",
        "struct Outer",
        "struct Unused",
    ] {
        assert!(
            full.text.contains(decl),
            "expected {decl} in full effect_source"
        );
    }
}

/// Even when a parent struct occupies a lower object index than the nested struct it embeds,
/// `ProgramWriter::program` emits the nested dependency before the parent struct.
#[test]
fn nested_structs_emit_in_topological_order_when_object_indices_invert() {
    let entry_body = FunctionBody {
        arguments: 1,
        ret: struct_var("ret", 1),
        locals: vec![float_var("a")],
        immediates: Vec::new(),
        statement: Some(block(vec![expr_stmt(vec![Sequence::Variable {
            cbuffer: 0,
            variable: 0,
        }])])),
    };
    let effect = Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(struct_object("Outer", vec![struct_var("mid", 2)])),
            Some(struct_object("Inner", vec![struct_var("leaf", 3)])),
            Some(struct_object("Leaf", vec![float_var("x")])),
            Some(struct_object("Unrelated", vec![float_var("u")])),
            Some(function_object("Entry", entry_body)),
        ],
        string_pool: Vec::new(),
        fill: 0,
    };
    let states = States::defaults(&effect);
    let program = effect
        .program_writer()
        .program(5, &states)
        .expect("program writes");

    let leaf_pos = program.text.find("struct Leaf").expect("Leaf emitted");
    let inner_pos = program.text.find("struct Inner").expect("Inner emitted");
    let outer_pos = program.text.find("struct Outer").expect("Outer emitted");
    assert!(
        leaf_pos < inner_pos && inner_pos < outer_pos,
        "{}",
        program.text
    );
    assert!(
        !program.text.contains("struct Unrelated"),
        "{}",
        program.text
    );
}

fn sem_var(name: &str, ctype: u8, type_info: u32, sname: &str, sindex: u8) -> Variable {
    Variable {
        name: Some(Text::from(name)),
        attr: 0,
        ctype,
        size: 1,
        type_info,
        sname: Some(Text::from(sname)),
        sindex,
        offset: 0,
        svalue: 0,
        annotations: Vec::new(),
        initial_values: None,
    }
}

fn vec_var(name: &str, cols: u32, sname: &str, sindex: u8) -> Variable {
    sem_var(
        name,
        3,
        1 | (cols << 4) | (1 << 8) | (1 << 20),
        sname,
        sindex,
    )
}

fn array_vec_var(name: &str, cols: u32, elements: u32, sname: &str, sindex: u8) -> Variable {
    sem_var(
        name,
        3,
        1 | (cols << 4) | (1 << 8) | (elements << 20),
        sname,
        sindex,
    )
}

#[test]
fn dialect_tree_preserves_mfx_semantics_while_d3d9_lowers_them() {
    let vs_in = struct_object(
        "VS_IN",
        vec![
            vec_var("pos", 3, "Position", 0),
            vec_var("uv0", 2, "UV_Primary", 0),
            vec_var("uv1", 2, "UV_Secondary", 0),
            vec_var("col", 4, "VertexColor", 0),
            vec_var("wt", 4, "Weight", 0),
            vec_var("jt", 4, "Joint", 0),
        ],
    );
    let vs_out = struct_object(
        "VS_OUT",
        vec![
            vec_var("svpos", 4, "SV_Position", 0),
            vec_var("spos", 2, "ScreenPosition", 0),
            vec_var("wnorm", 3, "WorldNormal", 0),
            array_vec_var("taps", 4, 8, "TexCoord", 0),
            sem_var(
                "occ",
                2,
                1 | (1 << 4) | (1 << 8) | (1 << 20),
                "OCCLUSION",
                0,
            ),
        ],
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![None, Some(vs_in), Some(vs_out)],
        string_pool: Vec::new(),
        fill: 0,
    };

    let tree = effect.struct_sources(Dialect::Tree);
    assert!(
        tree[&1].contains("float2 uv0 : UV_Primary;"),
        "{}",
        tree[&1]
    );
    assert!(tree[&1].contains("float4 wt : Weight;"), "{}", tree[&1]);
    assert!(
        tree[&2].contains("float4 svpos : SV_Position;"),
        "{}",
        tree[&2]
    );
    assert!(
        tree[&2].contains("float2 spos : ScreenPosition;"),
        "{}",
        tree[&2]
    );

    let d3d9 = effect.struct_sources(Dialect::Direct3D9);
    assert!(d3d9[&1].contains("float3 pos : POSITION;"), "{}", d3d9[&1]);
    assert!(d3d9[&1].contains("float2 uv0 : TEXCOORD;"), "{}", d3d9[&1]);
    assert!(d3d9[&1].contains("float2 uv1 : TEXCOORD1;"), "{}", d3d9[&1]);
    assert!(d3d9[&1].contains("float4 col : COLOR;"), "{}", d3d9[&1]);
    assert!(
        d3d9[&1].contains("float4 wt : BLENDWEIGHT;"),
        "{}",
        d3d9[&1]
    );
    assert!(
        d3d9[&1].contains("float4 jt : BLENDINDICES;"),
        "{}",
        d3d9[&1]
    );
    assert!(
        d3d9[&2].contains("float4 svpos : POSITION;"),
        "{}",
        d3d9[&2]
    );
    assert!(d3d9[&2].contains("float2 spos : TEXCOORD;"), "{}", d3d9[&2]);
    assert!(
        d3d9[&2].contains("float3 wnorm : TEXCOORD1;"),
        "{}",
        d3d9[&2]
    );
    assert!(
        d3d9[&2].contains("float4 taps[8] : TEXCOORD2;"),
        "{}",
        d3d9[&2]
    );
    assert!(d3d9[&2].contains("float occ : TEXCOORD10;"), "{}", d3d9[&2]);
}

fn semantic_stage_objects() -> Vec<Option<Object>> {
    let vs_in_1 = struct_object(
        "VS_IN_A",
        vec![
            vec_var("pos", 3, "Position", 0),
            vec_var("uv", 2, "UV_Primary", 0),
        ],
    );
    let vs_in_2 = struct_object("VS_IN_B", vec![vec_var("view", 3, "View", 0)]);
    let shared_io = struct_object(
        "STAGE_IO",
        vec![
            vec_var("svposition", 4, "SV_Position", 0),
            vec_var("spos", 2, "ScreenPosition", 0),
            vec_var("nrm", 3, "Normal", 0),
            vec_var("wnrm", 3, "WorldNormal", 0),
        ],
    );
    let mrt_out = struct_object(
        "MRT_OUT",
        vec![
            vec_var("c0", 4, "SV_Target", 0),
            vec_var("c1", 4, "SV_Target", 1),
        ],
    );
    let helper = function_object(
        "FAlbedo",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 3, "Albedo", 0),
            locals: vec![vec_var("x", 3, "WorldNormal", 0)],
            immediates: Vec::new(),
            statement: Some(block(vec![expr_stmt(vec![Sequence::Variable {
                cbuffer: 0,
                variable: 0,
            }])])),
        },
    );
    vec![
        None,
        Some(vs_in_1),
        Some(vs_in_2),
        Some(shared_io),
        Some(mrt_out),
        Some(helper),
    ]
}

fn semantic_stage_effect() -> Effect {
    let mut objects = semantic_stage_objects();
    objects.push(Some(function_object(
        "VS_Main",
        FunctionBody {
            arguments: 2,
            ret: struct_var("ret", 3),
            locals: vec![struct_var("a", 1), struct_var("b", 2)],
            immediates: Vec::new(),
            statement: Some(block(vec![expr_stmt(vec![
                Sequence::Variable {
                    cbuffer: 0,
                    variable: 0,
                },
                Sequence::StructCast {
                    class: 5,
                    hstruct: 3,
                },
            ])])),
        },
    )));
    objects.push(Some(function_object(
        "PS_Main",
        FunctionBody {
            arguments: 2,
            ret: struct_var("ret", 4),
            locals: vec![
                struct_var("io", 3),
                vec_var("pos_arg", 4, "SV_Position", 0),
                vec_var("helper_in", 3, "WorldNormal", 0),
            ],
            immediates: Vec::new(),
            statement: Some(block(vec![expr_stmt(vec![
                Sequence::Variable {
                    cbuffer: 0,
                    variable: 0,
                },
                Sequence::Function {
                    arguments: 1,
                    function: 5,
                },
                Sequence::StructCast {
                    class: 5,
                    hstruct: 4,
                },
            ])])),
        },
    )));
    objects.push(Some(function_object(
        "PS_Bare",
        FunctionBody {
            arguments: 2,
            ret: vec_var("ret", 4, "SV_Target", 0),
            locals: vec![
                vec_var("svpos", 4, "SV_Position", 0),
                vec_var("spos", 4, "ScreenPosition", 0),
            ],
            immediates: Vec::new(),
            statement: Some(block(vec![expr_stmt(vec![Sequence::Variable {
                cbuffer: 0,
                variable: 0,
            }])])),
        },
    )));
    Effect {
        shader_version: 0,
        objects,
        string_pool: Vec::new(),
        fill: 0,
    }
}

#[test]
fn program_for_stage_lowers_vertex_semantics_without_collisions() {
    let effect = semantic_stage_effect();
    let states = States::defaults(&effect);
    let vs_prog = effect
        .program_writer()
        .program_for_stage(6, Stage::Vertex, &states)
        .expect("VS writes");
    // Multi-struct entry inputs share the pool: UV_Primary gets TEXCOORD, View gets TEXCOORD1.
    assert!(
        vs_prog.text.contains("float2 uv : TEXCOORD;"),
        "{}",
        vs_prog.text
    );
    assert!(
        vs_prog.text.contains("float3 view : TEXCOORD1;"),
        "{}",
        vs_prog.text
    );
    // VS output struct uses POSITION and TEXCOORDn (never NORMAL).
    assert!(
        vs_prog.text.contains("float4 svposition : POSITION;"),
        "{}",
        vs_prog.text
    );
    assert!(
        vs_prog.text.contains("float2 spos : TEXCOORD;"),
        "{}",
        vs_prog.text
    );
    assert!(
        vs_prog.text.contains("float3 nrm : TEXCOORD1;"),
        "{}",
        vs_prog.text
    );
    assert!(
        vs_prog.text.contains("float3 wnrm : TEXCOORD2;"),
        "{}",
        vs_prog.text
    );
}

#[test]
fn program_for_stage_lowers_pixel_semantics_without_collisions() {
    let effect = semantic_stage_effect();
    let states = States::defaults(&effect);
    let writer = effect.program_writer();
    let ps_prog = writer
        .program_for_stage(7, Stage::Pixel, &states)
        .expect("PS writes");
    assert!(
        ps_prog.text.contains("float2 svposition : VPOS;"),
        "{}",
        ps_prog.text
    );
    assert!(
        ps_prog.text.contains("float2 spos : TEXCOORD;"),
        "{}",
        ps_prog.text
    );
    assert!(
        ps_prog.text.contains("float3 nrm : TEXCOORD1;"),
        "{}",
        ps_prog.text
    );
    assert!(
        ps_prog.text.contains("float3 wnrm : TEXCOORD2;"),
        "{}",
        ps_prog.text
    );
    // Helper function keeps its MFX return semantic.
    assert!(
        ps_prog
            .text
            .contains("float3 FAlbedo(float3 x : WorldNormal) : Albedo"),
        "{}",
        ps_prog.text
    );
    // Pixel VPOS entry wraps float4 VPOS inputs into float2 : VPOS and keeps MRT semantics.
    assert!(
        ps_prog
            .text
            .contains("MRT_OUT PS_Main(__VPOS_STAGE_IO __in_io, float2 __vpos_pos_arg : VPOS)\n"),
        "{}",
        ps_prog.text
    );
    assert!(
        ps_prog.text.contains("float4 c0 : COLOR;"),
        "{}",
        ps_prog.text
    );
    assert!(
        ps_prog.text.contains("float4 c1 : COLOR1;"),
        "{}",
        ps_prog.text
    );

    let ps_bare_prog = writer
        .program_for_stage(8, Stage::Pixel, &states)
        .expect("PS bare writes");
    assert!(
        ps_bare_prog.text.contains(
            "float4 PS_Bare(float2 __vpos_svpos : VPOS, float4 spos : TEXCOORD) : COLOR\n"
        ),
        "{}",
        ps_bare_prog.text
    );
}
