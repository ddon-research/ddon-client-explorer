//! `font export` and `font import` over synthetic browser fonts (rBrowserFont): one file or
//! both come back byte for byte through the text and the XML descriptor, each coverage level
//! is an alpha of 17 steps, a code with no character or with an earlier code's character is in
//! the sidecar with its slot, and each refusal is named.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::browser_font::{BrowserFont, BrowserFontData, PAGES, SIDE, cell_of, slot_of};
use ddon_client::core::{Resource, Rest};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_export::font::browser::{self, BrowserFile, ImportedFile, PageChange};
use ddon_export::font::{Exported, FontError};
use rstest::rstest;
use std::collections::BTreeMap;
use std::path::Path;
use tempfile::TempDir;

/// Coverage `value` at texel (`x`, `y`) of `page`.
#[derive(Clone, Copy)]
struct Dot {
    page: usize,
    x: usize,
    y: usize,
    value: u8,
}

/// A font file whose pages are clear but for `dots`.
fn font(dots: &[Dot]) -> BrowserFont {
    let mut pages: [Vec<u8>; PAGES] = std::array::from_fn(|_| vec![0; SIDE * SIDE]);
    for dot in dots {
        pages[dot.page][dot.y * SIDE + dot.x] = dot.value;
    }
    BrowserFont::V20140000(BrowserFontData::from_coverage_pages(&pages).expect("the pages fit"))
}

/// A glyph's worth of coverage at the cell of `code`, every level from 1 to 15 on its pages.
fn glyph_dots(code: u16) -> Vec<Dot> {
    let cell = cell_of(slot_of(code).expect("a slot")).expect("a cell");
    let at = |offset: u32| usize::try_from(offset).expect("a texel");
    (1..=15)
        .map(|value| Dot {
            page: usize::from(cell.page),
            x: at(cell.x + u32::from(value)),
            y: at(cell.y + 2),
            value,
        })
        .collect()
}

fn file_0() -> BrowserFont {
    font(&[glyph_dots(0x41), glyph_dots(0x82a0)].concat())
}

fn file_1() -> BrowserFont {
    font(&glyph_dots(0xfa40))
}

fn exported(files: &[(u32, &str, &BrowserFont)]) -> Exported {
    let files: Vec<BrowserFile<'_>> = files
        .iter()
        .map(|&(index, name, font)| BrowserFile { index, name, font })
        .collect();
    browser::export(&files, "test").expect("the font exports")
}

/// `exported` imported from `descriptor`, its PNGs `exported`'s with `pngs` over them.
fn imported(
    descriptor: &[u8],
    sidecar: &[u8],
    exported: &Exported,
    pngs: &BTreeMap<String, Vec<u8>>,
) -> Result<Vec<ImportedFile>, FontError> {
    let png = |name: &str| {
        pngs.get(name)
            .or_else(|| {
                let page = exported.pages.iter().find(|page| page.file == name);
                page.map(|page| &page.png)
            })
            .cloned()
            .ok_or_else(|| FontError::File(format!("{name}: none")))
    };
    browser::import(descriptor, sidecar, &png, Layout::Pc)
}

fn bft(font: &BrowserFont) -> Vec<u8> {
    font.write(Layout::Pc).expect("the font writes")
}

fn text(exported: &Exported) -> bmfont_rs::Font {
    bmfont_rs::text::from_bytes(&exported.text).expect("the descriptor reads")
}

fn sidecar(exported: &Exported) -> serde_json::Value {
    serde_json::from_slice(&exported.sidecar).expect("the sidecar reads")
}

fn png_of(image: &image::RgbaImage) -> Vec<u8> {
    let mut png = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("the PNG encodes");
    png.into_inner()
}

fn decode(png: &[u8]) -> image::RgbaImage {
    image::load_from_memory(png)
        .expect("the PNG decodes")
        .to_rgba8()
}

