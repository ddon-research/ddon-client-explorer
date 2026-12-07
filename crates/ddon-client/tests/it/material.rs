//! rMaterial: its tables, its texture union chosen by `dti`, its bit fields, each material's state
//! block and animation list placed by its offsets, its versions, its field table, and the
//! crossing to the PS4 layout through the PC image.

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::material::{
    ANIMATION_LIST, ANIMATION_OFFSET, Animation, AnimationList, KeyFloat, KeyTexCoord, Keys,
    LutInfo, Material, MaterialInfo, Materials, Param, STATE_BUFSIZE, STATE_TYPE, State,
    StateBlock, StateKind, TextureData, TextureInfo,
};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

pub(crate) fn path(name: &str) -> TextureInfo {
    TextureInfo {
        dti: 0x241f_5deb,
        data: TextureData::Path {
            path: Text::from(name),
        },
    }
}

fn lut() -> TextureInfo {
    TextureInfo {
        dti: 0,
        data: TextureData::Lut(LutInfo {
            kind: 1,
            format: 2,
            width: 256,
            height: 1,
            min_value: 0.0,
            max_value: 1.0,
            param1: -0.5,
            param2: 0.25,
            hermite_x: [1, 2, 3, 4, 5, 6, 7, 8],
            hermite_y: [8, 7, 6, 5, 4, 3, 2, 1],
        }),
    }
}

pub(crate) fn state(kind: StateKind, value: u32) -> State {
    State {
        kind,
        group: 2,
        index: 3,
        value,
        handle: 0x1234_5678,
    }
}

/// A state block of `count` constant-buffer STATEs, with two words of constants when `constants`.
pub(crate) fn block(count: usize, constants: bool) -> StateBlock {
    StateBlock {
        states: vec![state(StateKind::ConstantBuffer, 16); count],
        constants: if constants {
            vec![0x5a5a_5a5a; 2]
        } else {
            vec![]
        },
    }
}

/// An animation list of two animations: one with two constant buffers and two PARAMs (a
/// `PARAM_TEXCOORD` of two keys, a `PARAM_FLOAT` of one), one with neither; 140 bytes.
fn animations() -> AnimationList {
    AnimationList {
        animations: vec![
            Animation {
                length: 30,
                repeat: true,
                run: false,
                crc: 0xdead_beef,
                cbuffers: vec![7, 8],
                params: vec![
                    Param {
                        handle: 1,
                        kind: 6,
                        interpolate: 1,
                        keys: Keys::TexCoord {
                            svhandle: 0x11,
                            keys: vec![
                                KeyTexCoord {
                                    frame: 0,
                                    value: [1.0, 2.0, 3.0, 4.0],
                                    rad: 0.5,
                                };
                                2
                            ],
                        },
                    },
                    Param {
                        handle: 2,
                        kind: 0,
                        interpolate: 0,
                        keys: Keys::Float {
                            svhandle: 0x22,
                            keys: vec![KeyFloat {
                                frame: 3,
                                value: -1.0,
                            }],
                        },
                    },
                ],
            },
            Animation {
                length: 0,
                repeat: false,
                run: true,
                crc: 1,
                cbuffers: vec![],
                params: vec![],
            },
        ],
    }
}

pub(crate) fn info(states: StateBlock, animation: Option<AnimationList>) -> MaterialInfo {
    MaterialInfo {
        dti: 0x655a_905b,
        name: 0x656d_9af4,
        bsstate: 1,
        dsstate: 2,
        rsstate: 3,
        reserved1: true,
        id: 0xffff,
        fog: false,
        tangent: true,
        half_lambert: true,
        stencil_ref: 0xff,
        alphatest_ref: 0x80,
        polygon_offset: 15,
        alphatest: true,
        alphatest_func: 7,
        draw_pass: 31,
        layer_id: 3,
        deferred_lighting: true,
        blend_factor: [0.0, -0.0, 1.0, 0.5],
        states,
        animation,
    }
}

pub(crate) fn material(textures: Vec<TextureInfo>, materials: Vec<MaterialInfo>) -> Material {
    Material::V34(Materials {
        shader_version: 0x4363_cdf4,
        textures,
        materials,
    })
}

