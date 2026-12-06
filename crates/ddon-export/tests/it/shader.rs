//! Shader model 3 programs translated into naga modules: one row per instruction class and per
//! register file, each validated and written as WGSL, and the refusals, each naming its
//! instruction. The programs are token streams assembled here.

use ddon_client::shader_package::program::Stage;
use ddon_export::shader::{self, ShaderError};
use rstest::rstest;

/// Register types (`D3DSHADER_PARAM_REGISTER_TYPE`).
const TEMP: u32 = 0;
const INPUT: u32 = 1;
const CONST: u32 = 2;
const ADDR: u32 = 3;
const OUTPUT: u32 = 6;
const CONSTINT: u32 = 7;
const COLOROUT: u32 = 8;
const DEPTHOUT: u32 = 9;
const SAMPLER: u32 = 10;
const CONSTBOOL: u32 = 14;
const LOOP: u32 = 15;
const MISCTYPE: u32 = 17;
const PREDICATE: u32 = 19;

/// The identity swizzle, `xyzw`.
const XYZW: u32 = 0xe4;
/// The swizzle `xxxx`.
const XXXX: u32 = 0x00;

/// A register type's bits in a parameter token.
const fn kind(kind: u32) -> u32 {
    ((kind & 7) << 28) | (((kind >> 3) & 3) << 11)
}

/// A destination writing the components `mask` (bit 0 `x`).
const fn dst(register: u32, number: u32, mask: u32) -> u32 {
    0x8000_0000 | kind(register) | (mask << 16) | number
}

/// A source through `swizzle` and `modifier`.
const fn src_with(register: u32, number: u32, swizzle: u32, modifier: u32) -> u32 {
    0x8000_0000 | kind(register) | (swizzle << 16) | (modifier << 24) | number
}

const fn src(register: u32, number: u32) -> u32 {
    src_with(register, number, XYZW, 0)
}

/// An instruction: its opcode, control and parameter tokens.
fn op(opcode: u32, control: u32, params: &[u32]) -> Vec<u32> {
    let length = u32::try_from(params.len()).unwrap_or(0xf);
    let mut tokens = vec![opcode | (control << 16) | (length << 24)];
    tokens.extend_from_slice(params);
    tokens
}

/// `dcl` of an input or output with `usage` and `index`.
fn dcl(usage: u32, index: u32, register: u32, number: u32) -> Vec<u32> {
    op(
        31,
        0,
        &[
            0x8000_0000 | usage | (index << 16),
            dst(register, number, 0xf),
        ],
    )
}

/// `dcl` of sampler `number` with texture type `texture` (2D 2, cube 3, volume 4).
fn dcl_sampler(texture: u32, number: u32) -> Vec<u32> {
    op(
        31,
        0,
        &[0x8000_0000 | (texture << 27), dst(SAMPLER, number, 0xf)],
    )
}

fn def(number: u32, value: [f32; 4]) -> Vec<u32> {
    let mut params = vec![dst(CONST, number, 0xf)];
    params.extend(value.map(f32::to_bits));
    op(81, 0, &params)
}

fn defi(number: u32, value: [i32; 4]) -> Vec<u32> {
    let mut params = vec![dst(CONSTINT, number, 0xf)];
    params.extend(value.map(|value| u32::from_le_bytes(value.to_le_bytes())));
    op(48, 0, &params)
}

/// A program: the version token, the instructions and the end token.
fn program(version: u32, instructions: &[Vec<u32>]) -> Vec<u8> {
    std::iter::once(version)
        .chain(instructions.iter().flatten().copied())
        .chain(std::iter::once(0x0000_ffff))
        .flat_map(u32::to_le_bytes)
        .collect()
}

/// A `vs_3_0` program: `v0` and `o0` the positions, then `body`, then `mov o0, r0`.
fn vertex(body: &[Vec<u32>]) -> Vec<u8> {
    let mut instructions = vec![dcl(0, 0, INPUT, 0), dcl(0, 0, OUTPUT, 0)];
    instructions.extend_from_slice(body);
    instructions.push(op(1, 0, &[dst(OUTPUT, 0, 0xf), src(TEMP, 0)]));
    program(0xfffe_0300, &instructions)
}

/// A `ps_3_0` program: `v0` a texture coordinate and `s0` a 2D sampler, then `body`, then
/// `mov oC0, r0`.
fn pixel(body: &[Vec<u32>]) -> Vec<u8> {
    let mut instructions = vec![dcl(5, 0, INPUT, 0), dcl_sampler(2, 0)];
    instructions.extend_from_slice(body);
    instructions.push(op(1, 0, &[dst(COLOROUT, 0, 0xf), src(TEMP, 0)]));
    program(0xffff_0300, &instructions)
}

