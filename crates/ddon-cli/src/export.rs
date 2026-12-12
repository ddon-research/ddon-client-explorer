//! `export <in…> --to json|yaml --out <dir> [--layout pc|ps4]` writes each file of a class the
//! schema reads as a document ([`crate::document`]); `import <in…> --out <dir> [--layout
//! pc|ps4]` writes each document's file back, byte for byte, in the document's layout or the
//! one named; `check <in…> [--layout pc|ps4]` reads each document and writes its file in
//! memory only, so a document's mistakes show before any write. An input folder is walked for the files each command takes, which keep their
//! path under `<out>`; two inputs whose outputs would be the same file are both refused.
//!
//! `export --enrich <client folder> [--translation <csv>]` also names each document's stage
//! numbers, its quest, item, NPC, enemy, job, area, spot and land ids and its message indices
//! from that folder's files, and its enum values by their enumerators
//! ([`ddon_client::enrich`]), and each `cResPath`'s resource by the path of the entry of that
//! folder's archives that has its id, and reports how many it named and each value no file, enum
//! or archive names. A document whose message file is named after its own file is named only
//! when its file is in that folder. Each name is a field beside the value it names, in the same
//! record (`category: 1, category_name: "CATEGORY_USE_ITEM"`), each `null` field is left out and
//! `enriched: true` marks the document: it is for reading, and `import` and `check` refuse it.

use crate::Failure;
use crate::document::{self, ClientEnricher, ClientReader, TextForm, Views};
use crate::inputs::{self, Converted, Job, Naming, Summary, with_suffix};
use crate::text_form::form_of;
use clap::Args;
use ddon_client::catalog::{self, ClassInfo};
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::document::Placement;
use ddon_client::dti;
use ddon_client::enrich::{Enricher, NameKind, ResourceFile, Resources, Translation, Unnamed};
use ddon_client::shader::Shader;
use ddon_client::{BuildNumber, ClientBuild, Layout, Platform};
use ddon_client_fs::{ArchiveIndex, ClientFolder, FsSource, entry_file};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

/// The arguments of `export`.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// Files of a class the schema reads, or folders to walk for them.
    #[arg(required = true)]
    inputs: Vec<PathBuf>,
    /// The document's text.
    #[arg(long, value_parser = crate::text_form::parser())]
    to: TextForm,
    /// Where the documents go: `<file>.json` or `<file>.yaml`, and a texture's pixels in
    /// `<file>.pixels` beside it.
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// The layout the files are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
    /// An effect file (`.mfx`, in the files' layout) that names each rMaterial's states in its
    /// document beside its values.
    #[arg(long)]
    effect: Option<PathBuf>,
    /// A client folder (its `rom`) whose tables and message files name each document's stage
    /// numbers, its quest, item, NPC, enemy, job, area, spot and land ids and its message
    /// indices, with its enum values' enumerators and the resources its `cResPath`s name in the
    /// folder's archives, each beside its value; the document is for reading, and does not
    /// import.
    #[arg(long, visible_alias = "client")]
    enrich: Option<PathBuf>,
    /// A translation's CSV whose Japanese and English text go beside each name.
    #[arg(long, requires = "enrich")]
    translation: Option<PathBuf>,
    /// With `--enrich`, bypass the shared index cache.
    #[arg(long, requires = "enrich")]
    no_cache: bool,
    /// With `--enrich`, walk the folder to refresh the shared index cache with added archives.
    #[arg(long, requires = "enrich")]
    rescan: bool,
    /// With `--enrich`, the input folders' place in the client folder (`stage/st0100`, `/`
    /// separators), for inputs outside it such as an extracted archive's folder: each file's
    /// place is this place joined with its path under its input, so a document whose message
    /// file is named after its own file is named.
    #[arg(long, requires = "enrich")]
    place: Option<String>,
}

/// The arguments of `import`.
#[derive(Args, Debug)]
pub(crate) struct ImportArgs {
    /// `.json`, `.yaml` or `.yml` documents, or folders to walk for them.
    #[arg(required = true)]
    inputs: Vec<PathBuf>,
    /// Where the files go, each named as its document without the document's extension.
    #[arg(short = 'o', long)]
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
    wanted: |path| form_of(path).is_some(),
    output: |relative| relative.with_extension(""),
};

/// `check`'s files: each document, named as itself, since nothing is written.
const CHECKED: Naming = Naming {
    wanted: |path| form_of(path).is_some(),
    output: Path::to_path_buf,
};

