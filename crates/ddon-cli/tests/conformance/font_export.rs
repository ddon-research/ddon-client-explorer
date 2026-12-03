//! The GUI fonts as BMFont and back: every rGUIFont exports with its pages beside it, a BMFont
//! reader reads its text and XML descriptors, and it imports back unchanged byte for byte, its
//! pages kept; the named fonts show their pages, sizes, descents and offsets; and a glyph added
//! on a new page writes a font and a page that read back.

use crate::support::{FamilyInfo, format_of, shown, walked};
use ddon_cli::font::{self, Exported, Imported, PageFiles};
use ddon_cli::texture::{self, Coverage, Fidelity};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::gui_font::{Font, GuiFont};
use ddon_client::texture::Texture;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(crate) const FAMILY: FamilyInfo = FamilyInfo::NONE;

/// A font file read, with its pages from its folder by the names the font gives them.
struct Loaded {
    bytes: Vec<u8>,
    font: GuiFont,
    pages: BTreeMap<String, Vec<u8>>,
}

impl Loaded {
    fn read(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
        let font = GuiFont::read(&bytes, Layout::Pc).map_err(|error| error.to_string())?;
        let GuiFont::V10C06(model) = &font else {
            return Err("a version with no layout".to_owned());
        };
        let folder = path.parent().ok_or("no folder")?;
        let pages = model
            .page_paths()
            .iter()
            .map(|page| {
                let name = String::from_utf8_lossy(page.as_bytes());
                let name = name.rsplit('\\').next().unwrap_or_default().to_owned();
                let bytes = std::fs::read(folder.join(&name))
                    .map_err(|error| format!("{name}: {error}"))?;
                Ok((name, bytes))
            })
            .collect::<Result<_, String>>()?;
        Ok(Self { bytes, font, pages })
    }

    fn model(&self) -> &Font {
        match &self.font {
            GuiFont::V10C06(font) => Some(font),
            GuiFont::Unknown { .. } => None,
        }
        .expect("the font has a layout")
    }

    fn exported(&self, name: &str) -> Result<Exported, String> {
        let pages = self
            .model()
            .page_paths()
            .iter()
            .map(|page| {
                let name = String::from_utf8_lossy(page.as_bytes());
                let name = name.rsplit('\\').next().unwrap_or_default();
                let bytes = self.pages.get(name).ok_or("a page")?;
                Texture::read(bytes, Layout::Pc).map_err(|error| error.to_string())
            })
            .collect::<Result<Vec<_>, String>>()?;
        font::export(&self.font, name, &pages, Layout::Pc).map_err(|error| error.to_string())
    }

    /// `exported` imported from `descriptor`, its PNGs `exported`'s with `pngs` over them.
    fn imported(
        &self,
        descriptor: &[u8],
        exported: &Exported,
        pngs: &BTreeMap<String, Vec<u8>>,
    ) -> Result<Imported, String> {
        let png = |name: &str| {
            pngs.get(name)
                .or_else(|| {
                    let page = exported.pages.iter().find(|page| page.file == name);
                    page.map(|page| &page.png)
                })
                .cloned()
                .ok_or_else(|| format!("{name}: none"))
        };
        let texture = |name: &str| Ok(self.pages.get(name).cloned());
        let files = PageFiles {
            png: &png,
            texture: &texture,
        };
        font::import(descriptor, &exported.sidecar, &files, Layout::Pc)
            .map_err(|error| error.to_string())
    }
}

fn fonts(paths: &[PathBuf]) -> Vec<&PathBuf> {
    paths
        .iter()
        .filter(|path| format_of(path).is_some_and(|info| info.class == GuiFont::CLASS))
        .collect()
}

