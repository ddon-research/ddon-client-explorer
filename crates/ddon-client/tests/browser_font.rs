//! rBrowserFont: a font reads and writes back with the size the writer computes, a short file is
//! refused, another version is kept as bytes, and the texture's view gives each slot its code
//! and cell and each texel's four pages, high byte first.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

#[expect(
    dead_code,
    reason = "with_version sets the word after a magic, and this class starts with its version"
)]
mod support;

use ddon_client::browser_font::{
    BrowserFont, BrowserFontData, GlyphCell, NOT_THE_TEXTURE, PAGES, SIDE, cell_of, code_of,
    slot_codes, slot_of,
};
use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, word};

#[rstest]
#[case::the_size("mFontSize", Some(0x70))]
#[case::the_texture("mpFontData", Some(0x78))]
fn the_field_table_names_each_member(#[case] name: &str, #[case] member_offset: Option<usize>) {
    let rows = BrowserFont::field_table(Layout::Pc);
    assert_eq!(
        row(&rows, "rBrowserFont", name).member_offset,
        member_offset
    );
}

fn font(texels: Vec<u8>) -> BrowserFont {
    BrowserFont::V20140000(BrowserFontData { texels })
}

#[rstest]
#[case::no_byte(vec![])]
#[case::one_byte(vec![0xf0])]
#[case::many(vec![0, 0xf0, 0xff, 0x0f, 7])]
fn a_font_round_trips(#[case] texels: Vec<u8>) {
    let len = texels.len();
    let model = font(texels);
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, 0), 0x2014_0000, "DATA_VERSION");
    assert_eq!(
        word(&bytes, 4),
        u32::try_from(len).expect("few"),
        "mFontSize"
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::empty(vec![], Error::Truncated { what: "rBrowserFont", at: 0 })]
#[case::three_bytes(vec![0, 0, 0x14], Error::Truncated { what: "rBrowserFont", at: 0 })]
#[case::no_size(vec![0, 0, 0x14, 0x20], Error::Truncated { what: "rBrowserFont", at: 0 })]
#[case::a_size_past_the_end(
    vec![0, 0, 0x14, 0x20, 2, 0, 0, 0, 1],
    Error::Truncated { what: "rBrowserFont", at: 0 }
)]
#[case::a_trailing_byte(
    vec![0, 0, 0x14, 0x20, 1, 0, 0, 0, 1, 2],
    Error::Trailing { at: 9, count: 1 }
)]
fn a_malformed_font_is_refused(#[case] bytes: Vec<u8>, #[case] expected: Error) {
    assert_eq!(BrowserFont::read(&bytes, Layout::Pc), Err(expected));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let bytes = set_word(font(vec![1, 2]).write(Layout::Pc).expect("writes"), 0, 7);
    let model = BrowserFont::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(
        model,
        BrowserFont::Unknown {
            version: 7,
            bytes: Rest(bytes[4..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(7)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_first_of_ascii(0x21, 0)]
#[case::the_last_of_ascii(0x7e, 93)]
#[case::the_first_half_width_kana(0xa1, 94)]
#[case::the_last_half_width_kana(0xdf, 156)]
#[case::the_first_symbol_after_the_full_width_space(0x8141, 157)]
#[case::the_last_symbol(0x84be, 845)]
#[case::the_first_numbered(0x8740, 846)]
#[case::the_last_numbered(0x879c, 937)]
#[case::the_first_level_1_kanji(0x889f, 938)]
#[case::the_last_level_1_kanji(0x9872, 3902)]
#[case::the_first_level_2_kanji(0x989f, 3903)]
#[case::the_last_level_2_kanji_below_0xa0(0x9ffc, 5312)]
#[case::the_first_level_2_kanji_from_0xe0(0xe040, 5313)]
#[case::the_last_level_2_kanji(0xeaa4, 7292)]
#[case::the_first_nec_selected(0xed40, 7293)]
#[case::the_last_nec_selected(0xeefc, 7668)]
#[case::the_first_ibm_extension(0xfa40, 7669)]
#[case::the_last_ibm_extension(0xfc4b, 8056)]
fn each_range_s_first_and_last_code_has_its_slot(#[case] code: u16, #[case] slot: u32) {
    assert_eq!(slot_of(code), Some(slot));
    assert_eq!(code_of(slot), Some(code));
}

#[rstest]
#[case::nul(0)]
#[case::line_feed(0x0a)]
#[case::below_the_first_range(0x20)]
#[case::delete(0x7f)]
#[case::the_full_width_space(0x8140)]
#[case::a_trail_byte_of_0x7f(0x817f)]
#[case::between_ranges(0x84bf)]
#[case::past_the_last(0xfc4c)]
fn a_code_outside_the_slots_has_none(#[case] code: u16) {
    assert_eq!(slot_of(code), None);
}

#[test]
fn the_slots_follow_the_codes_one_by_one() {
    let codes = slot_codes();
    assert_eq!(codes.len(), 8057);
    assert!(codes.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(code_of(8057), None);
}

#[rstest]
#[case::the_first(0, GlyphCell { file: 0, page: 0, x: 1, y: 1 })]
#[case::the_second(1, GlyphCell { file: 0, page: 0, x: 33, y: 1 })]
#[case::a_row_s_last(31, GlyphCell { file: 0, page: 0, x: 993, y: 1 })]
#[case::the_next_row(32, GlyphCell { file: 0, page: 0, x: 1, y: 33 })]
#[case::a_page_s_last(1023, GlyphCell { file: 0, page: 0, x: 993, y: 993 })]
#[case::page_1(1024, GlyphCell { file: 0, page: 1, x: 1, y: 1 })]
#[case::page_2(2048, GlyphCell { file: 0, page: 2, x: 1, y: 1 })]
#[case::page_3(3072, GlyphCell { file: 0, page: 3, x: 1, y: 1 })]
#[case::the_second_file(4096, GlyphCell { file: 1, page: 0, x: 1, y: 1 })]
#[case::the_last(8056, GlyphCell { file: 1, page: 3, x: 769, y: 865 })]
fn each_slot_has_its_cell(#[case] slot: u32, #[case] cell: GlyphCell) {
    assert_eq!(cell_of(slot), Some(cell));
}

#[test]
fn a_slot_past_the_last_has_no_cell() {
    assert_eq!(cell_of(8057), None);
}

/// A texture whose first texel is stored `0x12 0x34`, and every other zero.
fn first_texel(high: u8, low: u8) -> BrowserFontData {
    let mut texels = vec![0; SIDE * SIDE * 2];
    texels[0] = high;
    texels[1] = low;
    BrowserFontData { texels }
}

#[rstest]
#[case::page_0(0, 4)]
#[case::page_1(1, 3)]
#[case::page_2(2, 2)]
#[case::page_3(3, 1)]
fn each_page_is_a_nibble_of_the_texel_read_high_byte_first(#[case] page: usize, #[case] value: u8) {
    let data = first_texel(0x12, 0x34);
    let coverage = data.coverage_page(page).expect("reads");
    assert_eq!(coverage.len(), SIDE * SIDE);
    assert_eq!(coverage[0], value);
    assert!(coverage[1..].iter().all(|value| *value == 0));
}

#[test]
fn the_pages_give_the_texture_back() {
    let data = first_texel(0xf0, 0x0f);
    let pages: [Vec<u8>; PAGES] =
        std::array::from_fn(|page| data.coverage_page(page).expect("reads"));
    assert_eq!(BrowserFontData::from_coverage_pages(&pages), Ok(data));
}

#[rstest]
#[case::no_texel(vec![])]
#[case::one_byte_short(vec![0; SIDE * SIDE * 2 - 1])]
#[case::one_byte_over(vec![0; SIDE * SIDE * 2 + 1])]
fn a_texture_of_another_size_has_no_page(#[case] texels: Vec<u8>) {
    let data = BrowserFontData { texels };
    assert_eq!(data.coverage_page(0), Err(NOT_THE_TEXTURE));
}

#[test]
fn a_page_past_the_fourth_is_refused() {
    let data = first_texel(0, 0);
    assert!(matches!(
        data.coverage_page(PAGES),
        Err(Error::Invalid {
            what: "the page",
            ..
        })
    ));
}

#[rstest]
#[case::a_short_page(vec![0; SIDE * SIDE - 1], "a coverage page")]
#[case::a_coverage_past_15(vec![16; SIDE * SIDE], "a coverage, which holds 0 to 15")]
fn malformed_pages_are_refused(#[case] page: Vec<u8>, #[case] what: &str) {
    let pages = [
        page,
        vec![0; SIDE * SIDE],
        vec![0; SIDE * SIDE],
        vec![0; SIDE * SIDE],
    ];
    let refused = BrowserFontData::from_coverage_pages(&pages).expect_err("refused");
    let named = match refused {
        Error::Invalid { what, .. } | Error::Overflow { what } => what,
        _ => "",
    };
    assert_eq!(named, what);
}
