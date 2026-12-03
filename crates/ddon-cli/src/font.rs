//! `font export <gfd> --out <dir>`: an rGUIFont as an AngelCode BMFont: the descriptor as
//! text (`<name>.fnt`) and as XML (`<name>.xml.fnt`), one PNG per texture page, and the
//! sidecar `<name>.ddon.json` with what a descriptor has no place for. The pages are read from
//! the font's folder.
//!
//! `font import <fnt> --sidecar <json> --out <gfd>`: the font written back from a descriptor,
//! text or XML, and its sidecar, with its pages beside it: an unchanged page keeps its
//! texture's bytes, a changed or new one is encoded to the page format. The pages as they were
//! are read from `--pages`, by default the output's folder. A font and its pages exported and
//! imported unchanged are the same bytes.
//!
//! The launcher browser's font (rBrowserFont, `.bft`) goes the same way through [`browser`]:
//! `font export` takes one or both of its files, and `font import` writes them into the
//! `--out` folder when the sidecar is a browser font's.

mod bmfont;
pub mod browser;
mod pages;
mod sidecar;

use crate::Failure;
use crate::inputs;
use crate::texture::{ConvertError, Extent};
use bmfont::{Characters, PageSet};
use clap::{Args, Subcommand};
use ddon_client::Layout;
use ddon_client::browser_font::BrowserFont;
use ddon_client::core::Resource;
use ddon_client::gui_font::{ATTR_DYNAMIC, Font, GuiFont};
use ddon_client::texture::Texture;
pub use pages::ImportedPage;
use sidecar::{CharFlags, Inferred, Sidecar};
use std::io::Write;
use std::path::{Path, PathBuf};

/// `font`'s commands.
#[derive(Subcommand, Debug)]
pub(crate) enum FontCommand {
    /// Write an rGUIFont as a BMFont descriptor (text and XML), its pages as PNG images with
    /// the coverage in alpha over white, and the sidecar that writes it back.
    Export(ExportArgs),
    /// Write an rGUIFont, and its pages beside it, from a BMFont descriptor and its sidecar;
    /// then list each page and how it was written.
    Import(ImportArgs),
}

/// The arguments of `font export`.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// The `.gfd` file, its pages read from its folder; or one or both `.bft` files of a
    /// browser font.
    #[arg(required = true, num_args = 1..=2)]
    inputs: Vec<PathBuf>,
    /// The folder the descriptor, the pages and the sidecar go to.
    #[arg(long)]
    out: PathBuf,
    /// A `.bft` file's place in the font, 0 or 1, for a file not named `fontjpn00` or
    /// `fontjpn01`.
    #[arg(long)]
    file: Option<u32>,
    /// Write a `.bft` file's coverage pages alone, with no descriptor or sidecar.
    #[arg(long)]
    pages: bool,
    /// The layout the files are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

