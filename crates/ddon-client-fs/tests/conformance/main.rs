//! Conformance of the client folder on the real client folder `DDON_CLIENT_DIR` names (its
//! `nativePC/rom`). Each family's own checks are in its module. Without the folder each test
//! reports `unavailable` and checks nothing.
//!
//! A test that walks the folder's files is a milestone row, `#[ignore = "milestone: …"]` with
//! what it walks: it runs only when the whole suite does. The other rows read named files.

/// What the rows share, from the test kit.
mod support {
    pub(crate) use ddon_client_test::conformance::*;
}

use ddon_client_fs::verify::{self, Files, UnreadTally};
use std::collections::BTreeSet;
use support::{WALKED, walked};

/// The classes that have files under `rom` and no reader, one per line: the row fails on a class
/// with files and no reader that the list does not name, and on a line whose class has a reader
/// or no file, so the list holds exactly the classes still unread.
const UNREAD_CLASSES: &str = include_str!("unread.txt");

#[test]
fn the_classes_with_files_and_no_reader_are_the_listed_ones() {
    let Some((rom, _)) = walked() else {
        return;
    };
    let files = Files {
        walk: |_| Ok(WALKED.get().cloned().unwrap_or_default()),
        read: |path| std::fs::read(path),
    };
    let unread = verify::unread(&rom, &files).expect("the folder lists");
    for line in &unread {
        eprintln!(
            "conformance: unread: .{} {}: {} files",
            line.extension,
            line.class.unwrap_or("no class"),
            line.files
        );
    }
    let tally = UnreadTally::of(&unread);
    eprintln!(
        "conformance: classes with files and no reader: {} ({} files); extensions with no \
         class: {} ({} files)",
        tally.classes, tally.class_files, tally.unclassed, tally.unclassed_files
    );
    let listed: BTreeSet<&str> = UNREAD_CLASSES.lines().collect();
    let found: BTreeSet<&str> = unread.iter().filter_map(|line| line.class).collect();
    let read: Vec<&str> = listed.difference(&found).copied().collect();
    let unlisted: Vec<&str> = found.difference(&listed).copied().collect();
    assert!(
        unlisted.is_empty() && read.is_empty(),
        "classes with files and no reader that `unread.txt` does not list: {unlisted:?}; \
         classes it lists that have a reader or no file: {read:?}"
    );
}
