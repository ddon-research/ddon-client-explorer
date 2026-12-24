//! A client folder read and written back: every loose file of a class the schema knows and
//! every archive, each written back and compared, and a report per class and per archive
//! format, the way the format census is: the files, how many were read, how many round-tripped
//! byte for byte, and the first that did not; and how much of the class's files its models hold
//! as fields (its [`Level`]), with the files kept whole as bytes. Beside them, the files no
//! reader handles: one line per extension whose class has no reader, and the classes read
//! against the classes with files left unread. The archives' entries follow: how many inflate
//! to their `orgsize`, and with [`Recompression::Measure`] how many a level-6 rewrite
//! reproduces. With [`Entries::ReadByClass`] every archive entry is read by its class as well
//! ([`EntryCensus`]). The last line is the [`Lead`]: the classes read of those with files or
//! entries, the classes writing back and the files kept whole.

pub(crate) mod entries;

pub use entries::{Entries, EntryCensus, UnreadEntries, XfsReadable};

use crate::{ARCHIVE_EXTENSION, ArchiveReport};
use ddon_client::Layout;
use ddon_client::catalog::{self, AnyResource, ClassInfo, Kind};
use ddon_client::container::ContainerError;
use ddon_client::container::{Cipher, Recompression};
use ddon_client::core::{ReadContext, VersionStatus};
use ddon_client::dti;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The file system a run reads, passed in so a test gives it files of its own.
#[derive(Debug, Clone, Copy)]
pub struct Files {
    /// Every file under a folder, at any depth.
    pub walk: fn(&Path) -> io::Result<Vec<PathBuf>>,
    /// A file's bytes.
    pub read: fn(&Path) -> io::Result<Vec<u8>>,
}

/// Why a report was not made.
#[derive(Debug, thiserror::Error)]
pub enum VerifyError {
    /// Listing the folder failed.
    #[error("reading the input failed: {0}")]
    Input(#[source] io::Error),
    /// The container layer refused its own setup (the cipher key).
    #[error(transparent)]
    Container(ContainerError),
}

/// One class's line of the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassReport {
    /// The class's name.
    pub class: &'static str,
    /// The class's family, or the archive format of an archive's line.
    pub family: &'static str,
    /// The files with the class's extension.
    pub files: usize,
    /// Those the reader accepted.
    pub read: usize,
    /// Those whose written bytes are the file's.
    pub round_tripped: usize,
    /// The files read whose version has no layout, each kept whole as bytes.
    pub carried: usize,
    /// The first file that failed, in path order, and why.
    pub first_failure: Option<String>,
}

/// How much of a class's files its models hold as fields, the least first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// A file is kept whole as bytes, its version having no layout.
    Carried,
    /// No file is kept whole: every byte is a field.
    LoadDeep,
}

impl Level {
    /// The level's name in the report.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Carried => "carried",
            Self::LoadDeep => "load-deep",
        }
    }
}

impl ClassReport {
    /// `format`'s line before any file.
    fn of(format: &ClassInfo) -> Self {
        Self {
            class: format.class,
            family: format.family.name(),
            files: 0,
            read: 0,
            round_tripped: 0,
            carried: 0,
            first_failure: None,
        }
    }

    /// Counts one file: what its model keeps as bytes, when it read, and what came of writing
    /// it back; `name` names the file in the class's first failure.
    fn count(&mut self, kept: Option<Kept>, outcome: Outcome, name: impl FnOnce() -> String) {
        self.files += 1;
        if let Some(kept) = kept {
            self.carried += usize::from(kept.carried);
        }
        let failure = match outcome {
            Outcome::Identical => {
                self.read += 1;
                self.round_tripped += 1;
                None
            }
            Outcome::Differs(at) => {
                self.read += 1;
                Some(format!("first differing byte 0x{at:x}"))
            }
            Outcome::Refused(why) => Some(why),
        };
        if let Some(why) = failure.filter(|_| self.first_failure.is_none()) {
            self.first_failure = Some(format!("{}: {why}", name()));
        }
    }