/// A program, and a piece of the WGSL it is written as.
fn row(name: &str) -> Option<(Vec<u8>, &'static str)> {
    let r0 = dst(TEMP, 0, 0xf);
    let (v0, c0) = (src(INPUT, 0), src(CONST, 0));
    Some(match name {
        "mov" => (vertex(&[op(1, 0, &[r0, v0])]), "r0_ = "),
        "mad" => (vertex(&[op(4, 0, &[r0, v0, c0, v0])]), "c[0]"),
        "rcp" => (
            vertex(&[op(6, 0, &[r0, src_with(INPUT, 0, XXXX, 0)])]),
            "(1f / ",
        ),
        "rsq" => (
            vertex(&[op(7, 0, &[r0, src_with(INPUT, 0, XXXX, 0)])]),
            "inverseSqrt(",
        ),
        "pow" => (vertex(&[op(32, 0, &[r0, v0, c0])]), "pow("),
        "dp4" => (vertex(&[op(9, 0, &[r0, v0, c0])]), "dot("),
        "m4x4" => (vertex(&[op(20, 0, &[r0, v0, c0])]), "c[3]"),
        "lit" => (vertex(&[op(16, 0, &[r0, v0])]), "clamp("),
        "nrm" => (vertex(&[op(36, 0, &[r0, v0])]), "inverseSqrt("),
        "crs" => (vertex(&[op(33, 0, &[dst(TEMP, 0, 7), v0, c0])]), "cross("),
        "sincos" => (vertex(&[op(37, 0, &[dst(TEMP, 0, 3), v0])]), "sin("),
        "slt" => (vertex(&[op(12, 0, &[r0, v0, c0])]), "select("),
        "lrp" => (pixel(&[op(18, 0, &[r0, v0, v0, v0])]), "mix("),
        "cmp" => (pixel(&[op(88, 0, &[r0, v0, v0, v0])]), "select("),
        "saturate" => (
            pixel(&[op(1, 0, &[dst(TEMP, 0, 0xf) | (1 << 20), v0])]),
            "saturate(",
        ),
        "negate and abs" => (
            pixel(&[op(1, 0, &[r0, src_with(INPUT, 0, XYZW, 12)])]),
            "-(abs(",
        ),
        "dsx" => (pixel(&[op(91, 0, &[r0, v0])]), "dpdx("),
        "texld" => (
            pixel(&[op(66, 0, &[r0, v0, src(SAMPLER, 0)])]),
            "textureSample(",
        ),
        "texldp" => (
            pixel(&[op(66, 1, &[r0, v0, src(SAMPLER, 0)])]),
            "textureSample(",
        ),
        "texldb" => (
            pixel(&[op(66, 2, &[r0, v0, src(SAMPLER, 0)])]),
            "textureSampleBias(",
        ),
        "texldd" => (
            pixel(&[op(93, 0, &[r0, v0, src(SAMPLER, 0), v0, v0])]),
            "textureSampleGrad(",
        ),
        "texldl in a vertex program" => (
            program(
                0xfffe_0300,
                &[
                    dcl(0, 0, INPUT, 0),
                    dcl(0, 0, OUTPUT, 0),
                    dcl_sampler(2, 0),
                    op(95, 0, &[dst(OUTPUT, 0, 0xf), v0, src(SAMPLER, 0)]),
                ],
            ),
            "textureSampleLevel(",
        ),
        "texkill" => (pixel(&[op(65, 0, &[dst(INPUT, 0, 7)])]), "discard"),
        _ => return flow_row(name),
    })
}

/// The rows of flow.
fn flow_row(name: &str) -> Option<(Vec<u8>, &'static str)> {
    let r0 = dst(TEMP, 0, 0xf);
    let v0 = src(INPUT, 0);
    Some(match name {
        "def" => (
            vertex(&[
                def(5, [1.0, 2.0, 3.0, 4.0]),
                op(2, 0, &[r0, v0, src(CONST, 5)]),
            ]),
            "4f",
        ),
        "if b0 else endif" => (
            vertex(&[
                op(40, 0, &[src(CONSTBOOL, 0)]),
                op(1, 0, &[r0, v0]),
                op(42, 0, &[]),
                op(1, 0, &[r0, src(CONST, 1)]),
                op(43, 0, &[]),
            ]),
            "b[0]",
        ),
        "ifc" => (
            vertex(&[
                op(41, 4, &[v0, src(CONST, 0)]),
                op(1, 0, &[r0, v0]),
                op(43, 0, &[]),
            ]),
            "if (",
        ),
        "rep i0 and breakc" => (
            vertex(&[
                op(38, 0, &[src(CONSTINT, 0)]),
                op(2, 0, &[r0, src(TEMP, 0), v0]),
                op(45, 1, &[src(TEMP, 0), src(CONST, 0)]),
                op(39, 0, &[]),
            ]),
            "loop {",
        ),
        "loop aL with a relative read" => (
            vertex(&[
                defi(0, [4, 0, 1, 0]),
                op(27, 0, &[src(LOOP, 0), src(CONSTINT, 0)]),
                op(
                    2,
                    0,
                    &[r0, src(TEMP, 0), src(CONST, 0) | 0x2000, src(LOOP, 0)],
                ),
                op(29, 0, &[]),
            ]),
            "continuing {",
        ),
        _ => return register_row(name),
    })
}

