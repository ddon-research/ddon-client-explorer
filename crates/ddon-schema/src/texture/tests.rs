use super::{Header, MAGIC, ShFactor, TYPE_CUBE, Texture, VERSIONS};
use crate::core::{FieldTable, Resource};
use crate::{Error, Layout};
use rstest::rstest;

fn header(kind: u8, level_count: u8, array_count: u8) -> Header {
    Header {
        version: VERSIONS[0],
        attr: 0,
        prebias: 1,
        kind,
        level_count,
        width: 8191,
        height: 4,
        array_count,
        format: 24,
        depth: 1,
        auto_resize: false,
        render_target: true,
        use_vtf: true,
    }
}

/// A texture of `level_count` levels in `array_count` layers, each subresource's bytes its
/// index repeated, sized `index + 1` so every offset differs (and one subresource is empty).
fn texture(kind: u8, level_count: u8, array_count: u8) -> Texture {
    let header = header(kind, level_count, array_count);
    let subresources = (0..header.subresource_count())
        .map(|index| {
            let byte = u8::try_from(index).expect("few subresources");
            vec![byte; index % 3]
        })
        .collect();
    let sh_factor = (kind == TYPE_CUBE).then_some(ShFactor {
        r: [0.5; 9],
        g: [-1.0; 9],
        b: [2.25; 9],
    });
    Texture {
        header,
        sh_factor,
        subresources,
    }
}

#[rstest]
#[case::no_subresource(texture(2, 0, 1))]
#[case::one_level(texture(2, 1, 1))]
#[case::many_levels(texture(2, 10, 1))]
#[case::a_cube_map(texture(TYPE_CUBE, 3, 6))]
fn a_texture_round_trips_and_crosses_layouts(#[case] texture: Texture) {
    for layout in Layout::ALL {
        let bytes = texture.write(layout).expect("writes");
        let read = Texture::read(&bytes, layout).expect("reads");
        assert_eq!(read, texture, "{layout}");
        assert_eq!(read.write(layout), Ok(bytes), "{layout}");
    }
    let pc = texture.write(Layout::Pc).expect("writes");
    let ps4 = Texture::read(&pc, Layout::Pc)
        .and_then(|read| read.write(Layout::Ps4))
        .expect("crosses to the PS4");
    let back = Texture::read(&ps4, Layout::Ps4).and_then(|read| read.write(Layout::Pc));
    assert_eq!(back, Ok(pc));
}

#[rstest]
#[case::pc(Layout::Pc, 4)]
#[case::ps4(Layout::Ps4, 8)]
fn each_offset_moves_by_the_table_width(#[case] layout: Layout, #[case] width: usize) {
    let bytes = texture(2, 3, 1).write(layout).expect("writes");
    let table_end = 16 + 3 * width;
    let first = bytes.get(16..20).expect("the first offset");
    assert_eq!(
        u32::from_le_bytes(first.try_into().expect("four bytes")),
        u32::try_from(table_end).expect("small")
    );
    // The subresources are 0, 1 and 2 bytes long.
    assert_eq!(bytes.len(), table_end + 3);
}

#[test]
fn the_header_bits_sit_where_dwarf_declares_them() {
    let bytes = texture(2, 1, 1).write(Layout::Pc).expect("writes");
    let word = |index: usize| {
        let at = index * 4;
        u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
    };
    assert_eq!(word(0), MAGIC);
    assert_eq!(word(1), 0x209d | 1 << 24 | 2 << 28);
    assert_eq!(word(2), 1 | 8191 << 6 | 4 << 19);
    assert_eq!(word(3), 1 | 24 << 8 | 1 << 16 | 1 << 30 | 1 << 31);
}

#[test]
fn a_texture_exports_to_json_and_back() {
    let texture = texture(TYPE_CUBE, 1, 6);
    let json = serde_json::to_string(&texture).expect("serializes");
    assert!(json.contains("\"type\":6"), "{json}");
    assert_eq!(
        serde_json::from_str::<Texture>(&json).expect("and back"),
        texture
    );
}

fn set_u32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

