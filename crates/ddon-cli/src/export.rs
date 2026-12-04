//! `export <in…> --to json|yaml --out <dir> [--layout pc|ps4]` writes each file of a class the
//! schema reads as a document ([`crate::document`]); `import <in…> --out <dir> [--layout
//! pc|ps4]` writes each document's file back, byte for byte, in the document's layout or the
//! one named; `check <in…> [--layout pc|ps4]` reads each document and writes its file in
//! memory only, so a document's mistakes show before any write. An input folder is walked for the files each command takes, which keep their
//! path under `<out>`; two inputs whose outputs would be the same file are both refused.

use crate::Failure;
use crate::document::{self, TextForm};
use crate::inputs::{self, Converted, Job, Naming, Summary, with_suffix};
use clap::Args;
use ddon_client::Layout;
use ddon_client::catalog::{self, ClassInfo};
use ddon_client::core::Resource;
use ddon_client::shader::{Effect, Shader};
use rayon::prelude::*;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The arguments of `export`.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// Files of a class the schema reads, or folders to walk for them.
    #[arg(required = true)]
    inputs: Vec<PathBuf>,
    /// The document's text.
    #[arg(long)]
    to: TextForm,
    /// Where the documents go: `<file>.json` or `<file>.yaml`, and a texture's pixels in
    /// `<file>.pixels` beside it.
    #[arg(long)]
    out: PathBuf,
    /// The layout the files are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
    /// An effect file (`.mfx`, in the files' layout) that names each rMaterial's states in its
    /// document beside its values.
    #[arg(long)]
    effect: Option<PathBuf>,
}

/// The arguments of `import`.
#[derive(Args, Debug)]
pub(crate) struct ImportArgs {
    /// `.json`, `.yaml` or `.yml` documents, or folders to walk for them.
    #[arg(required = true)]
    inputs: Vec<PathBuf>,
    /// Where the files go, each named as its document without the document's extension.
    #[arg(long)]
    out: PathBuf,
    /// The layout to write; without it, the one each document names.
    #[arg(long)]
    layout: Option<Layout>,
}

/// The arguments of `check`.
#[derive(Args, Debug)]
pub(crate) struct CheckArgs {
    /// `.json`, `.yaml` or `.yml` documents, or folders to walk for them.
    #[arg(required = true)]
    inputs: Vec<PathBuf>,
    /// The layout to check the file's writing in; without it, the one each document names.
    #[arg(long)]
    layout: Option<Layout>,
}

/// The extension of the sidecar holding a texture's pixels.
const PIXELS_EXTENSION: &str = "pixels";

/// `export`'s files: each of a class the schema reads, its document named after it in full.
const EXPORTED: Naming = Naming {
    wanted: |path| format_of(path).is_some(),
    output: Path::to_path_buf,
};

/// `import`'s files: each document, its file named without the document's extension.
const IMPORTED: Naming = Naming {
    wanted: |path| TextForm::of(path).is_some(),
    output: |relative| relative.with_extension(""),
};

/// `check`'s files: each document, named as itself, since nothing is written.
const CHECKED: Naming = Naming {
    wanted: |path| TextForm::of(path).is_some(),
    output: Path::to_path_buf,
};

pub(crate) fn export(args: &ExportArgs, out: &mut impl Write) -> Result<(), Failure> {
    let plan = inputs::plan(&args.inputs, &args.out, &EXPORTED).map_err(Failure::Input)?;
    let shader = match &args.effect {
        Some(path) => Some(read_effect(path, args.layout)?),
        None => None,
    };
    let effect = shader.as_ref().and_then(Shader::effect);
    let results: Vec<(PathBuf, Converted)> = plan
        .jobs
        .par_iter()
        .map(|job| (job.input.clone(), export_one(job, args, effect)))
        .collect();
    Summary::of(plan.refused, results).print("class", "exported", out)
}

