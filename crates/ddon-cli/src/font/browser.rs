//! An rBrowserFont as an AngelCode BMFont, and back.
//!
//! A browser font is two files, `fontjpn00` and `fontjpn01` (the resources `RES_ID_FONTJPN00`
//! and `RES_ID_FONTJPN01` `sBrowser::loadFontData` loads), each four coverage pages; a BMFont
//! holds one or both, four pages per file in file order. Each page is a white PNG image with
//! its coverage in alpha.
//!
//! A slot's glyph is a character whose `id` is the Unicode character its Shift-JIS code
//! decodes to, from the first code in slot order that decodes to that character; `x` and `y`
//! are its cell's, `width` and `height` the glyph's. A code that decodes to no character, or to
//! one an earlier slot's code has, keeps its glyph on its page and is listed in the sidecar
//! with its slot.
//!
//! Back, each page's alpha is the coverage, exactly; the descriptor's characters are checked
//! against their codes' cells.

use super::bmfont::{self, Face, PageSet};
use super::sidecar::{BrowserFileRecord, BrowserInferred, BrowserSidecar, UnnamedCode};
use super::{
    ExportArgs, Exported, FontError, ImportArgs, PagePng, pages, plain, read, read_descriptor,
    refused, write,
};
use crate::Failure;
use crate::modding::sha256;
use crate::texture;
use bmfont_rs::{Char, Chnl};
use ddon_client::Layout;
use ddon_client::browser_font::{
    BrowserFont, BrowserFontData, GLYPH, PAGES, SIDE, SLOTS_PER_FILE, cell_of, code_of, slot_of,
};
use ddon_client::core::Resource;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

/// `rBrowserFont::DATA_VERSION`, the one version with a layout.
const VERSION: u32 = 0x2014_0000;

/// The font's files by their resource names, in file order.
const FILE_NAMES: [&str; 2] = ["fontjpn00", "fontjpn01"];

/// The name of the font both files make.
pub const FONT_NAME: &str = "fontjpn";

/// [`SIDE`] as a page's width and height.
#[expect(clippy::cast_possible_truncation, reason = "SIDE is 1024")]
const SIDE_U32: u32 = SIDE as u32;

/// A file of a browser font.
#[derive(Debug, Clone, Copy)]
pub struct BrowserFile<'a> {
    /// Its place in the font: 0 for `fontjpn00`, 1 for `fontjpn01`.
    pub index: u32,
    /// Its file name without `.bft`.
    pub name: &'a str,
    pub font: &'a BrowserFont,
}

/// A file's place in the font from its name without `.bft`: `fontjpn00` is 0, `fontjpn01` 1.
pub fn file_index(name: &str) -> Option<u32> {
    let index = FILE_NAMES
        .iter()
        .position(|known| known.eq_ignore_ascii_case(name))?;
    u32::try_from(index).ok()
}

/// The character `code` decodes to as Shift-JIS, if it decodes to exactly one.
fn character(code: u16) -> Option<char> {
    let bytes = code.to_be_bytes();
    let bytes = if code <= 0xff {
        &bytes[1..]
    } else {
        &bytes[..]
    };
    let decoded =
        encoding_rs::SHIFT_JIS.decode_without_bom_handling_and_without_replacement(bytes)?;
    let mut chars = decoded.chars();
    let first = chars.next()?;
    chars.next().is_none().then_some(first)
}

/// A slot's code and its glyph's place in the descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Glyph {
    code: u16,
    slot: u32,
    /// The descriptor's page.
    page: u8,
    x: u16,
    y: u16,
}

/// The glyphs of a font's files: each named one by its character, and the codes with no name.
struct Naming {
    named: BTreeMap<char, Glyph>,
    unnamed: Vec<UnnamedCode>,
}

/// The glyphs of the files `indices`, in the descriptor's page order.
fn naming(indices: &[u32]) -> Result<Naming, FontError> {
    let mut named = BTreeMap::new();
    let mut unnamed = Vec::new();
    for (position, &index) in indices.iter().enumerate() {
        let first = index
            .checked_mul(SLOTS_PER_FILE)
            .filter(|&first| code_of(first).is_some())
            .ok_or(FontError::FileIndex(index))?;
        for slot in first..first + SLOTS_PER_FILE {
            let (Some(cell), Some(code)) = (cell_of(slot), code_of(slot)) else {
                break;
            };
            let glyph = Glyph {
                code,
                slot,
                page: page_of(position, cell.page)?,
                x: u16::try_from(cell.x).map_err(|_| FontError::FileIndex(index))?,
                y: u16::try_from(cell.y).map_err(|_| FontError::FileIndex(index))?,
            };
            match character(code) {
                Some(character) if !named.contains_key(&character) => {
                    named.insert(character, glyph);
                }
                character => unnamed.push(UnnamedCode {
                    code,
                    slot,
                    character,
                }),
            }
        }
    }
    Ok(Naming { named, unnamed })
}

