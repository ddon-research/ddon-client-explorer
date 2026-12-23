//! Shader model 3 to HLSL decompilation equivalence-class tables: `rsq`/`rcp` `sqrt` folding,
//! `sincos` range-reduction collapsing, negated `def` literal subtraction, algebraic/rounding
//! folds, statement ordering, and control-flow/`defi`/`defb`/`vFace` lowering.
#![expect(
    clippy::expect_used,
    reason = "the test helpers fail the test through expect"
)]

use ddon_client_test::fixture::shader::sm3;
use ddon_schema::shader_package::hlsl;
use rstest::rstest;

pub(super) use sm3::{
    COLOROUT, CONST, CONSTBOOL, CONSTINT, END, INPUT, MISCTYPE, OUTPUT, PS_3_0, SWZ_XYZW as XYZW,
    TEMP, dst, encode_words as bytes, scalar_src, src_with as src, swz,
};

pub(super) fn op(opcode: u32, operands: &[u32]) -> Vec<u32> {
    sm3::op(opcode, 0, operands)
}

pub(super) fn pixel(body: &[Vec<u32>]) -> Vec<u8> {
    let mut words = vec![PS_3_0];
    words.extend(op(31, &[0x8000_0005, dst(INPUT, 0, 0xf)]));
    for instruction in body {
        words.extend(instruction);
    }
    words.push(END);
    bytes(&words)
}

pub(super) fn statements(code: &[u8]) -> Vec<String> {
    let text = hlsl::decompile(code).expect("decompiles");
    text.lines()
        .skip_while(|line| !line.starts_with('{'))
        .filter(|line| !line.trim_start().starts_with("float4 r"))
        .map(|line| line.trim().to_owned())
        .filter(|line| !matches!(line.as_str(), "{" | "}"))
        .collect()
}

#[derive(Clone, Copy)]
enum RsqRcpCase {
    VectorSqrt,
    LiveTemp,
    Saturated,
}

fn rsq_rcp_program(case: RsqRcpCase) -> (Vec<u8>, Vec<&'static str>) {
    match case {
        RsqRcpCase::VectorSqrt => (
            pixel(&[
                op(1, &[dst(TEMP, 0, 0xf), src(INPUT, 0, XYZW, 0)]),
                op(7, &[dst(TEMP, 0, 0x1), scalar_src(TEMP, 0, 0, 0)]),
                op(6, &[dst(COLOROUT, 0, 0x1), scalar_src(TEMP, 0, 0, 0)]),
                op(7, &[dst(TEMP, 0, 0x1), scalar_src(TEMP, 0, 1, 0)]),
                op(7, &[dst(TEMP, 0, 0x2), scalar_src(TEMP, 0, 2, 0)]),
                op(6, &[dst(COLOROUT, 0, 0x4), scalar_src(TEMP, 0, 1, 0)]),
                op(6, &[dst(COLOROUT, 0, 0x2), scalar_src(TEMP, 0, 0, 0)]),
                op(1, &[dst(COLOROUT, 0, 0x8), scalar_src(TEMP, 0, 3, 0)]),
            ]),
            vec!["r0 = v0;", "oC0.xyz = sqrt(r0.xyz);", "oC0.w = r0.w;"],
        ),
        RsqRcpCase::LiveTemp => (
            pixel(&[
                op(7, &[dst(TEMP, 0, 0x1), scalar_src(INPUT, 0, 0, 0)]),
                op(6, &[dst(TEMP, 1, 0x1), scalar_src(TEMP, 0, 0, 0)]),
                // Reads r0.x after the rsq+rcp pair: must not fold into sqrt.
                op(
                    5,
                    &[
                        dst(COLOROUT, 0, 0xf),
                        scalar_src(TEMP, 0, 0, 0),
                        scalar_src(TEMP, 1, 0, 0),
                    ],
                ),
            ]),
            vec!["r0.x = rsqrt(v0.x);", "oC0 = r0.xxxx / r0.x;"],
        ),
        RsqRcpCase::Saturated => (
            pixel(&[
                op(7, &[dst(TEMP, 0, 0x1), scalar_src(INPUT, 0, 0, 0)]),
                op(
                    6,
                    &[dst(COLOROUT, 0, 0x2) | (1 << 20), scalar_src(TEMP, 0, 0, 0)],
                ),
                op(7, &[dst(TEMP, 0, 0x1), scalar_src(INPUT, 0, 1, 0)]),
                op(
                    6,
                    &[dst(COLOROUT, 0, 0x4) | (1 << 20), scalar_src(TEMP, 0, 0, 0)],
                ),
            ]),
            vec!["oC0.yz = saturate(sqrt(v0.xy));"],
        ),
    }
}

