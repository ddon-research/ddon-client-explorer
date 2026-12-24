//! The archives' entries by class: every entry of every archive inflated, read by the class
//! its DTI id names, written back and compared, the way the loose files are. One line per
//! class with entries and a reader, and one per DTI id whose class has no reader. An entry
//! that is an archive itself is written back as one, and its own entries are read in turn. An
//! archive that does not read and an entry that does not inflate are the archive check's
//! findings, and are not counted here.

use super::{ARCHIVE_CLASS, ClassReport, Kept, Outcome, check_with_model, print_rows};
use ddon_client::Layout;
use ddon_client::catalog::{self, AnyResource, ClassInfo};
use ddon_client::container::{
    Cipher, EntryCheck, Recompression, ResourceArchive, ResourceInfo, RoundTrip, check_container,
    check_entry_with,
};
use ddon_client::core::{Family, ReadContext};
use ddon_client::dti;
use ddon_client::xfs::{self, Readability, XfsFile};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};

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
pub(crate) struct Read {
    classes: BTreeMap<(&'static str, &'static str), ClassReport>,
    unread: BTreeMap<u32, UnreadEntries>,
    readable: BTreeMap<&'static str, XfsReadable>,
}

/// What checking one inflated archive entry produced for the class census.
pub(crate) enum EntryCensusOutcome {
    Archive {
        path: String,
        line: ClassReport,
        kept: Option<Kept>,
        outcome: Outcome,
        nested: Read,
    },
    Class {
        path: String,
        format: &'static ClassInfo,
        kept: Option<Kept>,
        outcome: Outcome,
        readable: ReadableOutcome,
    },
    Unread {
        type_id: u32,
        class: Option<&'static str>,
        bytes: u64,
    },
}

