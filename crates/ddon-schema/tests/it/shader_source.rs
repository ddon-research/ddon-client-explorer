//! Transitive structure closure in Direct3D 9 pass programs (`ProgramWriter::program`)
//! compared against the full effect source (`Effect::effect_source`).

use ddon_schema::Text;
use ddon_schema::shader::{
    Attribute, CBUFFER, ConstantBuffer, Dialect, Effect, Expression, FUNCTION, FunctionBody,
    FunctionObject, Object, ObjectBody, RESERVED_C0, STRUCT, Sequence, Statement, Structure,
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
