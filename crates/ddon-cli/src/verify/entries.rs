//! The archives' entries by class: every entry of every archive inflated, read by the class
//! its DTI id names, written back and compared, the way the loose files are. One line per
//! class with entries and a reader, and one per DTI id whose class has no reader. An archive
//! that does not read and an entry that does not inflate are the archive check's findings,
//! and are not counted here.

use super::{ClassReport, Files, check, print_rows};
use ddon_client::Layout;
use ddon_client::catalog;
use ddon_client::container::{Archive, Cipher};
use ddon_client::dti;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Whether `verify` reads the archives' entries by class, which inflates every entry once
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
    pub entries: usize,
    /// Their inflated bytes.
    pub bytes: u64,
}

/// Every archive entry, by class.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EntryCensus {
    /// One line per class with entries and a reader, by class name; a line's files are the
    /// class's entries.
    pub classes: Vec<ClassReport>,
    /// One line per DTI id whose class has no reader, by id.
    pub unread: Vec<UnreadEntries>,
}

/// One archive's entries, by class and by unread DTI id.
#[derive(Default)]
struct Read {
    classes: BTreeMap<&'static str, ClassReport>,
    unread: BTreeMap<u32, UnreadEntries>,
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
        .map(|archive| read_archive(rom, archive, cipher, files))
        .collect();
    // The archives' lines are summed in the archives' order, so each class's first failure is
    // its first in path order and then in record order.
    let mut whole = Read::default();
    for archive in read {
        for (class, report) in archive.classes {
            match whole.classes.get_mut(class) {
                Some(sum) => sum.add(report),
                None => {
                    whole.classes.insert(class, report);
                }
            }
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
    }
}

fn read_archive(rom: &Path, archive: &Path, cipher: &Cipher, files: &Files) -> Read {
    let mut read = Read::default();
    let Ok(bytes) = (files.read)(&rom.join(archive)) else {
        return read;
    };
    let Ok(Archive::Resources(resources)) = Archive::read(&bytes, cipher) else {
        return read;
    };
    for entry in &resources.entries {
        let Ok(content) = entry.inflate() else {
            continue;
        };
        let type_id = entry.info().type_id;
        let class = dti::class_of(type_id);
        if let Some(format) = class.and_then(|class| catalog::by_class(class.name)) {
            let (kept, outcome) = check(format, &content.data, Layout::Pc);
            let report = read.classes.entry(format.class);
            let report = report.or_insert_with(|| ClassReport::of(format));
            report.count(kept, outcome, || {
                format!("{}: {}", archive.display(), entry.info().path_text())
            });
        } else {
            let line = read.unread.entry(type_id).or_insert(UnreadEntries {
                type_id,
                class: class.map(|class| class.name),
                entries: 0,
                bytes: 0,
            });
            line.entries += 1;
            let size = u64::try_from(content.data.len()).unwrap_or(u64::MAX);
            line.bytes = line.bytes.saturating_add(size);
        }
    }
    read
}

/// Writes the census: a header, one line per class with entries and the totals, each after
/// `entry`; one line per DTI id whose class has no reader; and the classes read beside those
/// left unread.
pub(super) fn print(census: &EntryCensus, out: &mut impl Write) -> io::Result<()> {
    writeln!(
        out,
        "entry\tclass\tformat\tentries\tread\tround trip\tlevel\tcarried\tregion bytes\tfirst \
         failure"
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
    let classed = census.unread.iter().filter(|line| line.class.is_some());
    let unclassed = census.unread.iter().filter(|line| line.class.is_none());
    writeln!(
        out,
        "entry classes read: {}; classes with entries and no reader: {} ({} entries); ids with \
         no class: {} ({} entries)",
        census.classes.len(),
        classed.clone().count(),
        classed.map(|line| line.entries).sum::<usize>(),
        unclassed.clone().count(),
        unclassed.map(|line| line.entries).sum::<usize>(),
    )
}