/// The arguments of `font import`.
#[derive(Args, Debug)]
pub(crate) struct ImportArgs {
    /// The descriptor, text or XML; its pages' PNG files are read from its folder.
    descriptor: PathBuf,
    /// The sidecar `font export` wrote beside it.
    #[arg(long)]
    sidecar: PathBuf,
    /// The `.gfd` file to write, the pages beside it; for a browser font's sidecar, the folder
    /// its `.bft` files go to.
    #[arg(long)]
    out: PathBuf,
    /// The folder of an rGUIFont's pages as they were; by default the output's.
    #[arg(long)]
    pages: Option<PathBuf>,
    /// The layout the files are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

/// Why a font does not export or import.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FontError {
    #[error("version 0x{0:x} has no layout here: its file is kept as bytes")]
    Version(u32),
    #[error("the descriptor does not read: {0}")]
    Descriptor(String),
    #[error("the sidecar does not read: {0}")]
    Sidecar(String),
    #[error("character {code}'s {field} {value} is outside 0..={max}")]
    Range {
        code: u32,
        field: &'static str,
        value: i64,
        max: u16,
    },
    #[error(
        "character {code}'s yoffset needs a 17th descent value: descentIndex holds 16 (0..=15)"
    )]
    Descents { code: u32 },
    #[error("{0} pages: a font has at most 255")]
    Pages(usize),
    #[error("character {0} is in the descriptor twice")]
    DuplicateCode(u32),
    #[error("page {file}: {error}")]
    Page { file: String, error: ConvertError },
    #[error("page {file}: {format} has no encoder, so a changed page cannot be written")]
    NoEncoder { file: String, format: &'static str },
    #[error("page {file} has {layers} layers: a font page has one")]
    Layers { file: String, layers: usize },
    #[error("page {file}'s PNG is {found}, smaller than the page's {expected}")]
    PngSize {
        file: String,
        found: Extent,
        expected: Extent,
    },
    #[error("page {0}: no texture to keep or to take the format from")]
    MissingTexture(String),
    #[error("{0}")]
    File(String),
    #[error("file {0}: a browser font's slots fill files 0 and 1")]
    FileIndex(u32),
    #[error("file {0} is in the font twice")]
    FileTwice(u32),
    #[error("{pages} pages for {files} files: a browser font file has 4")]
    BrowserPages { pages: usize, files: usize },
    #[error("page {file}: pixel ({x}, {y})'s alpha {alpha} is not a coverage, a multiple of 17")]
    Level {
        file: String,
        x: u32,
        y: u32,
        alpha: u8,
    },
    #[error("character {0}: no code in the font's files decodes to it first")]
    NoGlyph(u32),
    #[error(
        "character {id} (code 0x{code:04x}) is at {found:?} (x, y, page): its code's cell is at \
         {cell:?}"
    )]
    Misplaced {
        id: u32,
        code: u16,
        found: (u16, u16, u8),
        cell: (u16, u16, u8),
    },
    #[error("code 0x{code:04x} has no slot {slot} in the font's files")]
    CodeSlot { code: u16, slot: u32 },
}

impl FontError {
    /// A page's conversion error, a format with no encoder named as such.
    fn page(file: &str, error: ConvertError) -> Self {
        match error {
            ConvertError::NoEncoder(format) => Self::NoEncoder {
                file: file.to_owned(),
                format,
            },
            error => Self::Page {
                file: file.to_owned(),
                error,
            },
        }
    }
}

/// What an import changed from its descriptor to write the font.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warning {
    /// A negative `xoffset`, which `offset` cannot hold, written as 0.
    NegativeXoffset { code: u32, xoffset: i16 },
    /// Kerning pairs, which a font has no place for, left out.
    KerningDropped(usize),
    /// A descent value appended to the table for a character's `yoffset`, by its inferred
    /// rule.
    DescentAppended { code: u32, descent: u32 },
}

impl std::fmt::Display for Warning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NegativeXoffset { code, xoffset } => write!(
                f,
                "character {code}'s xoffset {xoffset} is negative: written as 0"
            ),
            Self::KerningDropped(count) => {
                write!(f, "{count} kerning pairs dropped: a font has no kerning")
            }
            Self::DescentAppended { code, descent } => write!(
                f,
                "character {code}'s yoffset appends the descent {} (inferred)",
                f32::from_bits(*descent)
            ),
        }
    }
}

/// A PNG file of one page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PagePng {
    /// Its file name, as the descriptor names it.
    pub file: String,
    pub png: Vec<u8>,
}

/// The files `font export` writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exported {
    /// The descriptor as text.
    pub text: Vec<u8>,
    /// The descriptor as XML.
    pub xml: Vec<u8>,
    /// The sidecar, JSON.
    pub sidecar: Vec<u8>,
    pub pages: Vec<PagePng>,
}