#[rstest]
#[case::empty(material(vec![], vec![]))]
#[case::one_texture(material(vec![path("obj\\a_BM")], vec![info(block(1, true), None)]))]
#[case::an_animation_list(material(vec![lut()], vec![info(block(2, false), Some(animations()))]))]
#[case::many(material(vec![path(""), lut(), path("b")], vec![
    info(StateBlock::default(), None),
    info(block(3, true), Some(animations())),
    info(block(0, true), None),
    info(block(1, true), Some(animations())),
]))]
#[case::no_bit_set(material(vec![], vec![MaterialInfo {
    reserved1: false, id: 0, tangent: false, half_lambert: false, stencil_ref: 0,
    alphatest_ref: 0, polygon_offset: 0, alphatest: false, alphatest_func: 0, draw_pass: 0,
    layer_id: 0, deferred_lighting: false, ..info(StateBlock::default(), None)
}]))]
fn a_material_round_trips_in_the_pc_layout(#[case] model: Material) {
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(Material::read(&bytes, Layout::Pc).as_ref(), Ok(&model));
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
    let json = serde_json::to_string(&model).expect("serializes");
    assert_eq!(
        serde_json::from_str::<Material>(&json).expect("and back"),
        model
    );
}

#[test]
fn the_header_holds_the_counts_and_the_tables_offsets() {
    let model = material(vec![path("a"), lut()], vec![info(block(1, true), None)]);
    let bytes = model.write(Layout::Pc).expect("writes");
    let words: Vec<u32> = (0..7).map(|index| word(&bytes, index * 4)).collect();
    assert_eq!(words, [0x004c_524d, 34, 1, 2, 0x4363_cdf4, 0x1c, 0xb4]);
    // `state_bufsize`, `states` and `animation_list`: the block at the data's start.
    assert_eq!(
        (
            word(&bytes, 0xb4 + 8),
            word(&bytes, 0xb4 + 0x34),
            word(&bytes, 0xb4 + 0x38)
        ),
        (24, 0xf0, 0)
    );
    assert_eq!(bytes.len(), 0x110);
}

#[test]
fn the_blocks_lie_where_the_layout_puts_them() {
    let model = material(
        vec![path("a")],
        vec![
            info(block(1, true), Some(animations())),
            info(StateBlock::default(), Some(animations())),
        ],
    );
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(&bytes[0x28..0x2a], b"a\0", "the path and its NUL");
    assert_eq!(&bytes[0x2a..0x68], &[0xcd; 62], "the path's fill");
    // The records end at 0xe0: the state block there, 24 bytes; the empty block at the next
    // 16-byte boundary, taking no room; each animation list straight after the block before it.
    let first = 0x1c + 0x4c;
    let second = first + 0x3c;
    let at = |record: usize, member: usize| word(&bytes, record + member);
    assert_eq!((at(first, 8), at(first, 0x34)), (24, 0xe0));
    assert_eq!((at(second, 8), at(second, 0x34)), (0, 0x100));
    assert_eq!((at(first, 0x30), at(first, 0x38)), (140, 0xf8));
    assert_eq!((at(second, 0x30), at(second, 0x38)), (140, 0xf8 + 140));
    let list = 0xf8;
    // `animations`, the first animation's `cbuffers` and `params`, the second's `cbuffers`.
    assert_eq!(
        [4, 8, 12 + 8, 12 + 16, 12 + 20, 124 + 8].map(|member| word(&bytes, list + member)),
        [12, 124, 36, 44, 104, 0]
    );
    assert_eq!(bytes.len(), 0xf8 + 140 + 140);
}

