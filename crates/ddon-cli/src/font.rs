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

mod bft;

use crate::Failure;
use crate::inputs;
use clap::{Args, Subcommand};
use ddon_client::Layout;
use ddon_client::browser_font::BrowserFont;
use ddon_client::core::Resource;
use ddon_client::gui_font::GuiFont;
use ddon_client::texture::Texture;
pub use ddon_export::font::{
    Exported, FontError, Imported, ImportedPage, PageFiles, PagePng, TextureReader, Warning,
    browser, export, import, page_textures, sidecar_class,
};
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
        return bft::run_export(args, out);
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
    let textures = page_textures(&font).map_err(&refused)?;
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
    let class = sidecar_class(&sidecar).map_err(refused(&args.sidecar))?;
    if class.as_deref() == Some(BrowserFont::CLASS) {
        return bft::run_import(args, &descriptor, &sidecar, &pngs, out);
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
