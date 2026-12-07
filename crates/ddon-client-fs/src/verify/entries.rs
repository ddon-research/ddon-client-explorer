//! The archives' entries by class: every entry of every archive inflated, read by the class
//! its DTI id names, written back and compared, the way the loose files are. One line per
//! class with entries and a reader, and one per DTI id whose class has no reader. An entry
//! that is an archive itself is written back as one, and its own entries are read in turn. An
//! archive that does not read and an entry that does not inflate are the archive check's
//! findings, and are not counted here.

use super::{ARCHIVE_CLASS, ClassReport, Files, Kept, Outcome, check, print_rows};
use ddon_client::Layout;
use ddon_client::catalog;
use ddon_client::container::{Archive, Cipher, Recompression, RoundTrip};
use ddon_client::core::Family;
use ddon_client::core::Resource as _;
use ddon_client::dti;
use ddon_client::xfs::{self, Readability};
use ddon_client::zone::Zone;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Whether a report reads the archives' entries by class, which inflates every entry once
/// more and reads and writes each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entries {
    /// The archives are checked as containers only.
    Skip,
    /// Every entry is read by its class, written back and compared.
    ReadByClass,
}

/// The entries of one DTI id whose class has no reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadEntries {
    /// The entries' DTI id.
    pub type_id: u32,
    /// The class the DTI table names for the id, or `None` when it names none.
    pub class: Option<&'static str>,
    /// The entries with the id.
    pub entries: usize,
    /// Their inflated bytes.
    pub bytes: u64,
}

/// Every archive entry, by class.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EntryCensus {
    /// One line per class with entries and a reader, and per archive format with entries, by
    /// class name; a line's files are the class's entries.
    pub classes: Vec<ClassReport>,
    /// One line per DTI id whose class has no reader, by id.
    pub unread: Vec<UnreadEntries>,
    /// One line per standalone XFS class with entries: what their readable documents keep, by
    /// class name.
    pub readable: Vec<XfsReadable>,
}

/// One archive's entries, by class and format and by unread DTI id.
#[derive(Default)]
struct Read {
    classes: BTreeMap<(&'static str, &'static str), ClassReport>,
    unread: BTreeMap<u32, UnreadEntries>,
    readable: BTreeMap<&'static str, XfsReadable>,
}

/// The census of `archives` (relative to `rom`), each read through `files`, one per thread.
/// The entries are in the PC layout, the archives' one.
pub(super) fn census(
    rom: &Path,
    archives: &[PathBuf],
    cipher: &Cipher,
    files: &Files,
) -> EntryCensus {
    let read: Vec<Read> = archives
        .par_iter()
        .map(|archive| {
            let mut read = Read::default();
            if let Ok(bytes) = (files.read)(&rom.join(archive)) {
                read.count(&archive.display().to_string(), &bytes, cipher);
            }
            read
        })
        .collect();
    // The archives' lines are summed in the archives' order, so each class's first failure is
    // its first in path order and then in record order.
    let mut whole = Read::default();
    for archive in read {
        for (class, report) in archive.classes {
            match whole.classes.get_mut(&class) {
                Some(sum) => sum.add(report),
                None => {
                    whole.classes.insert(class, report);
                }
            }
        }
        for (class, line) in archive.readable {
            whole.readable.entry(class).or_default().add(line);
        }
        for (type_id, line) in archive.unread {
            match whole.unread.get_mut(&type_id) {
                Some(sum) => {
                    sum.entries += line.entries;
                    sum.bytes = sum.bytes.saturating_add(line.bytes);
                }
                None => {
                    whole.unread.insert(type_id, line);
                }
            }
        }
    }
    EntryCensus {
        classes: whole.classes.into_values().collect(),
        unread: whole.unread.into_values().collect(),
        readable: whole.readable.into_values().collect(),
    }
}