#[test]
fn the_bit_fields_pack_from_the_lowest_bit() {
    let one = MaterialInfo {
        reserved1: false,
        id: 2,
        fog: true,
        tangent: false,
        half_lambert: false,
        stencil_ref: 3,
        alphatest_ref: 4,
        polygon_offset: 5,
        alphatest: false,
        alphatest_func: 6,
        draw_pass: 7,
        layer_id: 1,
        deferred_lighting: false,
        ..info(block(1, false), None)
    };
    let bytes = material(vec![], vec![one])
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(word(&bytes, 0x1c + 0x18), 1 | 2 << 13 | 1 << 29);
    assert_eq!(
        word(&bytes, 0x1c + 0x1c),
        3 | 4 << 8 | 5 << 16 | 6 << 21 | 7 << 24 | 1 << 29
    );
    // The STATE at the 16-byte boundary after the record: `type` 1, `group` 2 and `index` 3
    // from the lowest bit.
    assert_eq!(word(&bytes, 0x60), 1 | 2 << 4 | 3 << 20);
}

#[rstest]
#[case::another_version(35)]
#[case::an_earlier_version(33)]
fn another_version_reads_and_writes_back_as_bytes(#[case] version: u32) {
    let model = material(vec![path("a")], vec![info(block(1, true), None)]);
    let (read, bytes) = with_version(&model, version);
    let read = read.expect("reads");
    assert_eq!(
        read,
        Material::Unknown {
            version,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        read.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(version)
    );
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

const OUTSIDE: Error = Error::Invalid {
    what: "states",
    why: "it does not point into the data after the tables",
};

/// The one material's record in [`a_malformed_material_is_refused`], and its state block.
pub(crate) const RECORD: usize = 0x68;
const BLOCK: usize = 0xb0;

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rMaterial", at: 0 })]
#[case::another_magic(
    |mut b: Vec<u8>| { b[0] = 0x4e; b },
    Error::Binary { at: Some(0), why: "the magic is 5001806".to_owned() }
)]
#[case::a_moved_texture_table(
    |b: Vec<u8>| set_word(b, 0x14, 0x20),
    Error::Unexpected { what: "textures", at: 0x14, found: 0x20, expected: 0x1c }
)]
#[case::a_moved_material_table(
    |b: Vec<u8>| set_word(b, 0x18, 0x6c),
    Error::Unexpected { what: "materials", at: 0x18, found: 0x6c, expected: 0x68 }
)]
#[case::a_pointer_the_load_fills(
    |mut b: Vec<u8>| { b[0x20] = 1; b },
    Error::NonZero { what: "padding", at: 0x20 }
)]
#[case::states_inside_the_tables(|b: Vec<u8>| set_word(b, RECORD + 0x34, 0x10), OUTSIDE)]
#[case::states_past_the_file(|b: Vec<u8>| set_word(b, RECORD + 0x34, 0x1000), OUTSIDE)]
#[case::a_state_block_off_its_boundary(
    |b: Vec<u8>| set_word(b, RECORD + 0x34, 0xa4),
    Error::Unexpected { what: "MATERIAL_INFO::states", at: RECORD + 0x34, found: 0xa4, expected: 0xb0 }
)]
#[case::a_state_bufsize_short_of_its_states(|b: Vec<u8>| set_word(b, RECORD + 8, 8), STATE_BUFSIZE)]
#[case::a_state_bufsize_short_of_its_constants(|b: Vec<u8>| set_word(b, RECORD + 8, 14), STATE_BUFSIZE)]
#[case::a_padding_byte_before_the_block(
    |mut b: Vec<u8>| { b[0xa4] = 1; b },
    Error::NonZero { what: "the padding between a material's blocks", at: 0xa4 }
)]
#[case::a_padding_byte_before_the_constants(
    |mut b: Vec<u8>| { b[BLOCK + 12] = 1; b },
    Error::NonZero { what: "the padding before a state block's constant buffers", at: BLOCK + 12 }
)]
#[case::a_padding_byte_at_the_end(
    |mut b: Vec<u8>| { b[BLOCK + 24] = 1; b },
    Error::NonZero { what: "the padding between a material's blocks", at: BLOCK + 24 }
)]
#[case::bytes_after_the_end(
    |mut b: Vec<u8>| { b.extend([0; 16]); b },
    Error::Trailing { at: BLOCK + 32, count: 16 }
)]
#[case::an_animation_list_without_its_size(
    |b: Vec<u8>| set_word(b, RECORD + 0x38, 0xc8),
    ANIMATION_LIST
)]
#[case::a_path_without_nul(
    |mut b: Vec<u8>| { b[0x28..0x68].fill(b'a'); b },
    Error::Invalid { what: "TEXTURE_INFO::rpath", why: "it has no NUL in its 64 bytes" }
)]
#[case::a_zero_after_the_path_s_nul(
    |mut b: Vec<u8>| { b[0x2a] = 0; b },
    Error::Unexpected { what: "TEXTURE_INFO::rpath's fill", at: 0x2a, found: 0, expected: 0xcd }
)]
#[case::another_byte_at_the_path_s_end(
    |mut b: Vec<u8>| { b[0x67] = 0xcc; b },
    Error::Unexpected { what: "TEXTURE_INFO::rpath's fill", at: 0x67, found: 0xcc, expected: 0xcd }
)]
#[case::a_table_past_the_file(
    |mut b: Vec<u8>| { b[8] = 9; b[RECORD + 0x34] = 0; b },
    Error::Truncated { what: "rMaterial", at: 0 }
)]
fn a_malformed_material_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let model = material(vec![path("a")], vec![info(block(1, true), None)]);
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(Material::read(&spoil(bytes), Layout::Pc), Err(expected));
}