    /// Adds `other`'s counts, a line of the same class counted after this one.
    fn add(&mut self, other: Self) {
        self.files += other.files;
        self.read += other.read;
        self.round_tripped += other.round_tripped;
        self.carried += other.carried;
        if self.first_failure.is_none() {
            self.first_failure = other.first_failure;
        }
    }

    /// The class's level over the files read; `None` when none was read.
    pub const fn level(&self) -> Option<Level> {
        if self.read == 0 {
            None
        } else if self.carried > 0 {
            Some(Level::Carried)
        } else {
            Some(Level::LoadDeep)
        }
    }

    /// Whether the class has files and every one writes back byte for byte from fields.
    const fn writes_back(&self) -> bool {
        self.files > 0 && self.round_tripped == self.files && self.carried == 0
    }
}

/// The lead numbers: how far the classes with files are read, written back and held as fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Lead {
    /// The classes with files or entries and a reader, the archives' class among them.
    pub read: usize,
    /// The classes with files or entries: those read and those with no reader.
    pub classes: usize,
    /// The classes read whose every file writes back byte for byte, none kept whole as bytes.
    pub writing_back: usize,
    /// The files kept whole as bytes.
    pub carried: usize,
}

/// The files of one extension whose class has no reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadExtension {
    /// The extension, without the dot, as the files spell it; empty for a file with none.
    pub extension: String,
    /// The class the DTI table names for the extension, or `None` when it names none.
    pub class: Option<&'static str>,
    /// The files with the extension.
    pub files: usize,
    /// Their bytes, or `None` when one of them did not read.
    pub bytes: Option<u64>,
}

/// The unread extensions summed: the classes they name, and the extensions that name none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UnreadTally {
    /// The classes with files and no reader.
    pub classes: usize,
    /// Their files.
    pub class_files: usize,
    /// The extensions the DTI table names no class for.
    pub unclassed: usize,
    /// Their files.
    pub unclassed_files: usize,
}

impl UnreadTally {
    /// The tally of `unread`, each class counted once whatever its extensions.
    pub fn of(unread: &[UnreadExtension]) -> Self {
        let mut classes = BTreeSet::new();
        let mut tally = Self::default();
        for extension in unread {
            if let Some(class) = extension.class {
                classes.insert(class);
                tally.class_files += extension.files;
            } else {
                tally.unclassed += 1;
                tally.unclassed_files += extension.files;
            }
        }
        tally.classes = classes.len();
        tally
    }
}

/// The whole report: the schema's classes, the files no reader handles and the archives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// One line per class the schema knows, by class name.
    pub classes: Vec<ClassReport>,
    /// One line per extension whose class has no reader, by extension.
    pub unread: Vec<UnreadExtension>,
    /// The archives, by format.
    pub archives: ArchiveReport,
    /// The archives' entries read by class, when they were.
    pub entries: Option<EntryCensus>,
}

impl Report {
    /// One line per class the schema knows and one per archive format, the archives' under
    /// their one class.
    fn rows(&self) -> Vec<ClassReport> {
        let mut rows = self.classes.clone();
        for (kind, tally) in &self.archives.kinds {
            rows.push(ClassReport {
                class: ARCHIVE_CLASS,
                family: kind.map_or("unknown", |kind| kind.name()),
                files: tally.files,
                read: tally.files - tally.refused,
                round_tripped: tally.identical,
                carried: 0,
                first_failure: tally.first_failure.clone(),
            });
        }
        rows
    }

    /// The lead numbers, a class counted once whatever its lines: over the loose files, and
    /// over the archives' entries when they were read.
    pub fn lead(&self) -> Lead {
        let mut rows = self.rows();
        let mut unread: BTreeSet<&str> = self.unread.iter().filter_map(|line| line.class).collect();
        if let Some(census) = &self.entries {
            rows.extend(census.classes.iter().cloned());
            unread.extend(census.unread.iter().filter_map(|line| line.class));
        }
        let with_files = rows.iter().filter(|row| row.files > 0);
        let read: BTreeSet<&str> = with_files.clone().map(|row| row.class).collect();
        let fails: BTreeSet<&str> = with_files
            .filter(|row| !row.writes_back())
            .map(|row| row.class)
            .collect();
        Lead {
            read: read.len(),
            classes: read.len() + unread.len(),
            writing_back: read.difference(&fails).count(),
            carried: rows.iter().map(|row| row.carried).sum(),
        }
    }

