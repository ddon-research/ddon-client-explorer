//! Live `fxc` compilation checks for shader-bridge regressions when `DDON_FXC` or `fxc` is available.
#![expect(clippy::expect_used, reason = "test helpers fail via expect")]

use ddon_client::Text;
use ddon_client::shader::{
    Attribute, BridgeRequest, Effect, Expression, FUNCTION, FunctionBody, FunctionObject,
    HANDLE_ID_SHIFT, INPUTLAYOUT, InputElement, InputLayout, Object, ObjectBody, STRUCT, Sequence,
    Stage, Statement, Structure, ValueType, Variable, object_id,
};
use ddon_client::shader_package::key::{RequestHead, States};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn vs_var(name: &str, ctype: u8, type_info: u32, sname: Option<&str>) -> Variable {
    Variable {
        name: Some(Text::from(name)),
        attr: 0,
        ctype,
        size: 1,
        type_info,
        sname: sname.map(Text::from),
        sindex: 0,
        offset: 0,
        svalue: 0,
        annotations: Vec::new(),
        initial_values: None,
    }
}

fn vec_v(name: &str, dtype: u32, cols: u32, sname: Option<&str>) -> Variable {
    vs_var(name, 3, dtype | (cols << 4) | (1 << 8) | (1 << 20), sname)
}

fn scalar_v(name: &str, sname: Option<&str>) -> Variable {
    vs_var(name, 2, 1 | (1 << 4) | (1 << 8) | (1 << 20), sname)
}

