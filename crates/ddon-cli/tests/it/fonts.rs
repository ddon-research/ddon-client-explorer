//! `font export` and `font import` over synthetic fonts and pages the schema writes: an
//! unchanged font comes back byte for byte through the text and the XML descriptor, each
//! `CHAR` field at 0 and at its maximum, a new glyph and a new descent take their places, a
//! changed page is encoded and an unchanged one kept, pages of two sizes are padded and
//! restored, and each refusal is named.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use bmfont_rs::Kerning;
use ddon_cli::{Context, Failure, run};
use ddon_client::core::Resource;
use ddon_client::gui_font::{Font, FontChar, GuiFont};
use ddon_client::tbl2::types::F32;
use ddon_client::texture::{Header, Image, Texture};
use ddon_client::{Layout, Text};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_export::font::{self, Exported, FontError, Imported, PageFiles, Warning};
use ddon_export::texture::{self, Coverage, Fidelity};
use rstest::rstest;
use std::collections::BTreeMap;
use std::path::Path;
use tempfile::TempDir;

/// `nDraw::FORMAT_TYPE`'s `BCX_YCCA_SRGB` and `BC5_SNORM`.
const YCCA: u8 = 43;
const BC5: u8 = 27;

/// A page of `format`, `width` by `height`, every 4×4 block `block`.
fn page(format: u8, width: u16, height: u16, block: &[u8]) -> Texture {
    let header = Header {
        attr: 0,
        prebias: 0,
        kind: 2,
        level_count: 1,
        width,
        height,
        array_count: 1,
        format,
        depth: 1,
        auto_resize: false,
        render_target: false,
        use_vtf: false,
    };
    let blocks = usize::from(width / 4) * usize::from(height / 4);
    Texture::V209d(Image {
        header,
        sh_factor: None,
        subresources: vec![block.repeat(blocks)],
    })
}

/// A YCCA block: alpha 240, every pixel at the colour block's second endpoint.
fn ycca_block() -> Vec<u8> {
    let mut block = vec![240, 240, 0, 0, 0, 0, 0, 0];
    block.extend([0x10, 0x7c, 0x00, 0x7c, 0x55, 0x55, 0x55, 0x55]);
    block
}

fn glyph(code: u32, texture_index: u8) -> FontChar {
    FontChar {
        code,
        texture_index,
        u: 4,
        v: 0,
        offset: 1,
        tw: 3,
        th: 8,
        w: 5,
        descent_index: 1,
        invisible: code == 0x20,
        ..FontChar::default()
    }
}

/// A font of two pages with `chars`.
fn font(chars: Vec<FontChar>) -> Font {
    Font {
        attr: 0,
        suffix: 2,
        font_type: 1,
        font_size: 12,
        texture_num: 2,
        max_ascent: 7.25,
        max_descent: 1.5,
        descents: vec![F32(0.0), F32(1.5), F32(-0.75)],
        texture_path: Text::from("ui\\00_font\\test_font"),
        chars,
        dynamic: None,
    }
}

fn default_chars() -> Vec<FontChar> {
    vec![glyph(0x20, 0), glyph(0x41, 0), glyph(0x3042, 1)]
}

/// The two pages: 8×8 and 4×4.
fn two_pages() -> Vec<Texture> {
    vec![
        page(YCCA, 8, 8, &ycca_block()),
        page(YCCA, 4, 4, &ycca_block()),
    ]
}

fn exported(font: &Font, pages: &[Texture]) -> Exported {
    font::export(
        &GuiFont::V10C06(font.clone()),
        "test_font",
        pages,
        Layout::Pc,
    )
    .expect("the font exports")
}

fn gfd(font: &Font) -> Vec<u8> {
    GuiFont::V10C06(font.clone())
        .write(Layout::Pc)
        .expect("the font writes")
}

/// The texture files of `pages` by the names the font gives them.
fn originals(pages: &[Texture]) -> BTreeMap<String, Vec<u8>> {
    pages
        .iter()
        .enumerate()
        .map(|(index, page)| {
            let name = format!("test_font_{index:02}_HQ.tex");
            (name, page.write(Layout::Pc).expect("the page writes"))
        })
        .collect()
}