    /// The files and entries that did not round-trip and the archives' findings: what makes
    /// `verify` exit 1. An entry that only keeps its stored stream is not one.
    pub fn failures(&self) -> usize {
        let entries = self.entries.iter().flat_map(|census| &census.classes);
        let classes = self.classes.iter().chain(entries);
        let files: usize = classes.map(|class| class.files - class.round_tripped).sum();
        files + self.archives.findings.len()
    }
}

/// What happened to one file.
pub(crate) enum Outcome {
    Identical,
    Differs(usize),
    Refused(String),
}

/// What a file's model keeps as bytes.
#[derive(Clone, Copy)]
pub(crate) struct Kept {
    /// The whole file, its version having no layout.
    carried: bool,
}

/// The class report over `rom` in `layout`: one line per class the schema knows, by class name.
pub fn verify(rom: &Path, layout: Layout, files: &Files) -> io::Result<Vec<ClassReport>> {
    let paths = (files.walk)(rom)?;
    Ok(classes(rom, paths, layout.into(), files))
}

/// The whole report over `rom`, its folder walked once: the classes in `layout`, every archive
/// (the archives have one layout, the PC client's), and when `entries` asks, every archive
/// entry by its class.
pub fn report(
    rom: &Path,
    layout: Layout,
    recompression: Recompression,
    entries: Entries,
    files: &Files,
) -> Result<Report, VerifyError> {
    report_in(rom, layout, recompression, entries, files)
}

/// Like [`report`], taking a [`ReadContext`] or a [`Layout`] so multi-build resource versions
/// select the layout for the client's build.
pub fn report_in(
    rom: &Path,
    ctx: impl Into<ReadContext>,
    recompression: Recompression,
    entries: Entries,
    files: &Files,
) -> Result<Report, VerifyError> {
    report_with_sizes_in(rom, ctx, recompression, entries, files, |path| {
        (files.read)(path).and_then(|bytes| u64::try_from(bytes.len()).map_err(io::Error::other))
    })
}

/// Like [`report`], measuring unread file sizes with `size` instead of reading their bytes
/// through `files.read`.
pub fn report_with_sizes<S>(
    rom: &Path,
    layout: Layout,
    recompression: Recompression,
    entries: Entries,
    files: &Files,
    size: S,
) -> Result<Report, VerifyError>
where
    S: Fn(&Path) -> io::Result<u64> + Sync,
{
    report_with_sizes_in(rom, layout, recompression, entries, files, size)
}

/// Like [`report_with_sizes`], taking a [`ReadContext`] or a [`Layout`].
pub fn report_with_sizes_in<S>(
    rom: &Path,
    ctx: impl Into<ReadContext>,
    recompression: Recompression,
    entries: Entries,
    files: &Files,
    size: S,
) -> Result<Report, VerifyError>
where
    S: Fn(&Path) -> io::Result<u64> + Sync,
{
    let ctx = ctx.into();
    let paths = (files.walk)(rom).map_err(VerifyError::Input)?;
    let mut archives: Vec<PathBuf> = paths
        .iter()
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case(ARCHIVE_EXTENSION))
        })
        .map(|path| path.strip_prefix(rom).unwrap_or(path).to_path_buf())
        .collect();
    archives.sort();
    let cipher = Cipher::pc().map_err(VerifyError::Container)?;
    let read = |archive: &Path| (files.read)(&rom.join(archive));
    let unread = unread_extensions(&paths, &size);
    let classes = classes(rom, paths, ctx, files);
    let (archives, entries) = crate::archives::verify_archives_with_entries(
        &archives,
        read,
        &cipher,
        recompression,
        entries,
        ctx,
    );
    Ok(Report {
        classes,
        unread,
        archives,
        entries,
    })
}

/// Like [`report`], reading files and their sizes from the real file system so unread files
/// are measured with [`std::fs::metadata`] instead of read into memory.
pub fn report_fs(
    rom: &Path,
    layout: Layout,
    recompression: Recompression,
    entries: Entries,
) -> Result<Report, VerifyError> {
    report_fs_in(rom, layout, recompression, entries)
}

