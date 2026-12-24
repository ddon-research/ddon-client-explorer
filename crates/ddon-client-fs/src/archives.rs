//! The client folder's archives: where they are, where their entries extract to, and the
//! check of every one of them.

use crate::verify::{Entries, EntryCensus, entries};
use ddon_client::Layout;
use ddon_client::container::{
    ArcKind, ArchiveCheck, Cipher, Entry, EntryCheck, EntryFailure, RecompressScratch,
    Recompression, ResourceInfo, RoundTrip, check_container, check_entry_with,
};
use ddon_client::core::ReadContext;
use ddon_client::dti::extension_of;
use rayon::prelude::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::{Component, Path, PathBuf};

/// The extension of an archive file, compared without case.
pub const ARCHIVE_EXTENSION: &str = "arc";

/// Every `.arc` file under `root`, relative to it, sorted.
pub fn archive_paths(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    collect_archives(root, Path::new(""), &mut paths)?;
    paths.sort();
    Ok(paths)
}

fn collect_archives(dir: &Path, rel: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut subdirs = Vec::new();
    let entries = std::fs::read_dir(dir)
        .map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", dir.display())))?;
    for entry in entries {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let name = entry.file_name();
        if file_type.is_dir() {
            subdirs.push((entry.path(), rel.join(&name)));
        } else if file_type.is_file()
            && Path::new(&name)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case(ARCHIVE_EXTENSION))
        {
            out.push(rel.join(&name));
        }
    }
    if !subdirs.is_empty() {
        let nested: io::Result<Vec<Vec<PathBuf>>> = subdirs
            .par_iter()
            .map(|(sub_dir, sub_rel)| {
                let mut local = Vec::new();
                collect_archives(sub_dir, sub_rel, &mut local)?;
                Ok(local)
            })
            .collect();
        for chunk in nested? {
            out.extend(chunk);
        }
    }
    Ok(())
}

/// An entry path that names no file inside the extraction folder: absolute, with `..`, or
/// empty.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the entry path `{0}` names no file inside the output folder")]
pub struct EscapingPath(pub String);

/// Where an entry of the archive at `archive` (relative to the client folder) extracts to,
/// relative to the output folder: the archive's path without its extension, then the entry's
/// path (its `\` separators as folders) with its class's extension.
pub fn entry_path(archive: &Path, info: &ResourceInfo) -> Result<PathBuf, EscapingPath> {
    let file = entry_file(&info.path_text(), &extension_of(info.type_id))?;
    Ok(archive.with_extension("").join(file))
}

/// Where an entry whose record's path is `path` extracts to inside its archive's folder: the
/// path's `\` and `/` separators as folders, then `.extension`.
pub fn entry_file(path: &str, extension: &str) -> Result<PathBuf, EscapingPath> {
    let mut relative = relative_path(path)?;
    let mut file = relative.file_name().unwrap_or_default().to_os_string();
    file.push(".");
    file.push(extension);
    relative.set_file_name(file);
    Ok(relative)
}

/// `path`, its `\` and `/` separators as folders, as a path that stays inside the folder it
/// is joined to: relative, with no `..`, and naming a file.
pub fn relative_path(path: &str) -> Result<PathBuf, EscapingPath> {
    let mut parts = Vec::new();
    for part in path
        .split(['\\', '/'])
        .filter(|part| !part.is_empty() && *part != ".")
    {
        let mut components = Path::new(part).components();
        match (components.next(), components.next()) {
            (Some(Component::Normal(name)), None) => parts.push(name),
            _ => return Err(EscapingPath(path.to_owned())),
        }
    }
    let Some((file, folders)) = parts.split_last() else {
        return Err(EscapingPath(path.to_owned()));
    };
    let mut relative: PathBuf = folders.iter().collect();
    relative.push(file);
    Ok(relative)
}