/// `exported` imported from `descriptor`, its PNGs those of `exported` with `pngs` over
/// them, the textures `textures`.
fn imported(
    descriptor: &[u8],
    exported: &Exported,
    pngs: &BTreeMap<String, Vec<u8>>,
    textures: &BTreeMap<String, Vec<u8>>,
) -> Result<Imported, FontError> {
    let png = |name: &str| {
        pngs.get(name)
            .cloned()
            .or_else(|| {
                exported
                    .pages
                    .iter()
                    .find(|page| page.file == name)
                    .map(|page| page.png.clone())
            })
            .ok_or_else(|| FontError::File(format!("{name}: none")))
    };
    let texture = |name: &str| Ok(textures.get(name).cloned());
    let files = PageFiles {
        png: &png,
        texture: &texture,
    };
    font::import(descriptor, &exported.sidecar, &files, Layout::Pc)
}

fn read_text(exported: &Exported) -> bmfont_rs::Font {
    bmfont_rs::text::from_bytes(&exported.text).expect("the text descriptor reads")
}

/// The font a `.gfd` holds, of the one version with a layout.
fn read_font(gfd: &[u8]) -> Font {
    match GuiFont::read(gfd, Layout::Pc).expect("the font reads") {
        GuiFont::V10C06(font) => Some(font),
        GuiFont::Unknown { .. } => None,
    }
    .expect("the import writes version 0x10c06")
}

fn decode(png: &[u8]) -> image::RgbaImage {
    image::load_from_memory(png)
        .expect("the PNG decodes")
        .to_rgba8()
}

#[rstest]
#[case::text(|exported: &Exported| exported.text.clone())]
#[case::xml(|exported: &Exported| exported.xml.clone())]
fn an_unchanged_font_comes_back_byte_for_byte(#[case] descriptor: fn(&Exported) -> Vec<u8>) {
    let font = font(default_chars());
    let pages = two_pages();
    let exported = exported(&font, &pages);
    let textures = originals(&pages);
    let back = imported(
        &descriptor(&exported),
        &exported,
        &BTreeMap::new(),
        &textures,
    )
    .expect("the font imports");
    assert_eq!(back.gfd, gfd(&font));
    assert_eq!(back.warnings, Vec::new());
    for page in &back.pages {
        assert_eq!(page.fidelity, Fidelity::Unchanged, "{}", page.file);
        assert_eq!(Some(&page.bytes), textures.get(&page.file), "{}", page.file);
    }
}

#[test]
fn a_reader_reads_both_descriptors_alike() {
    let exported = exported(&font(default_chars()), &two_pages());
    let text = read_text(&exported);
    let xml = bmfont_rs::xml::from_bytes(&exported.xml).expect("the XML descriptor reads");
    assert_eq!(text, xml);
    let ids: Vec<u32> = text.chars.iter().map(|char| char.id).collect();
    assert_eq!(ids, [0x20, 0x41, 0x3042]);
    assert_eq!(text.pages, ["test_font_00_HQ.png", "test_font_01_HQ.png"]);
    // base round(7.25), lineHeight round(8.75); yoffset round(7.25 - (8 - 1.5)), inferred.
    assert_eq!((text.common.base, text.common.line_height), (7, 9));
    assert_eq!(text.chars[1].yoffset, 1);
}

#[test]
fn pages_of_two_sizes_are_padded_to_the_largest_and_shown_in_colour() {
    let exported = exported(&font(default_chars()), &two_pages());
    let text = read_text(&exported);
    assert_eq!((text.common.scale_w, text.common.scale_h), (8, 8));
    let small = decode(&exported.pages[1].png);
    assert_eq!(small.dimensions(), (8, 8));
    // The page's own 4×4 pixels: YCbCr decoded colour with stored alpha 130; the padding clear.
    assert_eq!(small.get_pixel(0, 0).0, [240, 255, 22, 130]);
    assert_eq!(small.get_pixel(7, 7).0, [0, 0, 0, 0]);
}

