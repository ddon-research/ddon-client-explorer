//! Conformance on the real client folder `DDON_CLIENT_DIR` names: every archive is read,
//! written back to the same bytes, and every entry inflates to its `orgsize`. Without the
//! folder the test reports `unavailable` and checks nothing.
//!
//! On the PC client 02030004 (`nativePC/rom`): 18,918 archives (16,923 ARCC, 1,995 ARCS),
//! 319,556 entries.

use ddon_client::container::{Cipher, Recompression};
use ddon_client_fs::{ClientFolder, archive_paths, verify_archives};

#[test]
fn every_client_archive_round_trips_and_every_entry_inflates() {
    let root = match ClientFolder::from_env() {
        ClientFolder::Available(dirs) => dirs.rom,
        ClientFolder::Unavailable(reason) => {
            eprintln!("conformance: unavailable ({reason})");
            return;
        }
    };
    let paths = archive_paths(&root).expect("the client folder lists");
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let read = |path: &std::path::Path| std::fs::read(root.join(path));
    let report = verify_archives(&paths, read, &cipher, Recompression::Skip);
    for (kind, tally) in &report.kinds {
        eprintln!("conformance: {kind:?} {tally:?}");
    }
    assert!(!paths.is_empty(), "no archive under {}", root.display());
    assert!(report.passed(), "{:#?}", report.findings);
    for tally in report.kinds.values() {
        assert_eq!(tally.identical, tally.files);
        assert_eq!(tally.inflated, tally.entries);
    }
}