#[rstest]
#[case::file_0_alone(&[0], &["test00_0.png", "test00_1.png", "test00_2.png", "test00_3.png"])]
#[case::file_1_alone(&[1], &["test01_0.png", "test01_1.png", "test01_2.png", "test01_3.png"])]
#[case::both(&[0, 1], &["test00_0.png", "test00_1.png", "test00_2.png", "test00_3.png", "test01_0.png", "test01_1.png", "test01_2.png", "test01_3.png"])]
fn an_unchanged_font_comes_back_byte_for_byte(
    #[case] indices: &[u32],
    #[case] pages: &[&str],
    #[values(true, false)] as_text: bool,
) {
    let fonts = [file_0(), file_1()];
    let names = ["test00", "test01"];
    let files: Vec<(u32, &str, &BrowserFont)> = indices
        .iter()
        .map(|&index| {
            let at = usize::try_from(index).expect("an index");
            (index, names[at], &fonts[at])
        })
        .collect();
    let exported = exported(&files);
    let descriptor = if as_text {
        &exported.text
    } else {
        &exported.xml
    };
    assert_eq!(text(&exported).pages, pages);
    let back = imported(descriptor, &exported.sidecar, &exported, &BTreeMap::new())
        .expect("the font imports");
    assert_eq!(back.len(), files.len());
    for (file, (_, name, font)) in back.iter().zip(&files) {
        assert_eq!(&file.name, name);
        assert_eq!(file.bft, bft(font), "{name}");
        assert!(
            file.pages
                .iter()
                .all(|page| page.change == PageChange::Unchanged)
        );
    }
}

#[test]
fn a_reader_reads_both_descriptors_alike_and_each_glyph_is_at_its_cell() {
    let exported = exported(&[(0, "test00", &file_0()), (1, "test01", &file_1())]);
    let text = text(&exported);
    let xml = bmfont_rs::xml::from_bytes(&exported.xml).expect("the XML reads");
    assert_eq!(text, xml);
    // 'A' slot 32 and あ slot 439; ⅰ from 0xeeef, slot 7655 (file 1, page 3), the first of its
    // codes in slot order, so 0xfa40 (slot 7669) is in the sidecar.
    for (id, place) in [
        ('A', (1, 33, 0)),
        ('あ', (737, 417, 0)),
        ('ⅰ', (225, 481, 7)),
    ] {
        let char = text
            .chars
            .iter()
            .find(|char| char.id == u32::from(id))
            .expect("the character");
        assert_eq!((char.x, char.y, char.page), place, "{id}");
        assert_eq!(
            (char.width, char.height, char.xadvance),
            (30, 30, 30),
            "{id}"
        );
    }
    let codes = sidecar(&exported)["codes"].as_array().expect("codes").len();
    assert_eq!(text.chars.len() + codes, 8_057);
}

#[rstest]
#[case::no_coverage(0, 0)]
#[case::the_least(1, 17)]
#[case::full(15, 255)]
fn a_coverage_level_is_an_alpha_of_17_steps_and_comes_back(#[case] value: u8, #[case] alpha: u8) {
    let dot = Dot {
        page: 2,
        x: 100,
        y: 7,
        value,
    };
    let font = font(&[dot]);
    let exported = exported(&[(0, "test00", &font)]);
    let page = decode(&exported.pages[2].png);
    assert_eq!(page.get_pixel(100, 7).0, [255, 255, 255, alpha]);
    let back = imported(
        &exported.text,
        &exported.sidecar,
        &exported,
        &BTreeMap::new(),
    )
    .expect("the font imports");
    assert_eq!(back[0].bft, bft(&font));
}

#[test]
fn a_changed_page_writes_its_coverage() {
    let exported = exported(&[(0, "test00", &file_0())]);
    let mut page = decode(&exported.pages[1].png);
    page.put_pixel(5, 9, image::Rgba([255, 255, 255, 34]));
    let pngs = BTreeMap::from([("test00_1.png".to_owned(), png_of(&page))]);
    let back = imported(&exported.text, &exported.sidecar, &exported, &pngs).expect("it imports");
    let changes: Vec<PageChange> = back[0].pages.iter().map(|page| page.change).collect();
    let (unchanged, changed) = (PageChange::Unchanged, PageChange::Changed);
    assert_eq!(changes, [unchanged, changed, unchanged, unchanged]);
    let data = match BrowserFont::read(&back[0].bft, Layout::Pc).expect("the file reads") {
        BrowserFont::V20140000(data) => Some(data),
        BrowserFont::Unknown { .. } => None,
    }
    .expect("version 0x20140000");
    assert_eq!(data.coverage_page(1).expect("a page")[9 * SIDE + 5], 2);
}