/// The rows of the register files other than temporaries, inputs and `c#`.
fn register_row(name: &str) -> Option<(Vec<u8>, &'static str)> {
    let r0 = dst(TEMP, 0, 0xf);
    let v0 = src(INPUT, 0);
    Some(match name {
        "mova and a0" => (
            vertex(&[
                op(46, 0, &[dst(ADDR, 0, 1), v0]),
                op(
                    1,
                    0,
                    &[r0, src(CONST, 2) | 0x2000, src_with(ADDR, 0, XXXX, 0)],
                ),
            ]),
            "round(",
        ),
        "setp and a predicated mov" => (
            vertex(&[
                op(94, 1, &[dst(PREDICATE, 0, 0xf), v0, src(CONST, 0)]),
                op(1 | 0x1000_0000, 0, &[r0, src(PREDICATE, 0), v0]),
            ]),
            "p0",
        ),
        "an output by its semantic" => (
            program(
                0xfffe_0300,
                &[
                    dcl(0, 0, INPUT, 0),
                    dcl(0, 0, OUTPUT, 0),
                    dcl(5, 3, OUTPUT, 1),
                    op(1, 0, &[dst(OUTPUT, 0, 0xf), v0]),
                    op(1, 0, &[dst(OUTPUT, 1, 0xf), v0]),
                ],
            ),
            "@location(5)",
        ),
        "oDepth" => (
            pixel(&[op(1, 0, &[dst(DEPTHOUT, 0, 1), v0])]),
            "@builtin(frag_depth)",
        ),
        "vPos" => (
            pixel(&[dcl(0, 0, MISCTYPE, 0), op(1, 0, &[r0, src(MISCTYPE, 0)])]),
            "@builtin(position)",
        ),
        "vFace" => (
            pixel(&[dcl(0, 0, MISCTYPE, 1), op(1, 0, &[r0, src(MISCTYPE, 1)])]),
            "@builtin(front_facing)",
        ),
        "cube sampler" => (
            program(
                0xffff_0300,
                &[
                    dcl(5, 0, INPUT, 0),
                    dcl_sampler(3, 1),
                    op(
                        66,
                        0,
                        &[dst(COLOROUT, 0, 0xf), src(INPUT, 0), src(SAMPLER, 1)],
                    ),
                ],
            ),
            "texture_cube<f32>",
        ),
        _ => return None,
    })
}

#[rstest]
#[case::mov("mov")]
#[case::mad("mad")]
#[case::rcp("rcp")]
#[case::rsq("rsq")]
#[case::pow("pow")]
#[case::dp4("dp4")]
#[case::m4x4("m4x4")]
#[case::lit("lit")]
#[case::nrm("nrm")]
#[case::crs("crs")]
#[case::sincos("sincos")]
#[case::slt("slt")]
#[case::lrp("lrp")]
#[case::cmp("cmp")]
#[case::saturate("saturate")]
#[case::negate_and_abs("negate and abs")]
#[case::dsx("dsx")]
#[case::texld("texld")]
#[case::texldp("texldp")]
#[case::texldb("texldb")]
#[case::texldd("texldd")]
#[case::texldl_in_a_vertex_program("texldl in a vertex program")]
#[case::texkill("texkill")]
#[case::def("def")]
#[case::if_else("if b0 else endif")]
#[case::ifc("ifc")]
#[case::rep_breakc("rep i0 and breakc")]
#[case::loop_relative("loop aL with a relative read")]
#[case::mova("mova and a0")]
#[case::predicate("setp and a predicated mov")]
#[case::output_semantic("an output by its semantic")]
#[case::depth("oDepth")]
#[case::vpos("vPos")]
#[case::vface("vFace")]
#[case::cube("cube sampler")]
fn a_program_validates_and_writes_wgsl(#[case] name: &str) {
    let (code, piece) = row(name).expect("a row of that name");
    let translation = shader::translate(&code).expect("the program translates and validates");
    let wgsl = translation.wgsl().expect("the module writes as WGSL");
    assert!(wgsl.contains(piece), "{name}: no {piece:?} in\n{wgsl}");
    assert!(
        wgsl.contains("fn main("),
        "{name}: no entry point in\n{wgsl}"
    );
}

