use super::{LutInfo, Material, MaterialInfo, TextureInfo};
use crate::core::{FieldTable, Resource};
use crate::{Error, Layout, Text};
use rstest::rstest;

fn path(name: &str) -> TextureInfo {
    TextureInfo::Path {
        dti: 0x241f_5deb,
        path: Text::from(name),
        fill: vec![0xcd; 63 - name.len()],
    }
}

fn lut() -> TextureInfo {
    TextureInfo::Lut(LutInfo {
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
    })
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
        states,
        animation_list,
    }
}

fn material(textures: Vec<TextureInfo>, materials: Vec<MaterialInfo>) -> Material {
    Material {
        shader_version: 0x4363_cdf4,
        textures,
        materials,
        data: vec![0x5a; 12],
    }
}

#[rstest]
#[case::empty(material(vec![], vec![]))]
#[case::one_texture(material(vec![path("obj\\a_BM")], vec![info(Some(0), None)]))]
#[case::a_lookup_table(material(vec![lut()], vec![info(Some(4), Some(8))]))]
#[case::many(material(vec![path(""), lut(), path("b")], vec![info(Some(0), Some(12)); 3]))]
fn a_material_round_trips_in_the_pc_layout(#[case] model: Material) {
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(Material::read(&bytes, Layout::Pc).as_ref(), Ok(&model));
    let json = serde_json::to_string(&model).expect("serializes");
    assert_eq!(
        serde_json::from_str::<Material>(&json).expect("and back"),
        model
    );
    assert_eq!(Material::field_table(Layout::Pc).len(), 33);
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "magic", at: 0 })]
#[case::another_version(
    |mut b: Vec<u8>| { b[4] = 35; b },
    Error::Unexpected { what: "version", at: 4, found: 35, expected: 34 }
)]
#[case::a_moved_texture_table(
    |mut b: Vec<u8>| { b[0x14] = 0x20; b },
    Error::Unexpected { what: "textures", at: 0x14, found: 0x20, expected: 0x1c }
)]
#[case::a_pointer_the_load_fills(
    |mut b: Vec<u8>| { b[0x20] = 1; b },
    Error::NonZero { what: "TEXTURE_INFO's pointers", at: 0x20 }
)]
#[case::states_inside_the_tables(
    |mut b: Vec<u8>| { b[0x68 + 0x34] = 0x10; b },
    Error::Invalid { what: "states", why: "it does not point into the data after the tables" }
)]
#[case::a_path_without_nul(
    |mut b: Vec<u8>| { b[0x28..0x68].fill(b'a'); b },
    Error::Invalid { what: "TEXTURE_INFO::rpath", why: "it has no NUL in its 64 bytes" }
)]
fn a_malformed_material_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let model = material(vec![path("a")], vec![info(Some(0), None)]);
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(Material::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::a_path_too_long(
    material(vec![TextureInfo::Path { dti: 1, path: Text::from("a"), fill: vec![] }], vec![]),
    Error::Invalid { what: "TEXTURE_INFO::rpath", why: "the path, its NUL and the fill are not 64 bytes" }
)]
#[case::a_path_of_dti_zero(
    material(vec![TextureInfo::Path { dti: 0, path: Text::from(""), fill: vec![0; 63] }], vec![]),
    Error::Invalid { what: "TEXTURE_INFO::dti", why: "a path's dti of 0 reads back as a lookup table" }
)]
#[case::states_past_the_data(
    material(vec![], vec![info(Some(13), None)]),
    Error::Invalid { what: "states", why: "it points past the data" }
)]
#[case::a_bit_field_too_wide(
    material(vec![], vec![MaterialInfo { draw_pass: 32, ..info(None, None) }]),
    Error::Overflow { what: "draw_pass" }
)]
fn a_material_the_format_cannot_hold_is_refused(#[case] model: Material, #[case] expected: Error) {
    assert_eq!(model.write(Layout::Pc), Err(expected));
}

/// A material with one state block of one STATE (`bits`, `ivalue`) and 4 bytes of data, at the
/// 16-byte boundary after the records, as every PC file places it.
fn with_states(bits: u32, ivalue: u32) -> Material {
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
    Material {
        data,
        ..material(vec![path("a")], vec![state])
    }
}

#[rstest]
#[case::empty(Material { data: vec![0; 4], ..material(vec![], vec![]) })]
#[case::a_state_block(with_states(2, 7))]
#[case::a_state_with_an_offset(with_states(1, 12))]
fn a_material_crosses_to_the_ps4_layout_and_back(#[case] model: Material) {
    let ps4 = model.write(Layout::Ps4).expect("widens");
    assert_eq!(Material::read(&ps4, Layout::Ps4).as_ref(), Ok(&model));
    let pc = model.write(Layout::Pc).expect("writes");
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
    let mut model = with_states(2, 7);
    model.data[0] = 1;
    assert_eq!(
        model.write(Layout::Ps4),
        Err(Error::NonZero {
            what: "a byte the PS4 translation drops",
            at: 0xa4
        })
    );
}