fn struct_o(name: &str, members: Vec<Variable>) -> Object {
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

fn make_fn(name: &str, body: FunctionBody) -> Object {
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

fn nested_ps_object() -> Object {
    make_fn(
        "PS_Nested",
        FunctionBody {
            arguments: 1,
            ret: vec_v("ret", 1, 4, Some("SV_Target")),
            locals: vec![vs_var("I", 5, 4, None)],
            immediates: vec![0x3f80_0000],
            statement: Some(Statement::Block {
                attribute: Attribute::default(),
                statements: vec![Statement::Return(Some(Expression {
                    sequences: vec![
                        Sequence::Variable {
                            cbuffer: 0,
                            variable: 0,
                        },
                        Sequence::Member {
                            member: 1,
                            hstruct: 4,
                        },
                        Sequence::Variable {
                            cbuffer: 0,
                            variable: 0,
                        },
                        Sequence::Member {
                            member: 2,
                            hstruct: 4,
                        },
                        Sequence::Member {
                            member: 0,
                            hstruct: 3,
                        },
                        Sequence::Operator {
                            arguments: 2,
                            operator: 43,
                        },
                        Sequence::Variable {
                            cbuffer: 0,
                            variable: 0,
                        },
                        Sequence::Member {
                            member: 2,
                            hstruct: 4,
                        },
                        Sequence::Member {
                            member: 1,
                            hstruct: 3,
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
                            arguments: 3,
                            value: ValueType {
                                class: 3,
                                data: 1,
                                cols: 4,
                                rows: 1,
                            },
                        },
                    ],
                }))],
            }),
        },
    )
}

fn matrix_vs_objects() -> [Object; 3] {
    let ia_mat = Object {
        name: Some(Text::from("IA_MAT")),
        sname: None,
        kind: INPUTLAYOUT,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::InputLayout(InputLayout {
            stride: 12,
            elements: vec![InputElement {
                sname: Some(Text::from("TexCoord")),
                sindex: 0,
                format: 1,
                count: 3,
                start: 0,
                offset: 0,
                instance: false,
            }],
        }),
    };
    let mat_in = struct_o(
        "MAT_IN",
        vec![vs_var(
            "m",
            4,
            1 | (1 << 4) | (3 << 8) | (1 << 20),
            Some("TEXCOORD"),
        )],
    );
    let vs_mat = make_fn(
        "VS_Mat",
        FunctionBody {
            arguments: 1,
            ret: scalar_v("ret", Some("SV_Position")),
            locals: vec![vs_var("I", 5, 8, None)],
            immediates: vec![0],
            statement: Some(Statement::Block {
                attribute: Attribute::default(),
                statements: vec![Statement::Return(Some(Expression {
                    sequences: vec![
                        Sequence::Variable {
                            cbuffer: 0,
                            variable: 0,
                        },
                        Sequence::Member {
                            member: 0,
                            hstruct: 8,
                        },
                        Sequence::Immediate {
                            value: ValueType {
                                class: 2,
                                data: 4,
                                cols: 1,
                                rows: 1,
                            },
                            offset: 0,
                        },
                        Sequence::Operator {
                            arguments: 2,
                            operator: 91,
                        },
                    ],
                }))],
            }),
        },
    );
    [ia_mat, mat_in, vs_mat]
}

fn discard_ps_object() -> Object {
    make_fn(
        "PS_Discard",
        FunctionBody {
            arguments: 1,
            ret: vec_v("ret", 1, 4, Some("SV_Target")),
            locals: vec![vec_v("c", 1, 4, Some("TEXCOORD"))],
            immediates: Vec::new(),
            statement: Some(Statement::Block {
                attribute: Attribute::default(),
                statements: vec![
                    Statement::Discard,
                    Statement::Return(Some(Expression {
                        sequences: vec![Sequence::Variable {
                            cbuffer: 0,
                            variable: 0,
                        }],
                    })),
                ],
            }),
        },
    )
}

fn build_fxc_regression_effect() -> Effect {
    let ps_f3 = make_fn(
        "PS_Float3",
        FunctionBody {
            arguments: 1,
            ret: vec_v("ret", 1, 3, Some("SV_Target")),
            locals: vec![vec_v("c", 1, 3, Some("TEXCOORD"))],
            immediates: Vec::new(),
            statement: Some(Statement::Block {
                attribute: Attribute::default(),
                statements: vec![Statement::Return(Some(Expression {
                    sequences: vec![Sequence::Variable {
                        cbuffer: 0,
                        variable: 0,
                    }],
                }))],
            }),
        },
    );
    let inner = struct_o("INNER", vec![vec_v("a", 1, 2, None), scalar_v("b", None)]);
    let vs_out = struct_o(
        "NESTED_OUT",
        vec![
            vec_v("pos", 1, 4, Some("SV_Position")),
            vec_v("iv", 4, 2, Some("TEXCOORD")),
            vs_var("sub", 5, 3, None),
        ],
    );
    let vs_nested = make_fn(
        "VS_Nested",
        FunctionBody {
            arguments: 0,
            ret: vs_var("ret", 5, 4, None),
            locals: vec![vs_var("O", 5, 4, None)],
            immediates: Vec::new(),
            statement: Some(Statement::Block {
                attribute: Attribute::default(),
                statements: vec![
                    Statement::Declaration {
                        variable: 0,
                        initializer: None,
                    },
                    Statement::Return(Some(Expression {
                        sequences: vec![Sequence::Variable {
                            cbuffer: 0,
                            variable: 0,
                        }],
                    })),
                ],
            }),
        },
    );
    let [ia_mat, mat_in, vs_mat] = matrix_vs_objects();
    Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(discard_ps_object()),
            Some(ps_f3),
            Some(inner),
            Some(vs_out),
            Some(vs_nested),
            Some(nested_ps_object()),
            Some(ia_mat),
            Some(mat_in),
            Some(vs_mat),
        ],
        string_pool: Vec::new(),
        fill: 0,
    }
}

fn find_fxc() -> Result<Option<PathBuf>, ddon_client_fs::fxc::FxcError> {
    match ddon_client_fs::FxcRunner::discover() {
        Ok(runner) => Ok(Some(runner.into_path())),
        Err(ddon_client_fs::fxc::FxcError::NotFound) => Ok(None),
        Err(err) => Err(err),
    }
}