/// `font` as a BMFont named `name`, with `pages` its textures in page order.
pub fn export(
    font: &GuiFont,
    name: &str,
    pages: &[Texture],
    layout: Layout,
) -> Result<Exported, FontError> {
    let font = font_of(font)?;
    let textures = texture_files(font);
    if textures.len() != pages.len() {
        return Err(FontError::File(format!(
            "{} pages for the font's {}",
            pages.len(),
            textures.len()
        )));
    }
    let shown = textures
        .iter()
        .zip(pages)
        .map(|(file, page)| pages::shown(page, file, layout))
        .collect::<Result<Vec<_>, _>>()?;
    let width = shown
        .iter()
        .map(|page| page.image.width())
        .max()
        .unwrap_or(0);
    let height = shown
        .iter()
        .map(|page| page.image.height())
        .max()
        .unwrap_or(0);
    let files: Vec<String> = textures.iter().map(|file| png_name(file)).collect();
    let pngs = files
        .iter()
        .zip(&shown)
        .map(|(file, page)| {
            pages::padded_png(page, width, height)
                .map(|png| PagePng {
                    file: file.clone(),
                    png,
                })
                .map_err(|why| FontError::File(format!("{file}: {why}")))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let set = PageSet {
        files: &files,
        width,
        height,
        white: !shown.is_empty()
            && shown
                .iter()
                .all(|page| page.coverage == crate::texture::Coverage::Alpha),
    };
    let descriptor = bmfont::descriptor(font, name, &set);
    let bmfont = |error: bmfont_rs::Error| FontError::Descriptor(error.to_string());
    let sidecar = Sidecar {
        version: VERSION,
        attr: font.attr,
        suffix: font.suffix,
        font_type: font.font_type,
        size: font.font_size,
        max_ascent_bits: font.max_ascent.to_bits(),
        max_descent_bits: font.max_descent.to_bits(),
        descent_bits: font.descents.iter().map(|d| d.0.to_bits()).collect(),
        texture_path: font.texture_path.clone(),
        texture_num: font.texture_num,
        chars: font.chars.iter().map(CharFlags::of).collect(),
        pages: textures
            .iter()
            .zip(&shown)
            .map(|(file, page)| pages::record(file, page))
            .collect(),
        inferred: Inferred::default(),
        dynamic: font.dynamic.clone(),
    };
    Ok(Exported {
        text: bmfont_rs::text::to_vec(&descriptor).map_err(bmfont)?,
        xml: bmfont_rs::xml::to_vec(&descriptor).map_err(bmfont)?,
        sidecar: serde_json::to_vec_pretty(&sidecar)
            .map_err(|error| FontError::Sidecar(error.to_string()))?,
        pages: pngs,
    })
}

/// `rGUIFont::VERSION`, the one version with a layout.
const VERSION: u32 = 0x0001_0c06;

fn font_of(font: &GuiFont) -> Result<&Font, FontError> {
    match font {
        GuiFont::V10C06(font) => Ok(font),
        GuiFont::Unknown { version, .. } => Err(FontError::Version(*version)),
    }
}

/// Each page's texture file name, from the font's page paths.
fn texture_files(font: &Font) -> Vec<String> {
    font.page_paths()
        .iter()
        .map(|path| {
            let bytes = path.as_bytes();
            let name = bytes
                .rsplit(|byte| *byte == b'\\' || *byte == b'/')
                .next()
                .unwrap_or(bytes);
            String::from_utf8_lossy(name).into_owned()
        })
        .collect()
}

/// A page's PNG file name: its texture's with `.png` for `.tex`.
fn png_name(texture: &str) -> String {
    let stem = texture
        .strip_suffix(&format!(".{}", Texture::EXTENSION))
        .unwrap_or(texture);
    format!("{stem}.png")
}

/// Where [`import`] reads a font's pages from.
pub struct PageFiles<'a> {
    /// A page's PNG file, by the name the descriptor gives it.
    pub png: &'a (dyn Fn(&str) -> Result<Vec<u8>, String> + 'a),
    /// A page's texture as it was, by the file name the font gives it; `None` when there is
    /// none.
    pub texture: &'a TextureReader<'a>,
}

/// A reader of a page's texture by its file name: its bytes, or `None` when there is none.
pub type TextureReader<'a> = dyn Fn(&str) -> Result<Option<Vec<u8>>, String> + 'a;

/// A font [`import`] wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    /// The `.gfd` file.
    pub gfd: Vec<u8>,
    /// Each page's texture file, in page order.
    pub pages: Vec<ImportedPage>,
    pub warnings: Vec<Warning>,
}

