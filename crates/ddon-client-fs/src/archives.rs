//! The client folder's archives: where they are, where their entries extract to, and the
//! check of every one of them.

use ddon_client::container::{
    ArcKind, ArchiveCheck, Cipher, Recompression, ResourceInfo, RoundTrip,
};
use ddon_client::dti::extension_of;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::{Component, Path, PathBuf};

/// The extension of an archive file, compared without case.
pub const ARCHIVE_EXTENSION: &str = "arc";

/// Every `.arc` file under `root`, relative to it, sorted.
pub fn archive_paths(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for entry in walkdir::WalkDir::new(root).sort_by_file_name() {
        let entry = entry.map_err(io::Error::other)?;
        let is_archive = entry.file_type().is_file()
            && entry
                .path()
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case(ARCHIVE_EXTENSION));
        if is_archive && let Ok(relative) = entry.path().strip_prefix(root) {
            paths.push(relative.to_path_buf());
        }
    }
    Ok(paths)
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

/// Checks every archive in `archives` (relative to the client folder), each read through
/// `read`, one per thread.
pub fn verify_archives<R>(
    archives: &[PathBuf],
    read: R,
    cipher: &Cipher,
    recompression: Recompression,
) -> ArchiveReport
where
    R: Fn(&Path) -> io::Result<Vec<u8>> + Sync,
{
    let checks: Vec<io::Result<ArchiveCheck>> = archives
        .par_iter()
        .map(|archive| {
            read(archive).map(|bytes| ddon_client::container::check(&bytes, cipher, recompression))
        })
        .collect();
    let mut report = ArchiveReport::default();
    for (archive, check) in archives.iter().zip(checks) {
        match check {
            Ok(check) => report.add(archive, check),
            Err(error) => report.add_unreadable(archive, &error),
        }
    }
    report.findings.sort();
    report
}