/// A font whose one character has `field` at `value`, and sixteen descents.
fn one_field(set: fn(&mut FontChar)) -> Font {
    let mut char = glyph(0x41, 0);
    set(&mut char);
    let mut font = font(vec![char]);
    font.descents = (0u8..16).map(|step| F32(f32::from(step) * 0.5)).collect();
    font
}

#[rstest]
#[case::texture_index_0(|c: &mut FontChar| c.texture_index = 0)]
#[case::texture_index_last(|c: &mut FontChar| c.texture_index = 1)]
#[case::u_0(|c: &mut FontChar| c.u = 0)]
#[case::u_max(|c: &mut FontChar| c.u = 4095)]
#[case::v_0(|c: &mut FontChar| c.v = 0)]
#[case::v_max(|c: &mut FontChar| c.v = 4095)]
#[case::offset_0(|c: &mut FontChar| c.offset = 0)]
#[case::offset_max(|c: &mut FontChar| c.offset = 255)]
#[case::tw_0(|c: &mut FontChar| c.tw = 0)]
#[case::tw_max(|c: &mut FontChar| c.tw = 4095)]
#[case::th_0(|c: &mut FontChar| c.th = 0)]
#[case::th_max(|c: &mut FontChar| c.th = 4095)]
#[case::w_0(|c: &mut FontChar| c.w = 0)]
#[case::w_max(|c: &mut FontChar| c.w = 4095)]
#[case::descent_index_0(|c: &mut FontChar| c.descent_index = 0)]
#[case::descent_index_max(|c: &mut FontChar| c.descent_index = 15)]
#[case::is_valid(|c: &mut FontChar| c.is_valid = true)]
#[case::request_layout(|c: &mut FontChar| c.request_layout = true)]
#[case::invisible(|c: &mut FontChar| c.invisible = true)]
#[case::padding_0(|c: &mut FontChar| c.padding = 0)]
#[case::padding_max(|c: &mut FontChar| c.padding = 0x1fff)]
fn each_char_field_comes_back_at_0_and_at_its_maximum(#[case] set: fn(&mut FontChar)) {
    let font = one_field(set);
    let pages = two_pages();
    let exported = exported(&font, &pages);
    let back = imported(
        &exported.text,
        &exported,
        &BTreeMap::new(),
        &originals(&pages),
    )
    .expect("the font imports");
    assert_eq!(back.gfd, gfd(&font));
}

/// The exported text descriptor with `edit` made to it, written as text again.
fn edited(exported: &Exported, edit: fn(&mut bmfont_rs::Font)) -> Vec<u8> {
    let mut descriptor = read_text(exported);
    edit(&mut descriptor);
    bmfont_rs::text::to_vec(&descriptor).expect("the descriptor writes")
}

fn import_edited(font: &Font, edit: fn(&mut bmfont_rs::Font)) -> Result<Imported, FontError> {
    let pages = two_pages();
    let exported = exported(font, &pages);
    imported(
        &edited(&exported, edit),
        &exported,
        &BTreeMap::new(),
        &originals(&pages),
    )
}

#[rstest]
#[case::xoffset_past_255(|f: &mut bmfont_rs::Font| f.chars[1].xoffset = 256, "xoffset")]
#[case::x_past_4095(|f: &mut bmfont_rs::Font| f.chars[1].x = 4096, "x")]
#[case::y_past_4095(|f: &mut bmfont_rs::Font| f.chars[1].y = 4096, "y")]
#[case::width_past_4095(|f: &mut bmfont_rs::Font| f.chars[1].width = 4096, "width")]
#[case::height_past_4095(|f: &mut bmfont_rs::Font| f.chars[1].height = 4096, "height")]
#[case::xadvance_past_4095(|f: &mut bmfont_rs::Font| f.chars[1].xadvance = 4096, "xadvance")]
#[case::xadvance_negative(|f: &mut bmfont_rs::Font| f.chars[1].xadvance = -1, "xadvance")]
fn a_value_past_its_bit_field_is_refused(
    #[case] edit: fn(&mut bmfont_rs::Font),
    #[case] named: &str,
) {
    let refused = import_edited(&font(default_chars()), edit);
    assert!(
        matches!(&refused, Err(FontError::Range { code: 0x41, field, .. }) if *field == named),
        "{refused:?}"
    );
}