#[rstest]
#[case::vector_sqrt(RsqRcpCase::VectorSqrt)]
#[case::live_temp(RsqRcpCase::LiveTemp)]
#[case::saturated(RsqRcpCase::Saturated)]
fn rsq_and_rcp_folding_table(#[case] case: RsqRcpCase) {
    let (code, expected) = rsq_rcp_program(case);
    assert_eq!(statements(&code), expected);
}

#[rstest]
#[case::mad(
    pixel(&[
        op(
            81,
            &[
                dst(CONST, 0, 0xf),
                0x3f80_0000, // 1.0
                0x3f00_0000, // 0.5
                0xbf80_0000, // -1.0
                0x8000_0000, // -0.0
            ],
        ),
        op(
            4,
            &[
                dst(COLOROUT, 0, 0x1),
                scalar_src(INPUT, 0, 0, 0),
                scalar_src(CONST, 0, 1, 1),
                scalar_src(CONST, 0, 0, 0),
            ],
        ),
        op(
            4,
            &[
                dst(COLOROUT, 0, 0x2),
                scalar_src(INPUT, 0, 1, 0),
                scalar_src(CONST, 0, 2, 1),
                scalar_src(CONST, 0, 3, 0),
            ],
        ),
    ]),
    vec!["oC0.x = 1.0 - v0.x * 0.5;", "oC0.y = v0.y * 1.0 + -0.0;"]
)]
#[case::add(
    pixel(&[
        op(81, &[dst(CONST, 0, 0xf), 0x3f80_0000, 0xbf80_0000, 0, 0]),
        op(
            2,
            &[
                dst(COLOROUT, 0, 0x1),
                scalar_src(INPUT, 0, 0, 0),
                scalar_src(CONST, 0, 0, 1),
            ],
        ),
        op(
            2,
            &[
                dst(COLOROUT, 0, 0x2),
                scalar_src(INPUT, 0, 1, 0),
                scalar_src(CONST, 0, 1, 1),
            ],
        ),
    ]),
    vec!["oC0.x = v0.x - 1.0;", "oC0.y = v0.y + 1.0;"]
)]
fn negated_def_literal_subtraction_table(#[case] code: Vec<u8>, #[case] expected: Vec<&str>) {
    assert_eq!(statements(&code), expected);
}

fn sincos_range_reduce_def(mul_bits: u32) -> Vec<u32> {
    op(
        81,
        &[
            dst(CONST, 0, 0xf),
            mul_bits,
            0x3f00_0000, // 0.5
            0x40c9_0fdb, // 2 * pi
            0xc049_0fdb, // -pi
        ],
    )
}

#[derive(Clone, Copy)]
enum SincosCase {
    DeadTempSin,
    InsideRepLoop,
    PairedXyInvTwoPi,
    PairedXyScaled,
}

fn sincos_reduce_ops() -> [Vec<u32>; 3] {
    [
        op(
            4,
            &[
                dst(TEMP, 0, 0x1),
                scalar_src(INPUT, 0, 0, 0),
                scalar_src(CONST, 0, 0, 0),
                scalar_src(CONST, 0, 1, 0),
            ],
        ),
        op(19, &[dst(TEMP, 0, 0x1), scalar_src(TEMP, 0, 0, 0)]),
        op(
            4,
            &[
                dst(TEMP, 0, 0x1),
                scalar_src(TEMP, 0, 0, 0),
                scalar_src(CONST, 0, 2, 0),
                scalar_src(CONST, 0, 3, 0),
            ],
        ),
    ]
}

