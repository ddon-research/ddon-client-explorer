//! `verify`'s entry census: every archive entry read by the class its DTI id names, one line
//! per class with entries and a reader, one per id whose class has no reader, and the lead
//! numbers over the loose files and the entries together.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::verify::{self, Entries, Files, Level, Report, UnreadEntries};
use ddon_client::Layout;
use ddon_client::archive_list::{ArchiveList, ArchiveListArray};
use ddon_client::container::{
    Archive, Cipher, Ciphering, Entry, EntryName, Recompression, ResourceArchive,
};
use ddon_client::core::{Resource, Rest};
use ddon_client::xfs::{AiFsm, Class, Xfs, XfsFile};
use rstest::rstest;
use std::io;
use std::path::{Path, PathBuf};

/// rAIFSM's DTI id, rArchiveListArray's, rAIConditionTree's (a class with no reader), and one
/// the DTI table does not know.
const FSM: u32 = 0x66b4_5610;
const LIST: u32 = 0x0464_0630;
const TREE: u32 = 0x785e_6622;
const NO_CLASS: u32 = 1;
/// rArchive's DTI id.
const ARCHIVE: u32 = 0x7385_0d05;

/// The fake folder's files, each folder named for the case that walks it.
fn fake_walk(root: &Path) -> io::Result<Vec<PathBuf>> {
    let files: &[&str] = match root.to_str() {
        Some("no_archive") => &[],
        Some("one_class") => &["fsm2.arc"],
        Some("a_region") => &["list.arc"],
        Some("kept_whole") => &["old.arc"],
        Some("not_read") => &["bad.arc"],
        Some("unread") => &["tree.arc", "noclass.arc"],
        Some("summed") => &["fsm2.arc", "sub/mixed.arc", "list.arc"],
        Some("a_loose_file_beside") => &["q.fsm", "tree.arc"],
        Some("an_archive_in_an_archive") => &["outer.arc"],
        _ => return Err(io::Error::new(io::ErrorKind::NotFound, "no such folder")),
    };
    Ok(files.iter().map(|file| root.join(file)).collect())
}

fn fsm() -> Vec<u8> {
    AiFsm(XfsFile::V15(Xfs {
        minor_version: 3,
        max_object_id: 0,
        reserved: 0,
        objects: vec![],
        root: Class::Null { inst: false, id: 0 },
    }))
    .write(Layout::Pc)
    .expect("the XFS writes")
}

/// An rArchiveListArray file with no tag and `data` after its header.
fn list(data: &[u8]) -> Vec<u8> {
    ArchiveListArray::V11(ArchiveList {
        magic_no: 0,
        conv_hash: 0,
        target_tag_no: 0,
        tags: vec![],
        data: Rest(data.to_vec()),
    })
    .write(Layout::Pc)
    .expect("the list writes")
}

/// An rArchiveListArray file of a version with no layout.
fn old() -> Vec<u8> {
    ArchiveListArray::Unknown {
        version: 99,
        bytes: Rest(vec![7; 6]),
    }
    .write(Layout::Pc)
    .expect("the bytes write")
}

/// An archive of `entries`, each a DTI id and its content, named `e0`, `e1`, …
fn archive(entries: &[(u32, Vec<u8>)]) -> io::Result<Vec<u8>> {
    let mut archive = ResourceArchive::new(Ciphering::Blowfish);
    for (index, (type_id, data)) in entries.iter().enumerate() {
        let path = format!("ai\\e{index}");
        let name = EntryName {
            path: &path,
            type_id: *type_id,
            quality: 2,
        };
        let entry = Entry::new(name, data).map_err(io::Error::other)?;
        archive.entries.push(entry);
    }
    archive.relayout().map_err(io::Error::other)?;
    let cipher = Cipher::pc().map_err(io::Error::other)?;
    Archive::Resources(archive)
        .write(&cipher)
        .map_err(io::Error::other)
}

