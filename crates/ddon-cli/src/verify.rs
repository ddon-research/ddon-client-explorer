//! `verify <rom>`: reads every loose file of a class the schema knows, writes it back and
//! compares the bytes, and reports per class, the way the format census does: the files, how
//! many were read, how many round-tripped byte for byte, and the first that did not.

use ddon_schema::Layout;
use ddon_schema::catalog::Format;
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

/// What happened to one file.
enum Outcome {
    Identical,
    Differs(usize),
    Refused(String),
}

/// The report over `rom` in `layout`: one line per class the schema knows, by class name.
pub fn verify(rom: &Path, layout: Layout, files: &Files) -> io::Result<Vec<ClassReport>> {
    let mut reports: BTreeMap<&str, ClassReport> = Format::all()
        .map(|format| {
            let report = ClassReport {
                class: format.class(),
                family: format.family(),
                files: 0,
                read: 0,
                round_tripped: 0,
                first_failure: None,
            };
            (format.class(), report)
        })
        .collect();
    let mut paths = (files.walk)(rom)?;
    paths.sort();
    for path in paths {
        let extension = path.extension().and_then(|extension| extension.to_str());
        let Some(format) = extension.and_then(Format::by_extension) else {
            continue;
        };
        let outcome = match (files.read)(&path) {
            Ok(bytes) => check(format, &bytes, layout),
            Err(error) => Outcome::Refused(format!("not read: {error}")),
        };
        let Some(report) = reports.get_mut(format.class()) else {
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
    Ok(reports.into_values().collect())
}

fn check(format: Format, bytes: &[u8], layout: Layout) -> Outcome {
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

/// Writes the report: a header, one tab-separated line per class, and the totals.
pub fn print(reports: &[ClassReport], out: &mut impl Write) -> io::Result<()> {
    writeln!(out, "class\tformat\tfiles\tread\tround trip\tfirst failure")?;
    for report in reports {
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}",
            report.class,
            report.family,
            report.files,
            report.read,
            report.round_tripped,
            report.first_failure.as_deref().unwrap_or("-"),
        )?;
    }
    let sum = |count: fn(&ClassReport) -> usize| reports.iter().map(count).sum::<usize>();
    writeln!(
        out,
        "total\t-\t{}\t{}\t{}\t-",
        sum(|report| report.files),
        sum(|report| report.read),
        sum(|report| report.round_tripped),
    )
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
