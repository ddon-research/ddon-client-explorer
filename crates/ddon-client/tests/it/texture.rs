//! rTexture and rRenderTargetTexture read, write back in both layouts, cross between them,
//! refuse what their writes would not give back, and keep another version as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::render_target::{self, RenderTarget};
use ddon_client::texture::{
    self, Header, Image, SH_FACTOR_TYPE, SUBRESOURCE_COUNT, ShFactor, TYPE_CUBE, Texture,
};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn header(kind: u8, level_count: u8, array_count: u8) -> Header {
    Header {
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

/// An image of `level_count` levels in `array_count` layers, each subresource's bytes its
/// index repeated, sized `index % 3` so neighbouring offsets differ (and some subresources
/// are empty).
fn image(kind: u8, level_count: u8, array_count: u8) -> Image {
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
    Image {
        header,
        sh_factor,
        subresources,
    }
}

fn texture(kind: u8, level_count: u8, array_count: u8) -> Texture {
    Texture::V209d(image(kind, level_count, array_count))
}

#[rstest]
#[case::no_subresource(texture(2, 0, 1))]
#[case::one_level(texture(2, 1, 1))]
#[case::many_levels(texture(2, 10, 1))]
#[case::a_cube_map(texture(TYPE_CUBE, 3, 6))]
#[case::the_version_without_srgb(Texture::Va09d(image(2, 2, 1)))]
fn a_texture_round_trips_and_crosses_layouts(#[case] texture: Texture) {
    let pc = round_trip(&texture);
    assert_eq!(word(&pc, 0), texture::MAGIC);
}

#[rstest]
#[case::pc(Layout::Pc, 4)]
#[case::ps4(Layout::Ps4, 8)]
fn each_offset_moves_by_the_table_width(#[case] layout: Layout, #[case] width: usize) {
    let bytes = texture(2, 3, 1).write(layout).expect("writes");
    let table_end = 16 + 3 * width;
    assert_eq!(word(&bytes, 16), u32::try_from(table_end).expect("small"));
    // The subresources are 0, 1 and 2 bytes long.
    assert_eq!(bytes.len(), table_end + 3);
}

#[test]
fn the_header_bits_sit_where_the_header_declares_them() {
    let bytes = texture(2, 1, 1).write(Layout::Pc).expect("writes");
    assert_eq!(word(&bytes, 0), texture::MAGIC);
    assert_eq!(word(&bytes, 4), 0x209d | 1 << 24 | 2 << 28);
    assert_eq!(word(&bytes, 8), 1 | 8191 << 6 | 4 << 19);
    assert_eq!(word(&bytes, 12), 1 | 24 << 8 | 1 << 16 | 1 << 30 | 1 << 31);
}

#[test]
fn a_texture_names_its_type_and_version_in_json() {
    let json = serde_json::to_string(&texture(TYPE_CUBE, 1, 6)).expect("serializes");
    assert!(json.starts_with("{\"V209d\":"), "{json}");
    assert!(json.contains("\"type\":6"), "{json}");
}

#[rstest]
#[case::empty(|_: Vec<u8>| Vec::new(), Error::Truncated { what: "rTexture", at: 0 })]
#[case::not_tex(
    |bytes: Vec<u8>| set_word(bytes, 0, 0x2053_4444),
    Error::Binary { at: Some(0), why: format!("the magic is {}", 0x2053_4444) }
)]
#[case::a_short_table(|bytes: Vec<u8>| bytes[..20].to_vec(), Error::Truncated { what: "rTexture", at: 0 })]
#[case::a_gap_after_the_table(
    |bytes: Vec<u8>| set_word(bytes, 16, 29),
    Error::Unexpected { what: "a subresource offset", at: 16, found: 29, expected: 28 }
)]
#[case::decreasing_offsets(
    |bytes: Vec<u8>| set_word(bytes, 20, 30),
    Error::Invalid { what: "the subresource offsets", why: "they decrease" }
)]
#[case::an_offset_past_the_end(
    |bytes: Vec<u8>| set_word(bytes, 24, 99),
    Error::Truncated { what: "a subresource", at: 28 }
)]
fn a_malformed_file_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    // Three subresources of 0, 1 and 2 bytes: the table ends at 28, the pixels at 31.
    let bytes = texture(2, 3, 1).write(Layout::Pc).expect("writes");
    assert_eq!(Texture::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::with_srgb(texture(2, 1, 1), VersionStatus::Expected)]
#[case::without_srgb(Texture::Va09d(image(2, 1, 1)), VersionStatus::Expected)]
fn each_version_the_game_takes_has_its_status(
    #[case] texture: Texture,
    #[case] status: VersionStatus,
) {
    assert_eq!(
        texture.version_status(&ddon_client::Layout::Pc.into()),
        status
    );
}