#[rstest]
#[case::more_than_255_pages(
    |f: &mut bmfont_rs::Font| {
        f.pages = (0..256).map(|page| format!("p{page}.png")).collect();
        f.common.pages = 256;
    },
    FontError::Pages(256)
)]
#[case::a_code_twice(
    |f: &mut bmfont_rs::Font| f.chars[2].id = 0x41,
    FontError::DuplicateCode(0x41)
)]
fn a_descriptor_the_font_cannot_hold_is_refused(
    #[case] edit: fn(&mut bmfont_rs::Font),
    #[case] expected: FontError,
) {
    assert_eq!(import_edited(&font(default_chars()), edit), Err(expected));
}

#[rstest]
#[case::a_negative_xoffset_is_clamped(
    |f: &mut bmfont_rs::Font| f.chars[1].xoffset = -3,
    Warning::NegativeXoffset { code: 0x41, xoffset: -3 },
    0
)]
#[case::kerning_is_dropped(
    |f: &mut bmfont_rs::Font| f.kernings = vec![Kerning { first: 0x41, second: 0x20, amount: -1 }],
    Warning::KerningDropped(1),
    1
)]
fn a_value_the_font_has_no_place_for_is_warned(
    #[case] edit: fn(&mut bmfont_rs::Font),
    #[case] warning: Warning,
    #[case] offset: u8,
) {
    let back = import_edited(&font(default_chars()), edit).expect("the font imports");
    assert_eq!(back.warnings, [warning]);
    let font = read_font(&back.gfd);
    assert_eq!(font.chars[1].offset, offset);
}

#[test]
fn a_new_glyph_takes_its_place_in_code_order_with_the_descent_its_yoffset_gives() {
    let back = import_edited(&font(default_chars()), |f| {
        let mut new = f.chars[1];
        new.id = 0x42;
        new.x = 0;
        // yoffset round(7.25 - (8 - -0.75)) = -2: the third descent.
        new.yoffset = -2;
        f.chars.push(new);
    })
    .expect("the font imports");
    let font = read_font(&back.gfd);
    let codes: Vec<u32> = font.chars.iter().map(|char| char.code).collect();
    assert_eq!(codes, [0x20, 0x41, 0x42, 0x3042]);
    let new = font.chars[2];
    assert_eq!((new.u, new.descent_index, new.invisible), (0, 2, false));
    assert_eq!(font.descents.len(), 3);
}

/// A font of `descents` descents, its `0x41` moved to a yoffset none of them gives.
fn new_descent(descents: u8) -> Result<Imported, FontError> {
    let mut font = font(default_chars());
    font.descents = (0..descents)
        .map(|step| F32(f32::from(step) * 0.5))
        .collect();
    for char in &mut font.chars {
        char.descent_index = 0;
    }
    let pages = two_pages();
    let exported = exported(&font, &pages);
    let descriptor = edited(&exported, |f| f.chars[1].yoffset = 40);
    imported(&descriptor, &exported, &BTreeMap::new(), &originals(&pages))
}

#[test]
fn a_new_descent_is_appended_as_the_16th() {
    let back = new_descent(15).expect("the font imports");
    // yoffset 40 = round(7.25 - (8 - d)): d = 8 - 7.25 + 40.
    let descent = 40.75_f32;
    assert_eq!(
        back.warnings,
        [Warning::DescentAppended {
            code: 0x41,
            descent: descent.to_bits()
        }]
    );
    let font = read_font(&back.gfd);
    assert_eq!(font.descents.len(), 16);
    assert_eq!(font.descents[15], F32(descent));
    assert_eq!(font.chars[1].descent_index, 15);
}