pub(crate) fn export(
    args: &ExportArgs,
    given: Option<BuildNumber>,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let build = export_build(args, given)?;
    let plan = inputs::plan(&args.inputs, &args.out, &EXPORTED).map_err(Failure::Input)?;
    let shader = match &args.effect {
        Some(path) => Some(read_effect(path, args.layout)?),
        None => None,
    };
    let enricher = match &args.enrich {
        Some(folder) => Some(enricher(
            folder,
            args.translation.as_deref(),
            args.to,
            build,
            crate::index::CacheMode::from_flags(args.no_cache, args.rescan),
        )?),
        None => None,
    };
    let views = Views {
        effect: shader.as_ref().and_then(Shader::effect),
        enricher: enricher.as_ref(),
        file: None,
    };
    let exported: Vec<(PathBuf, Result<Enriched, String>)> = plan
        .jobs
        .par_iter()
        .map(|job| (job.input.clone(), export_one(job, args, build, &views)))
        .collect();
    if enricher.is_some() {
        print_enriched(&first_input(&args.inputs), &exported, out)?;
    }
    let results = exported
        .into_iter()
        .map(|(input, result)| (input, result.map(|enriched| enriched.class)))
        .collect();
    Summary::of(plan.refused, results).print("class", "exported", out)
}

/// The client build the exported files are of: in `--layout`'s platform, its number the
/// `--enrich` folder's `dlinfo/versionlist` records or else `--client-build`'s; refused where
/// the two disagree.
fn export_build(args: &ExportArgs, given: Option<BuildNumber>) -> Result<ClientBuild, Failure> {
    let recorded = match &args.enrich {
        Some(folder) => {
            let folder = ClientFolder::resolve(Some(folder.clone().into_os_string()), Path::is_dir);
            crate::folder_build(&folder, given, |path| std::fs::read(path))?
        }
        None => None,
    };
    Ok(ClientBuild {
        platform: Platform::of(args.layout),
        number: recorded.and_then(|build| build.number).or(given),
    })
}

/// An exported file's class, and what enrichment named in it.
struct Enriched {
    class: &'static str,
    named: usize,
    unnamed: Vec<Unnamed>,
}

/// The enricher reading `folder`'s files, with the translation at `translation`.
fn enricher(
    folder: &Path,
    translation: Option<&Path>,
    form: TextForm,
    build: ClientBuild,
    cache_mode: crate::index::CacheMode,
) -> Result<ClientEnricher, Failure> {
    let translation = match translation {
        Some(path) => {
            let refused = |error: String| Failure::Refused(format!("{}: {error}", path.display()));
            let bytes = std::fs::read(path).map_err(|error| refused(error.to_string()))?;
            Some(Translation::read(&bytes).map_err(|error| refused(error.to_string()))?)
        }
        None => None,
    };
    let resources = resources(folder, form, build, cache_mode);
    let folder = folder.to_path_buf();
    let read: ClientReader = Box::new(move |path| std::fs::read(folder.join(path)).ok());
    Ok(Enricher::new(read, translation)
        .with_resources(resources)
        .with_placement(Placement::Inline))
}

/// The resources of `folder`'s archives by resource key, through the index of every archive
/// under it, built when a document first names one: the first holder in sorted archive order,
/// and its document in `form` beside the entry's file in the archive's folder.
fn resources(
    folder: &Path,
    form: TextForm,
    build: ClientBuild,
    cache_mode: crate::index::CacheMode,
) -> Resources {
    let folder = folder.to_path_buf();
    let index: OnceLock<Option<ArchiveIndex>> = OnceLock::new();
    Box::new(move |id| {
        let index = index
            .get_or_init(|| archive_index(&folder, build, cache_mode))
            .as_ref()?;
        let holder = index.holders_of_key(id).first()?;
        let path = holder.info.path_text();
        let file = entry_file(&path, &dti::extension_of(holder.info.type_id)).ok()?;
        let document = Path::new(index.archive_of(holder))
            .with_extension("")
            .join(file);
        Some(ResourceFile {
            path,
            document: slashed(&with_suffix(&document, form.extension()))?,
        })
    })
}

/// The index of every archive under `folder`; `None` when the folder does not list.
fn archive_index(
    folder: &Path,
    build: ClientBuild,
    cache_mode: crate::index::CacheMode,
) -> Option<ArchiveIndex> {
    let source = FsSource::archives(folder);
    let cipher = Cipher::pc().ok()?;
    crate::index::cached_index(
        &source,
        folder,
        crate::index::CacheKind::Archives,
        cache_mode,
        &cipher,
        build,
    )
    .ok()
}

/// `path`'s place in `folder`, with `/` separators; none for a path outside it.
fn place_in(folder: &Path, path: &Path) -> Option<String> {
    let relative = match path.strip_prefix(folder) {
        Ok(relative) => relative.to_path_buf(),
        Err(_) => std::fs::canonicalize(path)
            .ok()?
            .strip_prefix(std::fs::canonicalize(folder).ok()?)
            .ok()?
            .to_path_buf(),
    };
    slashed(&relative)
}

