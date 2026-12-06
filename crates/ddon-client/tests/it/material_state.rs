//! rMaterial's shader states read from a material's state block, and a material found by the
//! hash of its name.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::Resource;
use ddon_client::material::{
    Material, MaterialInfo, Materials, State, StateBlock, StateKind, TextureData, TextureInfo,
    name_hash,
};
use ddon_client::{Layout, Text};
use rstest::rstest;

fn info(name: &str, states: Vec<State>) -> MaterialInfo {
    MaterialInfo {
        dti: 0x7a11_6358,
        name: name_hash(name.as_bytes()),
        bsstate: 0,
        dsstate: 0,
        rsstate: 0,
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
        states: StateBlock {
            states,
            constants: vec![],
        },
        animation: None,
    }
}

fn materials(materials: Vec<MaterialInfo>) -> Materials {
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
    }
}

/// The file of one material whose state block is one STATE of `bits`, value 2 and handle
/// 0xabcde36d, read from its bytes.
fn read_state(bits: u32) -> Materials {
    let model = Material::V34(materials(vec![info(
        "body",
        vec![State {
            kind: StateKind::Function,
            group: 0,
            index: 0,
            value: 2,
            handle: 0xabcd_e36d,
        }],
    )]));
    let mut bytes = model.write(Layout::Pc).expect("writes");
    // The records end at 0xa4; the block starts at the 16-byte boundary after them.
    bytes[0xb0..0xb4].copy_from_slice(&bits.to_le_bytes());
    match Material::read(&bytes, Layout::Pc).expect("reads") {
        Material::V34(file) => Some(file),
        Material::Unknown { .. } => None,
    }
    .expect("version 34")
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
    let file = materials(vec![info("body", vec![]), info("hair", vec![])]);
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
    let file = read_state(bits);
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
    let state = State {
        kind: StateKind::Texture,
        group: 0,
        index: 0,
        value,
        handle: 0,
    };
    let file = materials(vec![info("body", vec![state])]);
    let states = file.states(0).expect("the states read");
    assert_eq!(states[0].texture(), texture);
    let path = texture.and_then(|texture| file.texture_path(texture));
    assert_eq!(path.is_some(), texture.is_some());
}

#[rstest]
#[case::no_state(0)]
#[case::one(1)]
#[case::many(3)]
fn a_state_block_holds_its_states(#[case] count: usize) {
    let state = State {
        kind: StateKind::Sampler,
        group: 0,
        index: 0,
        value: 0,
        handle: 0,
    };
    let file = materials(vec![info("body", vec![state; count])]);
    assert_eq!(file.states(0).map(|states| states.len()), Ok(count));
}

#[test]
fn a_material_past_the_table_is_refused() {
    let file = materials(vec![]);
    assert!(file.states(0).is_err());
}