pub(crate) enum ReadableOutcome {
    None,
    Xfs(&'static str, Option<Readability>),
    Zone(&'static str, Option<Vec<Readability>>),
}

/// Checks one inflated archive entry for the entry census.
pub(crate) fn check_entry(
    archive: &str,
    info: &ResourceInfo,
    data: &[u8],
    cipher: &Cipher,
    ctx: ReadContext,
) -> EntryCensusOutcome {
    let path = format!("{archive}: {}", info.path_text());
    let class = dti::class_of(info.type_id);
    if class.is_some_and(|class| class.name == ARCHIVE_CLASS) {
        let (line, kept, outcome, resources) = archive_entry(data, cipher);
        let mut nested = Read::default();
        if let Some(resources) = resources {
            nested.count_resources(&path, &resources, cipher, ctx);
        }
        EntryCensusOutcome::Archive {
            path,
            line,
            kept,
            outcome,
            nested,
        }
    } else if let Some(format) = class.and_then(|class| catalog::by_class(class.name)) {
        let (model, kept, outcome) = check_with_model(format, data, ctx);
        let readable = readable_of_model(format, model.as_ref(), data);
        EntryCensusOutcome::Class {
            path,
            format,
            kept,
            outcome,
            readable,
        }
    } else {
        EntryCensusOutcome::Unread {
            type_id: info.type_id,
            class: class.map(|class| class.name),
            bytes: u64::try_from(data.len()).unwrap_or(u64::MAX),
        }
    }
}

fn xfs_file_of(model: &AnyResource) -> Option<&XfsFile> {
    match model {
        AnyResource::AiFsm(v) => Some(&v.0),
        AnyResource::BowActParamList(v) => Some(&v.0),
        AnyResource::CameraParamList(v) => Some(&v.0),
        AnyResource::CameraQuakeList(v) => Some(&v.0),
        AnyResource::CnsIk(v) => Some(&v.0),
        AnyResource::FullbodyIkHuman2(v) => Some(&v.0),
        AnyResource::LoadingParam(v) => Some(&v.0),
        AnyResource::OccluderEx(v) => Some(&v.0),
        AnyResource::OmKey(v) => Some(&v.0),
        AnyResource::OutlineParamList(v) => Some(&v.0),
        AnyResource::QuestList(v) => Some(&v.0),
        AnyResource::Scenario(v) => Some(&v.0),
        AnyResource::ShlParamList(v) => Some(&v.0),
        AnyResource::SoundAttributeSe(v) => Some(&v.0),
        AnyResource::SoundMotionSe(v) => Some(&v.0),
        AnyResource::SoundSequenceSe(v) => Some(&v.0),
        AnyResource::SoundSubMixerSet(v) => Some(&v.0),
        AnyResource::TblMenuComm(v) => Some(&v.0),
        AnyResource::TblMenuOption(v) => Some(&v.0),
        AnyResource::TexDetailEdit(v) => Some(&v.0),
        _ => None,
    }
}

fn readable_of_model(
    format: &ClassInfo,
    model: Option<&AnyResource>,
    data: &[u8],
) -> ReadableOutcome {
    if format.family == Family::Xfs {
        let item = match model {
            Some(model) => match xfs_file_of(model) {
                Some(XfsFile::V15(graph)) => Some(xfs::readability(graph)),
                Some(XfsFile::Unknown { .. }) => None,
                None => xfs::readability_of(data, Layout::Pc).ok().flatten(),
            },
            None => None,
        };
        ReadableOutcome::Xfs(format.class, item)
    } else if format.class == ZONE {
        let graphs = match model {
            Some(AnyResource::Zone(zone)) => {
                Some(zone.graphs().into_iter().map(xfs::readability).collect())
            }
            _ => None,
        };
        ReadableOutcome::Zone(format.class, graphs)
    } else {
        ReadableOutcome::None
    }
}

impl Read {
    /// Folds one checked entry into this archive's census in record order.
    pub(crate) fn record(&mut self, entry: EntryCensusOutcome) {
        match entry {
            EntryCensusOutcome::Archive {
                path,
                line,
                kept,
                outcome,
                nested,
            } => {
                let report = self.classes.entry((line.class, line.family));
                report.or_insert(line).count(kept, outcome, || path);
                self.merge(nested);
            }
            EntryCensusOutcome::Class {
                path,
                format,
                kept,
                outcome,
                readable,
            } => {
                self.record_readable(readable);
                let report = self.classes.entry((format.class, format.family.name()));
                let report = report.or_insert_with(|| ClassReport::of(format));
                report.count(kept, outcome, || path);
            }
            EntryCensusOutcome::Unread {
                type_id,
                class,
                bytes,
            } => {
                let line = self.unread.entry(type_id).or_insert(UnreadEntries {
                    type_id,
                    class,
                    entries: 0,
                    bytes: 0,
                });
                line.entries += 1;
                line.bytes = line.bytes.saturating_add(bytes);
            }
        }
    }

    fn record_readable(&mut self, readable: ReadableOutcome) {
        match readable {
            ReadableOutcome::None => {}
            ReadableOutcome::Xfs(class, item) => {
                let line = self.readable.entry(class).or_default();
                line.class = class;
                line.count_item(item);
            }
            ReadableOutcome::Zone(class, graphs) => {
                let line = self.readable.entry(class).or_default();
                line.class = class;
                line.count_graphs(graphs);
            }
        }
    }

    /// Sums `other` after this one, keeping `first_failure` in archive and record order.
    pub(crate) fn merge(&mut self, other: Self) {
        for (class, report) in other.classes {
            match self.classes.get_mut(&class) {
                Some(sum) => sum.add(report),
                None => {
                    self.classes.insert(class, report);
                }
            }
        }
        for (class, line) in other.readable {
            self.readable.entry(class).or_default().add(line);
        }
        for (type_id, line) in other.unread {
            match self.unread.get_mut(&type_id) {
                Some(sum) => {
                    sum.entries += line.entries;
                    sum.bytes = sum.bytes.saturating_add(line.bytes);
                }
                None => {
                    self.unread.insert(type_id, line);
                }
            }
        }
    }

    pub(crate) fn into_census(self) -> EntryCensus {
        EntryCensus {
            classes: self.classes.into_values().collect(),
            unread: self.unread.into_values().collect(),
            readable: self.readable.into_values().collect(),
        }
    }

    /// Counts the entries of a parsed nested archive, which a failure names `archive`. An entry
    /// that is an archive itself is written back as one, under its format, and its own
    /// entries are counted after it.
    fn count_resources(
        &mut self,
        archive: &str,
        resources: &ResourceArchive,
        cipher: &Cipher,
        ctx: ReadContext,
    ) {
        for entry in &resources.entries {
            let EntryCheck::Inflated { content, .. } = crate::archives::with_scratch(|scratch| {
                check_entry_with(entry, Recompression::Skip, scratch)
            }) else {
                continue;
            };
            self.record(check_entry(
                archive,
                entry.info(),
                &content.data,
                cipher,
                ctx,
            ));
        }
    }
}

/// An entry that is an archive, written back as one: its format's line before any entry,
/// what its model keeps as bytes when it read (nothing), how the written bytes compare, and
/// its parsed resource archive when it read.
fn archive_entry(
    bytes: &[u8],
    cipher: &Cipher,
) -> (ClassReport, Option<Kept>, Outcome, Option<ResourceArchive>) {
    let checked = check_container(bytes, cipher);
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
    let (kept, outcome) = match checked.round_trip {
        RoundTrip::Identical => (Some(fields), Outcome::Identical),
        RoundTrip::Differs { offset } => (Some(fields), Outcome::Differs(offset)),
        RoundTrip::Refused(error) => (None, Outcome::Refused(error.to_string())),
    };
    (line, kept, outcome, checked.resources)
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

    fn count_item(&mut self, readability: Option<Readability>) {
        let Some(readability) = readability else {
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
