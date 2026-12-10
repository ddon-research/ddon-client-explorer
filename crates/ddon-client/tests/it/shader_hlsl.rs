//! A shader model 3 token stream decompiles to HLSL: one statement per instruction class, the
//! declarations from the constant table, refusals by name; two decompiled programs compare
//! with their recompiled forms; a shader request's words hash to its id.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::shader_package::hlsl::{self, Comparison, HlslError};
use ddon_client::shader_package::key::{RequestHead, shader_id};
use rstest::rstest;

const END: u32 = 0x0000_ffff;
const PS_3_0: u32 = 0xffff_0300;
/// The identity swizzle, `xyzw`.
const XYZW: u32 = 0xe4;
const TEMP: u32 = 0;
const INPUT: u32 = 1;
const CONST: u32 = 2;
const COLOROUT: u32 = 8;
const SAMPLER: u32 = 10;

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn register(kind: u32, number: u32) -> u32 {
    0x8000_0000 | ((kind & 7) << 28) | ((kind & 0x18) << 8) | number
}

/// A destination writing `mask` (bit 0 x … bit 3 w).
fn dst(kind: u32, number: u32, mask: u32) -> u32 {
    register(kind, number) | (mask << 16)
}

/// A source with a swizzle and a modifier.
fn src(kind: u32, number: u32, swizzle: u32, modifier: u32) -> u32 {
    register(kind, number) | (swizzle << 16) | (modifier << 24)
}

fn r(number: u32) -> u32 {
    src(TEMP, number, XYZW, 0)
}

fn op(opcode: u32, operands: &[u32]) -> Vec<u32> {
    let length = u32::try_from(operands.len()).expect("short");
    let mut words = vec![opcode | (length << 24)];
    words.extend(operands);
    words
}

/// `dcl_texcoord0 v0` and `dcl_2d s0`, then `body`, in a `ps_3_0` stream with no table.
fn pixel(body: &[Vec<u32>]) -> Vec<u8> {
    let mut words = vec![PS_3_0];
    words.extend(op(31, &[0x8000_0005, dst(INPUT, 0, 0xf)]));
    words.extend(op(31, &[0x9000_0000, dst(SAMPLER, 0, 0xf)]));
    for instruction in body {
        words.extend(instruction);
    }
    words.push(END);
    bytes(&words)
}

/// The statement lines of the decompiled program, trimmed.
fn statements(code: &[u8]) -> Vec<String> {
    let text = hlsl::decompile(code).expect("decompiles");
    text.lines()
        .skip_while(|line| !line.starts_with('{'))
        .filter(|line| !line.trim_start().starts_with("float4 r"))
        .map(|line| line.trim().to_owned())
        .filter(|line| !matches!(line.as_str(), "{" | "}"))
        .collect()
}