fn run_fxc(fxc: &Path, dir: &Path, name: &str, target: &str, entry: &str, hlsl: &str) -> String {
    let src = dir.join(format!("{name}.hlsl"));
    let asm = dir.join(format!("{name}.asm"));
    std::fs::write(&src, hlsl).expect("write hlsl");
    let out = std::process::Command::new(fxc)
        .args(["/nologo", "/T", target, "/E", entry, "/Zpr", "/Fc"])
        .arg(&asm)
        .arg(&src)
        .output()
        .expect("run fxc");
    assert!(
        out.status.success(),
        "fxc failed for {name}:\n{}\n--- HLSL ---\n{hlsl}",
        String::from_utf8_lossy(&out.stderr)
    );
    std::fs::read_to_string(&asm).expect("read asm")
}

#[test]
fn fxc_compiles_encode_discard_and_float3_when_available() {
    let Some(fxc) = find_fxc().expect("discover fxc") else {
        return;
    };
    let dir = TempDir::new().expect("tempdir");
    let effect = build_fxc_regression_effect();
    let states = States::defaults(&effect);
    let et5 = RequestHead {
        layouts: [0; 4],
        encode_targets: 5,
    };
    let writer = effect.program_writer();

    let discard_src = writer
        .program_for_request(
            1,
            Stage::Pixel,
            &states,
            Some(&BridgeRequest {
                head: &et5,
                paired_entry: None,
            }),
        )
        .expect("discard ps");
    let discard_asm = run_fxc(
        &fxc,
        dir.path(),
        "discard",
        "ps_3_0",
        "PS_Discard",
        &discard_src.text,
    );
    assert!(discard_asm.contains("rsq "), "{discard_asm}");
    assert!(discard_asm.contains("rcp "), "{discard_asm}");

    let f3_src = writer
        .program_for_request(
            2,
            Stage::Pixel,
            &states,
            Some(&BridgeRequest {
                head: &et5,
                paired_entry: None,
            }),
        )
        .expect("f3 ps");
    let _ = run_fxc(
        &fxc,
        dir.path(),
        "float3",
        "ps_3_0",
        "PS_Float3",
        &f3_src.text,
    );
}

#[test]
fn fxc_compiles_nested_struct_and_matrix_inputs_when_available() {
    let Some(fxc) = find_fxc().expect("discover fxc") else {
        return;
    };
    let dir = TempDir::new().expect("tempdir");
    let effect = build_fxc_regression_effect();
    let states = States::defaults(&effect);
    let writer = effect.program_writer();
    let head0 = RequestHead {
        layouts: [0; 4],
        encode_targets: 0,
    };
    let nested_vs = writer
        .program_for_request(
            5,
            Stage::Vertex,
            &states,
            Some(&BridgeRequest {
                head: &head0,
                paired_entry: Some(6),
            }),
        )
        .expect("nested vs");
    let _ = run_fxc(
        &fxc,
        dir.path(),
        "nested_vs",
        "vs_3_0",
        "VS_Nested",
        &nested_vs.text,
    );
    let nested_ps = writer
        .program_for_request(
            6,
            Stage::Pixel,
            &states,
            Some(&BridgeRequest {
                head: &head0,
                paired_entry: None,
            }),
        )
        .expect("nested ps");
    let _ = run_fxc(
        &fxc,
        dir.path(),
        "nested_ps",
        "ps_3_0",
        "PS_Nested",
        &nested_ps.text,
    );

    let handle = (object_id(b"IA_MAT") << HANDLE_ID_SHIFT) | 7;
    let mat_head = RequestHead {
        layouts: [handle, 0xdead_beef, 0, 0],
        encode_targets: 0,
    };
    let mat_vs = writer
        .program_for_request(
            9,
            Stage::Vertex,
            &states,
            Some(&BridgeRequest {
                head: &mat_head,
                paired_entry: None,
            }),
        )
        .expect("mat vs");
    let _ = run_fxc(&fxc, dir.path(), "mat_vs", "vs_3_0", "VS_Mat", &mat_vs.text);
}
