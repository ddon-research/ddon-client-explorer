//! `verify` beside the classes it reads: the files under the folder whose class has no reader,
//! one line per extension with its class (or none, when the DTI table names none), its files
//! and bytes, and the summary of the classes read against those left unread. Unread files never
//! fail the run.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::Layout;
use ddon_client::container::Recompression;
use ddon_client::core::Resource;
use ddon_client::xfs::{AiFsm, Class, Xfs, XfsFile};
use ddon_client_fs::verify::{self, Entries, Files, Report, UnreadExtension};
use rstest::rstest;
use std::io;
use std::path::{Path, PathBuf};

/// The fake folder's files, each folder named for the case that walks it.
fn fake_walk(root: &Path) -> io::Result<Vec<PathBuf>> {
    let files: &[&str] = match root.to_str() {
        Some("read_only") => &["q.fsm"],
        Some("one_unread_extension") => &["a/one.cdt", "two.cdt"],
        Some("no_dti_class") => &["notes.txt", "noext"],
        Some("read_beside_unread") => &["q.fsm", "b/one.cdt"],
        Some("an_unread_file_that_fails") => &["one.cdt", "gone.cdt"],
        Some("an_archive") => &["st.arc"],
        Some("a_spelled_id_in_upper_case") => &["q.66B45610"],
        Some("a_spelled_id_in_lower_case") => &["q.66b45610"],
        Some("a_spelled_id_beside_its_extension") => &["q.fsm", "q.66B45610"],
        Some("a_spelled_id_with_no_reader") => &["c.785E6622"],
        Some("eight_digits_no_class_has") => &["x.00000000"],
        Some("seven_and_nine_digits") => &["x.66B4561", "x.66B456100"],
        Some("a_spelled_id_that_does_not_read") => &["bad.66B45610"],
        _ => return Err(io::Error::new(io::ErrorKind::NotFound, "no such folder")),
    };
    Ok(files.iter().map(|file| root.join(file)).collect())
}

/// A file's bytes: an XFS class's file that round-trips, three bytes for any unread file, and
/// an error for the file named `gone`.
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
        Some("gone") => Err(io::Error::other("unreadable")),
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

fn line(
    extension: &str,
    class: Option<&'static str>,
    files: usize,
    bytes: Option<u64>,
) -> UnreadExtension {
    UnreadExtension {
        extension: extension.to_owned(),
        class,
        files,
        bytes,
    }
}

#[rstest]
#[case::no_unread_file(
    "read_only",
    vec![],
    "classes read: 1 with files; classes with files and no reader: 0 (0 files); \
     extensions with no class: 0 (0 files)"
)]
#[case::one_unread_extension(
    "one_unread_extension",
    vec![line("cdt", Some("rAIConditionTree"), 2, Some(6))],
    "classes read: 0 with files; classes with files and no reader: 1 (2 files); \
     extensions with no class: 0 (0 files)"
)]
#[case::an_extension_with_no_dti_class(
    "no_dti_class",
    vec![line("", None, 1, Some(3)), line("txt", None, 1, Some(3))],
    "classes read: 0 with files; classes with files and no reader: 0 (0 files); \
     extensions with no class: 2 (2 files)"
)]
#[case::a_read_class_beside_an_unread_one(
    "read_beside_unread",
    vec![line("cdt", Some("rAIConditionTree"), 1, Some(3))],
    "classes read: 1 with files; classes with files and no reader: 1 (1 files); \
     extensions with no class: 0 (0 files)"
)]
#[case::an_unread_file_that_does_not_read(
    "an_unread_file_that_fails",
    vec![line("cdt", Some("rAIConditionTree"), 2, None)],
    "classes read: 0 with files; classes with files and no reader: 1 (2 files); \
     extensions with no class: 0 (0 files)"
)]
fn verify_lists_the_extensions_no_reader_handles(
    #[case] rom: &str,
    #[case] unread: Vec<UnreadExtension>,
    #[case] summary: &str,
) {
    let (report, out) = report(rom);
    assert_eq!(report.unread, unread);
    assert_eq!(
        verify::unread(Path::new(rom), &FILES).expect("the folder lists"),
        unread
    );
    assert!(out.lines().any(|line| line == summary), "{out}");
    assert_eq!(report.failures(), 0, "{out}");
}