/// One kind's counts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tally {
    /// Files of this kind.
    pub files: usize,
    /// Written back to the same bytes.
    pub identical: usize,
    /// Written back to other bytes.
    pub differs: usize,
    /// Not read, or not written.
    pub refused: usize,
    /// Entries their records list.
    pub entries: usize,
    /// Entries that inflate to their `orgsize`.
    pub inflated: usize,
    /// When measured: entries whose recompressed content is their stored bytes.
    pub reproduced: Option<usize>,
    /// The first archive of this kind, in the order checked, with a finding, and the finding.
    pub first_failure: Option<String>,
}

/// Something a check found wrong, in one archive.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    /// The archive, relative to the client folder.
    pub archive: PathBuf,
    /// What: the refusal, the difference or the entry that does not inflate.
    pub what: String,
}

/// The check of every archive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ArchiveReport {
    /// The counts by kind; `None` holds the files whose header does not read.
    pub kinds: BTreeMap<Option<ArcKind>, Tally>,
    /// What was found wrong, sorted.
    pub findings: Vec<Finding>,
    /// When measured: the entries no recompression reproduces, which keep their stored
    /// stream, sorted by archive and then in record order.
    pub kept_streams: Vec<Finding>,
}

impl ArchiveReport {
    /// Whether every archive round-tripped and every entry inflated.
    pub fn passed(&self) -> bool {
        self.findings.is_empty()
    }

    fn add(&mut self, archive: &Path, check: ArchiveCheck) {
        let tally = self.kinds.entry(check.kind).or_default();
        tally.files += 1;
        tally.entries += check.entries;
        tally.inflated += check.inflated;
        let finding = |what: String| Finding {
            archive: archive.to_path_buf(),
            what,
        };
        let mut found = Vec::new();
        match check.round_trip {
            RoundTrip::Identical => tally.identical += 1,
            RoundTrip::Differs { offset } => {
                tally.differs += 1;
                found.push(finding(format!(
                    "written back, differs at offset {offset:#x}"
                )));
            }
            RoundTrip::Refused(error) => {
                tally.refused += 1;
                found.push(finding(error.to_string()));
            }
        }
        if let Some(not_reproduced) = check.not_reproduced {
            let reproduced = check.inflated - not_reproduced.len();
            *tally.reproduced.get_or_insert(0) += reproduced;
            self.kept_streams
                .extend(not_reproduced.into_iter().map(finding));
        }
        found.extend(
            check
                .failures
                .into_iter()
                .map(|failure| finding(format!("{}: {}", failure.path, failure.error))),
        );
        if tally.first_failure.is_none() {
            tally.first_failure = found.first().map(Finding::to_string);
        }
        self.findings.extend(found);
    }

    fn add_unreadable(&mut self, archive: &Path, error: &io::Error) {
        let tally = self.kinds.entry(None).or_default();
        tally.files += 1;
        tally.refused += 1;
        let finding = Finding {
            archive: archive.to_path_buf(),
            what: format!("not read: {error}"),
        };
        if tally.first_failure.is_none() {
            tally.first_failure = Some(finding.to_string());
        }
        self.findings.push(finding);
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.archive.display(), self.what)
    }
}

thread_local! {
    static RECOMPRESS_SCRATCH: RefCell<RecompressScratch> = RefCell::new(RecompressScratch::new());
}

pub(crate) fn with_scratch<T>(f: impl FnOnce(&mut RecompressScratch) -> T) -> T {
    RECOMPRESS_SCRATCH.with(|cell| match cell.try_borrow_mut() {
        Ok(mut scratch) => f(&mut scratch),
        Err(_) => f(&mut RecompressScratch::new()),
    })
}

struct CheckedArchive {
    check: ArchiveCheck,
    census: entries::Read,
}

enum EntryOutcome {
    Inflated {
        reproduced: Option<bool>,
        census: Option<entries::EntryCensusOutcome>,
    },
    Failed(EntryFailure),
}