/// Like [`report_fs`], taking a [`ReadContext`] or a [`Layout`].
pub fn report_fs_in(
    rom: &Path,
    ctx: impl Into<ReadContext>,
    recompression: Recompression,
    entries: Entries,
) -> Result<Report, VerifyError> {
    let files = Files {
        walk: crate::walk,
        read: |path| std::fs::read(path),
    };
    report_with_sizes_in(rom, ctx, recompression, entries, &files, |path| {
        std::fs::metadata(path).map(|meta| meta.len())
    })
}

/// The files under `rom` whose class has no reader, one line per extension, by extension.
pub fn unread(rom: &Path, files: &Files) -> io::Result<Vec<UnreadExtension>> {
    let paths = (files.walk)(rom)?;
    Ok(unread_extensions(&paths, &|path| {
        (files.read)(path).and_then(|bytes| u64::try_from(bytes.len()).map_err(io::Error::other))
    }))
}

fn unread_extensions<S>(paths: &[PathBuf], size_of: &S) -> Vec<UnreadExtension>
where
    S: Fn(&Path) -> io::Result<u64> + Sync,
{
    // The files are sized in parallel, keeping the paths' order.
    let sized: Vec<(String, Option<u64>)> = paths
        .par_iter()
        .filter_map(|path| {
            let extension = path.extension().map_or_else(String::new, |extension| {
                extension.to_string_lossy().into_owned()
            });
            let archive = extension.eq_ignore_ascii_case(ARCHIVE_EXTENSION);
            let read = catalog::by_file_extension(&extension).is_some();
            if archive || read {
                return None;
            }
            let size = size_of(path).ok();
            Some((extension, size))
        })
        .collect();
    let mut unread = BTreeMap::<String, UnreadExtension>::new();
    for (extension, size) in sized {
        let class = dti::type_id_of(&extension)
            .and_then(dti::class_of)
            .map(|class| class.name);
        let line = unread
            .entry(extension.clone())
            .or_insert_with(|| UnreadExtension {
                extension,
                class,
                files: 0,
                bytes: Some(0),
            });
        line.files += 1;
        line.bytes = line.bytes.zip(size).map(|(sum, size)| sum + size);
    }
    unread.into_values().collect()
}

fn classes(
    rom: &Path,
    mut paths: Vec<PathBuf>,
    ctx: ReadContext,
    files: &Files,
) -> Vec<ClassReport> {
    let mut reports: BTreeMap<&str, ClassReport> = catalog::all()
        .iter()
        .map(|format| (format.class, ClassReport::of(format)))
        .collect();
    paths.sort();
    // The files are checked in parallel; the outcomes keep the paths' order, so each class's
    // first failure is its first in path order.
    let outcomes: Vec<(PathBuf, &ClassInfo, Option<Kept>, Outcome)> = paths
        .into_par_iter()
        .filter_map(|path| {
            let extension = path.extension().and_then(|extension| extension.to_str());
            let format = extension.and_then(catalog::by_file_extension)?;
            let (kept, outcome) = match (files.read)(&path) {
                Ok(bytes) => check(format, &bytes, ctx),
                Err(error) => (None, Outcome::Refused(format!("not read: {error}"))),
            };
            Some((path, format, kept, outcome))
        })
        .collect();
    for (path, format, kept, outcome) in outcomes {
        let Some(report) = reports.get_mut(format.class) else {
            continue;
        };
        let shown = || {
            path.strip_prefix(rom)
                .unwrap_or(&path)
                .display()
                .to_string()
        };
        report.count(kept, outcome, shown);
    }
    reports.into_values().collect()
}

/// A file read and written back: what its model keeps as bytes, when it read, and how the
/// written bytes compare.
pub(crate) fn check(format: &ClassInfo, bytes: &[u8], ctx: ReadContext) -> (Option<Kept>, Outcome) {
    let (_, kept, outcome) = check_with_model(format, bytes, ctx);
    (kept, outcome)
}

