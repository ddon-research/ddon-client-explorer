//! `cargo xtask site [--write] [--data-docs <dir>]`: the documentation site's sources under
//! `docs/` checked before Zensical builds them (`tools/docs/check.sh` runs both):
//!
//! - [`drawio`]: each draw.io diagram beside its SVG export, fresh, well formed, in the
//!   palette of `docs/stylesheets/ddon-palette.css`, light, and embedded by a page;
//! - [`internals`]: no page names a work item, a plan, a ruling path or a date;
//! - [`glossary`]: the hover abbreviations (`docs/includes/abbreviations.md`) are what the
//!   glossary's rows give; `--write` writes them;
//! - [`links`]: each link into the client data site names a page its docs folder holds
//!   (`--data-docs`, ddon-data-s2's `docs`); without the folder the step is `unavailable`.
//!
//! The site's own links and anchors are Zensical's strict build's to check.

pub mod drawio;
pub mod glossary;
pub mod internals;
pub mod links;

use crate::generated::{self, Mode, Target};
use anyhow::{Context as _, Result, bail};
use std::path::{Path, PathBuf};

/// The site's sources under the workspace root.
pub const DOCS: &str = "docs";
/// The glossary, under the workspace root.
pub const GLOSSARY: &str = "docs/reference/glossary.md";
/// The hover abbreviations the glossary gives, under the workspace root.
pub const ABBREVIATIONS: &str = "docs/includes/abbreviations.md";

/// One source file of the site: its path under the workspace root, `/`-separated, and its
/// bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// The path under the workspace root.
    pub path: String,
    /// The file's bytes.
    pub bytes: Vec<u8>,
}

/// What `site` found: a line per passing step, and every finding.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// A line per step that ran or was unavailable.
    pub lines: Vec<String>,
    /// Each finding, naming its file.
    pub findings: Vec<String>,
}

/// Every file under `root/docs`, sorted by path; the built site and caches are elsewhere.
///
/// # Errors
///
/// A file that cannot be read.
pub fn sources(root: &Path) -> Result<Vec<Source>> {
    let mut found = Vec::new();
    for entry in walkdir::WalkDir::new(root.join(DOCS)).sort_by_file_name() {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry
            .path()
            .strip_prefix(root)?
            .to_string_lossy()
            .replace('\\', "/");
        let bytes = std::fs::read(entry.path())
            .with_context(|| format!("read {}", entry.path().display()))?;
        found.push(Source { path, bytes });
    }
    Ok(found)
}

/// Whether `path` ends in `.extension`, in either case.
fn has_extension(path: &str, extension: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|found| found.eq_ignore_ascii_case(extension))
}

/// The checks over `sources`, with the data site's pages under `data_docs` when given.
#[must_use]
pub fn check(sources: &[Source], data_docs: Option<&[String]>) -> Report {
    let mut report = Report::default();
    let text = |source: &Source| String::from_utf8_lossy(&source.bytes).into_owned();
    let pages: Vec<(String, String)> = sources
        .iter()
        .filter(|source| has_extension(&source.path, "md"))
        .map(|source| (source.path.clone(), text(source)))
        .collect();

    match drawio::check(sources, &pages) {
        Ok(count) => report.lines.push(format!(
            "site: draw.io: {count} diagrams paired, fresh, in the palette and embedded"
        )),
        Err(found) => report.findings.extend(found),
    }

    let before = report.findings.len();
    for source in sources
        .iter()
        .filter(|source| has_extension(&source.path, "md") || has_extension(&source.path, "drawio"))
    {
        report
            .findings
            .extend(internals::findings(&source.path, &text(source)));
    }
    if report.findings.len() == before {
        report
            .lines
            .push("site: internals: no page names a work item, a plan or a date".to_owned());
    }

    match data_docs {
        None => report.lines.push(
            "site: data links: unavailable (no --data-docs folder; the client data site's pages \
             are not checked)"
                .to_owned(),
        ),
        Some(known) => {
            let found = links::findings(&pages, known);
            if found.is_empty() {
                report.lines.push(format!(
                    "site: data links: {} links into the client data site, each to a page it holds",
                    links::count(&pages)
                ));
            }
            report.findings.extend(found);
        }
    }
    report
}

