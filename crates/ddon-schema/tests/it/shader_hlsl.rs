//! Shader model 3 to HLSL decompilation: `sqrt` (`rsq` + `rcp`), `sincos` range-reduction
//! collapsing, `mad` negated-literal preservation, and `def`/`defi`/`defb` literals.
#![expect(
    clippy::expect_used,
    reason = "the test helpers fail the test through expect"
)]

use ddon_schema::shader_package::hlsl;

pub(super) const END: u32 = 0x0000_ffff;
const PS_3_0: u32 = 0xffff_0300;
pub(super) const XYZW: u32 = 0xe4;
pub(super) const TEMP: u32 = 0;
pub(super) const INPUT: u32 = 1;
pub(super) const CONST: u32 = 2;
pub(super) const OUTPUT: u32 = 6;
pub(super) const CONSTINT: u32 = 7;
pub(super) const COLOROUT: u32 = 8;
const CONSTBOOL: u32 = 14;
const MISCTYPE: u32 = 17;

pub(super) fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn register(kind: u32, number: u32) -> u32 {
    0x8000_0000 | ((kind & 7) << 28) | ((kind & 0x18) << 8) | number
}

pub(super) fn dst(kind: u32, number: u32, mask: u32) -> u32 {
    register(kind, number) | (mask << 16)
}

pub(super) fn src(kind: u32, number: u32, swizzle: u32, modifier: u32) -> u32 {
    register(kind, number) | (swizzle << 16) | (modifier << 24)
}

fn swz(x: u32, y: u32, z: u32, w: u32) -> u32 {
    x | (y << 2) | (z << 4) | (w << 6)
}

pub(super) fn scalar_src(kind: u32, number: u32, comp: u32, modifier: u32) -> u32 {
    src(kind, number, swz(comp, comp, comp, comp), modifier)
}