fn sincos_loop_code(inv_two_pi: u32) -> Vec<u8> {
    pixel(&[
        sincos_range_reduce_def(inv_two_pi),
        op(48, &[dst(CONSTINT, 0, 0xf), 4, 0, 0, 0]),
        op(1, &[dst(TEMP, 2, 0x1), scalar_src(CONST, 0, 1, 0)]),
        op(38, &[scalar_src(CONSTINT, 0, 0, 0)]),
        op(1, &[dst(TEMP, 0, 0x8), scalar_src(INPUT, 0, 0, 0)]),
        op(
            4,
            &[
                dst(TEMP, 0, 0x8),
                scalar_src(TEMP, 0, 3, 0),
                scalar_src(CONST, 0, 0, 0),
                scalar_src(CONST, 0, 1, 0),
            ],
        ),
        op(19, &[dst(TEMP, 0, 0x8), scalar_src(TEMP, 0, 3, 0)]),
        op(
            4,
            &[
                dst(TEMP, 0, 0x8),
                scalar_src(TEMP, 0, 3, 0),
                scalar_src(CONST, 0, 2, 0),
                scalar_src(CONST, 0, 3, 0),
            ],
        ),
        op(37, &[dst(TEMP, 1, 0x2), scalar_src(TEMP, 0, 3, 0)]),
        op(
            2,
            &[
                dst(TEMP, 2, 0x1),
                scalar_src(TEMP, 2, 0, 0),
                scalar_src(TEMP, 1, 1, 0),
            ],
        ),
        op(39, &[]),
        op(1, &[dst(COLOROUT, 0, 0xf), scalar_src(TEMP, 2, 0, 0)]),
    ])
}

fn sincos_case_code(case: SincosCase) -> Vec<u8> {
    const INV_TWO_PI: u32 = 0x3e22_f983;
    match case {
        SincosCase::DeadTempSin => {
            let [a, b, c] = sincos_reduce_ops();
            pixel(&[
                sincos_range_reduce_def(INV_TWO_PI),
                a,
                b,
                c,
                op(37, &[dst(COLOROUT, 0, 0x2), scalar_src(TEMP, 0, 0, 0)]),
            ])
        }
        SincosCase::InsideRepLoop => sincos_loop_code(INV_TWO_PI),
        SincosCase::PairedXyInvTwoPi | SincosCase::PairedXyScaled => {
            let mul_bits = if matches!(case, SincosCase::PairedXyInvTwoPi) {
                INV_TWO_PI
            } else {
                0x3980_0000
            };
            let [a, b, c] = sincos_reduce_ops();
            pixel(&[
                sincos_range_reduce_def(mul_bits),
                a,
                b,
                c,
                op(37, &[dst(TEMP, 1, 0x3), scalar_src(TEMP, 0, 0, 0)]),
                op(1, &[dst(COLOROUT, 0, 0xf), src(TEMP, 1, XYZW, 0)]),
            ])
        }
    }
}

#[rstest]
#[case::dead_temp_sin(SincosCase::DeadTempSin, Some(vec!["oC0.y = sin(v0.x);"]), None)]
#[case::inside_rep_loop(
    SincosCase::InsideRepLoop,
    Some(vec![
        "r2.x = 0.5;",
        "[loop] for (int i0 = 0; i0 < 4; i0++) {",
        "r0.w = v0.x;",
        "r1.y = sin(r0.w);",
        "r2.x = r2.x + r1.y;",
        "oC0 = r2.xxxx;",
    ]),
    None
)]
#[case::paired_xy_inv_two_pi(
    SincosCase::PairedXyInvTwoPi,
    Some(vec!["sincos(v0.x, r1.y, r1.x);", "oC0 = r1;"]),
    None
)]
#[case::paired_xy_scaled(SincosCase::PairedXyScaled, None, Some("frac("))]
fn sincos_range_reduction_table(
    #[case] case: SincosCase,
    #[case] exact: Option<Vec<&str>>,
    #[case] must_contain: Option<&str>,
) {
    let stmts = statements(&sincos_case_code(case));
    if let Some(expected) = exact {
        assert_eq!(stmts, expected);
    }
    if let Some(needle) = must_contain {
        assert!(
            stmts.iter().any(|line| line.contains(needle)),
            "expected {needle:?} in {stmts:?}"
        );
    }
}

#[derive(Clone, Copy)]
enum ArithmeticCase {
    Normalize,
    Trunc,
    Floor,
    RcpMulDiv,
    CommutativeRcpMulAndNormalize,
    ReorderByDefRegisterAndLane,
}

