//! `verify`'s ledger: each class's level over its files (a file kept whole as bytes, a region
//! kept to the file's end, or neither), the files kept whole, the regions' bytes, and the lead
//! numbers on the report's last line.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::verify::{self, Entries, Files, Lead, Level, Report};
use ddon_client::Layout;
use ddon_client::archive_list::{ArchiveList, ArchiveListArray};
use ddon_client::container::Recompression;
use ddon_client::core::{Resource, Rest};
use ddon_client::xfs::{AiFsm, Class, Xfs, XfsFile};
use rstest::rstest;
use std::io;
use std::path::{Path, PathBuf};

/// The fake folder's files, each folder named for the case that walks it.
fn fake_walk(root: &Path) -> io::Result<Vec<PathBuf>> {
    let files: &[&str] = match root.to_str() {
        Some("no_file") => &[],
        Some("every_byte_a_field") => &["q.fsm"],
        Some("a_region") => &["three.ala"],
        Some("regions_summed") => &["three.ala", "sub/five.ala"],
        Some("an_empty_region") => &["empty.ala"],
        Some("kept_whole") => &["old.ala"],
        Some("kept_whole_beside_a_region") => &["three.ala", "old.ala"],
        Some("not_read") => &["bad.ala"],
        Some("not_read_beside_a_region") => &["bad.ala", "five.ala"],
        Some("two_classes_and_an_unread_one") => &["q.fsm", "three.ala", "one.cdt"],
        _ => return Err(io::Error::new(io::ErrorKind::NotFound, "no such folder")),
    };
    Ok(files.iter().map(|file| root.join(file)).collect())
}

/// An rArchiveListArray file with no tag and `data` after its header.
fn list(data: &[u8]) -> io::Result<Vec<u8>> {
    ArchiveListArray::V11(ArchiveList {
        magic_no: 0,
        conv_hash: 0,
        target_tag_no: 0,
        tags: vec![],
        data: Rest(data.to_vec()),
    })
    .write(Layout::Pc)
    .map_err(io::Error::other)
}

/// A file's bytes, by its name: an XFS file, an rArchiveListArray with a region of the named
/// length, one of a version with no layout, and three bytes no reader accepts.
fn fake_read(path: &Path) -> io::Result<Vec<u8>> {
    match path.file_stem().and_then(|name| name.to_str()) {
        Some("q") => AiFsm(XfsFile::V15(Xfs {
            minor_version: 3,
            max_object_id: 0,
            reserved: 0,
            objects: vec![],
            root: Class::Null { inst: false, id: 0 },
        }))
        .write(Layout::Pc)
        .map_err(io::Error::other),
        Some("empty") => list(&[]),
        Some("three") => list(&[1, 2, 3]),
        Some("five") => list(&[1, 2, 3, 4, 5]),
        Some("old") => ArchiveListArray::Unknown {
            version: 99,
            bytes: Rest(vec![7; 6]),
        }
        .write(Layout::Pc)
        .map_err(io::Error::other),
        _ => Ok(vec![1, 2, 3]),
    }
}

const FILES: Files = Files {
    walk: fake_walk,
    read: fake_read,
};

fn report(rom: &str) -> (Report, String) {
    let report = verify::report(
        Path::new(rom),
        Layout::Pc,
        Recompression::Skip,
        Entries::Skip,
        &FILES,
    )
    .expect("the folder lists");
    let mut out = Vec::new();
    verify::print(&report, &mut out).expect("the report prints");
    (report, String::from_utf8(out).expect("UTF-8"))
}

/// A class's ledger: its level, the files kept whole and the regions' bytes.
#[derive(Debug, PartialEq, Eq)]
struct Ledger {
    level: Option<Level>,
    carried: usize,
    region: Option<u64>,
}

const fn ledger(level: Option<Level>, carried: usize, region: Option<u64>) -> Ledger {
    Ledger {
        level,
        carried,
        region,
    }
}