/// A file's bytes, by its name: a loose XFS file, or an archive with the entries its name
/// says.
fn fake_read(path: &Path) -> io::Result<Vec<u8>> {
    match path.file_stem().and_then(|name| name.to_str()) {
        Some("q") => Ok(fsm()),
        Some("fsm2") => archive(&[(FSM, fsm()), (FSM, fsm())]),
        Some("list") => archive(&[(LIST, list(&[1, 2, 3]))]),
        Some("old") => archive(&[(LIST, old())]),
        Some("bad") => archive(&[(FSM, vec![1, 2, 3])]),
        Some("tree") => archive(&[(TREE, vec![1, 2, 3, 4])]),
        Some("noclass") => archive(&[(NO_CLASS, vec![9; 5]), (NO_CLASS, vec![9; 2])]),
        Some("outer") => archive(&[
            (ARCHIVE, archive(&[(FSM, fsm()), (TREE, vec![1])])?),
            (ARCHIVE, vec![1, 2, 3]),
        ]),
        Some("mixed") => archive(&[
            (FSM, fsm()),
            (TREE, vec![1, 2]),
            (LIST, list(&[1, 2, 3, 4, 5])),
        ]),
        _ => Err(io::Error::other("no such file")),
    }
}

const FILES: Files = Files {
    walk: fake_walk,
    read: fake_read,
};

fn report(rom: &str, entries: Entries) -> (Report, String) {
    let report = verify::report(
        Path::new(rom),
        Layout::Pc,
        Recompression::Skip,
        entries,
        &FILES,
    )
    .expect("the folder lists");
    let mut out = Vec::new();
    verify::print(&report, &mut out).expect("the report prints");
    (report, String::from_utf8(out).expect("UTF-8"))
}

/// A class's line of the census: its entries, those read, those written back, its level, the
/// entries kept whole and the regions' bytes.
#[derive(Debug, PartialEq, Eq)]
struct Line {
    class: &'static str,
    counts: (usize, usize, usize),
    level: Option<Level>,
    carried: usize,
    region: Option<u64>,
}

const fn deep(class: &'static str, entries: usize) -> Line {
    Line {
        class,
        counts: (entries, entries, entries),
        level: Some(Level::LoadDeep),
        carried: 0,
        region: None,
    }
}

const fn unread(
    type_id: u32,
    class: Option<&'static str>,
    entries: usize,
    bytes: u64,
) -> UnreadEntries {
    UnreadEntries {
        type_id,
        class,
        entries,
        bytes,
    }
}

#[rstest]
#[case::no_archive("no_archive", vec![], vec![])]
#[case::one_class("one_class", vec![deep("rAIFSM", 2)], vec![])]
#[case::a_region(
    "a_region",
    vec![Line { level: Some(Level::Framed), region: Some(3), ..deep("rArchiveListArray", 1) }],
    vec![]
)]
#[case::an_entry_kept_whole(
    "kept_whole",
    vec![Line { level: Some(Level::Carried), carried: 1, ..deep("rArchiveListArray", 1) }],
    vec![]
)]
#[case::an_entry_that_does_not_read(
    "not_read",
    vec![Line { counts: (1, 0, 0), level: None, ..deep("rAIFSM", 1) }],
    vec![]
)]
#[case::a_class_with_no_reader_and_an_id_with_no_class(
    "unread",
    vec![],
    vec![unread(NO_CLASS, None, 2, 7), unread(TREE, Some("rAIConditionTree"), 1, 4)]
)]
#[case::archives_summed(
    "summed",
    vec![
        deep("rAIFSM", 3),
        Line { level: Some(Level::Framed), region: Some(8), ..deep("rArchiveListArray", 2) },
    ],
    vec![unread(TREE, Some("rAIConditionTree"), 1, 2)]
)]
#[case::an_archive_in_an_archive(
    "an_archive_in_an_archive",
    vec![deep("rAIFSM", 1), deep("rArchive", 1), Line { counts: (1, 0, 0), level: None, ..deep("rArchive", 1) }],
    vec![unread(TREE, Some("rAIConditionTree"), 1, 1)]
)]
fn every_entry_is_read_by_the_class_its_id_names(
    #[case] rom: &str,
    #[case] classes: Vec<Line>,
    #[case] unread: Vec<UnreadEntries>,
) {
    let (report, out) = report(rom, Entries::ReadByClass);
    let census = report.entries.expect("the entries were read");
    let found: Vec<Line> = census
        .classes
        .iter()
        .map(|line| Line {
            class: line.class,
            counts: (line.files, line.read, line.round_tripped),
            level: line.level(),
            carried: line.carried,
            region: line.region,
        })
        .collect();
    assert_eq!(found, classes, "{out}");
    assert_eq!(census.unread, unread, "{out}");
}