fn trunc_case_code() -> Vec<u8> {
    pixel(&[
        op(81, &[dst(CONST, 0, 0xf), 0x3dcccccd, 0, 0, 0]),
        op(
            5,
            &[
                dst(TEMP, 0, 0x8),
                scalar_src(INPUT, 0, 0, 0),
                scalar_src(CONST, 0, 0, 0),
            ],
        ),
        op(19, &[dst(TEMP, 1, 0x8), scalar_src(TEMP, 0, 3, 0)]),
        op(
            2,
            &[
                dst(TEMP, 2, 0x1),
                scalar_src(TEMP, 0, 3, 0),
                scalar_src(TEMP, 1, 3, 1),
            ],
        ),
        op(
            12,
            &[
                dst(TEMP, 0, 0x8),
                scalar_src(TEMP, 0, 3, 0),
                scalar_src(TEMP, 0, 3, 1),
            ],
        ),
        op(
            12,
            &[
                dst(TEMP, 1, 0x8),
                scalar_src(TEMP, 1, 3, 1),
                scalar_src(TEMP, 1, 3, 0),
            ],
        ),
        op(
            4,
            &[
                dst(COLOROUT, 0, 0x1),
                scalar_src(TEMP, 0, 3, 0),
                scalar_src(TEMP, 1, 3, 0),
                scalar_src(TEMP, 2, 0, 0),
            ],
        ),
    ])
}

fn commutative_norm_code() -> Vec<u8> {
    pixel(&[
        op(6, &[dst(TEMP, 0, 0x8), scalar_src(INPUT, 0, 3, 0)]),
        op(
            5,
            &[
                dst(TEMP, 1, 0x7),
                src(INPUT, 0, XYZW, 0),
                scalar_src(TEMP, 0, 3, 0),
            ],
        ),
        op(
            8,
            &[
                dst(TEMP, 0, 0x1),
                src(TEMP, 1, XYZW, 0),
                src(TEMP, 1, XYZW, 0),
            ],
        ),
        op(7, &[dst(TEMP, 0, 0x1), scalar_src(TEMP, 0, 0, 0)]),
        op(
            5,
            &[
                dst(TEMP, 2, 0x7),
                scalar_src(TEMP, 0, 0, 0),
                src(TEMP, 1, XYZW, 0),
            ],
        ),
        op(1, &[dst(COLOROUT, 0, 0xf), src(TEMP, 2, XYZW, 0)]),
    ])
}

fn reorder_case_code() -> Vec<u8> {
    pixel(&[
        op(
            81,
            &[
                dst(CONST, 0, 0xf),
                0x4000_0000, // 2.0
                0xbf80_0000, // -1.0
                0x0000_0000, // 0.0
                0x3f80_0000, // 1.0
            ],
        ),
        op(1, &[dst(TEMP, 0, 0x3), src(CONST, 0, swz(2, 3, 2, 3), 0)]),
        op(
            4,
            &[
                dst(TEMP, 1, 0x7),
                src(INPUT, 0, XYZW, 0),
                scalar_src(CONST, 0, 0, 0),
                scalar_src(CONST, 0, 1, 0),
            ],
        ),
        op(
            2,
            &[
                dst(COLOROUT, 0, 0x7),
                src(TEMP, 1, XYZW, 0),
                src(TEMP, 0, swz(0, 1, 0, 1), 0),
            ],
        ),
    ])
}