#[rstest]
#[case::zero(0)]
#[case::the_version_before(0x209c)]
#[case::the_version_after(0x209e)]
#[case::the_largest(0xffff)]
fn a_texture_of_another_version_reads_as_bytes(#[case] version: u16) {
    let (read, bytes) = with_version(&texture(2, 1, 1), version.into());
    let expected = Texture::Unknown {
        version,
        bytes: Rest(bytes[6..].to_vec()),
    };
    assert_eq!(read.as_ref(), Ok(&expected));
    assert_eq!(expected.image(), None);
    assert_eq!(
        expected.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(version.into())
    );
    assert_eq!(expected.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::a_width_past_13_bits(
    |image: &mut Image| image.header.width = 8192,
    Error::Overflow { what: "width" }
)]
#[case::a_level_count_past_6_bits(
    |image: &mut Image| { image.header.level_count = 64; image.subresources = vec![vec![]; 64]; },
    Error::Overflow { what: "level_count" }
)]
#[case::a_type_past_4_bits(|image: &mut Image| image.header.kind = 16, Error::Overflow { what: "type" })]
#[case::a_cube_without_sh_factors(|image: &mut Image| image.header.kind = TYPE_CUBE, SH_FACTOR_TYPE)]
#[case::sh_factors_without_a_cube(
    |image: &mut Image| image.sh_factor = Some(ShFactor { r: [0.0; 9], g: [0.0; 9], b: [0.0; 9] }),
    SH_FACTOR_TYPE
)]
#[case::a_missing_subresource(|image: &mut Image| { image.subresources.pop(); }, SUBRESOURCE_COUNT)]
fn a_model_the_layout_cannot_hold_is_refused(
    #[case] spoil: fn(&mut Image),
    #[case] expected: Error,
) {
    let mut image = image(2, 3, 1);
    spoil(&mut image);
    assert_eq!(Texture::V209d(image).write(Layout::Pc), Err(expected));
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
    let mut image = image(2, 3, 2);
    image.subresources[3] = vec![3; 3];
    assert_eq!(image.subresource(layer, level), expected);
    assert_eq!(Texture::V209d(image.clone()).image(), Some(&image));
}

#[rstest]
#[case::pc(Layout::Pc)]
#[case::ps4(Layout::Ps4)]
fn the_field_table_lists_the_header_and_the_tables(#[case] layout: Layout) {
    let rows = Texture::field_table(layout);
    // The magic, the version, twelve bit fields, the offsets and the SH factors' three.
    assert_eq!(rows.len(), 2 + 12 + 1 + 3);
    assert_eq!(rows[0].name, "magic");
    let offsets = row(&rows, "HEADER", "subresource_ofs");
    assert_eq!(offsets.offset, Some(16));
    assert_eq!(row(&rows, "SHFACTOR", "b").member_offset, Some(0x48));
}

#[rstest]
#[case::the_version("version", "u32 : 16", 4, None)]
#[case::the_first_words_upper_half("type", "u32 : 4", 6, Some(4))]
#[case::a_middle_one("width", "u32 : 13", 8, Some(8))]
#[case::one_bit("use_vtf", "u32 : 1", 12, Some(0xc))]
fn each_bit_field_has_its_words_kind_and_offset(
    #[case] name: &str,
    #[case] kind: &str,
    #[case] offset: usize,
    #[case] member_offset: Option<usize>,
) {
    for rows in [
        Texture::field_table(Layout::Ps4),
        RenderTarget::field_table(Layout::Pc),
    ] {
        let row = row(&rows, "HEADER", name);
        assert_eq!(
            (row.kind, row.offset, row.member_offset),
            (kind, Some(offset), member_offset)
        );
    }
}

// The render target.

fn target(width: u16, render_target: bool) -> RenderTarget {
    RenderTarget::V9e(Header {
        prebias: 0,
        width,
        render_target,
        ..header(2, 1, 1)
    })
}

#[rstest]
#[case::a_fixed_size(target(1024, true))]
#[case::the_widest(target(8191, true))]
#[case::not_a_render_target(target(16, false))]
fn a_target_round_trips_the_same_in_both_layouts(#[case] target: RenderTarget) {
    let pc = round_trip(&target);
    assert_eq!(pc.len(), 16);
    assert_eq!(word(&pc, 0), render_target::MAGIC);
    assert_eq!(target.write(Layout::Ps4), Ok(pc));
    assert_eq!(
        target.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::empty(|_: Vec<u8>| Vec::new(), Error::Truncated { what: "rRenderTargetTexture", at: 0 })]
#[case::a_texture(
    |bytes: Vec<u8>| set_word(bytes, 0, texture::MAGIC),
    Error::Binary { at: Some(0), why: format!("the magic is {}", texture::MAGIC) }
)]
#[case::a_trailing_byte(|mut bytes: Vec<u8>| { bytes.push(0); bytes }, Error::Trailing { at: 16, count: 1 })]
fn a_malformed_target_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = target(1024, true).write(Layout::Pc).expect("writes");
    assert_eq!(RenderTarget::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn a_target_of_another_version_reads_as_bytes() {
    let (read, bytes) = with_version(&target(1024, true), 0x9d);
    let expected = RenderTarget::Unknown {
        version: 0x9d,
        bytes: Rest(bytes[6..].to_vec()),
    };
    assert_eq!(read, Ok(expected.clone()));
    assert_eq!(
        expected.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(0x9d)
    );
    assert_eq!(expected.write(Layout::Pc), Ok(bytes));
}

#[test]
fn a_target_past_a_bit_field_is_refused() {
    let RenderTarget::V9e(header) = target(1024, true) else {
        return;
    };
    let wide = RenderTarget::V9e(Header {
        height: 8192,
        ..header
    });
    assert_eq!(
        wide.write(Layout::Pc),
        Err(Error::Overflow { what: "height" })
    );
    assert_eq!(RenderTarget::field_table(Layout::Pc).len(), 14);
}