#[rstest]
// 0x8790 decodes to U+2252, as 0x81e0 does, which comes first in slot order.
#[case::an_earlier_code_s_character(0x8790, Some("≒"))]
// 0x81ad decodes to no character.
#[case::no_character(0x81ad, None)]
fn a_code_with_no_id_is_in_the_sidecar_with_its_slot(
    #[case] code: u16,
    #[case] character: Option<&str>,
) {
    let exported = exported(&[(0, "test00", &file_0())]);
    let slot = slot_of(code).expect("a slot");
    let sidecar = sidecar(&exported);
    let codes = sidecar["codes"].as_array().expect("codes");
    let entry = codes
        .iter()
        .find(|entry| entry["code"] == u64::from(code))
        .expect("the code is in the sidecar");
    assert_eq!(entry["slot"], u64::from(slot));
    assert_eq!(entry["character"].as_str(), character);
    let ids: Vec<u32> = text(&exported).chars.iter().map(|char| char.id).collect();
    if let Some(character) = character.and_then(|text| text.chars().next()) {
        assert!(ids.contains(&u32::from(character)));
        let first = slot_of(0x81e0).expect("a slot");
        assert!(codes.iter().all(|entry| entry["slot"] != u64::from(first)));
    }
}

/// How a test changes a descriptor or a sidecar before the import.
type Change = fn(&mut bmfont_rs::Font, &mut serde_json::Value);

type Font = bmfont_rs::Font;
type Json = serde_json::Value;

#[rstest]
#[case::a_misplaced_char(|font: &mut Font, _: &mut Json| font.chars[0].x += 1, "is at")]
#[case::a_char_of_no_code(
    |font: &mut Font, _: &mut Json| font.chars[0].id = 0x1f600,
    "no code in the font's files"
)]
#[case::a_char_twice(
    |font: &mut Font, _: &mut Json| font.chars.push(font.chars[0]),
    "twice"
)]
#[case::a_fifth_page(
    |font: &mut Font, _: &mut Json| {
        font.pages.push("more.png".to_owned());
        font.common.pages += 1;
    },
    "5 pages for 1 files"
)]
#[case::a_code_with_another_slot(
    |_: &mut Font, sidecar: &mut Json| sidecar["codes"][0]["slot"] = 9.into(),
    "has no slot 9"
)]
#[case::a_file_past_the_slots(
    |font: &mut Font, sidecar: &mut Json| {
        sidecar["files"][0]["index"] = 2.into();
        font.chars.clear();
    },
    "file 2"
)]
#[case::an_unknown_version(
    |_: &mut Font, sidecar: &mut Json| sidecar["version"] = 7.into(),
    "version 0x7"
)]
fn a_descriptor_or_sidecar_that_does_not_fit_is_refused(
    #[case] change: Change,
    #[case] refusal: &str,
) {
    let exported = exported(&[(0, "test00", &file_0())]);
    let mut descriptor = text(&exported);
    let mut sidecar = sidecar(&exported);
    change(&mut descriptor, &mut sidecar);
    let descriptor = bmfont_rs::text::to_vec(&descriptor).expect("it writes");
    let sidecar = serde_json::to_vec(&sidecar).expect("it writes");
    let error = imported(&descriptor, &sidecar, &exported, &BTreeMap::new())
        .expect_err("the import is refused")
        .to_string();
    assert!(error.contains(refusal), "{error}");
}

