//! Unit tests for the 6 Direct3D 9 shader-bridge transforms via `ProgramWriter::program_for_request`
//! and backward compatibility of `ProgramWriter::program_for_stage`.

use ddon_schema::Text;
use ddon_schema::shader::{
    Attribute, BridgeRequest, ConstantBuffer, Effect, Expression, FUNCTION, FunctionBody,
    FunctionObject, INPUTLAYOUT, InputElement, InputLayout, Object, ObjectBody, STRUCT, Sequence,
    Stage, Statement, Structure, TEXTURE, Texture, Variable, object_id,
};
use ddon_schema::shader_package::key::{RequestHead, States};
use rstest::rstest;

pub(super) const HANDLE_ID_SHIFT: u32 = 12;

pub(super) fn var(
    name: &str,
    ctype: u8,
    type_info: u32,
    sname: Option<&str>,
    sindex: u8,
) -> Variable {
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

pub(super) fn scalar_var(name: &str, sname: Option<&str>, sindex: u8) -> Variable {
    var(name, 2, 1 | (1 << 4) | (1 << 8) | (1 << 20), sname, sindex)
}

pub(super) fn vec_var(name: &str, cols: u8, sname: Option<&str>, sindex: u8) -> Variable {
    var(
        name,
        3,
        1 | (u32::from(cols) << 4) | (1 << 8) | (1 << 20),
        sname,
        sindex,
    )
}

pub(super) fn array_vec_var(
    name: &str,
    cols: u8,
    elements: u32,
    sname: Option<&str>,
    sindex: u8,
) -> Variable {
    var(
        name,
        3,
        1 | (u32::from(cols) << 4) | (1 << 8) | (elements << 20),
        sname,
        sindex,
    )
}

pub(super) fn struct_var(name: &str, slot: u32) -> Variable {
    var(name, 5, slot, None, 0)
}

pub(super) fn struct_obj(name: &str, members: Vec<Variable>) -> Object {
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

pub(super) fn fn_obj(name: &str, body: FunctionBody) -> Object {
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

pub(super) fn block(statements: Vec<Statement>) -> Statement {
    Statement::Block {
        attribute: Attribute::default(),
        statements,
    }
}

pub(super) fn head_zero() -> RequestHead {
    RequestHead {
        layouts: [0; 4],
        encode_targets: 0,
    }
}

#[rstest]
#[case::vec2(2, "(__vpos_pos + 0.5)")]
#[case::vec3(3, "float3((__vpos_pos + 0.5), 0.0)")]
#[case::vec4(4, "float4((__vpos_pos + 0.5), 0.0, 1.0)")]
fn transform1_vpos_adds_half_pixel_and_preserves_legacy_stage(
    #[case] cols: u8,
    #[case] expected_rhs: &str,
) {
    let ps_fn = fn_obj(
        "PS_Main",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![vec_var("pos", cols, Some("SV_Position"), 0)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(Expression {
                sequences: vec![
                    Sequence::Variable {
                        cbuffer: 0,
                        variable: 0,
                    },
                    Sequence::Subscript {
                        cols: 2,
                        rows: 1,
                        count: 2,
                        components: [0, 1, 0, 0],
                    },
                ],
            }))])),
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
    let bridge = BridgeRequest {
        head: &head,
        paired_entry: None,
    };
    let src = effect
        .program_writer()
        .program_for_request(1, Stage::Pixel, &states, Some(&bridge))
        .expect("writes bridge");
    assert!(
        src.text.contains("float2 __vpos_pos : VPOS"),
        "{}",
        src.text
    );
    assert!(src.text.contains(expected_rhs), "{}", src.text);
    assert!(!src.text.contains("COLOR0"), "{}", src.text);

    // Legacy `program_for_stage` stays untouched.
    let legacy = effect
        .program_writer()
        .program_for_stage(1, Stage::Pixel, &states)
        .expect("writes legacy");
    assert!(!legacy.text.contains("+ 0.5"), "{}", legacy.text);
}

fn svpos_zw_pair_effect() -> Effect {
    let vs_out = struct_obj(
        "VS_OUT",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            vec_var("uv", 2, Some("TEXCOORD"), 0),
        ],
    );
    let vs_fn = fn_obj(
        "VS_Main",
        FunctionBody {
            arguments: 1,
            ret: struct_var("ret", 1),
            locals: vec![
                vec_var("in_pos", 4, Some("POSITION"), 0),
                struct_var("O", 1),
            ],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(Expression {
                sequences: vec![Sequence::Variable {
                    cbuffer: 0,
                    variable: 1,
                }],
            }))])),
        },
    );
    let ps_fn = fn_obj(
        "PS_Main",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![struct_var("I", 1)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(Expression {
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
                        cols: 4,
                        rows: 1,
                        count: 2,
                        components: [2, 3, 0, 0],
                    },
                ],
            }))])),
        },
    );
    Effect {
        shader_version: 0,
        objects: vec![None, Some(vs_out), Some(vs_fn), Some(ps_fn)],
        string_pool: Vec::new(),
        fill: 0,
    }
}