impl Read {
    /// Counts the entries of the archive `bytes`, which a failure names `archive`. An entry
    /// that is an archive itself is written back as one, under its format, and its own
    /// entries are counted after it.
    fn count(&mut self, archive: &str, bytes: &[u8], cipher: &Cipher) {
        let Ok(Archive::Resources(resources)) = Archive::read(bytes, cipher) else {
            return;
        };
        for entry in &resources.entries {
            let Ok(content) = entry.inflate() else {
                continue;
            };
            let info = entry.info();
            let name = || format!("{archive}: {}", info.path_text());
            let class = dti::class_of(info.type_id);
            if class.is_some_and(|class| class.name == ARCHIVE_CLASS) {
                let (line, kept, outcome) = archive_entry(&content.data, cipher);
                let report = self.classes.entry((line.class, line.family));
                report.or_insert(line).count(kept, outcome, name);
                self.count(&name(), &content.data, cipher);
            } else if let Some(format) = class.and_then(|class| catalog::by_class(class.name)) {
                if format.family == Family::Xfs {
                    let line = self.readable.entry(format.class).or_default();
                    line.class = format.class;
                    line.count(xfs::readability_of(&content.data, Layout::Pc));
                } else if format.class == ZONE {
                    let line = self.readable.entry(format.class).or_default();
                    line.class = format.class;
                    let zone = Zone::read(&content.data, Layout::Pc).ok();
                    line.count_graphs(
                        zone.as_ref()
                            .map(|zone| zone.graphs().into_iter().map(xfs::readability).collect()),
                    );
                }
                let (kept, outcome) = check(format, &content.data, Layout::Pc);
                let report = self.classes.entry((format.class, format.family.name()));
                let report = report.or_insert_with(|| ClassReport::of(format));
                report.count(kept, outcome, name);
            } else {
                let line = self.unread.entry(info.type_id).or_insert(UnreadEntries {
                    type_id: info.type_id,
                    class: class.map(|class| class.name),
                    entries: 0,
                    bytes: 0,
                });
                line.entries += 1;
                let size = u64::try_from(content.data.len()).unwrap_or(u64::MAX);
                line.bytes = line.bytes.saturating_add(size);
            }
        }
    }
}

/// An entry that is an archive, written back as one: its format's line before any entry,
/// what its model keeps as bytes when it read (nothing), and how the written bytes compare.
fn archive_entry(bytes: &[u8], cipher: &Cipher) -> (ClassReport, Option<Kept>, Outcome) {
    let checked = ddon_client::container::check(bytes, cipher, Recompression::Skip);
    let line = ClassReport {
        class: ARCHIVE_CLASS,
        family: checked.kind.map_or("unknown", |kind| kind.name()),
        files: 0,
        read: 0,
        round_tripped: 0,
        carried: 0,
        first_failure: None,
    };
    let fields = Kept { carried: false };
    match checked.round_trip {
        RoundTrip::Identical => (line, Some(fields), Outcome::Identical),
        RoundTrip::Differs { offset } => (line, Some(fields), Outcome::Differs(offset)),
        RoundTrip::Refused(error) => (line, None, Outcome::Refused(error.to_string())),
    }
}

/// Writes the census: a header, one line per class with entries and the totals, each after
/// `entry`; one line per DTI id whose class has no reader; and the classes read beside those
/// left unread.
pub(super) fn print(census: &EntryCensus, out: &mut impl Write) -> io::Result<()> {
    writeln!(
        out,
        "entry\tclass\tformat\tentries\tread\tround trip\tlevel\tcarried\tfirst failure"
    )?;
    print_rows("entry\t", &census.classes, out)?;
    if !census.unread.is_empty() {
        writeln!(out, "unread entry\ttype id\tclass\tentries\tbytes")?;
    }
    for line in &census.unread {
        writeln!(
            out,
            "unread entry\t{:08x}\t{}\t{}\t{}",
            line.type_id,
            line.class.unwrap_or("no class"),
            line.entries,
            line.bytes,
        )?;
    }
    // An archive format is a line of the one class.
    let read: BTreeSet<&str> = census.classes.iter().map(|line| line.class).collect();
    let classed = census.unread.iter().filter(|line| line.class.is_some());
    let unclassed = census.unread.iter().filter(|line| line.class.is_none());
    writeln!(
        out,
        "entry classes read: {}; classes with entries and no reader: {} ({} entries); ids with \
         no class: {} ({} entries)",
        read.len(),
        classed.clone().count(),
        classed.map(|line| line.entries).sum::<usize>(),
        unclassed.clone().count(),
        unclassed.map(|line| line.entries).sum::<usize>(),
    )
}