fn check_one_archive(
    archive_name: &str,
    bytes: Vec<u8>,
    cipher: &Cipher,
    recompression: Recompression,
    want_census: bool,
    ctx: ReadContext,
) -> CheckedArchive {
    let container = check_container(&bytes, cipher);
    drop(bytes);
    let mut check = ArchiveCheck {
        kind: container.kind,
        version: container.version,
        round_trip: container.round_trip,
        entries: 0,
        inflated: 0,
        failures: Vec::new(),
        not_reproduced: match recompression {
            Recompression::Skip => None,
            Recompression::Measure => Some(Vec::new()),
        },
    };
    let mut census = entries::Read::default();
    let Some(resources) = container.resources else {
        return CheckedArchive { check, census };
    };
    check.entries = resources.entries.len();
    let check_one = |entry: &Entry| match with_scratch(|scratch| {
        check_entry_with(entry, recompression, scratch)
    }) {
        EntryCheck::Inflated {
            content,
            reproduced,
        } => {
            let census = want_census.then(|| {
                entries::check_entry(archive_name, entry.info(), &content.data, cipher, ctx)
            });
            EntryOutcome::Inflated { reproduced, census }
        }
        EntryCheck::Failed(failure) => EntryOutcome::Failed(failure),
    };
    let outcomes: Vec<EntryOutcome> = if resources.entries.len() > 1 {
        resources.entries.par_iter().map(check_one).collect()
    } else {
        resources.entries.iter().map(check_one).collect()
    };
    for (entry, outcome) in resources.entries.iter().zip(outcomes) {
        match outcome {
            EntryOutcome::Inflated {
                reproduced,
                census: entry_census,
            } => {
                check.inflated += 1;
                if let (Some(not_reproduced), Some(false)) = (&mut check.not_reproduced, reproduced)
                {
                    not_reproduced.push(entry.info().path_text());
                }
                if let Some(entry_census) = entry_census {
                    census.record(entry_census);
                }
            }
            EntryOutcome::Failed(failure) => check.failures.push(failure),
        }
    }
    CheckedArchive { check, census }
}

/// Checks every archive in `archives` (relative to the client folder), each read through
/// `read`, parallelizing across archives and entries.
pub fn verify_archives<R>(
    archives: &[PathBuf],
    read: R,
    cipher: &Cipher,
    recompression: Recompression,
) -> ArchiveReport
where
    R: Fn(&Path) -> io::Result<Vec<u8>> + Sync,
{
    verify_archives_with_entries(
        archives,
        read,
        cipher,
        recompression,
        Entries::Skip,
        Layout::Pc.into(),
    )
    .0
}

/// Checks every archive in `archives` in one pass, also reading entries by class when `entries`
/// asks.
pub(crate) fn verify_archives_with_entries<R>(
    archives: &[PathBuf],
    read: R,
    cipher: &Cipher,
    recompression: Recompression,
    entries: Entries,
    ctx: ReadContext,
) -> (ArchiveReport, Option<EntryCensus>)
where
    R: Fn(&Path) -> io::Result<Vec<u8>> + Sync,
{
    let want_census = entries == Entries::ReadByClass;
    let results: Vec<io::Result<CheckedArchive>> = archives
        .par_iter()
        .map(|archive| {
            let name = archive.display().to_string();
            read(archive).map(|bytes| {
                check_one_archive(&name, bytes, cipher, recompression, want_census, ctx)
            })
        })
        .collect();
    let mut report = ArchiveReport::default();
    let mut whole_census = entries::Read::default();
    for (archive, result) in archives.iter().zip(results) {
        match result {
            Ok(checked) => {
                report.add(archive, checked.check);
                if want_census {
                    whole_census.merge(checked.census);
                }
            }
            Err(error) => report.add_unreadable(archive, &error),
        }
    }
    report.findings.sort();
    (report, want_census.then(|| whole_census.into_census()))
}