/// The descriptor's page of page `page` of the file at `position`.
fn page_of(position: usize, page: u8) -> Result<u8, FontError> {
    position
        .checked_mul(PAGES)
        .and_then(|first| first.checked_add(usize::from(page)))
        .and_then(|page| u8::try_from(page).ok())
        .ok_or(FontError::BrowserPages {
            pages: position.saturating_add(1).saturating_mul(PAGES),
            files: position.saturating_add(1),
        })
}

/// Each page's PNG file name: the file's name and the page.
fn png_name(file: &str, page: usize) -> String {
    format!("{file}_{page}.png")
}

/// The files of `files` in file order, refused when one is there twice.
fn in_order<'a>(files: &[BrowserFile<'a>]) -> Result<Vec<BrowserFile<'a>>, FontError> {
    let mut sorted = files.to_vec();
    sorted.sort_by_key(|file| file.index);
    if let Some(pair) = sorted
        .windows(2)
        .find(|pair| pair[0].index == pair[1].index)
    {
        return Err(FontError::FileTwice(pair[0].index));
    }
    Ok(sorted)
}

/// `files` as one BMFont named `name`: its descriptor, text and XML, four coverage pages per
/// file and the sidecar.
pub fn export(files: &[BrowserFile<'_>], name: &str) -> Result<Exported, FontError> {
    let files = in_order(files)?;
    let indices: Vec<u32> = files.iter().map(|file| file.index).collect();
    let naming = naming(&indices)?;
    let mut pngs = Vec::with_capacity(files.len() * PAGES);
    let mut records = Vec::with_capacity(files.len());
    for file in &files {
        let data = match file.font {
            BrowserFont::V20140000(data) => data,
            BrowserFont::Unknown { version, .. } => return Err(FontError::Version(*version)),
        };
        let mut hashes = Vec::with_capacity(PAGES);
        for page in 0..PAGES {
            let values = data
                .coverage_page(page)
                .map_err(|error| FontError::File(format!("{}: {error}", file.name)))?;
            let image = pages::coverage_image(&values, SIDE_U32)
                .map_err(|why| FontError::File(format!("{}: {why}", file.name)))?;
            let png_file = png_name(file.name, page);
            let png = texture::encode_png(&image)
                .map_err(|why| FontError::File(format!("{png_file}: {why}")))?;
            hashes.push(sha256(&values));
            pngs.push(PagePng {
                file: png_file,
                png,
            });
        }
        records.push(BrowserFileRecord {
            index: file.index,
            name: file.name.to_owned(),
            coverage_sha256: hashes,
        });
    }
    let chars = naming
        .named
        .iter()
        .map(|(&character, glyph)| Char {
            id: u32::from(character),
            x: glyph.x,
            y: glyph.y,
            width: GLYPH_U16,
            height: GLYPH_U16,
            xoffset: 0,
            yoffset: 0,
            // inferred: the browser's advance is the glyph's width.
            xadvance: GLYPH_I16,
            page: glyph.page,
            chnl: Chnl::ALL,
        })
        .collect();
    let files_named: Vec<String> = pngs.iter().map(|page| page.file.clone()).collect();
    let face = Face {
        name,
        size: GLYPH,
        // inferred: a line is a glyph high, its base at the glyph's foot.
        line_height: GLYPH_U16,
        base: GLYPH_U16,
    };
    let set = PageSet {
        files: &files_named,
        width: SIDE_U32,
        height: SIDE_U32,
        white: true,
    };
    let descriptor = bmfont::described(&face, &set, chars);
    let sidecar = BrowserSidecar {
        class: BrowserFont::CLASS.to_owned(),
        version: VERSION,
        files: records,
        codes: naming.unnamed,
        inferred: BrowserInferred::default(),
    };
    let bmfont = |error: bmfont_rs::Error| FontError::Descriptor(error.to_string());
    Ok(Exported {
        text: bmfont_rs::text::to_vec(&descriptor).map_err(bmfont)?,
        xml: bmfont_rs::xml::to_vec(&descriptor).map_err(bmfont)?,
        sidecar: serde_json::to_vec_pretty(&sidecar)
            .map_err(|error| FontError::Sidecar(error.to_string()))?,
        pages: pngs,
    })
}

/// [`GLYPH`] as a descriptor's width, height and line.
#[expect(clippy::cast_possible_truncation, reason = "GLYPH is 30")]
const GLYPH_U16: u16 = GLYPH as u16;
/// [`GLYPH`] as a descriptor's advance.
#[expect(clippy::cast_possible_truncation, reason = "GLYPH is 30")]
const GLYPH_I16: i16 = GLYPH as i16;

/// Whether a page's PNG has the pixels the export recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageChange {
    Unchanged,
    Changed,
}