/// The class whose model holds XFS graphs of its own, each read as a standalone class's is.
const ZONE: &str = "rZone";

/// One XFS class's entries as their readable documents hold them: a standalone class's graph,
/// or the graphs an rZone holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XfsReadable {
    /// The class's name.
    pub class: &'static str,
    /// The entries whose graph read.
    pub files: usize,
    /// The entries whose graph did not read, or is of a major version with no layout.
    pub unread: usize,
    /// The values their documents keep raw, by `MtProperty::TYPE`.
    pub raw: BTreeMap<u8, usize>,
    /// The graphs that keep their model's form, by why.
    pub refused: BTreeMap<&'static str, usize>,
}

impl XfsReadable {
    /// Whether every entry's document holds its values by field: some entries, each read,
    /// with no raw value and no graph in its model's form.
    #[must_use]
    pub fn editable(&self) -> bool {
        self.files > 0 && self.unread == 0 && self.raw.is_empty() && self.refused.is_empty()
    }

    fn count(&mut self, readability: Result<Option<Readability>, ddon_client::Error>) {
        let Ok(Some(readability)) = readability else {
            self.unread += 1;
            return;
        };
        self.files += 1;
        for (kind, values) in readability.raw {
            *self.raw.entry(kind).or_insert(0) += values;
        }
        if let Some(refusal) = readability.refused {
            *self.refused.entry(refusal.name()).or_insert(0) += 1;
        }
    }

    /// An entry holding XFS graphs: each one's readability, or `None` where it did not read.
    fn count_graphs(&mut self, graphs: Option<Vec<Readability>>) {
        let Some(graphs) = graphs else {
            self.unread += 1;
            return;
        };
        self.files += 1;
        for readability in graphs {
            for (kind, values) in readability.raw {
                *self.raw.entry(kind).or_insert(0) += values;
            }
            if let Some(refusal) = readability.refused {
                *self.refused.entry(refusal.name()).or_insert(0) += 1;
            }
        }
    }

    fn add(&mut self, other: Self) {
        self.class = other.class;
        self.files += other.files;
        self.unread += other.unread;
        for (kind, values) in other.raw {
            *self.raw.entry(kind).or_insert(0) += values;
        }
        for (why, graphs) in other.refused {
            *self.refused.entry(why).or_insert(0) += graphs;
        }
    }
}

/// Writes one line per standalone XFS class with entries: its entries, those unread, the raw
/// values and refused graphs their documents keep, each by type or why, and whether the class
/// is editable by field.
pub(super) fn print_readable(census: &EntryCensus, out: &mut impl Write) -> io::Result<()> {
    if census.readable.is_empty() {
        return Ok(());
    }
    writeln!(
        out,
        "xfs readable\tclass\tentries\tunread\traw values\trefused graphs\teditable"
    )?;
    for line in &census.readable {
        let raw: Vec<String> = line
            .raw
            .iter()
            .map(|(kind, values)| format!("type {kind}: {values}"))
            .collect();
        let refused: Vec<String> = line
            .refused
            .iter()
            .map(|(why, graphs)| format!("{why}: {graphs}"))
            .collect();
        writeln!(
            out,
            "xfs readable\t{}\t{}\t{}\t{} ({})\t{} ({})\t{}",
            line.class,
            line.files,
            line.unread,
            line.raw.values().sum::<usize>(),
            raw.join(", "),
            line.refused.values().sum::<usize>(),
            refused.join(", "),
            if line.editable() { "yes" } else { "no" },
        )?;
    }
    Ok(())
}