fn arithmetic_case(case: ArithmeticCase) -> (Vec<u8>, Vec<&'static str>) {
    match case {
        ArithmeticCase::Normalize => (
            pixel(&[
                op(
                    8,
                    &[
                        dst(TEMP, 0, 0x1),
                        src(INPUT, 0, XYZW, 0),
                        src(INPUT, 0, XYZW, 0),
                    ],
                ),
                op(7, &[dst(TEMP, 0, 0x1), scalar_src(TEMP, 0, 0, 0)]),
                op(
                    5,
                    &[
                        dst(OUTPUT, 1, 0x7),
                        scalar_src(TEMP, 0, 0, 0),
                        src(INPUT, 0, XYZW, 0),
                    ],
                ),
            ]),
            vec!["o1.xyz = normalize(v0.xyz);"],
        ),
        ArithmeticCase::Trunc => (trunc_case_code(), vec!["oC0.x = trunc(v0.x * 0.1);"]),
        ArithmeticCase::Floor => (
            pixel(&[
                op(81, &[dst(CONST, 0, 0xf), 0x4700_0000, 0, 0, 0]),
                op(
                    5,
                    &[
                        dst(TEMP, 0, 0x1),
                        scalar_src(CONST, 0, 0, 0),
                        scalar_src(INPUT, 0, 3, 0),
                    ],
                ),
                op(19, &[dst(TEMP, 0, 0x2), scalar_src(TEMP, 0, 0, 0)]),
                op(
                    2,
                    &[
                        dst(COLOROUT, 0, 0x1),
                        scalar_src(TEMP, 0, 1, 1),
                        scalar_src(TEMP, 0, 0, 0),
                    ],
                ),
            ]),
            vec!["oC0.x = floor(32768.0 * v0.w);"],
        ),
        ArithmeticCase::RcpMulDiv => (
            pixel(&[
                op(6, &[dst(TEMP, 0, 0x8), scalar_src(INPUT, 0, 3, 0)]),
                op(
                    5,
                    &[
                        dst(COLOROUT, 0, 0x7),
                        scalar_src(TEMP, 0, 3, 0),
                        src(INPUT, 0, XYZW, 0),
                    ],
                ),
            ]),
            vec!["oC0.xyz = v0.xyz / v0.w;"],
        ),
        ArithmeticCase::CommutativeRcpMulAndNormalize => (
            commutative_norm_code(),
            vec![
                "r1.xyz = v0.xyz / v0.w;",
                "r2.xyz = normalize(r1.xyz);",
                "oC0 = r2;",
            ],
        ),
        ArithmeticCase::ReorderByDefRegisterAndLane => (
            reorder_case_code(),
            vec![
                "r1.xyz = v0.xyz * float3(2.0, 2.0, 2.0) + float3(-1.0, -1.0, -1.0);",
                "r0.xy = float2(0.0, 1.0);",
                "oC0.xyz = r1.xyz + r0.xyx;",
            ],
        ),
    }
}

#[rstest]
#[case::normalize(ArithmeticCase::Normalize)]
#[case::trunc(ArithmeticCase::Trunc)]
#[case::floor(ArithmeticCase::Floor)]
#[case::rcp_mul_div(ArithmeticCase::RcpMulDiv)]
#[case::commutative_rcp_mul_and_normalize(ArithmeticCase::CommutativeRcpMulAndNormalize)]
#[case::reorder_by_def_register_and_lane(ArithmeticCase::ReorderByDefRegisterAndLane)]
fn arithmetic_and_ordering_folds_table(#[case] case: ArithmeticCase) {
    let (code, expected) = arithmetic_case(case);
    assert_eq!(statements(&code), expected);
}

#[rstest]
#[case::rep_leading_breakc(
    pixel(&[
        op(48, &[dst(CONSTINT, 0, 0xf), 255, 0, 0, 0]),
        op(38, &[scalar_src(CONSTINT, 0, 0, 0)]),
        op(
            0x0003_002d,
            &[scalar_src(TEMP, 0, 0, 0), scalar_src(INPUT, 0, 0, 0)],
        ),
        op(1, &[dst(COLOROUT, 0, 0xf), src(INPUT, 0, XYZW, 0)]),
        op(39, &[]),
    ]),
    vec![
        "[loop] for (int i0 = 0; i0 < 255 && (r0.x < v0.x); i0++) {",
        "oC0 = v0;",
    ]
)]
#[case::self_negated_cmp(
    pixel(&[
        op(
            0x0005_0029,
            &[scalar_src(TEMP, 0, 0, 0), scalar_src(TEMP, 0, 0, 1)],
        ),
        op(1, &[dst(COLOROUT, 0, 0xf), src(INPUT, 0, XYZW, 0)]),
        op(43, &[]),
    ]),
    vec!["[branch] if (r0.x != 0.0) {", "oC0 = v0;"]
)]
#[case::vface_strict_gt_zero(
    pixel(&[
        op(81, &[dst(CONST, 0, 0xf), 0x3f80_0000, 0xbf80_0000, 0, 0]),
        op(
            88,
            &[
                dst(COLOROUT, 0, 0x1),
                scalar_src(MISCTYPE, 1, 0, 0),
                scalar_src(CONST, 0, 0, 0),
                scalar_src(CONST, 0, 1, 0),
            ],
        ),
    ]),
    vec!["oC0.x = (vFace.x > 0 ? 1.0 : -1.0);"]
)]
fn control_flow_and_cmp_lowering_table(#[case] code: Vec<u8>, #[case] expected: Vec<&str>) {
    assert_eq!(statements(&code), expected);
}