pub(super) fn op(opcode: u32, operands: &[u32]) -> Vec<u32> {
    let length = u32::try_from(operands.len()).expect("short");
    let mut words = vec![opcode | (length << 24)];
    words.extend(operands);
    words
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

#[test]
fn rsq_and_rcp_sequence_folds_into_vector_sqrt() {
    let code = pixel(&[
        op(1, &[dst(TEMP, 0, 0xf), src(INPUT, 0, XYZW, 0)]),
        op(7, &[dst(TEMP, 0, 0x1), scalar_src(TEMP, 0, 0, 0)]),
        op(6, &[dst(COLOROUT, 0, 0x1), scalar_src(TEMP, 0, 0, 0)]),
        op(7, &[dst(TEMP, 0, 0x1), scalar_src(TEMP, 0, 1, 0)]),
        op(7, &[dst(TEMP, 0, 0x2), scalar_src(TEMP, 0, 2, 0)]),
        op(6, &[dst(COLOROUT, 0, 0x4), scalar_src(TEMP, 0, 1, 0)]),
        op(6, &[dst(COLOROUT, 0, 0x2), scalar_src(TEMP, 0, 0, 0)]),
        op(1, &[dst(COLOROUT, 0, 0x8), scalar_src(TEMP, 0, 3, 0)]),
    ]);
    assert_eq!(
        statements(&code),
        vec!["r0 = v0;", "oC0.xyz = sqrt(r0.xyz);", "oC0.w = r0.w;",]
    );
}

#[test]
fn rsq_and_rcp_with_live_temp_keeps_rsqrt_and_reciprocal() {
    let code = pixel(&[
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
    ]);
    assert_eq!(
        statements(&code),
        vec!["r0.x = rsqrt(v0.x);", "oC0 = r0.xxxx / r0.x;"]
    );
}

#[test]
fn saturated_rsq_rcp_pair_preserves_saturate() {
    let code = pixel(&[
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
    ]);
    assert_eq!(statements(&code), vec!["oC0.yz = saturate(sqrt(v0.xy));"]);
}

#[test]
fn mad_with_negated_positive_def_literal_emits_subtraction() {
    let code = pixel(&[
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
        // Positive def 0.5 negated in mad: should emit `1.0 - v0.x * 0.5`.
        op(
            4,
            &[
                dst(COLOROUT, 0, 0x1),
                scalar_src(INPUT, 0, 0, 0),
                scalar_src(CONST, 0, 1, 1),
                scalar_src(CONST, 0, 0, 0),
            ],
        ),
        // Negative def -1.0 negated in mad: stays `a * b + c`.
        op(
            4,
            &[
                dst(COLOROUT, 0, 0x2),
                scalar_src(INPUT, 0, 1, 0),
                scalar_src(CONST, 0, 2, 1),
                scalar_src(CONST, 0, 3, 0),
            ],
        ),
    ]);
    assert_eq!(
        statements(&code),
        vec!["oC0.x = 1.0 - v0.x * 0.5;", "oC0.y = v0.y * 1.0 + -0.0;",]
    );
}

#[test]
fn sincos_range_reduction_collapses_when_temp_is_dead() {
    let code = pixel(&[
        op(
            81,
            &[
                dst(CONST, 0, 0xf),
                0x3e22_f983, // 1 / (2 * pi)
                0x3f00_0000, // 0.5
                0x40c9_0fdb, // 2 * pi
                0xc049_0fdb, // -pi
            ],
        ),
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
        op(37, &[dst(COLOROUT, 0, 0x2), scalar_src(TEMP, 0, 0, 0)]),
    ]);
    assert_eq!(statements(&code), vec!["oC0.y = sin(v0.x);"]);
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
fn add_with_negated_positive_def_literal_emits_subtraction() {
    let code = pixel(&[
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
    ]);
    assert_eq!(
        statements(&code),
        vec!["oC0.x = v0.x - 1.0;", "oC0.y = v0.y + 1.0;"]
    );
}

#[test]
fn independent_statements_reorder_by_def_register_and_lane() {
    let code = pixel(&[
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
        // Reads c0.zw first, followed by an independent write reading c0.xy.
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
    ]);
    assert_eq!(
        statements(&code),
        vec![
            "r1.xyz = v0.xyz * float3(2.0, 2.0, 2.0) + float3(-1.0, -1.0, -1.0);",
            "r0.xy = float2(0.0, 1.0);",
            "oC0.xyz = r1.xyz + r0.xyx;",
        ]
    );
}

#[test]
fn sincos_range_reduction_collapses_inside_rep_loop() {
    let code = pixel(&[
        op(
            81,
            &[
                dst(CONST, 0, 0xf),
                0x3e22_f983, // 1 / (2 * pi)
                0x3f00_0000, // 0.5
                0x40c9_0fdb, // 2 * pi
                0xc049_0fdb, // -pi
            ],
        ),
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
    ]);
    assert_eq!(
        statements(&code),
        vec![
            "r2.x = 0.5;",
            "[loop] for (int i0 = 0; i0 < 4; i0++) {",
            "r0.w = v0.x;",
            "r1.y = sin(r0.w);",
            "r2.x = r2.x + r1.y;",
            "oC0 = r2.xxxx;",
        ]
    );
}

#[test]
fn dp3_rsq_mul_output_folds_into_normalize() {
    let code = pixel(&[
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
    ]);
    assert_eq!(statements(&code), vec!["o1.xyz = normalize(v0.xyz);"]);
}

#[test]
fn trunc_sequence_with_preceding_mul_folds_into_trunc() {
    let code = pixel(&[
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
    ]);
    assert_eq!(statements(&code), vec!["oC0.x = trunc(v0.x * 0.1);"]);
}

#[test]
fn floor_sequence_with_preceding_mul_folds_into_floor() {
    let code = pixel(&[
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
    ]);
    assert_eq!(statements(&code), vec!["oC0.x = floor(32768.0 * v0.w);"]);
}

#[test]
fn rcp_then_mul_folds_into_division() {
    let code = pixel(&[
        op(6, &[dst(TEMP, 0, 0x8), scalar_src(INPUT, 0, 3, 0)]),
        op(
            5,
            &[
                dst(COLOROUT, 0, 0x7),
                scalar_src(TEMP, 0, 3, 0),
                src(INPUT, 0, XYZW, 0),
            ],
        ),
    ]);
    assert_eq!(statements(&code), vec!["oC0.xyz = v0.xyz / v0.w;"]);
}

#[test]
fn rep_with_leading_breakc_folds_into_compound_loop_header() {
    let code = pixel(&[
        op(48, &[dst(CONSTINT, 0, 0xf), 255, 0, 0, 0]),
        op(38, &[scalar_src(CONSTINT, 0, 0, 0)]),
        op(
            0x0003_002d,
            &[scalar_src(TEMP, 0, 0, 0), scalar_src(INPUT, 0, 0, 0)],
        ), // break_ge r0.x, v0.x
        op(1, &[dst(COLOROUT, 0, 0xf), src(INPUT, 0, XYZW, 0)]),
        op(39, &[]),
    ]);
    assert_eq!(
        statements(&code),
        vec![
            "[loop] for (int i0 = 0; i0 < 255 && (r0.x < v0.x); i0++) {",
            "oC0 = v0;",
        ]
    );
}

#[test]
fn self_negated_comparison_simplifies_to_zero_comparison() {
    let code = pixel(&[
        op(
            0x0005_0029,
            &[scalar_src(TEMP, 0, 0, 0), scalar_src(TEMP, 0, 0, 1)],
        ), // if_ne r0.x, -r0.x
        op(1, &[dst(COLOROUT, 0, 0xf), src(INPUT, 0, XYZW, 0)]),
        op(43, &[]),
    ]);
    assert_eq!(
        statements(&code),
        vec!["[branch] if (r0.x != 0.0) {", "oC0 = v0;"]
    );
}

#[test]
fn paired_xy_sincos_emits_single_sincos_call_and_skips_non_inv_two_pi() {
    let make_code = |mul_bits: u32| {
        pixel(&[
            op(
                81,
                &[
                    dst(CONST, 0, 0xf),
                    mul_bits,
                    0x3f00_0000, // 0.5
                    0x40c9_0fdb, // 2 * pi
                    0xc049_0fdb, // -pi
                ],
            ),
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
            op(37, &[dst(TEMP, 1, 0x3), scalar_src(TEMP, 0, 0, 0)]),
            op(1, &[dst(COLOROUT, 0, 0xf), src(TEMP, 1, XYZW, 0)]),
        ])
    };
    let paired = statements(&make_code(0x3e22_f983));
    assert_eq!(paired, vec!["sincos(v0.x, r1.y, r1.x);", "oC0 = r1;"]);

    let scaled = statements(&make_code(0x3980_0000));
    assert!(
        scaled.iter().any(|line| line.contains("frac(")),
        "non-1/(2*pi) range reduction must not double-multiply: {scaled:?}"
    );
}

#[test]
fn commutative_rcp_mul_and_temp_normalize_fold_cleanly() {
    let code = pixel(&[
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
    ]);
    assert_eq!(
        statements(&code),
        vec![
            "r1.xyz = v0.xyz / v0.w;",
            "r2.xyz = normalize(r1.xyz);",
            "oC0 = r2;",
        ]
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
fn vface_cmp_uses_strict_gt_zero_to_avoid_fxc_optimizer_bug() {
    let code = pixel(&[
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
    ]);
    assert_eq!(
        statements(&code),
        vec!["oC0.x = (vFace.x > 0 ? 1.0 : -1.0);"]
    );
}