/// The font a descriptor (text or XML) and its sidecar give, with its pages from `files`.
pub fn import(
    descriptor: &[u8],
    sidecar: &[u8],
    files: &PageFiles<'_>,
    layout: Layout,
) -> Result<Imported, FontError> {
    let descriptor = read_descriptor(descriptor)?;
    let sidecar: Sidecar =
        serde_json::from_slice(sidecar).map_err(|error| FontError::Sidecar(error.to_string()))?;
    if sidecar.version != VERSION {
        return Err(FontError::Version(sidecar.version));
    }
    if descriptor.pages.len() > bmfont::PAGES {
        return Err(FontError::Pages(descriptor.pages.len()));
    }
    let Characters {
        chars,
        descents,
        warnings,
    } = bmfont::characters(&descriptor, &sidecar)?;
    let dynamic = sidecar.attr & ATTR_DYNAMIC != 0;
    let texture_num = if dynamic {
        sidecar.texture_num
    } else {
        u32::try_from(descriptor.pages.len())
            .map_err(|_| FontError::Pages(descriptor.pages.len()))?
    };
    let font = Font {
        attr: sidecar.attr,
        suffix: sidecar.suffix,
        font_type: sidecar.font_type,
        font_size: sidecar.size,
        texture_num,
        max_ascent: f32::from_bits(sidecar.max_ascent_bits),
        max_descent: f32::from_bits(sidecar.max_descent_bits),
        descents,
        texture_path: sidecar.texture_path.clone(),
        chars,
        dynamic: sidecar.dynamic.clone(),
    };
    let textures = texture_files(&font);
    let gfd = GuiFont::V10C06(font)
        .write(layout)
        .map_err(|error| FontError::File(error.to_string()))?;
    let mut pages = Vec::with_capacity(textures.len());
    let mut first = None;
    for (index, (texture, png)) in textures.iter().zip(&descriptor.pages).enumerate() {
        let original = (files.texture)(texture).map_err(FontError::File)?;
        let png = (files.png)(png).map_err(FontError::File)?;
        let input = pages::PageInput {
            file: texture,
            png: &png,
            recorded: sidecar.pages.get(index),
            original: original.as_deref(),
            first: first.as_ref(),
        };
        pages.push(pages::page(&input, layout)?);
        if index == 0 {
            first = original
                .as_deref()
                .and_then(|bytes| Texture::read(bytes, layout).ok());
        }
    }
    Ok(Imported {
        gfd,
        pages,
        warnings,
    })
}

/// A descriptor as XML when it starts with `<`, as text otherwise.
fn read_descriptor(bytes: &[u8]) -> Result<bmfont_rs::Font, FontError> {
    let error = |error: bmfont_rs::Error| FontError::Descriptor(error.to_string());
    let start = bytes.iter().find(|byte| !byte.is_ascii_whitespace());
    if start == Some(&b'<') {
        bmfont_rs::xml::from_bytes(bytes).map_err(error)
    } else {
        bmfont_rs::text::from_bytes(bytes).map_err(error)
    }
}

pub(crate) fn run(command: &FontCommand, out: &mut impl Write) -> Result<(), Failure> {
    match command {
        FontCommand::Export(args) => run_export(args, out),
        FontCommand::Import(args) => run_import(args, out),
    }
}

fn read(path: &Path) -> Result<Vec<u8>, Failure> {
    std::fs::read(path)
        .map_err(|error| Failure::Refused(format!("{}: not read: {error}", path.display())))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    inputs::write(path, bytes)
        .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))
}

fn refused(path: &Path) -> impl Fn(FontError) -> Failure {
    move |error| Failure::Refused(format!("{}: {error}", path.display()))
}

/// Whether `path` is a browser font's `.bft` file.
fn is_browser(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(BrowserFont::EXTENSION))
}