/// The pages of the client data site's `docs` folder, as [`links::findings`] takes them: each
/// `.md` file's path under it, `/`-separated.
///
/// # Errors
///
/// A folder that cannot be walked.
pub fn data_pages(data_docs: &Path) -> Result<Vec<String>> {
    if !data_docs.is_dir() {
        bail!("no client data docs folder at {}", data_docs.display());
    }
    let mut pages = Vec::new();
    for entry in walkdir::WalkDir::new(data_docs) {
        let entry = entry?;
        if entry.file_type().is_file() && entry.path().extension().is_some_and(|e| e == "md") {
            pages.push(
                entry
                    .path()
                    .strip_prefix(data_docs)?
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
        }
    }
    pages.sort();
    Ok(pages)
}

/// The diagrams under `root` whose export is absent or stamped for another source, by name.
///
/// # Errors
///
/// A file that cannot be read.
pub fn stale_diagrams(root: &Path) -> Result<Vec<String>> {
    let dir = root.join(drawio::DIAGRAMS);
    let mut stale = Vec::new();
    if !dir.is_dir() {
        return Ok(stale);
    }
    for entry in std::fs::read_dir(&dir)? {
        let path = entry?.path();
        if path.extension().is_none_or(|e| e != "drawio") {
            continue;
        }
        let expected = drawio::source_sha256(&std::fs::read(&path)?);
        let svg = std::fs::read_to_string(path.with_extension("svg")).unwrap_or_default();
        if !svg.contains(&format!("{}=\"{expected}\"", drawio::STAMP))
            && let Some(name) = path.file_stem()
        {
            stale.push(name.to_string_lossy().into_owned());
        }
    }
    stale.sort();
    Ok(stale)
}

/// `cargo xtask site --export <draw.io>`: each stale diagram exported by draw.io Desktop's
/// command line as an SVG whose colours follow the page's theme, then stamped with its
/// source's hash; the names exported.
///
/// # Errors
///
/// draw.io failing, or an export with no `<svg>` root.
pub fn export(root: &Path, drawio_exe: &Path) -> Result<Vec<String>> {
    let stale = stale_diagrams(root)?;
    for name in &stale {
        let source = root.join(drawio::DIAGRAMS).join(format!("{name}.drawio"));
        let svg = source.with_extension("svg");
        let status = std::process::Command::new(drawio_exe)
            .args([
                "--disable-update",
                "-x",
                "-f",
                "svg",
                "-t",
                "--theme",
                "auto",
                "--embed-svg-fonts",
                "false",
                "-o",
            ])
            .arg(&svg)
            .arg(&source)
            .status()
            .with_context(|| format!("run draw.io at {}", drawio_exe.display()))?;
        if !status.success() {
            bail!("draw.io failed on {} ({status})", source.display());
        }
        let text = std::fs::read_to_string(&svg)?;
        let Some(stamped) = drawio::stamp(&text, &drawio::source_sha256(&std::fs::read(&source)?))
        else {
            bail!("{}: draw.io's export has no <svg> root", svg.display());
        };
        std::fs::write(&svg, stamped)?;
    }
    Ok(stale)
}

/// `cargo xtask site`: the hover abbreviations written or checked, then every check; fails
/// naming each finding.
///
/// # Errors
///
/// A finding, a stale abbreviations file, or a file that cannot be read.
pub fn run(root: &Path, mode: Mode, data_docs: Option<&PathBuf>) -> Result<Vec<String>> {
    let glossary_text =
        std::fs::read_to_string(root.join(GLOSSARY)).with_context(|| format!("read {GLOSSARY}"))?;
    let abbreviations = glossary::abbreviations(&glossary_text)?;
    if let Some(parent) = root.join(ABBREVIATIONS).parent() {
        std::fs::create_dir_all(parent)?;
    }
    generated::emit(
        root,
        Target {
            path: ABBREVIATIONS,
            task: "site --write",
        },
        &abbreviations.text,
        mode,
    )?;
    let known = data_docs.map(|dir| data_pages(dir)).transpose()?;
    let mut report = check(&sources(root)?, known.as_deref());
    report.lines.insert(
        0,
        format!(
            "site: glossary: {} hover forms of {} terms",
            abbreviations.forms, abbreviations.terms
        ),
    );
    if !report.findings.is_empty() {
        bail!(
            "{} findings in the site's sources:\n{}",
            report.findings.len(),
            report.findings.join("\n")
        );
    }
    Ok(report.lines)
}