#[rstest]
#[case::mov(op(1, &[dst(TEMP, 0, 0xf), r(1)]), "r0 = r1;")]
#[case::masked_swizzled(op(1, &[dst(TEMP, 0, 0x3), src(TEMP, 1, 0x1b, 0)]), "r0.xy = r1.wz;")]
#[case::negated(op(2, &[dst(TEMP, 0, 0xf), r(1), src(TEMP, 2, XYZW, 1)]), "r0 = r1 + -r2;")]
#[case::absolute(op(1, &[dst(TEMP, 0, 0x1), src(TEMP, 1, XYZW, 11)]), "r0.x = abs(r1.x);")]
#[case::saturated(op(5, &[dst(TEMP, 0, 0xf) | (1 << 20), r(1), r(2)]), "r0 = saturate(r1 * r2);")]
#[case::mad(op(4, &[dst(TEMP, 0, 0xf), r(1), r(2), r(3)]), "r0 = r1 * r2 + r3;")]
#[case::dp3(op(8, &[dst(TEMP, 0, 0x1), r(1), r(2)]), "r0.x = dot(r1.xyz, r2.xyz);")]
#[case::dp4(op(9, &[dst(TEMP, 0, 0x2), r(1), r(2)]), "r0.y = dot(r1, r2);")]
#[case::rcp(op(6, &[dst(TEMP, 0, 0x1), src(TEMP, 1, 0, 0)]), "r0.x = 1.0 / r1.x;")]
#[case::rsq(op(7, &[dst(TEMP, 0, 0x1), src(TEMP, 1, 0x55, 0)]), "r0.x = rsqrt(r1.y);")]
#[case::min(op(10, &[dst(TEMP, 0, 0xf), r(1), r(2)]), "r0 = min(r1, r2);")]
#[case::slt(op(12, &[dst(TEMP, 0, 0x3), r(1), r(2)]), "r0.xy = (float2)(r1.xy < r2.xy);")]
#[case::exp(op(14, &[dst(TEMP, 0, 0x1), src(TEMP, 1, 0, 0)]), "r0.x = exp2(r1.x);")]
#[case::lrp(op(18, &[dst(TEMP, 0, 0xf), r(1), r(2), r(3)]), "r0 = lerp(r3, r2, r1);")]
#[case::frc(op(19, &[dst(TEMP, 0, 0xf), r(1)]), "r0 = frac(r1);")]
#[case::pow(op(32, &[dst(TEMP, 0, 0x1), src(TEMP, 1, 0, 0), src(TEMP, 2, 0, 0)]), "r0.x = pow(r1.x, r2.x);")]
#[case::nrm(op(36, &[dst(TEMP, 0, 0x7), r(1)]), "r0.xyz = normalize(r1.xyz).xyz;")]
#[case::cmp(op(88, &[dst(TEMP, 0, 0xf), r(1), r(2), r(3)]), "r0 = (r1 >= 0 ? r2 : r3);")]
#[case::dp2add(op(90, &[dst(TEMP, 0, 0x1), r(1), r(2), src(TEMP, 3, 0, 0)]), "r0.x = dot(r1.xy, r2.xy) + r3.x;")]
#[case::dsx(op(91, &[dst(TEMP, 0, 0xf), r(1)]), "r0 = ddx(r1);")]
#[case::texld(op(66, &[dst(TEMP, 0, 0xf), r(1), src(SAMPLER, 0, XYZW, 0)]), "r0 = tex2D(s0, r1.xy);")]
#[case::texldl(op(95, &[dst(TEMP, 0, 0x7), r(1), src(SAMPLER, 0, XYZW, 0)]), "r0.xyz = tex2Dlod(s0, r1).xyz;")]
#[case::texkill(op(65, &[dst(TEMP, 0, 0x7)]), "clip(r0.xyz);")]
#[case::an_input(op(1, &[dst(COLOROUT, 0, 0xf), src(INPUT, 0, XYZW, 0)]), "oC0 = v0;")]
fn each_instruction_class_is_one_statement(#[case] instruction: Vec<u32>, #[case] line: &str) {
    assert_eq!(statements(&pixel(&[instruction])), vec![line.to_owned()]);
}

#[test]
fn a_branch_nests_its_statements() {
    let code = pixel(&[
        op(0x0001_0029, &[r(1), r(2)]),
        op(1, &[dst(TEMP, 0, 0xf), r(1)]),
        op(42, &[]),
        op(1, &[dst(TEMP, 0, 0xf), r(2)]),
        op(43, &[]),
    ]);
    let text = hlsl::decompile(&code).expect("decompiles");
    assert!(
        text.contains(
            "    [branch] if (r1.x > r2.x) {\n        r0 = r1;\n    } else {\n        r0 = r2;\n    }\n"
        ),
        "{text}"
    );
}

#[test]
fn sibling_and_nested_loops_use_distinct_counters() {
    const CONSTINT: u32 = 7;
    let count = src(CONSTINT, 0, XYZW, 0);
    let mut words = vec![PS_3_0];
    words.extend(op(31, &[0x8000_0005, dst(INPUT, 0, 0xf)]));
    words.extend(op(31, &[0x9000_0000, dst(SAMPLER, 0, 0xf)]));
    words.extend(op(48, &[dst(CONSTINT, 0, 0xf), 4, 0, 0, 0]));
    // First loop (with a nested inner loop), then a sibling loop at the outer scope.
    words.extend(op(38, &[count]));
    words.extend(op(38, &[count]));
    words.extend(op(1, &[dst(TEMP, 0, 0xf), r(1)]));
    words.extend(op(39, &[]));
    words.extend(op(39, &[]));
    words.extend(op(38, &[count]));
    words.extend(op(1, &[dst(TEMP, 0, 0xf), r(2)]));
    words.extend(op(39, &[]));
    words.push(END);
    let text = hlsl::decompile(&bytes(&words)).expect("decompiles");
    assert!(
        text.contains(
            "    [loop] for (int i0 = 0; i0 < 4; i0++) {\n        [loop] for (int i1 = 0; i1 < 4; i1++) {\n            r0 = r1;\n        }\n    }\n    [loop] for (int i2 = 0; i2 < 4; i2++) {\n        r0 = r2;\n    }\n"
        ),
        "{text}"
    );
}