/// A font through `font export` and `font import` from its text and its XML descriptor:
/// whether each comes back byte for byte with every page kept, after a BMFont reader read both
/// descriptors alike.
fn through(path: &Path) -> Result<(), String> {
    let loaded = Loaded::read(path)?;
    let exported = loaded.exported("font")?;
    let text = bmfont_rs::text::from_bytes(&exported.text).map_err(|error| error.to_string())?;
    let xml = bmfont_rs::xml::from_bytes(&exported.xml).map_err(|error| error.to_string())?;
    if text != xml {
        return Err("the text and XML descriptors read differently".to_owned());
    }
    if text.chars.len() != loaded.model().chars.len() {
        return Err(format!("the reader read {} characters", text.chars.len()));
    }
    for (form, descriptor) in [("text", &exported.text), ("XML", &exported.xml)] {
        let back = loaded.imported(descriptor, &exported, &BTreeMap::new())?;
        if back.gfd != loaded.bytes {
            return Err(format!("{form}: the font differs"));
        }
        if !back.warnings.is_empty() {
            return Err(format!("{form}: {:?}", back.warnings));
        }
        for page in &back.pages {
            if page.fidelity != Fidelity::Unchanged || loaded.pages.get(&page.file) != Some(&page.bytes)
            {
                return Err(format!("{form}: page {} is {}", page.file, page.fidelity));
            }
        }
    }
    Ok(())
}

#[test]
fn every_font_comes_back_from_its_bmfont_byte_for_byte() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let fonts = fonts(paths);
    let results: Vec<(&PathBuf, Result<(), String>)> =
        fonts.par_iter().map(|path| (*path, through(path))).collect();
    let distinct: BTreeSet<Vec<u8>> = fonts
        .iter()
        .map(|path| std::fs::read(path).expect("the font reads"))
        .collect();
    let failures: Vec<String> = results
        .iter()
        .filter_map(|(path, result)| {
            result
                .as_ref()
                .err()
                .map(|why| format!("{}: {why}", shown(path, &rom)))
        })
        .collect();
    let pages: usize = fonts
        .iter()
        .filter_map(|path| Loaded::read(path).ok())
        .map(|loaded| loaded.pages.len())
        .sum();
    eprintln!(
        "conformance: font export: {} of {} fonts ({} distinct, {pages} pages) read by a BMFont \
         reader as text and XML and back byte for byte from both, every page kept",
        fonts.len() - failures.len(),
        fonts.len(),
        distinct.len()
    );
    assert!(!fonts.is_empty() && failures.is_empty(), "{failures:#?}");
}

/// A font named for what it shows.
struct Named {
    /// The file under `rom`.
    file: &'static str,
    /// Its characters, where named.
    characters: Option<usize>,
    /// Its pages' own sizes.
    pages: &'static [(u32, u32)],
    /// Its descents, where named; such a font also has characters with an offset.
    descents: Option<usize>,
}

/// An image font of one page; a font of 81 characters on two pages of different sizes; a font
/// of 7,326 characters on nine pages with three descents.
const NAMED: [Named; 3] = [
    Named {
        file: "ui/uGUIGaugeExp/ui/00_font/ddo_font_rodan_mini.gfd",
        characters: None,
        pages: &[],
        descents: None,
    },
    Named {
        file: "launcher/ui/l_uGUITitle/ui/00_font/ddo_font_vivi.gfd",
        characters: Some(81),
        pages: &[(512, 256), (128, 128)],
        descents: None,
    },
    Named {
        file: "launcher/ui/l_uGUITitle/ui/00_font/ddo_font_jpn_win.gfd",
        characters: Some(7_326),
        pages: &[(1024, 1024); 9],
        descents: Some(3),
    },
];

