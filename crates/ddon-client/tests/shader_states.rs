//! rShader2's blend and depth states read field by field, written back byte for byte in each
//! layout, with their equations and depth test; a state with a bit no field holds kept as bytes;
//! and a state handle resolved by its object's id.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

#[expect(
    dead_code,
    reason = "the support module serves every class's tests; these use a part"
)]
mod support;

use ddon_client::core::Resource;
use ddon_client::shader::{
    self, BlendDesc, BlendEquation, BlendFactor, BlendOp, ComparisonFunc, DepthStencilDesc, Effect,
    Object, ObjectBody, Shader, UNRESOLVED_HANDLE, object_id,
};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use support::round_trip;

/// `BSBlendAlpha`'s bytes in the PC layout: source alpha over the destination.
const BLEND_ALPHA: [u8; 16] = [2, 8, 10, 0, 1, 0, 0, 0, 15, 15, 15, 15, 15, 15, 15, 15];
/// `BSSolid`'s: no blend.
const SOLID: [u8; 16] = [0, 2, 0, 0, 1, 0, 0, 0, 15, 15, 15, 15, 15, 15, 15, 15];
/// `BSAddAlpha`'s: source alpha added to the destination.
const ADD_ALPHA: [u8; 16] = [2, 8, 2, 0, 1, 0, 0, 0, 15, 15, 15, 15, 15, 15, 15, 15];
/// `BSMax`'s: the larger of source and destination, with a separate alpha.
const MAX: [u8; 16] = [2, 2, 2, 8, 1, 1, 4, 0, 15, 15, 15, 15, 15, 15, 15, 15];
/// `DSZTest`'s bytes: the depth test `LESS_EQUAL`, no depth write.
const Z_TEST: [u8; 8] = [0x8d, 0xff, 0x7f, 0, 0x70, 0, 0x70, 0];
/// `DSZTestWrite`'s: the same with the depth write.
const Z_TEST_WRITE: [u8; 8] = [0x8f, 0xff, 0x7f, 0, 0x70, 0, 0x70, 0];

const fn equation(src: BlendFactor, dest: BlendFactor, op: BlendOp) -> BlendEquation {
    BlendEquation { src, dest, op }
}

#[rstest]
#[case::blend_alpha(
    BLEND_ALPHA,
    true,
    equation(BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha, BlendOp::Add),
    equation(BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha, BlendOp::Add)
)]
#[case::solid(
    SOLID,
    false,
    equation(BlendFactor::One, BlendFactor::Zero, BlendOp::Add),
    equation(BlendFactor::One, BlendFactor::Zero, BlendOp::Add)
)]
#[case::add_alpha(
    ADD_ALPHA,
    true,
    equation(BlendFactor::SrcAlpha, BlendFactor::One, BlendOp::Add),
    equation(BlendFactor::SrcAlpha, BlendFactor::One, BlendOp::Add)
)]
#[case::max_with_a_separate_alpha(
    MAX,
    true,
    equation(BlendFactor::One, BlendFactor::One, BlendOp::Max),
    equation(BlendFactor::One, BlendFactor::One, BlendOp::Max)
)]
fn a_blend_desc_reads_its_equations_and_writes_back(
    #[case] bytes: [u8; 16],
    #[case] blends: bool,
    #[case] color: BlendEquation,
    #[case] alpha: BlendEquation,
) {
    let desc = BlendDesc::read(&bytes, Layout::Pc).expect("the desc reads");
    assert_eq!(desc.blends(0), blends);
    assert!(!desc.blends(1));
    assert_eq!(desc.color(), color);
    assert_eq!(desc.alpha(), alpha);
    assert_eq!(desc.wmask, [15; 8]);
    assert_eq!(desc.bytes(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::a_separate_alpha_equation(
    [2, 8, 2, 0, 0, 2, 0, 0, 15, 15, 15, 15, 15, 15, 15, 15],
    equation(BlendFactor::Zero, BlendFactor::SrcColor, BlendOp::Add)
)]
#[case::constant_factors(
    [2, 0x16, 0x18, 0, 0x0b, 0x0c, 2, 0, 15, 15, 15, 15, 15, 15, 15, 15],
    equation(BlendFactor::ConstantColor, BlendFactor::OneMinusConstantColor, BlendOp::ReverseSubtract)
)]
#[case::past_the_tables(
    [2, 0x1a, 0, 0, 13, 0, 5, 0, 15, 15, 15, 15, 15, 15, 15, 15],
    equation(BlendFactor::Other(13), BlendFactor::Zero, BlendOp::Other(5))
)]
fn a_blend_desc_s_alpha_has_its_own_equation_unless_one_zero_add_or_the_colour_s(
    #[case] bytes: [u8; 16],
    #[case] alpha: BlendEquation,
) {
    let desc = BlendDesc::read(&bytes, Layout::Pc).expect("the desc reads");
    assert_eq!(desc.alpha(), alpha);
}

