//! rMaterial: its tables, its texture union chosen by `dti`, its bit fields, its offsets into the
//! carried data, its versions, its field table, and the crossing to the PS4 layout through the
//! PC image.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_schema::core::{FieldTable, RelOffset, Resource, Rest, VersionStatus};
use ddon_schema::material::{LutInfo, Material, MaterialInfo, Materials, TextureData, TextureInfo};
use ddon_schema::{Error, Layout, Text};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn path(name: &str) -> TextureInfo {
    TextureInfo {
        dti: 0x241f_5deb,
        data: TextureData::Path {
            path: Text::from(name),
            fill: vec![0xcd; 63 - name.len()],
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

fn info(states: Option<u32>, animation_list: Option<u32>) -> MaterialInfo {
    MaterialInfo {
        dti: 0x655a_905b,
        name: 0x656d_9af4,
        state_bufsize: 8,
        bsstate: 1,
        dsstate: 2,
        rsstate: 3,
        state_num: 0xfff,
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
        animation_bufsize: 4,
        states: RelOffset(states),
        animation_list: RelOffset(animation_list),
    }
}

fn tables(textures: Vec<TextureInfo>, materials: Vec<MaterialInfo>, data: Vec<u8>) -> Material {
    Material::V34(Materials {
        shader_version: 0x4363_cdf4,
        textures,
        materials,
        data: Rest(data),
    })
}

fn material(textures: Vec<TextureInfo>, materials: Vec<MaterialInfo>) -> Material {
    tables(textures, materials, vec![0x5a; 12])
}

#[rstest]
#[case::empty(material(vec![], vec![]))]
#[case::one_texture(material(vec![path("obj\\a_BM")], vec![info(Some(0), None)]))]
#[case::a_lookup_table(material(vec![lut()], vec![info(Some(4), Some(8))]))]
#[case::many(material(vec![path(""), lut(), path("b")], vec![info(Some(0), Some(12)); 3]))]
#[case::no_bit_set(material(vec![], vec![MaterialInfo {
    state_num: 0, reserved1: false, id: 0, tangent: false, half_lambert: false, stencil_ref: 0,
    alphatest_ref: 0, polygon_offset: 0, alphatest: false, alphatest_func: 0, draw_pass: 0,
    layer_id: 0, deferred_lighting: false, ..info(None, None)
}]))]
fn a_material_round_trips_in_the_pc_layout(#[case] model: Material) {
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(Material::read(&bytes, Layout::Pc).as_ref(), Ok(&model));
    assert_eq!(model.version_status(), VersionStatus::Season2);
    let json = serde_json::to_string(&model).expect("serializes");
    assert_eq!(
        serde_json::from_str::<Material>(&json).expect("and back"),
        model
    );
}

#[test]
fn the_header_holds_the_counts_and_the_tables_offsets() {
    let model = material(vec![path("a"), lut()], vec![info(Some(4), None)]);
    let bytes = model.write(Layout::Pc).expect("writes");
    let words: Vec<u32> = (0..7).map(|index| word(&bytes, index * 4)).collect();
    assert_eq!(words, [0x004c_524d, 34, 1, 2, 0x4363_cdf4, 0x1c, 0xb4]);
    // The material's `states` and `animation_list`: 4 bytes into the data after its record.
    assert_eq!(
        (word(&bytes, 0xb4 + 0x34), word(&bytes, 0xb4 + 0x38)),
        (0xf0 + 4, 0)
    );
    assert_eq!(bytes.len(), 0xf0 + 12);
}

#[test]
fn the_bit_fields_pack_from_the_lowest_bit() {
    let one = MaterialInfo {
        state_num: 1,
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
        ..info(None, None)
    };
    let bytes = material(vec![], vec![one])
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(word(&bytes, 0x1c + 0x18), 1 | 2 << 13 | 1 << 29);
    assert_eq!(
        word(&bytes, 0x1c + 0x1c),
        3 | 4 << 8 | 5 << 16 | 6 << 21 | 7 << 24 | 1 << 29
    );
}

