//! `font export` and `font import` of a browser font's `.bft` files, through
//! `ddon_export::font::browser`.

use super::{ExportArgs, ImportArgs, plain, read, refused, write};
use crate::Failure;
use ddon_client::browser_font::BrowserFont;
use ddon_client::core::Resource;
use ddon_export::font::browser::{BrowserFile, FONT_NAME, counts, export, file_index, import};
use std::io::Write;
use std::path::Path;

/// `font export` of `.bft` files: the files written, then `font\t<name>`,
/// `characters\t<n>`, `codes\t<n>` (the codes in the sidecar) and `pages\t<n>`; with
/// `--pages`, the pages alone and `pages\t<n>`.
pub(super) fn run_export(args: &ExportArgs, out: &mut impl Write) -> Result<(), Failure> {
    let loaded = args
        .inputs
        .iter()
        .map(|path| {
            let name = path
                .file_stem()
                .map_or_default(|stem| stem.to_string_lossy().into_owned());
            Ok((name, read(path)?, path.as_path()))
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    export_loaded(args, &loaded, out)
}

pub(super) fn export_loaded(
    args: &ExportArgs,
    loaded: &[(String, Vec<u8>, &Path)],
    out: &mut impl Write,
) -> Result<(), Failure> {
    let names: Vec<String> = loaded.iter().map(|(name, _, _)| name.clone()).collect();
    let indices = match (args.file, names.as_slice()) {
        (Some(_), [_, _]) => {
            return Err(Failure::Refused(
                "font export: --file names one file's place, and two files are given".to_owned(),
            ));
        }
        (Some(index), _) => vec![index],
        (None, names) => names
            .iter()
            .zip(loaded)
            .map(|(name, (_, _, path))| {
                file_index(name).ok_or_else(|| {
                    Failure::Refused(format!(
                        "{}: not fontjpn00 or fontjpn01: name its place with --file 0 or 1",
                        path.display()
                    ))
                })
            })
            .collect::<Result<_, _>>()?,
    };
    let fonts = loaded
        .iter()
        .map(|(_, bytes, path)| {
            BrowserFont::read(bytes, args.layout)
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
    let first = loaded.first().map_or(Path::new(""), |(_, _, p)| p);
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
        let counts = counts(&exported).map_err(refused(first))?;
        writeln!(out, "font\t{name}")?;
        writeln!(out, "characters\t{}", counts.characters)?;
        writeln!(out, "codes\t{}", counts.codes)?;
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
        let path = pngs.join(plain(name).map_err(ddon_export::font::FontError::File)?);
        std::fs::read(&path).map_err(|error| {
            ddon_export::font::FontError::File(format!("{}: not read: {error}", path.display()))
        })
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
