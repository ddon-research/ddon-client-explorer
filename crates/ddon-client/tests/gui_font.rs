//! rGUIFont: a font reads and writes back with the counts the writer computes, each `CHAR` bit
//! field lands in its word at 0 and at its maximum, a value past its width, a malformed file
//! and an unannounced dynamic part are refused, another version is kept as bytes, and the
//! pages' texture paths follow the suffix.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::gui_font::{ATTR_DYNAMIC, DynamicTextures, Font, FontChar, GuiFont, SourceChar};
use ddon_client::tbl2::types::F32;
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

/// The header's size: the magic, the version, seven words and two floats.
const HEADER: usize = 44;

fn glyph(code: u32) -> FontChar {
    FontChar {
        code,
        texture_index: 1,
        u: 128,
        v: 64,
        offset: 2,
        tw: 20,
        th: 24,
        w: 18,
        descent_index: 1,
        invisible: code == 0x20,
        ..FontChar::default()
    }
}

fn font(chars: Vec<FontChar>, path: &str) -> Font {
    Font {
        attr: 0,
        suffix: 3,
        font_type: 1,
        font_size: 24,
        texture_num: 2,
        max_ascent: 19.5,
        max_descent: -0.0,
        descents: vec![F32(0.0), F32(4.25), F32(-1.5)],
        texture_path: Text::from(path),
        chars,
        dynamic: None,
    }
}

fn dynamic(chars: usize) -> DynamicTextures {
    DynamicTextures {
        texture_num: 1,
        texture_size: 4,
        texture_format: 30,
        texture_misc: 0,
        source_chars: vec![
            SourceChar {
                texture_index: 0,
                u: 4095,
                v: 1,
                index: 7,
                padding: 0,
                layout_next: 0xffff,
                request_next: 0xffff,
            };
            chars
        ],
    }
}

fn dynamic_font() -> Font {
    Font {
        attr: ATTR_DYNAMIC,
        dynamic: Some(dynamic(2)),
        ..font(vec![glyph(0x41), glyph(0x3042)], "ui\\00_font\\dyn")
    }
}

/// The offset of the first `CHAR` after a path of `path` bytes and three descents.
fn chars_at(path: usize) -> usize {
    HEADER + 3 * 4 + 4 + path + 1
}

#[rstest]
#[case::a_full_font(font(vec![glyph(0x20), glyph(0x41), glyph(0x3042)], "ui\\00_font\\ddo_font_vivi"), 3)]
#[case::no_character(font(vec![], "ui\\00_font\\none"), 0)]
#[case::an_empty_path(font(vec![glyph(0x41)], ""), 1)]
#[case::a_code_page_932_path(Font { texture_path: Text::Bytes(vec![0x94, 0xad]), ..font(vec![glyph(1)], "") }, 1)]
#[case::a_dynamic_font(dynamic_font(), 2)]
fn a_font_round_trips(#[case] font: Font, #[case] chars: u32) {
    let model = GuiFont::V10C06(font);
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, 28), chars, "mCharNum");
    assert_eq!(word(&bytes, 32), 3, "mDescentNum");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

/// Each bit field set alone: the word it lands in (1 to 3 after `code`) and the word's value.
#[rstest]
#[case::all_zero(|_: &mut FontChar| {}, 1, 0)]
#[case::texture_index_max(|c: &mut FontChar| c.texture_index = 255, 1, 0x0000_00ff)]
#[case::u_max(|c: &mut FontChar| c.u = 4095, 1, 0x000f_ff00)]
#[case::v_max(|c: &mut FontChar| c.v = 4095, 1, 0xfff0_0000)]
#[case::offset_max(|c: &mut FontChar| c.offset = 255, 2, 0x0000_00ff)]
#[case::tw_max(|c: &mut FontChar| c.tw = 4095, 2, 0x000f_ff00)]
#[case::th_max(|c: &mut FontChar| c.th = 4095, 2, 0xfff0_0000)]
#[case::w_max(|c: &mut FontChar| c.w = 4095, 3, 0x0000_0fff)]
#[case::descent_index_max(|c: &mut FontChar| c.descent_index = 15, 3, 0x0000_f000)]
#[case::is_valid(|c: &mut FontChar| c.is_valid = true, 3, 0x0001_0000)]
#[case::request_layout(|c: &mut FontChar| c.request_layout = true, 3, 0x0002_0000)]
#[case::invisible(|c: &mut FontChar| c.invisible = true, 3, 0x0004_0000)]
#[case::padding_max(|c: &mut FontChar| c.padding = 0x1fff, 3, 0xfff8_0000)]
fn each_char_bit_field_lands_in_its_word(
    #[case] set: fn(&mut FontChar),
    #[case] word_index: usize,
    #[case] expected: u32,
) {
    let mut char = FontChar {
        code: 0xffe5,
        ..FontChar::default()
    };
    set(&mut char);
    let bytes = round_trip(&GuiFont::V10C06(font(vec![char], "p")));
    let at = chars_at(1);
    assert_eq!(word(&bytes, at), 0xffe5, "code");
    for index in 1..4 {
        let value = if index == word_index { expected } else { 0 };
        assert_eq!(word(&bytes, at + 4 * index), value, "word {index}");
    }
}