#[rstest]
#[case::no_file("no_file", "rArchiveListArray", ledger(None, 0, None))]
#[case::every_byte_a_field("every_byte_a_field", "rAIFSM", ledger(Some(Level::LoadDeep), 0, None))]
#[case::a_region(
    "a_region",
    "rArchiveListArray",
    ledger(Some(Level::Framed), 0, Some(3))
)]
#[case::regions_summed(
    "regions_summed",
    "rArchiveListArray",
    ledger(Some(Level::Framed), 0, Some(8))
)]
#[case::an_empty_region(
    "an_empty_region",
    "rArchiveListArray",
    ledger(Some(Level::Framed), 0, Some(0))
)]
#[case::kept_whole(
    "kept_whole",
    "rArchiveListArray",
    ledger(Some(Level::Carried), 1, None)
)]
#[case::kept_whole_beside_a_region(
    "kept_whole_beside_a_region",
    "rArchiveListArray",
    ledger(Some(Level::Carried), 1, Some(3))
)]
#[case::not_read("not_read", "rArchiveListArray", ledger(None, 0, None))]
#[case::not_read_beside_a_region(
    "not_read_beside_a_region",
    "rArchiveListArray",
    ledger(Some(Level::Framed), 0, Some(5))
)]
fn a_class_has_its_level_over_the_files_read(
    #[case] rom: &str,
    #[case] class: &str,
    #[case] expected: Ledger,
) {
    let (report, out) = report(rom);
    let line = report
        .classes
        .iter()
        .find(|line| line.class == class)
        .expect("the class has a line");
    let found = ledger(line.level(), line.carried, line.region);
    assert_eq!(found, expected, "{out}");
}

const fn lead(read: usize, classes: usize, writing_back: usize, carried: usize) -> Lead {
    Lead {
        read,
        classes,
        writing_back,
        carried,
        framed: 0,
    }
}

#[rstest]
#[case::no_file(
    "no_file",
    lead(0, 0, 0, 0),
    "lead: classes read 0 of 0; classes writing back 0; files carried 0; classes framed 0"
)]
#[case::every_byte_a_field(
    "every_byte_a_field",
    lead(1, 1, 1, 0),
    "lead: classes read 1 of 1; classes writing back 1; files carried 0; classes framed 0"
)]
#[case::a_region_writes_back(
    "regions_summed",
    Lead { framed: 1, ..lead(1, 1, 1, 0) },
    "lead: classes read 1 of 1; classes writing back 1; files carried 0; classes framed 1"
)]
#[case::a_file_kept_whole_does_not_write_back(
    "kept_whole",
    lead(1, 1, 0, 1),
    "lead: classes read 1 of 1; classes writing back 0; files carried 1; classes framed 0"
)]
#[case::a_file_not_read_does_not_write_back(
    "not_read_beside_a_region",
    Lead { framed: 1, ..lead(1, 1, 0, 0) },
    "lead: classes read 1 of 1; classes writing back 0; files carried 0; classes framed 1"
)]
#[case::an_unread_class_counts_among_the_classes(
    "two_classes_and_an_unread_one",
    Lead { framed: 1, ..lead(2, 3, 2, 0) },
    "lead: classes read 2 of 3; classes writing back 2; files carried 0; classes framed 1"
)]
fn the_report_ends_with_the_lead_numbers(
    #[case] rom: &str,
    #[case] expected: Lead,
    #[case] last: &str,
) {
    let (report, out) = report(rom);
    assert_eq!(report.lead(), expected, "{out}");
    assert_eq!(out.lines().last(), Some(last), "{out}");
}

#[rstest]
#[case::every_byte_a_field("every_byte_a_field", "rAIFSM\tXFS\t1\t1\t1\tload-deep\t0\t-\t-")]
#[case::a_region("regions_summed", "rArchiveListArray\tclass\t2\t2\t2\tframed\t0\t8\t-")]
#[case::kept_whole("kept_whole", "rArchiveListArray\tclass\t1\t1\t1\tcarried\t1\t-\t-")]
#[case::no_file("no_file", "rArchiveListArray\tclass\t0\t0\t0\t-\t0\t-\t-")]
#[case::the_total("kept_whole_beside_a_region", "total\t-\t2\t2\t2\t-\t1\t3\t-")]
fn a_class_line_has_its_level_its_files_kept_whole_and_its_region(
    #[case] rom: &str,
    #[case] expected: &str,
) {
    let (_, out) = report(rom);
    let header =
        "class\tformat\tfiles\tread\tround trip\tlevel\tcarried\tregion bytes\tfirst failure";
    assert_eq!(out.lines().next(), Some(header), "{out}");
    assert!(out.lines().any(|line| line == expected), "{out}");
}