/// Where [`a_malformed_animation_list_is_refused`]'s list starts: the empty state block takes
/// no room, so the list starts where the records end.
const LIST: usize = 0xa4;

#[rstest]
#[case::an_animation_off_its_place(|b: Vec<u8>| set_word(b, LIST + 4, 16), ANIMATION_OFFSET)]
#[case::constant_buffers_off_their_place(|b: Vec<u8>| set_word(b, LIST + 12 + 8, 40), ANIMATION_OFFSET)]
#[case::a_param_off_its_place(|b: Vec<u8>| set_word(b, LIST + 12 + 16, 48), ANIMATION_OFFSET)]
#[case::constant_buffers_without_a_count(|b: Vec<u8>| set_word(b, LIST + 124 + 8, 4), ANIMATION_OFFSET)]
#[case::an_animation_list_on_another_place(
    |b: Vec<u8>| set_word(b, RECORD + 0x38, 0xa8),
    Error::Unexpected { what: "MATERIAL_INFO::animation_list", at: RECORD + 0x38, found: 0xa8, expected: 0xa4 }
)]
fn a_malformed_animation_list_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let list = info(StateBlock::default(), Some(animations()));
    let bytes = material(vec![path("a")], vec![list])
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(word(&bytes, RECORD + 0x38), 0xa4);
    assert_eq!(Material::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::a_path_of_64_bytes(
    material(vec![path(&"a".repeat(64))], vec![]),
    Error::Invalid { what: "TEXTURE_INFO::rpath", why: "the path and its NUL are past 64 bytes" }
)]
#[case::a_path_with_a_nul(
    material(vec![TextureInfo { dti: 1, data: TextureData::Path { path: Text::from("a\0") } }], vec![]),
    Error::Invalid { what: "a string", why: "a string holds a NUL" }
)]
#[case::a_path_of_dti_zero(
    material(vec![TextureInfo { dti: 0, ..path("") }], vec![]),
    Error::Invalid { what: "TEXTURE_INFO::dti", why: "a path's dti of 0 reads back as a lookup table" }
)]
#[case::a_lookup_table_of_another_dti(
    material(vec![TextureInfo { dti: 1, ..lut() }], vec![]),
    Error::Invalid { what: "TEXTURE_INFO::dti", why: "a lookup table's dti that is not 0 reads back as a path" }
)]
#[case::a_bit_field_too_wide(
    material(vec![], vec![MaterialInfo { draw_pass: 32, ..info(StateBlock::default(), None) }]),
    Error::Overflow { what: "draw_pass" }
)]
#[case::a_state_count_too_wide(
    material(vec![], vec![info(block(0x1000, false), None)]),
    Error::Overflow { what: "MATERIAL_INFO::state_num" }
)]
#[case::a_state_type_that_reads_back_as_another(
    material(vec![], vec![info(StateBlock { states: vec![state(StateKind::Other(3), 0)], constants: vec![] }, None)]),
    STATE_TYPE
)]
#[case::a_state_type_too_wide(
    material(vec![], vec![info(StateBlock { states: vec![state(StateKind::Other(16), 0)], constants: vec![] }, None)]),
    STATE_TYPE
)]
#[case::a_state_index_too_wide(
    material(vec![], vec![info(StateBlock { states: vec![State { index: 0x1000, ..state(StateKind::Texture, 0) }], constants: vec![] }, None)]),
    Error::Overflow { what: "STATE::index" }
)]
#[case::a_param_type_too_wide(
    material(vec![], vec![info(StateBlock::default(), Some(AnimationList {
        animations: vec![Animation { params: vec![Param { kind: 16, ..Param::default() }], ..Animation::default() }],
    }))]),
    Error::Overflow { what: "PARAM::type" }
)]
fn a_material_the_format_cannot_hold_is_refused(#[case] model: Material, #[case] expected: Error) {
    assert_eq!(model.write(Layout::Pc), Err(expected));
}

