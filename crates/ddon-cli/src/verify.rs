//! `verify <rom>`: reads every loose file of a class the schema knows and every archive, writes
//! each back and compares the bytes, and reports per class and per archive format, the way the
//! format census does: the files, how many were read, how many round-tripped byte for byte, and
//! the first that did not. The archives' entries follow: how many inflate to their `orgsize`,
//! and with `--recompress` how many a level-6 rewrite reproduces.

use crate::Failure;
use ddon_client::Layout;
use ddon_client::catalog::{self, ClassInfo};
use ddon_client::container::{Cipher, Recompression};
use ddon_client_fs::{ARCHIVE_EXTENSION, ArchiveReport, verify_archives};
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The file system `verify` reads, passed in so a test gives it files of its own.
pub struct Files {
    /// Every file under a folder, at any depth.
    pub walk: fn(&Path) -> io::Result<Vec<PathBuf>>,
    /// A file's bytes.
    pub read: fn(&Path) -> io::Result<Vec<u8>>,
}

/// One class's line of the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassReport {
    pub class: &'static str,
    pub family: &'static str,
    /// The files with the class's extension.
    pub files: usize,
    /// Those the reader accepted.
    pub read: usize,
    /// Those whose written bytes are the file's.
    pub round_tripped: usize,
    /// The first file that failed, in path order, and why.
    pub first_failure: Option<String>,
}

/// The whole report: the schema's classes and the archives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// One line per class the schema knows, by class name.
    pub classes: Vec<ClassReport>,
    /// The archives, by format.
    pub archives: ArchiveReport,
}

impl Report {
    /// The files that did not round-trip and the archives' findings: what makes `verify`
    /// exit 1. An entry that only keeps its stored stream is not one.
    pub fn failures(&self) -> usize {
        let classes = self.classes.iter();
        let files: usize = classes.map(|class| class.files - class.round_tripped).sum();
        files + self.archives.findings.len()
    }
}

/// What happened to one file.
enum Outcome {
    Identical,
    Differs(usize),
    Refused(String),
}

/// The class report over `rom` in `layout`: one line per class the schema knows, by class name.
pub fn verify(rom: &Path, layout: Layout, files: &Files) -> io::Result<Vec<ClassReport>> {
    let paths = (files.walk)(rom)?;
    Ok(classes(rom, paths, layout, files))
}

/// The whole report over `rom`, its folder walked once: the classes in `layout`, and every
/// archive (the archives have one layout, the PC client's).
pub fn report(
    rom: &Path,
    layout: Layout,
    recompression: Recompression,
    files: &Files,
) -> Result<Report, Failure> {
    let paths = (files.walk)(rom).map_err(Failure::Input)?;
    let mut archives: Vec<PathBuf> = paths
        .iter()
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case(ARCHIVE_EXTENSION))
        })
        .map(|path| path.strip_prefix(rom).unwrap_or(path).to_path_buf())
        .collect();
    archives.sort();
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    let read = |archive: &Path| (files.read)(&rom.join(archive));
    Ok(Report {
        classes: classes(rom, paths, layout, files),
        archives: verify_archives(&archives, read, &cipher, recompression),
    })
}