#[test]
fn a_17th_descent_is_refused() {
    assert_eq!(new_descent(16), Err(FontError::Descents { code: 0x41 }));
}

/// `png` with its first pixel's alpha changed.
fn one_pixel_changed(png: &[u8]) -> Vec<u8> {
    let mut image = decode(png);
    image.get_pixel_mut(0, 0).0[3] = 20;
    let mut bytes = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("the PNG encodes");
    bytes.into_inner()
}

#[test]
fn a_changed_page_is_encoded_and_an_unchanged_one_kept() {
    let font = font(default_chars());
    let pages = two_pages();
    let exported = exported(&font, &pages);
    let textures = originals(&pages);
    let changed = &exported.pages[1];
    let pngs = BTreeMap::from([(changed.file.clone(), one_pixel_changed(&changed.png))]);
    let back = imported(&exported.text, &exported, &pngs, &textures).expect("the font imports");
    assert_eq!(back.gfd, gfd(&font));
    let fidelities: Vec<Fidelity> = back.pages.iter().map(|page| page.fidelity).collect();
    assert_eq!(fidelities, [Fidelity::Unchanged, Fidelity::Encoded]);
    // The changed page keeps its own 4×4 size and shows the new pixel.
    let page = Texture::read(&back.pages[1].bytes, Layout::Pc).expect("the page reads");
    let shown = texture::to_png(&page, Layout::Pc, 0, Coverage::Colour).expect("it shows");
    let shown = decode(&shown[0]);
    assert_eq!(shown.dimensions(), (4, 4));
    assert!(
        shown.get_pixel(0, 0).0[3] < 60,
        "{:?}",
        shown.get_pixel(0, 0)
    );
}

#[test]
fn a_changed_page_of_a_format_with_no_encoder_is_refused() {
    let font = font(default_chars());
    let pages = vec![
        page(YCCA, 8, 8, &ycca_block()),
        page(BC5, 4, 4, &[0x80; 16]),
    ];
    let exported = exported(&font, &pages);
    let changed = &exported.pages[1];
    let pngs = BTreeMap::from([(changed.file.clone(), one_pixel_changed(&changed.png))]);
    let refused = imported(&exported.text, &exported, &pngs, &originals(&pages));
    assert_eq!(
        refused,
        Err(FontError::NoEncoder {
            file: "test_font_01_HQ.tex".to_owned(),
            format: "BC5_SNORM"
        })
    );
}

#[test]
fn a_glyph_on_a_new_page_writes_a_font_and_a_page_that_read_back() {
    let font = font(default_chars());
    let pages = two_pages();
    let exported = exported(&font, &pages);
    let descriptor = edited(&exported, |f| {
        f.pages.push("added.png".to_owned());
        f.common.pages = 3;
        let mut new = f.chars[1];
        new.id = 0x43;
        new.page = 2;
        f.chars.push(new);
    });
    let mut picture = image::RgbaImage::from_pixel(8, 4, image::Rgba([255, 255, 255, 0]));
    picture.put_pixel(1, 1, image::Rgba([255, 255, 255, 255]));
    let mut png = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("the PNG encodes");
    let pngs = BTreeMap::from([("added.png".to_owned(), png.into_inner())]);
    let back =
        imported(&descriptor, &exported, &pngs, &originals(&pages)).expect("the font imports");
    let read = read_font(&back.gfd);
    assert_eq!(read.texture_num, 3);
    assert_eq!(read.chars[2].code, 0x43);
    assert_eq!(read.chars[2].texture_index, 2);
    let added = &back.pages[2];
    assert_eq!(added.file, "test_font_02_HQ.tex");
    assert_eq!(added.fidelity, Fidelity::Encoded);
    let page = Texture::read(&added.bytes, Layout::Pc).expect("the new page reads");
    let shown = texture::to_png(&page, Layout::Pc, 0, Coverage::Colour).expect("it shows");
    let shown = decode(&shown[0]);
    assert_eq!(shown.dimensions(), (8, 4));
    assert!(
        shown.get_pixel(1, 1).0[3] > 200,
        "{:?}",
        shown.get_pixel(1, 1)
    );
}