#[test]
fn transform1_and_6_inject_color0_when_ps_reads_svpos_zw() {
    let effect = svpos_zw_pair_effect();
    let states = States::defaults(&effect);
    let head = head_zero();

    let vs_src = effect
        .program_writer()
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
    assert!(
        vs_src.text.contains("float2 fScreenHalfPixelOffset;"),
        "{}",
        vs_src.text
    );
    assert!(
        vs_src.text.contains("float2 __svpos_zw : COLOR0;"),
        "{}",
        vs_src.text
    );
    assert!(
        vs_src.text.contains("__out.__svpos_zw = __out.__pos.zw;"),
        "{}",
        vs_src.text
    );
    assert!(
        vs_src
            .text
            .contains("__out.__pos.x -= fScreenHalfPixelOffset.x * __out.__pos.w;"),
        "{}",
        vs_src.text
    );
    assert!(
        vs_src
            .text
            .contains("__out.__pos.y += fScreenHalfPixelOffset.y * __out.__pos.w;"),
        "{}",
        vs_src.text
    );
    // Dead `uv` pruned from VS because PS only reads `I.pos.zw`.
    assert!(!vs_src.text.contains("__tc"), "{}", vs_src.text);

    let ps_src = effect
        .program_writer()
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
    assert!(
        ps_src
            .text
            .contains("struct __BRIDGE_PS_VS_OUT\n{\n    float2 __svpos_zw : COLOR0;"),
        "{}",
        ps_src.text
    );
    assert!(
        ps_src
            .text
            .contains("float4((__in_I.pos + 0.5), __in_I.__svpos_zw.x, __in_I.__svpos_zw.y)"),
        "{}",
        ps_src.text
    );
}

#[rstest]
#[case::srgb(0x80, "__ddon_decode_tex_80")]
#[case::nm2(0x03, "__ddon_decode_tex_03")]
#[case::gray(0x05, "__ddon_decode_tex_05")]
#[case::gray_srgb(0x85, "__ddon_decode_tex_85")]
#[case::ycca(0x15, "__ddon_decode_tex_15")]
#[case::ycca_srgb(0x16, "__ddon_decode_tex_16")]
#[case::rgbi(0x08, "__ddon_decode_tex_08")]
#[case::rgbi_srgb(0x88, "__ddon_decode_tex_88")]
fn transform3_texture_crc_emits_only_used_decode_helper(#[case] mode: u32, #[case] helper: &str) {
    let tex = Object {
        name: Some(Text::from("tMap")),
        sname: None,
        kind: TEXTURE,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Texture(Texture {
            ttype: 2,
            bits: 0,
            values: [0.0; 4],
            annotations: Vec::new(),
        }),
    };
    let ps_fn = fn_obj(
        "PS_Tex",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![vec_var("uv", 2, Some("TEXCOORD"), 0)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(Expression {
                sequences: vec![
                    Sequence::Variable {
                        cbuffer: 1,
                        variable: 0,
                    },
                    Sequence::System {
                        kind: 1,
                        object: 0,
                        texture: 1,
                    },
                    Sequence::Variable {
                        cbuffer: 0,
                        variable: 0,
                    },
                    Sequence::Method {
                        arguments: 2,
                        function: 96,
                    },
                ],
            }))])),
        },
    );
    let ss_obj = Object {
        name: Some(Text::from("SSLinear")),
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
    let effect = Effect {
        shader_version: 0,
        objects: vec![Some(ss_obj), Some(tex), Some(ps_fn)],
        string_pool: Vec::new(),
        fill: 0,
    };
    let mut states = States::defaults(&effect);
    states.set(1, mode).expect("set tex crc");
    let head = head_zero();
    let src = effect
        .program_writer()
        .program_for_request(
            2,
            Stage::Pixel,
            &states,
            Some(&BridgeRequest {
                head: &head,
                paired_entry: None,
            }),
        )
        .expect("writes");
    assert!(
        src.text.contains(&format!("float4 {helper}(")),
        "{}",
        src.text
    );
    assert!(
        src.text.contains(&format!("{helper}(tex2D(")),
        "{}",
        src.text
    );
    let count = src.text.matches("__ddon_decode_tex_").count();
    assert_eq!(count, 2, "only 1 def + 1 call expected:\n{}", src.text);
}