impl std::fmt::Display for PageChange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unchanged => "unchanged: the recorded pixels",
            Self::Changed => "changed: its coverage written as it is",
        })
    }
}

/// A coverage page an import read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedPage {
    /// Its PNG file, as the descriptor names it.
    pub png: String,
    pub change: PageChange,
}

/// A file of a browser font an import wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedFile {
    /// Its file name without `.bft`.
    pub name: String,
    /// The `.bft` file.
    pub bft: Vec<u8>,
    pub pages: Vec<ImportedPage>,
}

/// A PNG file's bytes by the name the descriptor gives it.
pub type PngReader<'a> = dyn Fn(&str) -> Result<Vec<u8>, String> + 'a;

/// The files of a browser font from a descriptor (text or XML), its sidecar and its pages from
/// `png`, in file order.
pub fn import(
    descriptor: &[u8],
    sidecar: &[u8],
    png: &PngReader<'_>,
    layout: Layout,
) -> Result<Vec<ImportedFile>, FontError> {
    let descriptor = read_descriptor(descriptor)?;
    let sidecar: BrowserSidecar =
        serde_json::from_slice(sidecar).map_err(|error| FontError::Sidecar(error.to_string()))?;
    if sidecar.version != VERSION {
        return Err(FontError::Version(sidecar.version));
    }
    let indices: Vec<u32> = sidecar.files.iter().map(|file| file.index).collect();
    if let Some(index) = indices
        .iter()
        .enumerate()
        .find_map(|(at, index)| indices[..at].contains(index).then_some(*index))
    {
        return Err(FontError::FileTwice(index));
    }
    let wanted = indices.len() * PAGES;
    if descriptor.pages.len() != wanted
        || sidecar
            .files
            .iter()
            .any(|file| file.coverage_sha256.len() != PAGES)
    {
        return Err(FontError::BrowserPages {
            pages: descriptor.pages.len(),
            files: indices.len(),
        });
    }
    check_chars(&descriptor, &naming(&indices)?)?;
    check_codes(&sidecar.codes, &indices)?;
    let mut files = Vec::with_capacity(sidecar.files.len());
    for (position, record) in sidecar.files.iter().enumerate() {
        let mut coverage: [Vec<u8>; PAGES] = Default::default();
        let mut read = Vec::with_capacity(PAGES);
        for (page, values) in coverage.iter_mut().enumerate() {
            let file = &descriptor.pages[position * PAGES + page];
            let bytes = png(file).map_err(FontError::File)?;
            let image = pages::decoded(&bytes, file, SIDE_U32)?;
            *values = pages::coverage_values(&image, file)?;
            let change = if record.coverage_sha256.get(page) == Some(&sha256(values)) {
                PageChange::Unchanged
            } else {
                PageChange::Changed
            };
            read.push(ImportedPage {
                png: file.clone(),
                change,
            });
        }
        let data = BrowserFontData::from_coverage_pages(&coverage)
            .map_err(|error| FontError::File(format!("{}: {error}", record.name)))?;
        let bft = BrowserFont::V20140000(data)
            .write(layout)
            .map_err(|error| FontError::File(format!("{}: {error}", record.name)))?;
        files.push(ImportedFile {
            name: record.name.clone(),
            bft,
            pages: read,
        });
    }
    Ok(files)
}

/// Each descriptor character refused unless its `id` names a glyph of the font's files and it
/// sits at that glyph's cell.
fn check_chars(descriptor: &bmfont_rs::Font, naming: &Naming) -> Result<(), FontError> {
    let mut seen = BTreeSet::new();
    for char in &descriptor.chars {
        if !seen.insert(char.id) {
            return Err(FontError::DuplicateCode(char.id));
        }
        let glyph = char::from_u32(char.id)
            .and_then(|character| naming.named.get(&character))
            .ok_or(FontError::NoGlyph(char.id))?;
        if (char.x, char.y, char.page) != (glyph.x, glyph.y, glyph.page) {
            return Err(FontError::Misplaced {
                id: char.id,
                code: glyph.code,
                found: (char.x, char.y, char.page),
                cell: (glyph.x, glyph.y, glyph.page),
            });
        }
    }
    Ok(())
}