pub(crate) fn import(args: &ImportArgs, out: &mut impl Write) -> Result<(), Failure> {
    let plan = inputs::plan(&args.inputs, &args.out, &IMPORTED).map_err(Failure::Input)?;
    let results: Vec<(PathBuf, Converted)> = plan
        .jobs
        .par_iter()
        .map(|job| (job.input.clone(), import_one(job, args.layout)))
        .collect();
    Summary::of(plan.refused, results).print("class", "imported", out)
}

pub(crate) fn check(args: &CheckArgs, out: &mut impl Write) -> Result<(), Failure> {
    let plan = inputs::plan(&args.inputs, Path::new(""), &CHECKED).map_err(Failure::Input)?;
    let results: Vec<(PathBuf, Converted)> = plan
        .jobs
        .par_iter()
        .map(|job| {
            let imported = read_document(&job.input, args.layout);
            (job.input.clone(), imported.map(|imported| imported.class))
        })
        .collect();
    Summary::of(plan.refused, results).print_total("checked", out)
}

/// The class whose files have `path`'s extension: as the file spells it, else the class whose
/// extension it is in another case (a few classes' extensions have a capital, `oIp`).
fn format_of(path: &Path) -> Option<&'static ClassInfo> {
    let extension = path.extension()?.to_str()?;
    catalog::by_file_extension(extension).or_else(|| {
        let mut classes = catalog::all().iter();
        classes.find(|info| info.extension.eq_ignore_ascii_case(extension))
    })
}

/// The effect file at `path`, read in `layout`.
fn read_effect(path: &Path, layout: Layout) -> Result<Shader, Failure> {
    let refused = |error: String| Failure::Refused(format!("{}: {error}", path.display()));
    let bytes = std::fs::read(path).map_err(|error| refused(error.to_string()))?;
    Shader::read(&bytes, layout).map_err(|error| refused(error.to_string()))
}

fn export_one(job: &Job, args: &ExportArgs, effect: Option<&Effect>) -> Converted {
    let extension = job.input.extension().map(|text| text.to_string_lossy());
    let format = format_of(&job.input).ok_or_else(|| match extension {
        Some(extension) => format!("no class the schema reads has `.{extension}` files"),
        None => "a file with no extension is no class's".to_owned(),
    })?;
    let bytes = std::fs::read(&job.input).map_err(|error| format!("not read: {error}"))?;
    let pixels = with_suffix(&job.output, PIXELS_EXTENSION);
    let pixels_name = pixels
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("{} is not a UTF-8 name", pixels.display()))?;
    let exported =
        document::export_named(format, &bytes, args.layout, args.to, pixels_name, effect)
            .map_err(|error| error.to_string())?;
    let document = with_suffix(&job.output, args.to.extension());
    let mut files = vec![(document, exported.document)];
    files.extend(exported.pixels.map(|bytes| (pixels, bytes)));
    for (path, bytes) in files {
        inputs::write(&path, &bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(format.class)
}

fn import_one(job: &Job, layout: Option<Layout>) -> Converted {
    let imported = read_document(&job.input, layout)?;
    inputs::write(&job.output, &imported.bytes)
        .map_err(|error| format!("{}: {error}", job.output.display()))?;
    Ok(imported.class)
}

/// The file the document at `path` holds, written in memory in `layout` or the document's.
pub(crate) fn read_document(
    path: &Path,
    layout: Option<Layout>,
) -> Result<document::Imported, String> {
    let form = TextForm::of(path)
        .ok_or_else(|| "a document is a `.json`, `.yaml` or `.yml` file".to_owned())?;
    let bytes = std::fs::read(path).map_err(|error| format!("not read: {error}"))?;
    let folder = path.parent().unwrap_or(Path::new(""));
    let pixels = |name: &str| std::fs::read(folder.join(name));
    document::import(&bytes, form, layout, pixels).map_err(|error| error.to_string())
}