// Distinct mode helper emission is covered by shader_bridge_encode; this table checks
// that single-nibble MRT dispatch wraps oC0 only and injects __svpos_zw only for depth24.
#[rstest]
#[case::srgb(0x5, "__ddon_encode_05")]
#[case::depth24(0xa, "__ddon_encode_0a")]
fn transform4_encode_targets_wraps_oc0_only(#[case] et: u32, #[case] helper: &str) {
    let cbuffer = Object {
        name: Some(Text::from("CBTest")),
        sname: None,
        kind: 0,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::ConstantBuffer(ConstantBuffer {
            id: 1,
            variables: vec![
                scalar_var("fHDRCompressEncode", None, 0),
                scalar_var("fStencilRef", None, 0),
            ],
            initial_values: Vec::new(),
        }),
    };
    let mrt_out = struct_obj(
        "MRT_OUT",
        vec![
            vec_var("c0", 4, Some("SV_Target"), 0),
            vec_var("c1", 4, Some("SV_Target"), 1),
        ],
    );
    let ps_fn = fn_obj(
        "PS_MRT",
        FunctionBody {
            arguments: 0,
            ret: struct_var("ret", 2),
            locals: vec![struct_var("O", 2)],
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
        objects: vec![None, Some(cbuffer), Some(mrt_out), Some(ps_fn)],
        string_pool: Vec::new(),
        fill: 0,
    };
    let states = States::defaults(&effect);
    let head = RequestHead {
        layouts: [0; 4],
        encode_targets: et,
    };
    let src = effect
        .program_writer()
        .program_for_request(
            3,
            Stage::Pixel,
            &states,
            Some(&BridgeRequest {
                head: &head,
                paired_entry: None,
            }),
        )
        .expect("writes");
    assert!(src.text.contains(helper), "{}", src.text);
    assert!(src.text.contains("__out.c0 = "), "{}", src.text);
    assert!(!src.text.contains("__out.c1 = "), "{}", src.text);
    if et == 0xa {
        assert!(
            src.text.contains("float2 __svpos_zw : COLOR0"),
            "{}",
            src.text
        );
    }
}

pub(super) fn playout_elem(sname: &str, format: u8, count: u8, offset: u16) -> InputElement {
    InputElement {
        sname: Some(Text::from(sname)),
        sindex: 0,
        format,
        count,
        start: 0,
        offset,
        instance: false,
    }
}

pub(super) fn playout_obj(name: &str, stride: u16, elements: Vec<InputElement>) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: INPUTLAYOUT,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::InputLayout(InputLayout { stride, elements }),
    }
}

#[test]
fn transform5_playout_copacks_elements_and_decompresses_ief() {
    let layout_obj = playout_obj(
        "IA_TEST",
        24,
        vec![
            playout_elem("Position", 1, 3, 0),
            playout_elem("Normal", 9, 3, 12),
            playout_elem("Occlusion", 10, 1, 15),
            playout_elem("VertexColor", 13, 3, 16),
            playout_elem("Joint", 4, 2, 20),
        ],
    );
    let vs_in = struct_obj(
        "VS_IN",
        vec![
            vec_var("position", 3, Some("Position"), 0),
            vec_var("normal", 3, Some("Normal"), 0),
            scalar_var("occlusion", Some("Occlusion"), 0),
            vec_var("vcolor", 3, Some("VertexColor"), 0),
            vec_var("joints", 2, Some("Joint"), 0),
        ],
    );
    let vs_fn = fn_obj(
        "VS_Main",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Position"), 0),
            locals: vec![struct_var("I", 2)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(Expression {
                sequences: vec![
                    Sequence::Variable {
                        cbuffer: 0,
                        variable: 0,
                    },
                    Sequence::Member {
                        member: 0,
                        hstruct: 2,
                    },
                ],
            }))])),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![None, Some(layout_obj), Some(vs_in), Some(vs_fn)],
        string_pool: Vec::new(),
        fill: 0,
    };
    let handle = (object_id(b"IA_TEST") << HANDLE_ID_SHIFT) | 1;
    let states = States::defaults(&effect);
    let head = RequestHead {
        layouts: [handle, 0, 0, 0],
        encode_targets: 0,
    };
    let src = effect
        .program_writer()
        .program_for_request(
            3,
            Stage::Vertex,
            &states,
            Some(&BridgeRequest {
                head: &head,
                paired_entry: None,
            }),
        )
        .expect("writes");
    assert!(
        src.text.contains("float3 __v0 : POSITION0;"),
        "{}",
        src.text
    );
    assert!(src.text.contains("float4 __v1 : NORMAL0;"), "{}", src.text);
    assert!(src.text.contains("float3 __v2 : TANGENT0;"), "{}", src.text);
    assert!(
        src.text.contains("float2 __v3 : BINORMAL0;"),
        "{}",
        src.text
    );
    assert!(src.text.contains("* 2.0 - 1.0"), "{}", src.text);
    assert!(src.text.contains("1.001 -"), "{}", src.text);
    assert!(src.text.contains("+ 32768.0"), "{}", src.text);
}