/// `font export` of `.bft` files: the files written, then `font\t<name>`,
/// `characters\t<n>`, `codes\t<n>` (the codes in the sidecar) and `pages\t<n>`; with
/// `--pages`, the pages alone and `pages\t<n>`.
pub(super) fn run_export(args: &ExportArgs, out: &mut impl Write) -> Result<(), Failure> {
    let stem = |path: &Path| {
        path.file_stem()
            .map_or_default(|stem| stem.to_string_lossy().into_owned())
    };
    let names: Vec<String> = args.inputs.iter().map(|path| stem(path)).collect();
    let indices = match (args.file, names.as_slice()) {
        (Some(_), [_, _]) => {
            return Err(Failure::Refused(
                "font export: --file names one file's place, and two files are given".to_owned(),
            ));
        }
        (Some(index), _) => vec![index],
        (None, names) => names
            .iter()
            .zip(&args.inputs)
            .map(|(name, path)| {
                file_index(name).ok_or_else(|| {
                    Failure::Refused(format!(
                        "{}: not fontjpn00 or fontjpn01: name its place with --file 0 or 1",
                        path.display()
                    ))
                })
            })
            .collect::<Result<_, _>>()?,
    };
    let fonts = args
        .inputs
        .iter()
        .map(|path| {
            BrowserFont::read(&read(path)?, args.layout)
                .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let files: Vec<BrowserFile<'_>> = indices
        .iter()
        .zip(&names)
        .zip(&fonts)
        .map(|((&index, name), font)| BrowserFile { index, name, font })
        .collect();
    let name = match names.as_slice() {
        [one] => one.clone(),
        _ => FONT_NAME.to_owned(),
    };
    let first = args.inputs.first().map_or(Path::new(""), PathBuf::as_path);
    let exported = export(&files, &name).map_err(refused(first))?;
    for page in &exported.pages {
        write(&args.out.join(&page.file), &page.png)?;
    }
    if !args.pages {
        write(&args.out.join(format!("{name}.fnt")), &exported.text)?;
        write(&args.out.join(format!("{name}.xml.fnt")), &exported.xml)?;
        write(
            &args.out.join(format!("{name}.ddon.json")),
            &exported.sidecar,
        )?;
        let font = read_descriptor(&exported.text).map_err(refused(first))?;
        let sidecar: BrowserSidecar = serde_json::from_slice(&exported.sidecar)
            .map_err(|error| refused(first)(FontError::Sidecar(error.to_string())))?;
        writeln!(out, "font\t{name}")?;
        writeln!(out, "characters\t{}", font.chars.len())?;
        writeln!(out, "codes\t{}", sidecar.codes.len())?;
    }
    writeln!(out, "pages\t{}", exported.pages.len())?;
    Ok(())
}

/// `font import` of a browser font's descriptor: the `.bft` files written into `--out`, then
/// `page\t<png>\t<change>` for each page and `file\t<name>.bft` for each file.
pub(super) fn run_import(
    args: &ImportArgs,
    descriptor: &[u8],
    sidecar: &[u8],
    pngs: &Path,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let png = |name: &str| {
        let path = pngs.join(plain(name)?);
        std::fs::read(&path).map_err(|error| format!("{}: not read: {error}", path.display()))
    };
    let files =
        import(descriptor, sidecar, &png, args.layout).map_err(refused(&args.descriptor))?;
    for file in &files {
        write(&args.out.join(format!("{}.bft", file.name)), &file.bft)?;
    }
    for page in files.iter().flat_map(|file| &file.pages) {
        writeln!(out, "page\t{}\t{}", page.png, page.change)?;
    }
    for file in &files {
        writeln!(out, "file\t{}.bft", file.name)?;
    }
    Ok(())
}

/// Each sidecar code refused unless it has its slot, in one of the font's files.
fn check_codes(codes: &[UnnamedCode], indices: &[u32]) -> Result<(), FontError> {
    for code in codes {
        let in_files = indices.contains(&(code.slot / SLOTS_PER_FILE));
        if slot_of(code.code) != Some(code.slot) || !in_files {
            return Err(FontError::CodeSlot {
                code: code.code,
                slot: code.slot,
            });
        }
    }
    Ok(())
}