/// `BSBlendAlpha`'s desc in the PS4 layout: its `wmask` from byte 7, byte 15 padding.
const PS4_BLEND_ALPHA: [u8; 16] = [2, 8, 10, 0, 1, 0, 0, 15, 15, 15, 15, 15, 15, 15, 15, 0];

#[rstest]
#[case::pc(Layout::Pc, BLEND_ALPHA)]
#[case::ps4(Layout::Ps4, PS4_BLEND_ALPHA)]
fn a_blend_desc_s_write_mask_is_where_its_layout_puts_it(
    #[case] layout: Layout,
    #[case] bytes: [u8; 16],
) {
    let pc = BlendDesc::read(&BLEND_ALPHA, Layout::Pc).expect("the PC desc reads");
    assert_eq!(BlendDesc::read(&bytes, layout), Some(pc));
    assert_eq!(pc.bytes(layout), Ok(bytes));
}

#[rstest]
#[case::the_pc_layout_s_byte_7(Layout::Pc, 7)]
#[case::the_ps4_layout_s_padding(Layout::Ps4, 15)]
#[case::the_second_word_s_bit_23(Layout::Pc, 6)]
fn a_blend_desc_with_a_bit_no_field_holds_does_not_read(#[case] layout: Layout, #[case] at: usize) {
    let mut bytes = match layout {
        Layout::Pc => BLEND_ALPHA,
        Layout::Ps4 => PS4_BLEND_ALPHA,
    };
    bytes[at] |= 0x80;
    assert_eq!(BlendDesc::read(&bytes, layout), None);
}

#[rstest]
#[case::short(&BLEND_ALPHA[..15])]
#[case::long(&[0; 17])]
#[case::empty(&[])]
fn a_blend_desc_of_another_size_does_not_read(#[case] bytes: &[u8]) {
    assert_eq!(BlendDesc::read(bytes, Layout::Pc), None);
}

#[rstest]
#[case::z_test(Z_TEST, true, false, ComparisonFunc::LessEqual)]
#[case::z_test_write(Z_TEST_WRITE, true, true, ComparisonFunc::LessEqual)]
#[case::off([0; 8], false, false, ComparisonFunc::Never)]
#[case::past_the_enumeration([0x3c, 0, 0, 0, 0, 0, 0, 0], false, false, ComparisonFunc::Other(15))]
fn a_depth_stencil_desc_reads_its_depth_test_and_writes_back(
    #[case] bytes: [u8; 8],
    #[case] test: bool,
    #[case] write: bool,
    #[case] func: ComparisonFunc,
) {
    let desc = DepthStencilDesc::read(&bytes).expect("the desc reads");
    assert_eq!(desc.depth_enable, test);
    assert_eq!(desc.depth_wmask, write);
    assert_eq!(desc.depth_func(), func);
    assert_eq!(desc.bytes(), Ok(bytes));
}

#[rstest]
#[case::the_first_word_s_bit_31(3, 0x80)]
#[case::the_second_word_s_top_byte(7, 0x01)]
fn a_depth_stencil_desc_with_a_bit_no_field_holds_does_not_read(
    #[case] at: usize,
    #[case] bit: u8,
) {
    let mut bytes = Z_TEST;
    bytes[at] |= bit;
    assert_eq!(DepthStencilDesc::read(&bytes), None);
}

#[rstest]
#[case::blend_op(|desc: &mut BlendDesc| desc.blend_op = 128, "blend_op")]
#[case::blend_aop(|desc: &mut BlendDesc| desc.blend_aop = 128, "blend_aop")]
fn a_blend_desc_refuses_a_value_one_past_its_width(
    #[case] change: fn(&mut BlendDesc),
    #[case] what: &'static str,
) {
    let mut desc = BlendDesc::read(&BLEND_ALPHA, Layout::Pc).expect("the desc reads");
    change(&mut desc);
    assert_eq!(desc.bytes(Layout::Pc), Err(Error::Overflow { what }));
}