#[test]
fn an_alpha_between_levels_is_refused_at_its_pixel() {
    let exported = exported(&[(0, "test00", &file_0())]);
    let mut page = decode(&exported.pages[3].png);
    page.put_pixel(40, 600, image::Rgba([255, 255, 255, 18]));
    let pngs = BTreeMap::from([("test00_3.png".to_owned(), png_of(&page))]);
    let error = imported(&exported.text, &exported.sidecar, &exported, &pngs)
        .expect_err("the import is refused");
    assert_eq!(
        error,
        FontError::Level {
            file: "test00_3.png".to_owned(),
            x: 40,
            y: 600,
            alpha: 18
        }
    );
}

#[rstest]
#[case::an_unknown_version(&[(0, BrowserFont::Unknown { version: 7, bytes: Rest(Vec::new()) })], FontError::Version(7))]
#[case::a_file_twice(&[(0, file_0()), (0, file_0())], FontError::FileTwice(0))]
#[case::a_file_past_the_slots(&[(2, file_0())], FontError::FileIndex(2))]
fn a_font_that_does_not_export_is_refused(
    #[case] files: &[(u32, BrowserFont)],
    #[case] refusal: FontError,
) {
    let files: Vec<BrowserFile<'_>> = files
        .iter()
        .map(|(index, font)| BrowserFile {
            index: *index,
            name: "test",
            font,
        })
        .collect();
    assert_eq!(
        browser::export(&files, "test").expect_err("refused"),
        refusal
    );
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

fn path(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 temporary path")
}

#[test]
fn the_commands_write_both_files_through_one_bmfont_and_back() {
    let root = TempDir::new().expect("a temporary folder");
    let font_dir = root.path().join("font");
    std::fs::create_dir_all(&font_dir).expect("a folder");
    let (first, second) = (
        font_dir.join("fontjpn00.bft"),
        font_dir.join("fontjpn01.bft"),
    );
    std::fs::write(&first, bft(&file_0())).expect("the file writes");
    std::fs::write(&second, bft(&file_1())).expect("the file writes");
    let bmfont = root.path().join("bmfont");
    let (result, out) = run_args(&[
        "font",
        "export",
        path(&first),
        path(&second),
        "--out",
        path(&bmfont),
    ]);
    assert!(result.is_ok(), "{result:?}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "font\tfontjpn");
    assert_eq!(lines[3], "pages\t8");
    let back = root.path().join("back");
    let (result, out) = run_args(&[
        "font",
        "import",
        path(&bmfont.join("fontjpn.xml.fnt")),
        "--sidecar",
        path(&bmfont.join("fontjpn.ddon.json")),
        "--out",
        path(&back),
    ]);
    assert!(result.is_ok(), "{result:?}");
    assert!(
        out.ends_with("file\tfontjpn00.bft\nfile\tfontjpn01.bft\n"),
        "{out}"
    );
    assert_eq!(
        std::fs::read(back.join("fontjpn00.bft")).expect("a file"),
        bft(&file_0())
    );
    assert_eq!(
        std::fs::read(back.join("fontjpn01.bft")).expect("a file"),
        bft(&file_1())
    );
}

#[rstest]
#[case::pages_alone(&["--pages", "--file", "1"], Some("pages\t4\n"), 4)]
#[case::a_place_by_file(&["--file", "1"], None, 7)]
#[case::no_place(&[], None, 0)]
fn a_file_of_another_name_needs_its_place(
    #[case] flags: &[&str],
    #[case] expected: Option<&str>,
    #[case] written: usize,
) {
    let root = TempDir::new().expect("a temporary folder");
    let input = root.path().join("other.bft");
    std::fs::write(&input, bft(&file_1())).expect("the file writes");
    let out_dir = root.path().join("out");
    let mut args = vec!["font", "export", path(&input), "--out", path(&out_dir)];
    args.extend(flags);
    let (result, out) = run_args(&args);
    let files = std::fs::read_dir(&out_dir).map_or(0, Iterator::count);
    assert_eq!(files, written);
    if written == 0 {
        assert!(matches!(result, Err(Failure::Refused(_))), "{result:?}");
    } else {
        assert!(result.is_ok(), "{result:?}");
    }
    if let Some(expected) = expected {
        assert_eq!(out, expected);
    }
}