#[rstest]
#[case::entries_not_read(
    "a_loose_file_beside",
    Entries::Skip,
    0,
    "lead: classes read 2 of 2; classes writing back 2; files carried 0; classes framed 0"
)]
#[case::an_unread_class_of_entries_counts(
    "a_loose_file_beside",
    Entries::ReadByClass,
    0,
    "lead: classes read 2 of 3; classes writing back 2; files carried 0; classes framed 0"
)]
#[case::classes_of_entries_count(
    "summed",
    Entries::ReadByClass,
    0,
    "lead: classes read 3 of 4; classes writing back 3; files carried 0; classes framed 1"
)]
#[case::an_entry_kept_whole_does_not_write_back(
    "kept_whole",
    Entries::ReadByClass,
    0,
    "lead: classes read 2 of 2; classes writing back 1; files carried 1; classes framed 0"
)]
#[case::an_entry_that_does_not_read_fails(
    "not_read",
    Entries::ReadByClass,
    1,
    "lead: classes read 2 of 2; classes writing back 1; files carried 0; classes framed 0"
)]
fn the_lead_numbers_count_the_entries_read(
    #[case] rom: &str,
    #[case] entries: Entries,
    #[case] failures: usize,
    #[case] last: &str,
) {
    let (report, out) = report(rom, entries);
    assert_eq!(report.entries.is_some(), entries == Entries::ReadByClass);
    assert_eq!(report.failures(), failures, "{out}");
    assert_eq!(out.lines().last(), Some(last), "{out}");
}

#[rstest]
#[case::the_header(
    "summed",
    "entry\tclass\tformat\tentries\tread\tround trip\tlevel\tcarried\tregion bytes\tfirst failure"
)]
#[case::a_class("summed", "entry\trAIFSM\tXFS\t3\t3\t3\tload-deep\t0\t-\t-")]
#[case::a_class_with_a_region(
    "summed",
    "entry\trArchiveListArray\tclass\t2\t2\t2\tframed\t0\t8\t-"
)]
#[case::the_total("summed", "entry\ttotal\t-\t5\t5\t5\t-\t0\t8\t-")]
#[case::an_unread_class("summed", "unread entry\t785e6622\trAIConditionTree\t1\t2")]
#[case::an_id_with_no_class("unread", "unread entry\t00000001\tno class\t2\t7")]
#[case::an_archive_in_an_archive(
    "an_archive_in_an_archive",
    "entry\trArchive\tARCC\t1\t1\t1\t-\t0\t-\t-"
)]
#[case::two_archive_formats_are_one_class(
    "an_archive_in_an_archive",
    "entry classes read: 2; classes with entries and no reader: 1 (1 entries); ids with no \
     class: 0 (0 entries)"
)]
#[case::the_summary(
    "unread",
    "entry classes read: 0; classes with entries and no reader: 1 (1 entries); ids with no \
     class: 1 (2 entries)"
)]
fn the_census_prints_after_the_archives(#[case] rom: &str, #[case] expected: &str) {
    let (_, out) = report(rom, Entries::ReadByClass);
    let archives = out
        .lines()
        .position(|line| line.starts_with("archive format\t"));
    let found = out.lines().position(|line| line == expected);
    assert!(archives < found && found.is_some(), "{out}");
}

#[test]
fn an_entry_that_does_not_read_is_named_with_its_archive() {
    let (report, out) = report("not_read", Entries::ReadByClass);
    let census = report.entries.expect("the entries were read");
    let failure = census
        .classes
        .first()
        .and_then(|line| line.first_failure.as_deref());
    assert!(
        failure.is_some_and(|why| why.starts_with("bad.arc: ai\\e0: ")),
        "{out}"
    );
}