/// `job`'s place in the client folder when its input folder's place is `place`: `place` joined
/// with the job's path under `out`, which is its path under its input folder; none for an empty
/// place's empty join or a path that is not UTF-8.
fn placed(place: &str, out: &Path, job: &Job) -> Option<String> {
    let relative = slashed(job.output.strip_prefix(out).ok()?)?;
    let place = place.replace('\\', "/");
    let place = place.trim_matches('/');
    Some(if place.is_empty() {
        relative
    } else {
        format!("{place}/{relative}")
    })
}

/// The relative `path` with `/` separators; none for a part that is not a name in UTF-8.
fn slashed(path: &Path) -> Option<String> {
    let parts: Option<Vec<&str>> = path
        .components()
        .map(|part| match part {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect();
    Some(parts?.join("/"))
}

/// The first input, from which each file's place is shown.
fn first_input(inputs: &[PathBuf]) -> PathBuf {
    inputs.first().cloned().unwrap_or_default()
}

/// Writes `enriched\t<count>`, the values named, then one `unnamed\t<kind>\t<value>\t<count>\t<file>\t<place>`
/// line per value of a kind no file names, with its first file and place.
fn print_enriched(
    base: &Path,
    exported: &[(PathBuf, Result<Enriched, String>)],
    out: &mut impl Write,
) -> Result<(), Failure> {
    let mut named = 0;
    let mut unnamed: BTreeMap<(NameKind, i128), (usize, &Path, &str)> = BTreeMap::new();
    for (input, result) in exported {
        let Ok(enriched) = result else { continue };
        named += enriched.named;
        for value in &enriched.unnamed {
            let entry = unnamed.entry((value.kind, value.value)).or_insert((
                0,
                input.as_path(),
                value.path.as_str(),
            ));
            entry.0 += 1;
        }
    }
    writeln!(out, "enriched\t{named}")?;
    for ((kind, value), (count, input, place)) in unnamed {
        let shown = input.strip_prefix(base).unwrap_or(input);
        writeln!(
            out,
            "unnamed\t{}\t{value}\t{count}\t{}\t{place}",
            kind.name(),
            shown.display()
        )?;
    }
    Ok(())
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
            let checked = read_document(&job.input, args.layout).and_then(|imported| {
                let findings = document_findings(&imported)?;
                if findings.is_empty() {
                    Ok(imported.class)
                } else {
                    Err(findings.join("; "))
                }
            });
            (job.input.clone(), checked)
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

fn export_one(
    job: &Job,
    args: &ExportArgs,
    build: ClientBuild,
    views: &Views<'_>,
) -> Result<Enriched, String> {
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
    let file = args.enrich.as_deref().and_then(|folder| {
        place_in(folder, &job.input).or_else(|| placed(args.place.as_deref()?, &args.out, job))
    });
    let views = Views {
        file: file.as_deref(),
        ..*views
    };
    let exported = document::export_viewed(format, &bytes, build, args.to, pixels_name, &views)
        .map_err(|error| error.to_string())?;
    let document = with_suffix(&job.output, args.to.extension());
    let mut files = vec![(document, exported.document)];
    files.extend(exported.pixels.map(|bytes| (pixels, bytes)));
    for (path, bytes) in files {
        inputs::write(&path, &bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(Enriched {
        class: format.class,
        named: exported.named,
        unnamed: exported.unnamed,
    })
}

fn import_one(job: &Job, layout: Option<Layout>) -> Converted {
    let imported = read_document(&job.input, layout)?;
    inputs::write(&job.output, &imported.bytes)
        .map_err(|error| format!("{}: {error}", job.output.display()))?;
    Ok(imported.class)
}

/// What the file an imported document holds has that its load would not take as written
/// ([`ClassInfo::findings`]).
pub(crate) fn document_findings(imported: &document::Imported) -> Result<Vec<String>, String> {
    catalog::by_class(imported.class).map_or(Ok(Vec::new()), |class| {
        class
            .findings(&imported.bytes, imported.layout)
            .map_err(|error| error.to_string())
    })
}

/// The file the document at `path` holds, written in memory in `layout` or the document's.
pub(crate) fn read_document(
    path: &Path,
    layout: Option<Layout>,
) -> Result<document::Imported, String> {
    let form = form_of(path)
        .ok_or_else(|| "a document is a `.json`, `.yaml` or `.yml` file".to_owned())?;
    let bytes = std::fs::read(path).map_err(|error| format!("not read: {error}"))?;
    let folder = path.parent().unwrap_or(Path::new(""));
    let pixels = |name: &str| std::fs::read(folder.join(name));
    document::import(&bytes, form, layout, pixels).map_err(|error| error.to_string())
}