fn classes(rom: &Path, mut paths: Vec<PathBuf>, layout: Layout, files: &Files) -> Vec<ClassReport> {
    let mut reports: BTreeMap<&str, ClassReport> = catalog::all()
        .iter()
        .map(|format| {
            let report = ClassReport {
                class: format.class,
                family: format.family.name(),
                files: 0,
                read: 0,
                round_tripped: 0,
                first_failure: None,
            };
            (format.class, report)
        })
        .collect();
    paths.sort();
    for path in paths {
        let extension = path.extension().and_then(|extension| extension.to_str());
        let Some(format) = extension.and_then(catalog::by_extension) else {
            continue;
        };
        let outcome = match (files.read)(&path) {
            Ok(bytes) => check(format, &bytes, layout),
            Err(error) => Outcome::Refused(format!("not read: {error}")),
        };
        let Some(report) = reports.get_mut(format.class) else {
            continue;
        };
        report.files += 1;
        let failure = match outcome {
            Outcome::Identical => {
                report.read += 1;
                report.round_tripped += 1;
                None
            }
            Outcome::Differs(at) => {
                report.read += 1;
                Some(format!("first differing byte 0x{at:x}"))
            }
            Outcome::Refused(why) => Some(why),
        };
        if let Some(why) = failure.filter(|_| report.first_failure.is_none()) {
            let shown = path.strip_prefix(rom).unwrap_or(&path).display();
            report.first_failure = Some(format!("{shown}: {why}"));
        }
    }
    reports.into_values().collect()
}

fn check(format: &ClassInfo, bytes: &[u8], layout: Layout) -> Outcome {
    match format.round_trip(bytes, layout) {
        Ok(written) if written == bytes => Outcome::Identical,
        Ok(written) => {
            let mut pairs = written.iter().zip(bytes);
            let at = pairs.position(|(a, b)| a != b);
            Outcome::Differs(at.unwrap_or(written.len().min(bytes.len())))
        }
        Err(error) => Outcome::Refused(error.to_string()),
    }
}

/// The class `rArchive` loads every archive format with.
const ARCHIVE_CLASS: &str = "rArchive";

/// Writes the report: a header, one tab-separated line per class and per archive format, the
/// totals; then the archives' entries per format, each finding, and each entry that keeps its
/// stored stream.
pub fn print(report: &Report, out: &mut impl Write) -> io::Result<()> {
    let mut rows: Vec<ClassReport> = report.classes.clone();
    for (kind, tally) in &report.archives.kinds {
        rows.push(ClassReport {
            class: ARCHIVE_CLASS,
            family: kind.map_or("unknown", |kind| kind.name()),
            files: tally.files,
            read: tally.files - tally.refused,
            round_tripped: tally.identical,
            first_failure: tally.first_failure.clone(),
        });
    }
    writeln!(out, "class\tformat\tfiles\tread\tround trip\tfirst failure")?;
    for row in &rows {
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}",
            row.class,
            row.family,
            row.files,
            row.read,
            row.round_tripped,
            row.first_failure.as_deref().unwrap_or("-"),
        )?;
    }
    let sum = |count: fn(&ClassReport) -> usize| rows.iter().map(count).sum::<usize>();
    writeln!(
        out,
        "total\t-\t{}\t{}\t{}\t-",
        sum(|row| row.files),
        sum(|row| row.read),
        sum(|row| row.round_tripped),
    )?;
    print_archives(&report.archives, out)
}

fn print_archives(report: &ArchiveReport, out: &mut impl Write) -> io::Result<()> {
    if report.kinds.is_empty() {
        return Ok(());
    }
    writeln!(out, "archive format\tentries\tinflated\treproduced")?;
    for (kind, tally) in &report.kinds {
        let reproduced = tally
            .reproduced
            .map_or_else(|| "-".to_owned(), |count| count.to_string());
        writeln!(
            out,
            "{}\t{}\t{}\t{reproduced}",
            kind.map_or("unknown", |kind| kind.name()),
            tally.entries,
            tally.inflated,
        )?;
    }
    for finding in &report.findings {
        writeln!(
            out,
            "finding\t{}\t{}",
            finding.archive.display(),
            finding.what
        )?;
    }
    for kept in &report.kept_streams {
        writeln!(out, "kept\t{}\t{}", kept.archive.display(), kept.what)?;
    }
    Ok(())
}

/// The real file system's walk: every file under `root`, at any depth.
pub fn walk(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in walkdir::WalkDir::new(root) {
        let entry = entry.map_err(io::Error::other)?;
        if entry.file_type().is_file() {
            files.push(entry.into_path());
        }
    }
    Ok(files)
}
