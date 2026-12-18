//! Unit tests for Direct3D 9 `FOutputEncode*` output-encode dispatch and MRT COLOR0 placement.

use super::shader_bridge::{block, fn_obj, scalar_var, struct_obj, struct_var, vec_var};
use super::shader_bridge_lowering::{cbuffer_obj, render_program};
use ddon_schema::shader::{
    BridgeRequest, Effect, Expression, FunctionBody, Sequence, Stage, Statement,
};
use ddon_schema::shader_package::key::{RequestHead, States};
use rstest::rstest;

#[rstest]
#[case::none(0x0, None, "")]
#[case::rcrgb(0x1, Some("__ddon_encode_01"), "fHDRCompressEncode")]
#[case::rrrgbi(0x2, Some("__ddon_encode_02"), "fHDRRelativeEncode")]
#[case::rrrgb(0x3, Some("__ddon_encode_03"), "fHDRRelativeEncode")]
#[case::rgbi(0x4, Some("__ddon_encode_04"), "float y = max")]
#[case::srgb(0x5, Some("__ddon_encode_05"), "sqrt(color.xyz)")]
#[case::srgb_rcrgb(0x6, Some("__ddon_encode_06"), "fHDRCompressEncode")]
#[case::srgb_rrrgbi(0x7, Some("__ddon_encode_07"), "fHDRRelativeEncode")]
#[case::srgb_rrrgb(0x8, Some("__ddon_encode_08"), "fHDRRelativeEncode")]
#[case::srgb_rgbi(0x9, Some("__ddon_encode_09"), "sqrt(color.xyz * y)")]
#[case::depth24(0xa, Some("__ddon_encode_0a"), "65025.0")]
#[case::normal(
    0xb,
    Some("__ddon_encode_0b"),
    "normalize(color.xyz) * 0.5 + 128.0 / 255.0"
)]
#[case::variance(0xc, Some("__ddon_encode_0c"), "float4(color.xy, 0.0, 1.0)")]
#[case::zero(0xd, Some("__ddon_encode_0d"), "float4(0.0, 0.0, 0.0, 0.0)")]
fn all_14_encode_modes_emit_expected_helper(
    #[case] mode: u32,
    #[case] helper: Option<&str>,
    #[case] expected_body: &str,
) {
    let cbuffer = cbuffer_obj(
        "CBTest",
        1,
        vec![
            scalar_var("fHDRCompressEncode", None, 0),
            scalar_var("fHDRRelativeEncode", None, 0),
            scalar_var("fStencilRef", None, 0),
        ],
    );
    let ps_fn = fn_obj(
        "PS_Single",
        FunctionBody {
            arguments: 1,
            ret: vec_var("ret", 4, Some("SV_Target"), 0),
            locals: vec![vec_var("c", 4, Some("TEXCOORD"), 0)],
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
        objects: vec![None, Some(cbuffer), Some(ps_fn)],
        string_pool: Vec::new(),
        fill: 0,
    };
    let states = States::defaults(&effect);
    let head = RequestHead {
        layouts: [0; 4],
        encode_targets: mode,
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
    match helper {
        Some(name) => {
            assert!(
                src.text.contains(&format!("float4 {name}(")),
                "{}",
                src.text
            );
            assert!(src.text.contains(expected_body), "{}", src.text);
        }
        None => assert!(!src.text.contains("__ddon_encode_"), "{}", src.text),
    }
}

fn mrt_effect() -> Effect {
    let ps_in = struct_obj(
        "PS_IN",
        vec![
            vec_var("pos", 4, Some("SV_Position"), 0),
            vec_var("uv", 2, Some("TEXCOORD"), 0),
        ],
    );
    let mrt_out = struct_obj(
        "MRT_OUT",
        vec![
            vec_var("c0", 4, Some("SV_Target"), 0),
            vec_var("c1", 4, Some("SV_Target"), 1),
            vec_var("c2", 4, Some("SV_Target"), 2),
            vec_var("c3", 4, Some("SV_Target"), 3),
        ],
    );
    let ps_fn = fn_obj(
        "PS_MRT",
        FunctionBody {
            arguments: 1,
            ret: struct_var("ret", 2),
            locals: vec![struct_var("I", 1), struct_var("O", 2)],
            immediates: Vec::new(),
            statement: Some(block(vec![
                Statement::Expression(Expression {
                    sequences: vec![
                        Sequence::Variable {
                            cbuffer: 0,
                            variable: 0,
                        },
                        Sequence::Member {
                            member: 1,
                            hstruct: 1,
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
    Effect {
        shader_version: 0,
        objects: vec![None, Some(ps_in), Some(mrt_out), Some(ps_fn)],
        string_pool: Vec::new(),
        fill: 0,
    }
}

#[test]
fn mrt_nibble_dispatch_dedupes_helpers_and_places_color0_inside_struct() {
    let effect = mrt_effect();
    let states = States::defaults(&effect);
    // RT0=0x5 (sRGB), RT1=0x5 (sRGB, deduped), RT2=0xa (Depth24), RT3=0x0 (none).
    let head = RequestHead {
        layouts: [0; 4],
        encode_targets: 0x0a55,
    };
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

    assert_eq!(src.text.matches("float4 __ddon_encode_05(").count(), 1);
    assert!(
        src.text.contains("__out.c0 = __ddon_encode_05(__out.c0);"),
        "{}",
        src.text
    );
    assert!(
        src.text.contains("__out.c1 = __ddon_encode_05(__out.c1);"),
        "{}",
        src.text
    );
    assert!(
        src.text
            .contains("__out.c2 = __ddon_encode_0a(__in_I.__svpos_zw);"),
        "{}",
        src.text
    );
    assert!(!src.text.contains("__out.c3 = "), "{}", src.text);
    assert!(
        src.text
            .contains("struct __BRIDGE_PS_PS_IN\n{\n    float2 __svpos_zw : COLOR0;"),
        "{}",
        src.text
    );
}