#[rstest]
#[case::depth_func(|desc: &mut DepthStencilDesc| desc.depth_func = 16, "depth_func")]
#[case::bface_func(|desc: &mut DepthStencilDesc| desc.bface_func = 16, "bface_func")]
fn a_depth_stencil_desc_refuses_a_value_one_past_its_width(
    #[case] change: fn(&mut DepthStencilDesc),
    #[case] what: &'static str,
) {
    let mut desc = DepthStencilDesc::read(&Z_TEST).expect("the desc reads");
    change(&mut desc);
    assert_eq!(desc.bytes(), Err(Error::Overflow { what }));
}

fn object(name: &str, kind: u8, index: u16, body: ObjectBody) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind,
        attr: 0,
        sindex: 0,
        index,
        hash: 0xffff_ffff,
        body,
    }
}

/// An effect file of a blend state and a depth state, each read field by field.
fn effect() -> Shader {
    let blend = BlendDesc::read(&BLEND_ALPHA, Layout::Pc).expect("the desc reads");
    let depth = DepthStencilDesc::read(&Z_TEST).expect("the desc reads");
    Shader::V33(Effect {
        shader_version: 1,
        objects: vec![
            Some(object(
                "BSBlendAlpha",
                shader::BLEND,
                0,
                ObjectBody::Blend(blend),
            )),
            Some(object(
                "DSZTest",
                shader::DEPTHSTENCIL,
                1,
                ObjectBody::DepthStencil(depth),
            )),
        ],
        string_pool: b"\0BSBlendAlpha\0DSZTest\0".to_vec(),
        fill: 0,
    })
}

/// The PC file's bytes after the header (0x14 bytes and two offsets) and each object's
/// `nDraw::OBJECT` (0x18 bytes).
const FIRST_DESC: usize = 0x14 + 2 * 4 + 0x18;

#[test]
fn an_effect_file_s_states_round_trip_in_both_layouts_and_hold_their_bytes() {
    let model = effect();
    let pc = round_trip(&model);
    assert_eq!(pc[FIRST_DESC..FIRST_DESC + 16], BLEND_ALPHA);
    let depth = FIRST_DESC + 16 + 0x18;
    assert_eq!(pc[depth..depth + 8], Z_TEST);
}

#[test]
fn a_state_with_a_bit_no_field_holds_is_kept_as_bytes() {
    let mut bytes = effect().write(Layout::Pc).expect("writes");
    bytes[FIRST_DESC + 7] = 1;
    let read = Shader::read(&bytes, Layout::Pc).expect("reads");
    let blend = read
        .effect()
        .and_then(|effect| effect.object(0))
        .expect("the blend state");
    assert!(matches!(&blend.body, ObjectBody::Kept(kept) if kept.bytes[7] == 1));
    assert_eq!(blend.blend(), None);
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

/// The handle of the object named `name` at `index`.
fn handle(name: &str, index: u32) -> u32 {
    object_id(name.as_bytes()) << shader::HANDLE_ID_SHIFT | index
}

#[rstest]
#[case::blend_at_its_index(handle("BSBlendAlpha", 0), Ok("BSBlendAlpha"))]
#[case::depth_at_its_index(handle("DSZTest", 1), Ok("DSZTest"))]
#[case::stale_index_bits(handle("DSZTest", 0xfff), Ok("DSZTest"))]
#[case::a_name_no_object_has(handle("BSAddAlpha", 0), Err(UNRESOLVED_HANDLE))]
#[case::zero(0, Err(UNRESOLVED_HANDLE))]
fn a_state_handle_names_the_object_whose_id_it_holds(
    #[case] handle: u32,
    #[case] expected: Result<&str, Error>,
) {
    let model = effect();
    let effect = model.effect().expect("version 33");
    let found = effect.object_by_handle(handle).map(|object| {
        String::from_utf8_lossy(object.name.as_ref().expect("a name").as_bytes()).into_owned()
    });
    assert_eq!(found.as_deref().map_err(Clone::clone), expected);
}

#[test]
fn an_object_s_id_is_its_name_s_jamcrc_s_low_20_bits() {
    // `BSBlendAlpha` and `BSSolid` as material files name them: 0x23baf188 and 0x62b2d186.
    assert_eq!(object_id(b"BSBlendAlpha"), 0x23baf);
    assert_eq!(object_id(b"BSSolid"), 0x62b2d);
}