#[rstest]
#[case::another_version(35)]
#[case::an_earlier_version(33)]
fn another_version_reads_and_writes_back_as_bytes(#[case] version: u32) {
    let model = material(vec![path("a")], vec![info(Some(0), None)]);
    let (read, bytes) = with_version(&model, version);
    let read = read.expect("reads");
    assert_eq!(
        read,
        Material::Unknown {
            version,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(read.version_status(), VersionStatus::Unknown(version));
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

const OUTSIDE: Error = Error::Invalid {
    what: "states",
    why: "it does not point into the data after the tables",
};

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
#[case::states_inside_the_tables(|mut b: Vec<u8>| { b[0x68 + 0x34] = 0x10; b }, OUTSIDE)]
#[case::states_past_the_file(|mut b: Vec<u8>| { b[0x68 + 0x34] = 0xb5; b }, OUTSIDE)]
#[case::a_path_without_nul(
    |mut b: Vec<u8>| { b[0x28..0x68].fill(b'a'); b },
    Error::Invalid { what: "TEXTURE_INFO::rpath", why: "it has no NUL in its 64 bytes" }
)]
#[case::a_table_past_the_file(
    |mut b: Vec<u8>| { b[8] = 9; b[0x68 + 0x34] = 0; b },
    Error::Truncated { what: "rMaterial", at: 0 }
)]
fn a_malformed_material_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let model = material(vec![path("a")], vec![info(Some(0), None)]);
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(Material::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::a_path_too_long(
    material(vec![TextureInfo { dti: 1, data: TextureData::Path { path: Text::from("a"), fill: vec![] } }], vec![]),
    Error::Invalid { what: "TEXTURE_INFO::rpath", why: "the path, its NUL and the fill are not 64 bytes" }
)]
#[case::a_path_with_a_nul(
    material(vec![TextureInfo { dti: 1, data: TextureData::Path { path: Text::from("a\0"), fill: vec![0; 61] } }], vec![]),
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
#[case::states_past_the_data(
    material(vec![], vec![info(Some(13), None)]),
    Error::Invalid { what: "states", why: "it points past the data" }
)]
#[case::an_animation_list_past_the_data(
    material(vec![], vec![info(None, Some(13))]),
    Error::Invalid { what: "animation_list", why: "it points past the data" }
)]
#[case::a_bit_field_too_wide(
    material(vec![], vec![MaterialInfo { draw_pass: 32, ..info(None, None) }]),
    Error::Overflow { what: "draw_pass" }
)]
#[case::a_state_count_too_wide(
    material(vec![], vec![MaterialInfo { state_num: 0x1000, ..info(None, None) }]),
    Error::Overflow { what: "state_num" }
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

/// A material with one state block of one STATE (`bits`, `ivalue`) and 4 bytes of data, at the
/// 16-byte boundary after the records, as the PC layout places it.
fn with_states(bits: u32, ivalue: u32) -> Material {
    Material::V34(state_tables(bits, ivalue))
}

/// [`with_states`]'s tables.
fn state_tables(bits: u32, ivalue: u32) -> Materials {
    // The records end at 0x1c + 0x4c + 0x3c = 0xa4; the block starts at 0xb0.
    let mut data = vec![0; 0xc];
    for word in [bits, ivalue, 0x1234_5678, 0x5a5a_5a5a] {
        data.extend(word.to_le_bytes());
    }
    let state = MaterialInfo {
        state_bufsize: 16,
        state_num: 1,
        animation_bufsize: 0,
        ..info(Some(0xc), None)
    };
    Materials {
        shader_version: 0x4363_cdf4,
        textures: vec![path("a")],
        materials: vec![state],
        data: Rest(data),
    }
}

#[rstest]
#[case::empty(tables(vec![], vec![], vec![0; 4]))]
#[case::a_state_block(with_states(2, 7))]
#[case::a_state_with_an_offset(with_states(1, 12))]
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
    let bytes = with_states(2, 7).write(Layout::Ps4).expect("widens");
    assert_eq!(Material::read(&spoil(bytes), Layout::Ps4), Err(expected));
}

#[test]
fn a_pc_block_off_its_rule_has_no_ps4_layout() {
    let mut tables = state_tables(2, 7);
    tables.data.0[0] = 1;
    assert_eq!(
        Material::V34(tables).write(Layout::Ps4),
        Err(Error::NonZero {
            what: "a byte the PS4 translation drops",
            at: 0xa4
        })
    );
}