#[test]
fn a_program_declares_its_inputs_and_outputs_by_semantic() {
    let code = pixel(&[op(1, &[dst(COLOROUT, 0, 0xf), src(INPUT, 0, XYZW, 0)])]);
    let text = hlsl::decompile(&code).expect("decompiles");
    assert_eq!(
        text,
        "sampler2D s0 : register(s0);\n\nvoid main(in float4 v0 : TEXCOORD0, out float4 oC0 : COLOR0)\n{\n    oC0 = v0;\n}\n"
    );
}

#[rstest]
#[case::predicated(
    pixel(&[vec![0x1200_0001, dst(TEMP, 0, 0xf), r(1)]]),
    "a predicated mov"
)]
#[case::an_opcode_it_does_not_write(pixel(&[op(16, &[dst(TEMP, 0, 0xf), r(1)])]), "lit")]
#[case::a_source_modifier(
    pixel(&[op(1, &[dst(TEMP, 0, 0xf), src(TEMP, 1, XYZW, 2)])]),
    "the source modifier 2"
)]
#[case::a_constant_no_table_names(
    pixel(&[op(1, &[dst(TEMP, 0, 0xf), src(CONST, 5, XYZW, 0)])]),
    "register c5, which neither the constant table nor a def names"
)]
#[case::shader_model_2(bytes(&[0xffff_0200, END]), "the version ps_2_0")]
fn a_token_it_does_not_cover_is_refused_by_name(#[case] code: Vec<u8>, #[case] what: &str) {
    let refused = hlsl::decompile(&code);
    assert!(
        matches!(&refused, Err(HlslError::Unsupported { what: found, .. }) if found == what),
        "{refused:?}"
    );
}

#[rstest]
#[case::the_same_bytes(pixel(&[op(1, &[dst(COLOROUT, 0, 0xf), r(0)])]), Comparison::ByteIdentical)]
#[case::another_comment(
    {
        let mut words = vec![PS_3_0, 0x0001_fffe, 0x4241_5443];
        words.extend(op(31, &[0x8000_0005, dst(INPUT, 0, 0xf)]));
        words.extend(op(31, &[0x9000_0000, dst(SAMPLER, 0, 0xf)]));
        words.extend(op(1, &[dst(COLOROUT, 0, 0xf), r(0)]));
        words.push(END);
        bytes(&words)
    },
    Comparison::InstructionIdentical
)]
#[case::another_operand(
    pixel(&[op(1, &[dst(COLOROUT, 0, 0xf), r(1)])]),
    Comparison::Differs { instruction: 2, class: "the operands of mov".into() }
)]
#[case::another_opcode(
    pixel(&[op(19, &[dst(COLOROUT, 0, 0xf), r(0)])]),
    Comparison::Differs { instruction: 2, class: "frc where the original has mov".into() }
)]
#[case::fewer(pixel(&[]), Comparison::Differs { instruction: 2, class: "fewer instructions".into() })]
fn a_recompiled_program_compares_with_its_original(
    #[case] compiled: Vec<u8>,
    #[case] expected: Comparison,
) {
    let original = pixel(&[op(1, &[dst(COLOROUT, 0, 0xf), r(0)])]);
    assert_eq!(hlsl::compare(&original, &compiled), Ok(expected));
}

#[rstest]
#[case::no_layout(RequestHead { layouts: [0; 4], encode_targets: 5 }, vec![5])]
#[case::every_layout(
    RequestHead { layouts: [0x1000_0001, 0x2000_0002, 0x3000_0003, 0x4000_0fff], encode_targets: 0 },
    vec![0x1000_0000, 0x2000_0001, 0x3000_0002, 0x4000_0003, 0]
)]
#[case::two_layouts(
    RequestHead { layouts: [0x1234_5678, 0, 0xabcd_e123, 0], encode_targets: 3 },
    vec![0x1234_5000, 0xabcd_e002, 3]
)]
fn a_requests_head_is_its_layouts_with_their_slots_then_its_encodings(
    #[case] head: RequestHead,
    #[case] words: Vec<u32>,
) {
    assert_eq!(head.words(), words);
}

#[rstest]
#[case::no_words(&[], 0xffff_ffff_811c_9dc5)]
#[case::a_head(&[0x1234_5000, 0xabcd_e002, 3], 0xeace_e8ec_2399_d758)]
#[case::a_head_and_a_stage(&[0x1234_5000, 0xabcd_e002, 3, 0x0004_2000, 7], 0xc031_cc62_6e1d_f301)]
fn the_id_is_the_crc_and_the_fnv_hash_of_the_words(#[case] words: &[u32], #[case] id: u64) {
    assert_eq!(shader_id(words), id);
}