#[rstest]
#[case::empty(
    |_: Vec<u8>| Vec::new(),
    Error::Truncated { what: "the magic", at: 0 }
)]
#[case::not_tex(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 0, 0x2053_4444); bytes },
    Error::Unexpected { what: "the magic", at: 0, found: 0x2053_4444, expected: MAGIC.into() }
)]
#[case::another_version(
    |mut bytes: Vec<u8>| { bytes[4] = 0x9c; bytes },
    Error::Unexpected { what: "the version", at: 4, found: 0x209c, expected: 0x209d }
)]
#[case::a_short_table(
    |bytes: Vec<u8>| bytes[..20].to_vec(),
    Error::Truncated { what: "a subresource offset", at: 20 }
)]
#[case::a_gap_after_the_table(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 16, 29); bytes },
    Error::Unexpected { what: "a subresource offset", at: 16, found: 29, expected: 28 }
)]
#[case::decreasing_offsets(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 20, 30); bytes },
    Error::Invalid { what: "the subresource offsets", why: "they decrease" }
)]
#[case::an_offset_past_the_end(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 24, 99); bytes },
    Error::Truncated { what: "a subresource", at: 28 }
)]
fn a_malformed_file_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    // Three subresources of 0, 1 and 2 bytes: the table ends at 28, the pixels at 31.
    let bytes = texture(2, 3, 1).write(Layout::Pc).expect("writes");
    assert_eq!(Texture::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::the_version_without_srgb(VERSIONS[1])]
#[case::the_version_with_srgb(VERSIONS[0])]
fn both_versions_the_game_takes_read(#[case] version: u16) {
    let mut texture = texture(2, 1, 1);
    texture.header.version = version;
    let bytes = texture.write(Layout::Pc).expect("writes");
    assert_eq!(Texture::read(&bytes, Layout::Pc), Ok(texture));
}

#[rstest]
#[case::a_width_past_13_bits(
    |texture: &mut Texture| texture.header.width = 8192,
    Error::Overflow { what: "width" }
)]
#[case::a_level_count_past_6_bits(
    |texture: &mut Texture| { texture.header.level_count = 64; texture.subresources = vec![vec![]; 64]; },
    Error::Overflow { what: "level_count" }
)]
#[case::a_cube_without_sh_factors(
    |texture: &mut Texture| texture.header.kind = TYPE_CUBE,
    Error::Invalid { what: "the SH factors", why: "a cube map holds them and no other type does" }
)]
#[case::a_missing_subresource(
    |texture: &mut Texture| { texture.subresources.pop(); },
    Error::Invalid { what: "the subresources", why: "their count is not level_count × array_count" }
)]
fn a_model_the_layout_cannot_hold_is_refused(
    #[case] spoil: fn(&mut Texture),
    #[case] expected: Error,
) {
    let mut texture = texture(2, 3, 1);
    spoil(&mut texture);
    assert_eq!(texture.write(Layout::Pc), Err(expected));
}

#[rstest]
#[case::the_first(0, 0, Some(&[][..]))]
#[case::the_last_level(0, 2, Some(&[2, 2][..]))]
#[case::the_second_layer(1, 0, Some(&[3, 3, 3][..]))]
#[case::a_level_past_the_count(0, 3, None)]
#[case::a_layer_past_the_count(2, 0, None)]
fn a_subresource_is_found_by_layer_and_level(
    #[case] layer: usize,
    #[case] level: usize,
    #[case] expected: Option<&[u8]>,
) {
    let mut texture = texture(2, 3, 2);
    texture.subresources[3] = vec![3; 3];
    assert_eq!(texture.subresource(layer, level), expected);
}

#[rstest]
#[case::pc(Layout::Pc, "u32", 4)]
#[case::ps4(Layout::Ps4, "u64", 8)]
fn the_field_table_names_the_offset_width(
    #[case] layout: Layout,
    #[case] kind: &str,
    #[case] width: usize,
) {
    let rows = Texture::field_table(layout);
    assert_eq!(rows.len(), 1 + 13 + 3 + 1);
    let last = rows.last().expect("the offset row");
    assert_eq!((last.kind, last.width), (kind, Some(width)));
    assert_eq!(rows[0].name, "magic");
}

#[rstest]
#[case::the_widest("version", "u32 : 16")]
#[case::a_middle_one("width", "u32 : 13")]
#[case::one_bit("use_vtf", "u32 : 1")]
fn the_field_table_gives_each_bit_field_its_width(#[case] name: &str, #[case] kind: &str) {
    let rows = Texture::field_table(Layout::Ps4);
    let row = rows
        .iter()
        .find(|row| row.name == name)
        .expect("the bit field's row");
    assert_eq!(row.kind, kind);
}
