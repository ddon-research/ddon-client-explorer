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

use crate::inputs;
use crate::{Context, Failure};
use clap::{Args, Subcommand};
use ddon_client::Layout;
use ddon_client::browser_font::BrowserFont;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::gui_font::GuiFont;
use ddon_client::texture::Texture;
pub(crate) use ddon_export::font::{
    FontError, PageFiles, export, import, page_textures, sidecar_class,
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
    #[arg(short = 'o', long)]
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
    /// Looks an entry path that is not a local file up in the client's archives: the client
    /// folder (its native folder or `rom`), or without a value the one `DDON_CLIENT_DIR` names.
    #[arg(long, num_args = 0..=1)]
    #[expect(
        clippy::option_option,
        reason = "clap's form of a flag with an optional value: absent, bare, or a folder"
    )]
    client: Option<Option<PathBuf>>,
    /// An archive under `rom` to look an entry up in first.
    #[arg(long, alias = "arc")]
    archive: Option<String>,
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
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// The folder of an rGUIFont's pages as they were; by default the output's.
    #[arg(long)]
    pages: Option<PathBuf>,
    /// The layout the files are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

pub(crate) fn run(
    command: &FontCommand,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    match command {
        FontCommand::Export(args) => run_export(args, context, out),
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
fn run_export(args: &ExportArgs, context: &Context, out: &mut impl Write) -> Result<(), Failure> {
    if args.inputs.iter().all(|path| path.is_file()) {
        return run_export_local(args, out);
    }
    let Some(client) = crate::archive_input::open_client(args.client.as_ref(), context)? else {
        return run_export_local(args, out);
    };
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    if args.inputs.iter().all(|path| is_browser(path)) {
        return run_export_bft_archive(args, &client, &cipher, out);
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
    let resolved = crate::archive_input::read_entry(
        &client,
        &cipher,
        input,
        &[GuiFont::CLASS],
        args.archive.as_deref(),
    )?;
    let font = GuiFont::read(&resolved.bytes, args.layout)
        .map_err(|error| Failure::Refused(format!("{}: {error}", input.display())))?;
    let own_archive = args.archive.as_deref().or(resolved.archive.as_deref());
    let pages = read_archive_gui_pages(
        &client,
        &cipher,
        &resolved.path,
        &font,
        own_archive,
        input,
        args.layout,
    )?;
    let name = Path::new(&resolved.path.replace('\\', "/"))
        .file_stem()
        .map_or_default(|stem| stem.to_string_lossy().into_owned());
    write_gui_export(args, &font, &name, &pages, input, out)
}

fn run_export_local(args: &ExportArgs, out: &mut impl Write) -> Result<(), Failure> {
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
    let font = GuiFont::read(&read(input)?, args.layout)
        .map_err(|error| Failure::Refused(format!("{}: {error}", input.display())))?;
    let folder = input.parent().unwrap_or(Path::new(""));
    let textures = page_textures(&font).map_err(refused(input))?;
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
    write_gui_export(args, &font, &name, &pages, input, out)
}

fn run_export_bft_archive(
    args: &ExportArgs,
    client: &crate::model::lookup::Client,
    cipher: &Cipher,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let mut resolved_items = Vec::with_capacity(args.inputs.len());
    for input in &args.inputs {
        let resolved = crate::archive_input::read_entry(
            client,
            cipher,
            input,
            &[BrowserFont::CLASS],
            args.archive.as_deref(),
        )?;
        let stem = Path::new(&resolved.path.replace('\\', "/"))
            .file_stem()
            .map_or_default(|s| s.to_string_lossy().into_owned());
        resolved_items.push((stem, resolved.bytes, input.as_path()));
    }
    bft::export_loaded(args, &resolved_items, out)
}

fn read_archive_gui_pages(
    client: &crate::model::lookup::Client,
    cipher: &Cipher,
    resolved_path: &str,
    font: &GuiFont,
    own_archive: Option<&str>,
    input: &Path,
    layout: Layout,
) -> Result<Vec<Texture>, Failure> {
    let entry_dir = Path::new(&resolved_path.replace('\\', "/"))
        .parent()
        .map_or_default(|p| p.to_string_lossy().replace('/', "\\"));
    let textures = page_textures(font).map_err(refused(input))?;
    let page_paths: Vec<String> = match font {
        GuiFont::V10C06(inner) => inner
            .page_paths()
            .iter()
            .map(|p| String::from_utf8_lossy(p.as_bytes()).into_owned())
            .collect(),
        GuiFont::Unknown { .. } => Vec::new(),
    };
    let mut pages = Vec::with_capacity(textures.len());
    for (idx, file_name) in textures.iter().enumerate() {
        let fallback = if entry_dir.is_empty() {
            file_name.clone()
        } else {
            format!("{entry_dir}\\{file_name}")
        };
        let candidate = page_paths
            .get(idx)
            .cloned()
            .unwrap_or_else(|| fallback.clone());
        let page_resolved = if let Ok(page) = crate::archive_input::read_entry(
            client,
            cipher,
            Path::new(&candidate),
            &[Texture::CLASS],
            own_archive,
        ) {
            page
        } else {
            crate::archive_input::read_entry(
                client,
                cipher,
                Path::new(&fallback),
                &[Texture::CLASS],
                own_archive,
            )?
        };
        let texture = Texture::read(&page_resolved.bytes, layout)
            .map_err(|error| Failure::Refused(format!("{file_name}: {error}")))?;
        pages.push(texture);
    }
    Ok(pages)
}

fn write_gui_export(
    args: &ExportArgs,
    font: &GuiFont,
    name: &str,
    pages: &[Texture],
    input: &Path,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let exported = export(font, name, pages, args.layout).map_err(refused(input))?;
    write(&args.out.join(format!("{name}.fnt")), &exported.text)?;
    write(&args.out.join(format!("{name}.xml.fnt")), &exported.xml)?;
    write(
        &args.out.join(format!("{name}.ddon.json")),
        &exported.sidecar,
    )?;
    for page in &exported.pages {
        write(&args.out.join(&page.file), &page.png)?;
    }
    let characters = match font {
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