#[test]
fn transform6_packs_arrays_then_size_descending_and_treats_color_as_texcoord() {
    let vs_out = struct_obj(
        "OUT",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            scalar_var("occ", Some("OCCLUSION"), 0),
            array_vec_var("arr", 4, 8, Some("TEXCOORD"), 0),
            vec_var("col", 4, Some("COLOR"), 0),
            vec_var("norm", 3, Some("NORMAL"), 0),
        ],
    );
    let vs_fn = fn_obj(
        "VS_Pack",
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
    // Array gets TEXCOORD0..7 (`__tc_arr0[8] : TEXCOORD`), `col` (4) -> TEXCOORD8, `norm` (3) + `occ` (1) -> TEXCOORD9.
    assert!(
        src.text.contains("float4 __tc_arr0[8] : TEXCOORD;"),
        "{}",
        src.text
    );
    assert!(
        src.text.contains("float4 __tc8 : TEXCOORD8;"),
        "{}",
        src.text
    );
    assert!(
        src.text.contains("float4 __tc9 : TEXCOORD9;"),
        "{}",
        src.text
    );
    let wrapper_part = src.text.split("struct __OUT_OUT").nth(1).unwrap_or("");
    assert!(!wrapper_part.contains(": COLOR"), "{wrapper_part}");
}

#[test]
fn matrix_float3x1_input_and_invalid_secondary_layout_recover_cleanly() {
    let layout_obj = playout_obj("IA_MAT", 12, vec![playout_elem("TexCoord", 1, 3, 0)]);
    let mat_var = var(
        "m",
        4,
        1 | (1 << 4) | (3 << 8) | (1 << 20),
        Some("TEXCOORD"),
        0,
    );
    let vs_in = struct_obj("VS_IN", vec![mat_var]);
    let vs_fn = fn_obj(
        "VS_Mat",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Position"), 0),
            locals: vec![struct_var("I", 2)],
            immediates: Vec::new(),
            statement: Some(block(vec![Statement::Return(Some(Expression {
                sequences: vec![
                    Sequence::Variable {
                        cbuffer: 0,
                        variable: 0,
                    },
                    Sequence::Member {
                        member: 0,
                        hstruct: 2,
                    },
                ],
            }))])),
        },
    );
    let effect = Effect {
        shader_version: 0,
        objects: vec![None, Some(layout_obj), Some(vs_in), Some(vs_fn)],
        string_pool: Vec::new(),
        fill: 0,
    };
    let handle = (object_id(b"IA_MAT") << HANDLE_ID_SHIFT) | 1;
    let states = States::defaults(&effect);
    let head = RequestHead {
        layouts: [handle, 0xdead_beef, 0, 0],
        encode_targets: 0,
    };
    let src = effect
        .program_writer()
        .program_for_request(
            3,
            Stage::Vertex,
            &states,
            Some(&BridgeRequest {
                head: &head,
                paired_entry: None,
            }),
        )
        .expect("writes");
    assert!(src.text.contains("struct __BRIDGE_VS_IN"), "{}", src.text);
    assert!(src.text.contains("I.m._m00 = __in.__v0.x;"), "{}", src.text);
    assert!(src.text.contains("I.m._m10 = __in.__v0.y;"), "{}", src.text);
    assert!(src.text.contains("I.m._m20 = __in.__v0.z;"), "{}", src.text);
    assert!(!src.text.contains(".x.x"), "{}", src.text);
}