#[test]
fn the_field_table_is_the_pc_layout_with_each_bit_field() {
    let rows = Material::field_table(Layout::Pc);
    assert_eq!(Material::field_table(Layout::Ps4), rows);
    let at = |record, name| {
        let row = row(&rows, record, name);
        (row.kind, row.offset, row.width, row.member_offset)
    };
    assert_eq!(at("HEADER", "magic"), ("u32", Some(0), Some(4), None));
    assert_eq!(
        at("HEADER", "materials"),
        ("u32", Some(0x18), Some(4), Some(0x20))
    );
    assert_eq!(
        at("TEXTURE_INFO", "plut"),
        ("u32", Some(8), Some(4), Some(0x10))
    );
    assert_eq!(
        at("TEXTURE_INFO", "rpath"),
        ("char[64]", Some(0xc), Some(64), Some(0x18))
    );
    assert_eq!(
        at("LUT_INFO", "hermite_y"),
        ("u16[8]", Some(0x30), Some(16), Some(0x30))
    );
    assert_eq!(
        at("MATERIAL_INFO", "id"),
        ("u32 : 16", Some(0x18), Some(4), Some(0x1c))
    );
    assert_eq!(
        at("MATERIAL_INFO", "deferred_lighting"),
        ("u32 : 1", Some(0x1c), Some(4), Some(0x20))
    );
    assert_eq!(
        at("MATERIAL_INFO", "animation_list"),
        ("u32", Some(0x38), Some(4), Some(0x40))
    );
    assert_eq!(rows.len(), 7 + 4 + 10 + 24);
}

/// A material with one state block of one STATE (`kind`, `value`) and 4 bytes of constants.
fn with_states(kind: StateKind, value: u32) -> Material {
    material(
        vec![path("a")],
        vec![info(
            StateBlock {
                states: vec![state(kind, value)],
                constants: vec![0x5a; 4],
            },
            None,
        )],
    )
}

#[rstest]
#[case::empty(material(vec![], vec![]))]
#[case::a_state_block(with_states(StateKind::Sampler, 7))]
#[case::a_state_with_an_offset(with_states(StateKind::ConstantBuffer, 16))]
#[case::animation_lists(material(vec![path("a")], vec![
    info(block(1, true), Some(animations())),
    info(block(1, true), Some(animations())),
]))]
fn a_material_crosses_to_the_ps4_layout_and_back(#[case] model: Material) {
    let pc = round_trip(&model);
    let ps4 = model.write(Layout::Ps4).expect("widens");
    assert!(ps4.len() > pc.len());
}

#[rstest]
#[case::padding1(
    |mut b: Vec<u8>| { b[0x14] = 1; b },
    Error::NonZero { what: "a byte the PS4 translation drops", at: 0x14 }
)]
#[case::a_moved_texture_table(
    |mut b: Vec<u8>| { b[0x18] = 0x30; b },
    Error::Invalid { what: "the PS4 translation", why: "the header's offsets" }
)]
fn a_malformed_ps4_material_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = with_states(StateKind::Sampler, 7)
        .write(Layout::Ps4)
        .expect("widens");
    assert_eq!(Material::read(&spoil(bytes), Layout::Ps4), Err(expected));
}