#[rstest]
#[case::u(|c: &mut FontChar| c.u = 4096, "u")]
#[case::th(|c: &mut FontChar| c.th = 4096, "th")]
#[case::w(|c: &mut FontChar| c.w = 4096, "w")]
#[case::descent_index(|c: &mut FontChar| c.descent_index = 16, "descentIndex")]
#[case::padding(|c: &mut FontChar| c.padding = 0x2000, "padding")]
fn a_value_past_its_width_is_refused(#[case] set: fn(&mut FontChar), #[case] what: &'static str) {
    let mut char = FontChar::default();
    set(&mut char);
    let model = GuiFont::V10C06(font(vec![char], "p"));
    assert_eq!(model.write(Layout::Pc), Err(Error::Overflow { what }));
}

fn spoil_at(at: usize, byte: u8) -> impl Fn(Vec<u8>) -> Vec<u8> {
    move |mut bytes| {
        bytes[at] = byte;
        bytes
    }
}

#[rstest]
#[case::empty(Box::new(|_: Vec<u8>| vec![]), Error::Truncated { what: "rGUIFont", at: 0 })]
#[case::the_header_cut(
    Box::new(|b: Vec<u8>| b[..HEADER - 1].to_vec()),
    Error::Truncated { what: "rGUIFont", at: 0 }
)]
#[case::the_last_char_cut(
    Box::new(|b: Vec<u8>| b[..b.len() - 1].to_vec()),
    Error::Truncated { what: "rGUIFont", at: 0 }
)]
#[case::a_char_count_past_the_end(
    Box::new(|b: Vec<u8>| set_word(b, 28, 1000)),
    Error::Truncated { what: "rGUIFont", at: 0 }
)]
#[case::a_nul_inside_the_path(
    Box::new(spoil_at(chars_at(4) - 3, 0)),
    Error::Invalid { what: "mpTexturePath", why: "it holds a NUL before its length" }
)]
#[case::no_nul_after_the_path(
    Box::new(spoil_at(chars_at(4) - 1, b'x')),
    Error::NonZero { what: "padding", at: chars_at(4) - 1 }
)]
#[case::a_trailing_byte(
    Box::new(|mut b: Vec<u8>| { b.push(0); b }),
    Error::Trailing { at: chars_at(4) + 16, count: 1 }
)]
fn a_malformed_font_is_refused(
    #[case] spoil: Box<dyn Fn(Vec<u8>) -> Vec<u8>>,
    #[case] expected: Error,
) {
    let bytes = GuiFont::V10C06(font(vec![glyph(0x41)], "path"))
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(GuiFont::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn a_wrong_magic_is_refused() {
    let bytes = set_word(
        GuiFont::V10C06(font(vec![], "p"))
            .write(Layout::Pc)
            .expect("writes"),
        0,
        0x0044_4d47,
    );
    assert!(matches!(
        GuiFont::read(&bytes, Layout::Pc),
        Err(Error::Binary { at: Some(0), .. })
    ));
}

#[rstest]
#[case::announced_but_missing(Font { attr: ATTR_DYNAMIC, ..font(vec![], "p") }, "is missing, but mAttr's ATTR_DYNAMIC bit is set")]
#[case::there_but_not_announced(Font { attr: 0, ..dynamic_font() }, "is there, but mAttr's ATTR_DYNAMIC bit is clear")]
#[case::a_source_char_short(Font { dynamic: Some(dynamic(1)), ..dynamic_font() }, "has a source character count other than mCharNum")]
fn a_dynamic_part_that_disagrees_is_refused(#[case] font: Font, #[case] why: &str) {
    assert_eq!(
        GuiFont::V10C06(font).write(Layout::Pc),
        Err(Error::Field {
            record: "rGUIFont".to_owned(),
            field: "the dynamic part",
            why: why.to_owned(),
        })
    );
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&GuiFont::V10C06(font(vec![glyph(1)], "p")), 0x10c05);
    let model = read.expect("reads");
    assert_eq!(
        model,
        GuiFont::Unknown {
            version: 0x10c05,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(0x10c05)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::none(0, 1, &["ui\\f_00.tex"])]
#[case::id_hq(3, 2, &["ui\\f_00_ID_HQ.tex", "ui\\f_01_ID_HQ.tex"])]
#[case::the_last(7, 1, &["ui\\f_00_DUMMY3.tex"])]
#[case::past_the_table(8, 1, &["ui\\f_00.tex"])]
#[case::no_page(3, 0, &[])]
fn each_page_has_its_texture_path(
    #[case] suffix: u32,
    #[case] texture_num: u32,
    #[case] expected: &[&str],
) {
    let font = Font {
        suffix,
        texture_num,
        ..font(vec![], "ui\\f")
    };
    let expected: Vec<Text> = expected.iter().map(|path| Text::from(*path)).collect();
    assert_eq!(font.page_paths(), expected);
}

#[test]
fn a_dynamic_font_names_no_page() {
    assert_eq!(dynamic_font().page_paths(), Vec::<Text>::new());
}

#[rstest]
#[case::the_attributes("rGUIFont", "mAttr", Some(0xf4))]
#[case::the_char_count("rGUIFont", "mCharNum", Some(0xc0))]
#[case::the_path("rGUIFont", "mpTexturePath", Some(0xd8))]
#[case::a_char_metric("rGUIFont::CHAR", "descentIndex", Some(0xc))]
#[case::a_source_char_link("rGUIFont::SRC_CHAR", "layoutNext", Some(8))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    let rows = GuiFont::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).member_offset, member_offset);
}
