//! A GUI font's pages as RGBA with the rectangles of the glyphs each holds.

use ddon_client::gui_font::{Font, FontChar, GuiFont};
use ddon_client::tbl2::types::F32;
use ddon_client::texture::{Header, Image, Texture};
use ddon_client::{Layout, Text};
use ddon_export::font::{self, FontError, Glyph};
use rstest::rstest;

/// `nDraw::FORMAT_TYPE`'s `BCX_YCCA_SRGB`.
const YCCA: u8 = 43;

/// A YCCA page, `width` by `height`, every block luma 240 in alpha at the colour block's
/// second endpoint (`Cr = 123`, `Alpha = 130`, `Cb = 0`).
fn page(width: u16, height: u16) -> Texture {
    let header = Header {
        attr: 0,
        prebias: 0,
        kind: 2,
        level_count: 1,
        width,
        height,
        array_count: 1,
        format: YCCA,
        depth: 1,
        auto_resize: false,
        render_target: false,
        use_vtf: false,
    };
    let mut block = vec![240, 240, 0, 0, 0, 0, 0, 0];
    block.extend([0x10, 0x7c, 0x00, 0x7c, 0x55, 0x55, 0x55, 0x55]);
    let blocks = usize::from(width / 4) * usize::from(height / 4);
    Texture::V209d(Image {
        header,
        sh_factor: None,
        subresources: vec![block.repeat(blocks)],
    })
}

fn glyph(code: u32, texture_index: u8, u: u16) -> FontChar {
    FontChar {
        code,
        texture_index,
        u,
        v: 0,
        tw: 3,
        th: 4,
        w: 5,
        ..FontChar::default()
    }
}

/// A font of two pages with `chars`.
fn font(chars: Vec<FontChar>) -> GuiFont {
    GuiFont::V10C06(Font {
        attr: 0,
        suffix: 2,
        font_type: 1,
        font_size: 12,
        texture_num: 2,
        max_ascent: 7.25,
        max_descent: 1.5,
        descents: vec![F32(0.0)],
        texture_path: Text::from("ui\\00_font\\test_font"),
        chars,
        dynamic: None,
    })
}

/// Each page's texture, size, first pixel and glyphs.
type Shown = (String, (u32, u32), [u8; 4], Vec<Glyph>);

fn shown(font: &GuiFont, pages: &[Texture]) -> Result<Vec<Shown>, FontError> {
    Ok(font::pages(font, pages, Layout::Pc)?
        .into_iter()
        .map(|page| {
            let first = page.image.get_pixel(0, 0).0;
            (page.texture, page.image.dimensions(), first, page.glyphs)
        })
        .collect())
}

fn rect(code: u32, x: u16) -> Glyph {
    Glyph {
        code,
        x,
        y: 0,
        width: 3,
        height: 4,
    }
}

#[rstest]
#[case::glyphs_on_both_pages(
    vec![glyph(0x41, 0, 0), glyph(0x42, 0, 4), glyph(0x3042, 1, 0)],
    Ok(vec![
        ("test_font_00_HQ.tex".to_owned(), (8, 8), [240, 255, 22, 130], vec![rect(0x41, 0), rect(0x42, 4)]),
        ("test_font_01_HQ.tex".to_owned(), (4, 4), [240, 255, 22, 130], vec![rect(0x3042, 0)]),
    ])
)]
#[case::a_page_with_no_glyph(
    vec![glyph(0x41, 1, 0)],
    Ok(vec![
        ("test_font_00_HQ.tex".to_owned(), (8, 8), [240, 255, 22, 130], vec![]),
        ("test_font_01_HQ.tex".to_owned(), (4, 4), [240, 255, 22, 130], vec![rect(0x41, 0)]),
    ])
)]
fn each_page_decodes_to_rgba_with_its_glyphs(
    #[case] chars: Vec<FontChar>,
    #[case] expected: Result<Vec<Shown>, FontError>,
) {
    assert_eq!(shown(&font(chars), &[page(8, 8), page(4, 4)]), expected);
}

#[test]
fn pages_short_of_the_font_s_count_are_refused() {
    let found = shown(&font(vec![]), &[page(8, 8)]);
    assert_eq!(
        found,
        Err(FontError::File("1 pages for the font's 2".to_owned()))
    );
}