#[test]
fn defi_and_defb_literals_render_cleanly() {
    let code = pixel(&[
        op(48, &[dst(CONSTINT, 0, 0xf), 3, 0, 0, 0]),
        op(47, &[dst(CONSTBOOL, 0, 0xf), 1, 0, 0, 0]),
        op(0x0000_0028, &[scalar_src(CONSTBOOL, 0, 0, 0)]), // if b0
        op(38, &[scalar_src(CONSTINT, 0, 0, 0)]),           // rep i0
        op(1, &[dst(COLOROUT, 0, 0xf), src(INPUT, 0, XYZW, 0)]),
        op(39, &[]),
        op(43, &[]),
    ]);
    let text = hlsl::decompile(&code).expect("decompiles");
    assert!(
        text.contains(
            "    [branch] if (true) {\n        [loop] for (int i0 = 0; i0 < 3; i0++) {\n            oC0 = v0;\n        }\n    }\n"
        ),
        "{text}"
    );
}

#[test]
fn break_inside_rep_prevents_unsafe_temp_elimination() {
    let code = pixel(&[
        op(48, &[dst(CONSTINT, 0, 0xf), 4, 0, 0, 0]),
        op(38, &[scalar_src(CONSTINT, 0, 0, 0)]),
        op(6, &[dst(TEMP, 0, 0x8), scalar_src(INPUT, 0, 3, 0)]),
        op(
            5,
            &[
                dst(TEMP, 1, 0x7),
                src(INPUT, 0, XYZW, 0),
                scalar_src(TEMP, 0, 3, 0),
            ],
        ),
        op(44, &[]), // break: r0.w may be live after endrep
        op(1, &[dst(TEMP, 0, 0x8), scalar_src(INPUT, 0, 0, 0)]),
        op(39, &[]),
        op(1, &[dst(COLOROUT, 0, 0xf), src(TEMP, 0, XYZW, 0)]),
    ]);
    let stmts = statements(&code);
    assert!(
        stmts.iter().any(|line| line == "r0.w = 1.0 / v0.w;"),
        "must not fold r0.w across break: {stmts:?}"
    );
}

#[test]
fn ifc_operand_keeps_temp_live_across_control_flow() {
    // ifc_gt (41 | (1 << 16)) reads r0.x after r0.x is computed and before it dies.
    let ifc_gt = 0x29 | (1 << 16);
    let code = pixel(&[
        op(48, &[dst(CONSTINT, 0, 0xf), 2, 0, 0, 0]),
        op(38, &[scalar_src(CONSTINT, 0, 0, 0)]), // rep i0
        op(6, &[dst(TEMP, 0, 0x1), scalar_src(INPUT, 0, 0, 0)]), // r0.x = 1 / v0.x
        op(
            ifc_gt,
            &[scalar_src(TEMP, 0, 0, 0), scalar_src(INPUT, 0, 1, 0)],
        ),
        op(1, &[dst(TEMP, 0, 0x1), scalar_src(INPUT, 0, 2, 0)]),
        op(1, &[dst(COLOROUT, 0, 0xf), src(INPUT, 0, XYZW, 0)]),
        op(42, &[]), // else
        op(1, &[dst(TEMP, 0, 0x1), scalar_src(INPUT, 0, 3, 0)]),
        op(1, &[dst(COLOROUT, 0, 0xf), src(INPUT, 1, XYZW, 0)]),
        op(43, &[]), // endif
        op(39, &[]), // endrep
    ]);
    let stmts = statements(&code);
    assert!(
        stmts.iter().any(|line| line == "r0.x = 1.0 / v0.x;"),
        "must keep r0.x live for ifc condition: {stmts:?}"
    );
    assert!(
        stmts.iter().any(|line| line.contains("if (r0.x")),
        "must emit ifc referencing r0.x: {stmts:?}"
    );
}