#[test]
fn the_named_fonts_show_their_pages_and_metrics() {
    let Some((rom, _)) = walked() else {
        return;
    };
    for named in &NAMED {
        let file = named.file;
        let loaded = Loaded::read(&rom.join(file)).expect("the font reads");
        let exported = loaded.exported("font").expect("the font exports");
        let text = bmfont_rs::text::from_bytes(&exported.text).expect("the descriptor reads");
        let offsets = text.chars.iter().filter(|char| char.xoffset != 0).count();
        let page_sizes: Vec<(u32, u32)> = exported
            .pages
            .iter()
            .map(|page| {
                let file = page.file.replace(".png", ".tex");
                let texture = Texture::read(&loaded.pages[&file], Layout::Pc).expect("a page");
                let png = texture::to_png(&texture, Layout::Pc, 0, Coverage::Alpha).expect("shown");
                let image = image::load_from_memory(&png[0]).expect("a PNG");
                (image.width(), image.height())
            })
            .collect();
        eprintln!(
            "conformance: font export: {file}: {} characters, pages {page_sizes:?} padded to \
             {}x{}, {} descents, {offsets} characters with an xoffset",
            text.chars.len(),
            text.common.scale_w,
            text.common.scale_h,
            loaded.model().descents.len()
        );
        if let Some(characters) = named.characters {
            assert_eq!(text.chars.len(), characters, "{file}");
            assert_eq!(page_sizes, named.pages, "{file}");
        } else {
            assert_eq!(text.pages.len(), 1, "{file}");
        }
        if let Some(descents) = named.descents {
            assert_eq!(loaded.model().descents.len(), descents, "{file}");
            assert!(offsets > 0, "{file}");
        }
        let largest = page_sizes.iter().copied().max().unwrap_or_default();
        for page in &exported.pages {
            let image = image::load_from_memory(&page.png).expect("a PNG");
            assert_eq!((image.width(), image.height()), largest, "{file}");
        }
    }
}

#[test]
fn a_glyph_added_on_a_new_page_writes_a_font_and_a_page_that_read_back() {
    let Some((rom, _)) = walked() else {
        return;
    };
    let loaded = Loaded::read(&rom.join(NAMED[0].file)).expect("the font reads");
    let exported = loaded.exported("font").expect("the font exports");
    let mut descriptor = bmfont_rs::text::from_bytes(&exported.text).expect("it reads");
    let code = descriptor.chars.iter().map(|char| char.id).max().unwrap_or(0) + 1;
    let mut added = descriptor.chars[0];
    added.id = code;
    added.x = 0;
    added.y = 0;
    added.page = u8::try_from(descriptor.pages.len()).expect("a page index");
    descriptor.chars.push(added);
    descriptor.pages.push("added.png".to_owned());
    descriptor.common.pages += 1;
    let mut picture = image::RgbaImage::from_pixel(64, 64, image::Rgba([255, 255, 255, 0]));
    for x in 4..20 {
        picture.put_pixel(x, 8, image::Rgba([255, 255, 255, 255]));
    }
    let mut png = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("the PNG encodes");
    let pngs = BTreeMap::from([("added.png".to_owned(), png.into_inner())]);
    let text = bmfont_rs::text::to_vec(&descriptor).expect("the descriptor writes");
    let back = loaded
        .imported(&text, &exported, &pngs)
        .expect("the font imports");
    let font = match GuiFont::read(&back.gfd, Layout::Pc).expect("the font re-reads") {
        GuiFont::V10C06(font) => Some(font),
        GuiFont::Unknown { .. } => None,
    }
    .expect("the import writes version 0x10c06");
    let new = font.chars.last().expect("a character");
    assert_eq!((new.code, usize::from(new.texture_index)), (code, back.pages.len() - 1));
    let page = back.pages.last().expect("the new page");
    let texture = Texture::read(&page.bytes, Layout::Pc).expect("the new page reads");
    let shown = texture::to_png(&texture, Layout::Pc, 0, Coverage::Alpha).expect("it shows");
    let image = image::load_from_memory(&shown[0]).expect("a PNG").to_rgba8();
    eprintln!(
        "conformance: font export: {} with character {code} added on page {} ({}, {}): {} \
         characters, the page {}x{}, alpha {} on the drawn row",
        NAMED[0].file,
        new.texture_index,
        page.file,
        page.fidelity,
        font.chars.len(),
        image.width(),
        image.height(),
        image.get_pixel(10, 8).0[3]
    );
    assert_eq!(image.dimensions(), (64, 64));
    assert!(image.get_pixel(10, 8).0[3] > 200);
    assert!(image.get_pixel(10, 40).0[3] < 50);
}