#[rstest]
#[case::a_classed_extension("one_unread_extension", "unread\tcdt\trAIConditionTree\t2\t6")]
#[case::no_extension("no_dti_class", "unread\t-\tno class\t1\t3")]
#[case::bytes_unknown("an_unread_file_that_fails", "unread\tcdt\trAIConditionTree\t2\t-")]
fn each_unread_extension_is_a_line_after_the_classes(#[case] rom: &str, #[case] expected: &str) {
    let (_, out) = report(rom);
    let total = out.lines().position(|line| line.starts_with("total\t"));
    let found = out.lines().position(|line| line == expected);
    assert!(total < found && found.is_some(), "{out}");
}

#[test]
fn an_archive_is_read_not_unread() {
    let (report, _) = report("an_archive");
    assert_eq!(report.unread, vec![]);
}

/// rAIFSM's line: its files, those read, those round-tripped, and the start of its first
/// failure.
#[derive(Debug)]
struct FsmLine {
    files: usize,
    read: usize,
    round_tripped: usize,
    failure: Option<&'static str>,
}

const fn fsm(files: usize, read: usize, round_tripped: usize) -> FsmLine {
    FsmLine {
        files,
        read,
        round_tripped,
        failure: None,
    }
}

#[rstest]
#[case::a_spelled_id_in_upper_case("a_spelled_id_in_upper_case", fsm(1, 1, 1), vec![])]
#[case::a_spelled_id_in_lower_case("a_spelled_id_in_lower_case", fsm(1, 1, 1), vec![])]
#[case::a_spelled_id_beside_its_extension(
    "a_spelled_id_beside_its_extension",
    fsm(2, 2, 2),
    vec![]
)]
#[case::a_spelled_id_with_no_reader(
    "a_spelled_id_with_no_reader",
    fsm(0, 0, 0),
    vec![line("785E6622", Some("rAIConditionTree"), 1, Some(3))]
)]
#[case::eight_digits_no_class_has(
    "eight_digits_no_class_has",
    fsm(0, 0, 0),
    vec![line("00000000", None, 1, Some(3))]
)]
#[case::seven_and_nine_digits(
    "seven_and_nine_digits",
    fsm(0, 0, 0),
    vec![line("66B4561", None, 1, Some(3)), line("66B456100", None, 1, Some(3))]
)]
#[case::a_spelled_id_that_does_not_read(
    "a_spelled_id_that_does_not_read",
    FsmLine { failure: Some("bad.66B45610: "), ..fsm(1, 0, 0) },
    vec![]
)]
fn an_extension_spelling_a_dti_id_is_read_as_its_class(
    #[case] rom: &str,
    #[case] fsm: FsmLine,
    #[case] unread: Vec<UnreadExtension>,
) {
    let (report, out) = report(rom);
    let line = report
        .classes
        .iter()
        .find(|class| class.class == "rAIFSM")
        .expect("rAIFSM has a line");
    assert_eq!(
        (line.files, line.read, line.round_tripped),
        (fsm.files, fsm.read, fsm.round_tripped),
        "{out}"
    );
    match fsm.failure {
        Some(start) => assert!(
            line.first_failure
                .as_deref()
                .is_some_and(|why| why.starts_with(start)),
            "{out}"
        ),
        None => assert_eq!(line.first_failure, None, "{out}"),
    }
    assert_eq!(report.unread, unread);
}

#[test]
fn report_with_sizes_skips_reading_unread_files_and_report_fs_reads_metadata() {
    let files = Files {
        walk: |_| Ok(vec![PathBuf::from("a/video.wmv"), PathBuf::from("q.fsm")]),
        read: |path| {
            if path.extension().is_some_and(|ext| ext == "wmv") {
                return Err(io::Error::other("unread files must not be read"));
            }
            fake_read(path)
        },
    };
    let report = verify::report_with_sizes(
        Path::new("."),
        Layout::Pc,
        Recompression::Skip,
        Entries::Skip,
        &files,
        |_| Ok(1_940_247_678),
    )
    .expect("report succeeds without reading .wmv");
    assert_eq!(
        report.unread,
        vec![line("wmv", None, 1, Some(1_940_247_678))]
    );

    let root = tempfile::tempdir().expect("tempdir");
    std::fs::write(root.path().join("intro.wmv"), [0u8; 42]).expect("write wmv");
    let fs_report = verify::report_fs(root.path(), Layout::Pc, Recompression::Skip, Entries::Skip)
        .expect("report_fs succeeds");
    assert_eq!(fs_report.unread, vec![line("wmv", None, 1, Some(42))]);
}
