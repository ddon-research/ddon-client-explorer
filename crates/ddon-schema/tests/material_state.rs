//! rMaterial's shader states read from a material's state block, and a material found by the
//! hash of its name.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_schema::Text;
use ddon_schema::core::{RelOffset, Rest};
use ddon_schema::material::{
    MaterialInfo, Materials, STATES_PAST_THE_DATA, State, StateKind, TextureData, TextureInfo,
    name_hash,
};
use rstest::rstest;

fn info(name: &str, state_num: u16, states: Option<u32>) -> MaterialInfo {
    MaterialInfo {
        dti: 0x7a11_6358,
        name: name_hash(name.as_bytes()),
        state_bufsize: u32::from(state_num) * 12,
        bsstate: 0,
        dsstate: 0,
        rsstate: 0,
        state_num,
        reserved1: false,
        id: 0,
        fog: false,
        tangent: false,
        half_lambert: false,
        stencil_ref: 0,
        alphatest_ref: 0,
        polygon_offset: 0,
        alphatest: false,
        alphatest_func: 0,
        draw_pass: 0,
        layer_id: 0,
        deferred_lighting: false,
        blend_factor: [0.0; 4],
        animation_bufsize: 0,
        states: RelOffset(states),
        animation_list: RelOffset(None),
    }
}

/// A STATE's 12 bytes: its bits, value and handle.
fn state_bytes(bits: u32, value: u32, handle: u32) -> Vec<u8> {
    [bits, value, handle]
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect()
}

fn materials(materials: Vec<MaterialInfo>, data: Vec<u8>) -> Materials {
    Materials {
        shader_version: 0,
        textures: vec![TextureInfo {
            dti: 0x241f_5deb,
            data: TextureData::Path {
                path: Text::from("obj\\a_BM"),
                fill: vec![0xcd; 55],
            },
        }],
        materials,
        data: Rest(data),
    }
}

#[rstest]
#[case::the_check_value(b"123456789", 0x340b_c6d9)]
#[case::empty(b"", 0xffff_ffff)]
fn a_name_hashes_as_mt_crc(#[case] name: &[u8], #[case] hash: u32) {
    assert_eq!(name_hash(name), hash);
}

#[rstest]
#[case::the_first("body", Some(0))]
#[case::the_second("hair", Some(1))]
#[case::no_material("cloth", None)]
fn a_name_finds_its_material_by_hash(#[case] name: &str, #[case] found: Option<usize>) {
    let file = materials(vec![info("body", 0, None), info("hair", 0, None)], vec![]);
    assert_eq!(file.find(name.as_bytes()), found);
}

#[rstest]
#[case::function(0x0010_0010, StateKind::Function, None)]
#[case::constant_buffer(0x0010_0011, StateKind::ConstantBuffer, None)]
#[case::sampler(0x0010_0012, StateKind::Sampler, None)]
#[case::texture(0x0010_0013, StateKind::Texture, Some(1))]
#[case::procedural(0x0010_0014, StateKind::Procedural, None)]
#[case::past_procedural(0x0010_001f, StateKind::Other(15), None)]
fn each_state_type_reads_with_its_fields(
    #[case] bits: u32,
    #[case] kind: StateKind,
    #[case] texture: Option<usize>,
) {
    let file = materials(
        vec![info("body", 1, Some(4))],
        [vec![0; 4], state_bytes(bits, 2, 0xabcd_e36d)].concat(),
    );
    let states = file.states(0).expect("the states read");
    let expected = State {
        kind,
        group: 1,
        index: 1,
        value: 2,
        handle: 0xabcd_e36d,
    };
    assert_eq!(states, [expected]);
    assert_eq!(states[0].texture(), texture);
    assert_eq!(states[0].object(), 0x36d);
}

#[rstest]
#[case::the_default(0, None)]
#[case::the_first(1, Some(0))]
fn a_texture_state_names_its_texture_from_1(#[case] value: u32, #[case] texture: Option<usize>) {
    let file = materials(vec![info("body", 1, Some(0))], state_bytes(3, value, 0));
    let states = file.states(0).expect("the states read");
    assert_eq!(states[0].texture(), texture);
    let path = texture.and_then(|texture| file.texture_path(texture));
    assert_eq!(path.is_some(), texture.is_some());
}

#[rstest]
#[case::no_state_block(info("body", 3, None), Ok(0))]
#[case::no_state(info("body", 0, Some(0)), Ok(0))]
#[case::past_the_data(info("body", 2, Some(0)), Err(STATES_PAST_THE_DATA))]
fn a_state_block_holds_its_states_or_is_refused(
    #[case] info: MaterialInfo,
    #[case] expected: Result<usize, ddon_schema::Error>,
) {
    let file = materials(vec![info], state_bytes(3, 1, 0));
    assert_eq!(file.states(0).map(|states| states.len()), expected);
}

#[test]
fn a_material_past_the_table_is_refused() {
    let file = materials(vec![], vec![]);
    assert!(file.states(0).is_err());
}