/// `font export`: the files written, then `font\t<name>`, `characters\t<n>` and `pages\t<n>`.
fn run_export(args: &ExportArgs, out: &mut impl Write) -> Result<(), Failure> {
    if args.inputs.iter().all(|path| is_browser(path)) {
        return browser::run_export(args, out);
    }
    let [input] = args.inputs.as_slice() else {
        return Err(Failure::Refused(
            "font export: two files are a browser font's `.bft` files".to_owned(),
        ));
    };
    if args.file.is_some() || args.pages {
        return Err(Failure::Refused(format!(
            "{}: --file and --pages are for a browser font's `.bft` files",
            input.display()
        )));
    }
    let refused = refused(input);
    let font = GuiFont::read(&read(input)?, args.layout)
        .map_err(|error| Failure::Refused(format!("{}: {error}", input.display())))?;
    let folder = input.parent().unwrap_or(Path::new(""));
    let textures = texture_files(font_of(&font).map_err(&refused)?);
    let pages = textures
        .iter()
        .map(|file| {
            let path = folder.join(file);
            Texture::read(&read(&path)?, args.layout)
                .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let name = input
        .file_stem()
        .map_or_default(|stem| stem.to_string_lossy().into_owned());
    let exported = export(&font, &name, &pages, args.layout).map_err(&refused)?;
    write(&args.out.join(format!("{name}.fnt")), &exported.text)?;
    write(&args.out.join(format!("{name}.xml.fnt")), &exported.xml)?;
    write(
        &args.out.join(format!("{name}.ddon.json")),
        &exported.sidecar,
    )?;
    for page in &exported.pages {
        write(&args.out.join(&page.file), &page.png)?;
    }
    let characters = match &font {
        GuiFont::V10C06(font) => font.chars.len(),
        GuiFont::Unknown { .. } => 0,
    };
    writeln!(out, "font\t{name}")?;
    writeln!(out, "characters\t{characters}")?;
    writeln!(out, "pages\t{}", exported.pages.len())?;
    Ok(())
}

/// `font import`: the font and its pages written, then `warning\t<what>` for each change,
/// `page\t<file>\t<fidelity>` for each page and `characters\t<n>`.
fn run_import(args: &ImportArgs, out: &mut impl Write) -> Result<(), Failure> {
    let descriptor = read(&args.descriptor)?;
    let sidecar = read(&args.sidecar)?;
    let pngs = args
        .descriptor
        .parent()
        .unwrap_or(Path::new(""))
        .to_path_buf();
    let class = serde_json::from_slice::<sidecar::Class>(&sidecar)
        .map_err(|error| refused(&args.sidecar)(FontError::Sidecar(error.to_string())))?;
    if class.class.as_deref() == Some(BrowserFont::CLASS) {
        return browser::run_import(args, &descriptor, &sidecar, &pngs, out);
    }
    let output = args.out.parent().unwrap_or(Path::new("")).to_path_buf();
    let originals = args.pages.clone().unwrap_or_else(|| output.clone());
    let png = |name: &str| {
        let path = pngs.join(plain(name)?);
        std::fs::read(&path).map_err(|error| format!("{}: not read: {error}", path.display()))
    };
    let texture = |name: &str| {
        let path = originals.join(plain(name)?);
        match std::fs::read(&path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("{}: not read: {error}", path.display())),
        }
    };
    let files = PageFiles {
        png: &png,
        texture: &texture,
    };
    let imported =
        import(&descriptor, &sidecar, &files, args.layout).map_err(refused(&args.descriptor))?;
    write(&args.out, &imported.gfd)?;
    for page in &imported.pages {
        write(&output.join(&page.file), &page.bytes)?;
    }
    for warning in &imported.warnings {
        writeln!(out, "warning\t{warning}")?;
    }
    for page in &imported.pages {
        writeln!(out, "page\t{}\t{}", page.file, page.fidelity)?;
    }
    let characters = GuiFont::read(&imported.gfd, args.layout)
        .ok()
        .and_then(|font| match font {
            GuiFont::V10C06(font) => Some(font.chars.len()),
            GuiFont::Unknown { .. } => None,
        })
        .unwrap_or(0);
    writeln!(out, "characters\t{characters}")?;
    Ok(())
}

/// `name` when it is a plain file name, refused when it names a folder too.
fn plain(name: &str) -> Result<&Path, String> {
    let path = Path::new(name);
    if path
        .file_name()
        .is_some_and(|file| file == path.as_os_str())
    {
        Ok(path)
    } else {
        Err(format!("{name}: a page file is a plain file name"))
    }
}