#[rstest]
#[case::a_texture_missing(|textures: &mut BTreeMap<String, Vec<u8>>| {
    textures.remove("test_font_01_HQ.tex");
}, FontError::MissingTexture("test_font_01_HQ.tex".to_owned()))]
fn a_page_without_its_texture_is_refused(
    #[case] edit: fn(&mut BTreeMap<String, Vec<u8>>),
    #[case] expected: FontError,
) {
    let pages = two_pages();
    let exported = exported(&font(default_chars()), &pages);
    let mut textures = originals(&pages);
    edit(&mut textures);
    let refused = imported(&exported.text, &exported, &BTreeMap::new(), &textures);
    assert_eq!(refused, Err(expected));
}

fn run_args(args: &[&str]) -> (Result<(), Failure>, String) {
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut out = Vec::new();
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let result = run(argv, &context, &mut out);
    (result, String::from_utf8(out).expect("UTF-8"))
}

fn text(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 temporary path")
}

#[test]
fn the_commands_write_the_font_s_files_and_back() {
    let root = TempDir::new().expect("a temporary folder");
    let font_dir = root.path().join("font");
    std::fs::create_dir_all(&font_dir).expect("a folder");
    let font = font(default_chars());
    std::fs::write(font_dir.join("test_font.gfd"), gfd(&font)).expect("the font writes");
    for (name, bytes) in originals(&two_pages()) {
        std::fs::write(font_dir.join(name), bytes).expect("the page writes");
    }
    let bmfont = root.path().join("bmfont");
    let (result, out) = run_args(&[
        "font",
        "export",
        text(&font_dir.join("test_font.gfd")),
        "--out",
        text(&bmfont),
    ]);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(out, "font\ttest_font\ncharacters\t3\npages\t2\n");
    let back = root.path().join("back/test_font.gfd");
    let (result, out) = run_args(&[
        "font",
        "import",
        text(&bmfont.join("test_font.xml.fnt")),
        "--sidecar",
        text(&bmfont.join("test_font.ddon.json")),
        "--pages",
        text(&font_dir),
        "--out",
        text(&back),
    ]);
    assert!(result.is_ok(), "{result:?}");
    let unchanged = Fidelity::Unchanged;
    assert_eq!(
        out,
        format!(
            "page\ttest_font_00_HQ.tex\t{unchanged}\npage\ttest_font_01_HQ.tex\t{unchanged}\n\
             characters\t3\n"
        )
    );
    assert_eq!(std::fs::read(&back).expect("the font reads"), gfd(&font));
    let page = std::fs::read(root.path().join("back/test_font_01_HQ.tex")).expect("a page");
    assert_eq!(
        page,
        std::fs::read(font_dir.join("test_font_01_HQ.tex")).expect("a page")
    );
}

#[rstest]
#[case::a_page_missing_beside_the_font(&["font", "export", "{root}/font/test_font.gfd", "--out", "{root}/out"])]
#[case::a_descriptor_missing(&["font", "import", "{root}/none.fnt", "--sidecar", "{root}/none.json", "--out", "{root}/o.gfd"])]
fn a_missing_file_is_refused(#[case] args: &[&str]) {
    let root = TempDir::new().expect("a temporary folder");
    let font_dir = root.path().join("font");
    std::fs::create_dir_all(&font_dir).expect("a folder");
    std::fs::write(font_dir.join("test_font.gfd"), gfd(&font(default_chars())))
        .expect("the font writes");
    let args: Vec<String> = args
        .iter()
        .map(|arg| arg.replace("{root}", text(root.path())))
        .collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (result, out) = run_args(&args);
    assert!(matches!(result, Err(Failure::Refused(_))), "{result:?}");
    assert_eq!(out, "");
}