/// Like [`check`], also returning the parsed model so callers can inspect it without parsing
/// the bytes a second time.
pub(crate) fn check_with_model(
    format: &ClassInfo,
    bytes: &[u8],
    ctx: ReadContext,
) -> (Option<AnyResource>, Option<Kept>, Outcome) {
    let Kind::Resource(id) = format.kind;
    let model = match id.read(bytes, ctx) {
        Ok(model) => model,
        Err(error) => return (None, None, Outcome::Refused(error.to_string())),
    };
    let kept = Kept {
        carried: matches!(model.version_status(&ctx), VersionStatus::Uncited(_)),
    };
    let outcome = match model.write(ctx) {
        Ok(written) if written == bytes => Outcome::Identical,
        Ok(written) => {
            let mut pairs = written.iter().zip(bytes);
            let at = pairs.position(|(a, b)| a != b);
            Outcome::Differs(at.unwrap_or(written.len().min(bytes.len())))
        }
        Err(error) => Outcome::Refused(error.to_string()),
    };
    (Some(model), Some(kept), outcome)
}

/// The class `rArchive` loads every archive format with.
const ARCHIVE_CLASS: &str = "rArchive";

/// Writes the report: a header, one tab-separated line per class and per archive format, the
/// totals; then the archives' entries per format, each finding, and each entry that keeps its
/// stored stream; the entries by class, when they were read; last, the lead numbers on one
/// line.
pub fn print(report: &Report, out: &mut impl Write) -> io::Result<()> {
    let rows = report.rows();
    writeln!(
        out,
        "class\tformat\tfiles\tread\tround trip\tlevel\tcarried\tfirst failure"
    )?;
    print_rows("", &rows, out)?;
    print_unread(&rows, &report.unread, out)?;
    print_archives(&report.archives, out)?;
    if let Some(census) = &report.entries {
        entries::print(census, out)?;
        entries::print_readable(census, out)?;
    }
    let lead = report.lead();
    writeln!(
        out,
        "lead: classes read {} of {}; classes writing back {}; files carried {}",
        lead.read, lead.classes, lead.writing_back, lead.carried,
    )
}

/// One line per row and their totals, each line after `prefix`: the counts, the level, the
/// files kept whole and the first failure.
fn print_rows(prefix: &str, rows: &[ClassReport], out: &mut impl Write) -> io::Result<()> {
    for row in rows {
        // The archives' level is not measured: an archive is its entries, read apart.
        let level = row.level().filter(|_| row.class != ARCHIVE_CLASS);
        writeln!(
            out,
            "{prefix}{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            row.class,
            row.family,
            row.files,
            row.read,
            row.round_tripped,
            level.map_or("-", Level::name),
            row.carried,
            row.first_failure.as_deref().unwrap_or("-"),
        )?;
    }
    let sum = |count: fn(&ClassReport) -> usize| rows.iter().map(count).sum::<usize>();
    writeln!(
        out,
        "{prefix}total\t-\t{}\t{}\t{}\t-\t{}\t-",
        sum(|row| row.files),
        sum(|row| row.read),
        sum(|row| row.round_tripped),
        sum(|row| row.carried),
    )
}

/// The extensions whose class has no reader, then the classes read beside those left unread.
fn print_unread(
    rows: &[ClassReport],
    unread: &[UnreadExtension],
    out: &mut impl Write,
) -> io::Result<()> {
    if !unread.is_empty() {
        writeln!(out, "unread\textension\tclass\tfiles\tbytes")?;
    }
    for line in unread {
        let bytes = line
            .bytes
            .map_or_else(|| "-".to_owned(), |bytes| bytes.to_string());
        writeln!(
            out,
            "unread\t{}\t{}\t{}\t{bytes}",
            if line.extension.is_empty() {
                "-"
            } else {
                &line.extension
            },
            line.class.unwrap_or("no class"),
            line.files,
        )?;
    }
    let read: BTreeSet<&str> = rows
        .iter()
        .filter(|row| row.files > 0)
        .map(|row| row.class)
        .collect();
    let tally = UnreadTally::of(unread);
    writeln!(
        out,
        "classes read: {} with files; classes with files and no reader: {} ({} files); \
         extensions with no class: {} ({} files)",
        read.len(),
        tally.classes,
        tally.class_files,
        tally.unclassed,
        tally.unclassed_files,
    )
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