#[rstest]
#[case::vertex(vertex(&[]), Stage::Vertex, "@vertex")]
#[case::pixel(pixel(&[]), Stage::Pixel, "@fragment")]
fn the_stage_is_the_version_tokens(
    #[case] code: Vec<u8>,
    #[case] stage: Stage,
    #[case] attribute: &str,
) {
    let translation = shader::translate(&code).expect("the program translates");
    assert_eq!(translation.stage, stage);
    assert!(translation.wgsl().expect("WGSL").contains(attribute));
}

#[rstest]
#[case::subroutine(vertex(&[op(25, 0, &[src(18, 0)])]), "call", "a subroutine")]
#[case::ps_1_x_instruction(pixel(&[op(80, 0, &[dst(TEMP, 0, 0xf), src(INPUT, 0), src(INPUT, 0), src(INPUT, 0)])]), "cnd", "an instruction the translator does not write")]
#[case::unknown_opcode(pixel(&[op(200, 0, &[dst(TEMP, 0, 0xf)])]), "opcode 200", "an instruction the translator does not write")]
#[case::source_modifier(pixel(&[op(1, 0, &[dst(TEMP, 0, 0xf), src_with(INPUT, 0, XYZW, 7)])]), "mov", "the source modifier 7")]
#[case::undeclared_sampler(pixel(&[op(66, 0, &[dst(TEMP, 0, 0xf), src(INPUT, 0), src(SAMPLER, 3)])]), "texld", "a load from s3, which no dcl declares")]
#[case::implicit_level_in_a_vertex_program(program(0xfffe_0300, &[dcl(0, 0, INPUT, 0), dcl(0, 0, OUTPUT, 0), dcl_sampler(2, 0), op(66, 0, &[dst(OUTPUT, 0, 0xf), src(INPUT, 0), src(SAMPLER, 0)])]), "texld", "a load at an implicit level in a vertex program")]
#[case::endif_alone(pixel(&[op(43, 0, &[])]), "endif", "an endif outside an if")]
#[case::not_finite_def(vertex(&[def(1, [f32::NAN, 0.0, 0.0, 0.0])]), "def", "a value that is not finite")]
fn an_instruction_the_translator_does_not_write_is_refused_by_name(
    #[case] code: Vec<u8>,
    #[case] instruction: &str,
    #[case] what: &str,
) {
    let refusal = shader::translate(&code).expect_err("the program is refused");
    assert!(
        matches!(
            &refusal,
            ShaderError::Unsupported { instruction: named, what: why, .. }
                if named == instruction && why == what
        ),
        "{refusal:?}"
    );
    assert_eq!(refusal.cause(), format!("{instruction}: {what}"));
}

#[rstest]
#[case::a_constant_past_c255(vertex(&[op(1, 0, &[dst(TEMP, 0, 0xf), src(CONST, 300)])]), "mov")]
fn a_module_the_validator_refuses_names_its_instruction(
    #[case] code: Vec<u8>,
    #[case] instruction: &str,
) {
    let refusal = shader::translate(&code).expect_err("the validator refuses the module");
    assert!(
        matches!(&refusal, ShaderError::Invalid { instruction: named, .. } if named == instruction),
        "{refusal:?}"
    );
}

#[rstest]
#[case::vs_2_0(program(0xfffe_0200, &[]), "vs_2_0")]
#[case::ps_3_1(program(0xffff_0301, &[]), "ps_3_1")]
fn another_version_is_refused(#[case] code: Vec<u8>, #[case] version: &str) {
    assert_eq!(
        shader::translate(&code).expect_err("refused"),
        ShaderError::Version(version.to_owned())
    );
}

#[rstest]
#[case::not_tokens(vec![1, 2, 3])]
#[case::no_end(vec![0x00, 0x03, 0xfe, 0xff])]
fn bytes_that_are_not_a_token_stream_are_refused(#[case] code: Vec<u8>) {
    assert!(matches!(
        shader::translate(&code),
        Err(ShaderError::Stream(_))
    ));
}

#[rstest]
#[case::color0(10, 0, Some(0))]
#[case::color1(10, 1, Some(1))]
#[case::color2(10, 2, None)]
#[case::texcoord0(5, 0, Some(2))]
#[case::texcoord9(5, 9, Some(11))]
#[case::texcoord10(5, 10, None)]
#[case::normal(3, 0, Some(12))]
#[case::fog(11, 0, Some(15))]
#[case::psize(4, 0, None)]
fn a_semantic_takes_its_location(
    #[case] usage: u32,
    #[case] index: u32,
    #[case] location: Option<u32>,
) {
    assert_eq!(shader::location(usage, index), location);
}
