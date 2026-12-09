//! The client folder's archives: the listing, the entries' output paths and the check of
//! every archive, over archives the schema writes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::container::{
    ArcKind, Archive, Cipher, Ciphering, Entry, EntryName, IdList, Recompression, ResourceArchive,
};
use ddon_client_fs::{EscapingPath, Tally, archive_paths, entry_path, verify_archives};
use rstest::rstest;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

fn cipher() -> Cipher {
    Cipher::pc().expect("the PC key suits Blowfish")
}

/// An ARCC file of `count` entries of type `type_id`.
fn arcc(count: usize, type_id: u32) -> Vec<u8> {
    let mut archive = ResourceArchive::new(Ciphering::Blowfish);
    for index in 0..count {
        let path = format!("ui\\e{index}");
        let name = EntryName {
            path: &path,
            type_id,
            quality: 2,
        };
        let data = format!("content {index}").repeat(20);
        archive
            .entries
            .push(Entry::new(name, data.as_bytes()).expect("a short path"));
    }
    archive.relayout().expect("it fits");
    Archive::Resources(archive)
        .write(&cipher())
        .expect("it writes")
}

fn info(path: &str, type_id: u32) -> ddon_client::container::ResourceInfo {
    *Entry::new(
        EntryName {
            path,
            type_id,
            quality: 2,
        },
        b"",
    )
    .expect("a short path")
    .info()
}

#[rstest]
#[case::nested("ui\\icon\\a", "stage/st0100.arc", Ok("stage/st0100/ui/icon/a.tex"))]
#[case::flat("a", "x.arc", Ok("x/a.tex"))]
#[case::forward_slashes("ui/a", "x.arc", Ok("x/ui/a.tex"))]
#[case::leading_separator("\\ui\\a", "x.arc", Ok("x/ui/a.tex"))]
#[case::current_folder("ui\\.\\a", "x.arc", Ok("x/ui/a.tex"))]
#[case::parent_folder("ui\\..\\..\\a", "x.arc", Err(EscapingPath("ui\\..\\..\\a".to_owned())))]
#[case::empty("", "x.arc", Err(EscapingPath(String::new())))]
#[case::separators_only("\\\\", "x.arc", Err(EscapingPath("\\\\".to_owned())))]
fn an_entry_extracts_under_its_archive_s_folder(
    #[case] path: &str,
    #[case] archive: &str,
    #[case] expected: Result<&str, EscapingPath>,
) {
    assert_eq!(
        entry_path(Path::new(archive), &info(path, 0x241f_5deb)),
        expected.map(PathBuf::from)
    );
}

#[test]
fn an_entry_of_an_unknown_class_takes_its_id_as_extension() {
    assert_eq!(
        entry_path(Path::new("x.arc"), &info("a", 0x0000_abcd)),
        Ok(PathBuf::from("x/a.0000abcd"))
    );
}

/// Checks the files `files` names, read from memory; a name it lacks does not read.
fn verify(
    files: &[(&str, Vec<u8>)],
    recompression: Recompression,
) -> ddon_client_fs::ArchiveReport {
    let files: BTreeMap<PathBuf, Vec<u8>> = files
        .iter()
        .map(|(name, bytes)| (PathBuf::from(name), bytes.clone()))
        .collect();
    let mut names: Vec<PathBuf> = files.keys().cloned().collect();
    names.push(PathBuf::from("missing.arc"));
    let read = |path: &Path| {
        files
            .get(path)
            .cloned()
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    };
    verify_archives(&names, read, &cipher(), recompression)
}

fn ids() -> Vec<u8> {
    Archive::Ids(IdList::new(vec![7, 8]))
        .write(&cipher())
        .expect("it writes")
}

#[rstest]
#[case::skip(Recompression::Skip, None)]
#[case::measure(Recompression::Measure, Some(5))]
fn every_archive_is_counted_by_kind(
    #[case] recompression: Recompression,
    #[case] reproduced: Option<usize>,
) {
    let report = verify(
        &[
            ("a.arc", arcc(2, 0x241f_5deb)),
            ("b.arc", arcc(3, 1)),
            ("c.arc", ids()),
            ("d.arc", b"ARCX\x07\x00\x00\x00".to_vec()),
        ],
        recompression,
    );
    let ciphered = Tally {
        files: 2,
        identical: 2,
        entries: 5,
        inflated: 5,
        reproduced,
        ..Tally::default()
    };
    let arcs = Tally {
        files: 1,
        identical: 1,
        reproduced: reproduced.map(|_| 0),
        ..Tally::default()
    };
    let unreadable = Tally {
        files: 2,
        refused: 2,
        reproduced: reproduced.map(|_| 0),
        ..Tally::default()
    };
    let kinds = BTreeMap::from([
        (None, unreadable),
        (Some(ArcKind::Ciphered), ciphered),
        (Some(ArcKind::Ids), arcs),
    ]);
    let mut tallies = report.kinds.clone();
    let first_failure = tallies
        .get_mut(&None)
        .and_then(|tally| tally.first_failure.take())
        .expect("the unreadable files have a first failure");
    assert!(
        first_failure.starts_with("d.arc: malformed record"),
        "{first_failure}"
    );
    assert_eq!(tallies, kinds);
    let findings: Vec<(&Path, &str)> = report
        .findings
        .iter()
        .map(|finding| (finding.archive.as_path(), finding.what.as_str()))
        .collect();
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0].0, Path::new("d.arc"));
    assert!(
        findings[0].1.starts_with("malformed record"),
        "{findings:?}"
    );
    assert_eq!(findings[1].0, Path::new("missing.arc"));
    assert!(findings[1].1.starts_with("not read"), "{findings:?}");
    assert!(!report.passed());
    assert_eq!(report.kept_streams, Vec::new());
}

#[test]
fn a_folder_of_good_archives_passes() {
    let files = [("a.arc", arcc(1, 1))];
    let names = vec![PathBuf::from("a.arc")];
    let read = |path: &Path| {
        files
            .iter()
            .find(|(name, _)| Path::new(name) == path)
            .map(|(_, bytes)| bytes.clone())
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    };
    let report = verify_archives(&names, read, &cipher(), Recompression::Measure);
    assert!(report.passed(), "{report:?}");
}

#[test]
fn the_archives_are_listed_sorted_and_relative_whatever_their_case() {
    let root = tempfile::tempdir().expect("a temporary folder");
    std::fs::create_dir(root.path().join("sub")).expect("a folder");
    for name in ["b.arc", "sub/A.ARC", "c.txt", "a.arc"] {
        std::fs::write(root.path().join(name), b"").expect("a file");
    }
    std::fs::create_dir(root.path().join("folder.arc")).expect("a folder");
    assert_eq!(
        archive_paths(root.path()).expect("the folder lists"),
        ["a.arc", "b.arc", "sub/A.ARC"].map(PathBuf::from).to_vec()
    );
}

#[test]
fn a_missing_folder_does_not_list() {
    let root = tempfile::tempdir().expect("a temporary folder");
    assert!(archive_paths(&root.path().join("none")).is_err());
}

fn stored_zlib(data: &[u8]) -> Vec<u8> {
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for &b in data {
        s1 = (s1 + u32::from(b)) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    let adler = (s2 << 16) | s1;
    let len = u16::try_from(data.len()).expect("small test payload");
    let mut out = vec![0x78, 0x9c, 0x01];
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&(!len).to_le_bytes());
    out.extend_from_slice(data);
    out.extend_from_slice(&adler.to_be_bytes());
    out.resize(out.len().next_multiple_of(8), 0);
    out
}

#[test]
fn parallel_entry_checks_preserve_record_order_in_kept_streams_and_first_failure() {
    let mut archive_a = ResourceArchive::new(Ciphering::Blowfish);
    for index in 0..8 {
        let path = format!("ui\\k{index}");
        let name = EntryName {
            path: &path,
            type_id: 1,
            quality: 2,
        };
        let data = format!("entry {index}").repeat(16);
        let stored = stored_zlib(data.as_bytes());
        archive_a
            .entries
            .push(Entry::with_stream(name, data.as_bytes(), stored).expect("valid stream"));
    }
    archive_a.relayout().expect("fits");
    let bytes_a = Archive::Resources(archive_a)
        .write(&cipher())
        .expect("writes");

    let report = verify(
        &[("b.arc", bytes_a.clone()), ("a.arc", bytes_a)],
        Recompression::Measure,
    );
    let kept: Vec<(&Path, &str)> = report
        .kept_streams
        .iter()
        .map(|f| (f.archive.as_path(), f.what.as_str()))
        .collect();
    let expected: Vec<(&Path, &str)> = ["a.arc", "b.arc"]
        .into_iter()
        .flat_map(|arc| {
            [
                "ui\\k0", "ui\\k1", "ui\\k2", "ui\\k3", "ui\\k4", "ui\\k5", "ui\\k6", "ui\\k7",
            ]
            .into_iter()
            .map(move |entry| (Path::new(arc), entry))
        })
        .collect();
    assert_eq!(kept, expected);
}

#[test]
fn fs_source_discovers_native_archives_and_loose_resources_and_reads_case_insensitively() {
    let root = tempfile::tempdir().expect("tempdir");
    let native = root.path().join("nativePC");
    let rom = native.join("rom");
    std::fs::create_dir_all(rom.join("stage")).expect("rom dir");
    std::fs::create_dir_all(native.join("sa/DX9")).expect("sa dir");
    std::fs::create_dir_all(native.join("system/texture")).expect("system dir");
    std::fs::create_dir_all(native.join("sound/se")).expect("sound dir");
    std::fs::create_dir_all(native.join("movie")).expect("movie dir");

    std::fs::write(rom.join("stage/st0100.arc"), arcc(1, 0x241f_5deb)).expect("rom arc");
    std::fs::write(native.join("sa/DX9/root.arc"), arcc(1, 0x241f_5deb)).expect("sa arc");
    std::fs::write(native.join("system/texture/DefaultCube_CM.tex"), b"cube").expect("tex");
    std::fs::write(native.join("sound/se/a.stqr"), b"stqr").expect("stqr");
    std::fs::write(native.join("movie/fullscreen.rtex"), b"rtex").expect("rtex");
    std::fs::write(native.join("movie/intro.wmv"), b"wmv").expect("wmv");
    std::fs::write(native.join("sa/DX9/log.txt"), b"log").expect("txt");

    let dirs = ddon_client_fs::ClientDirs { native, rom };
    let source = ddon_client_fs::FsSource::client(&dirs);
    let names = ddon_client::index::ByteSource::names(&source).expect("names");
    assert_eq!(
        names,
        vec![
            ddon_client::index::SourceName::Archive("stage/st0100.arc".to_owned()),
            ddon_client::index::SourceName::NativeArchive("sa/DX9/root.arc".to_owned()),
            ddon_client::index::SourceName::Loose("movie/fullscreen.rtex".to_owned()),
            ddon_client::index::SourceName::Loose("sound/se/a.stqr".to_owned()),
            ddon_client::index::SourceName::Loose("system/texture/DefaultCube_CM.tex".to_owned()),
        ]
    );
    let read = ddon_client::index::ByteSource::read(
        &source,
        &ddon_client::index::SourceName::Loose("SYSTEM\\TEXTURE\\defaultcube_cm.TEX".to_owned()),
    )
    .expect("case-insensitive read");
    assert_eq!(read, b"cube");

    let mut query = names.clone();
    query.push(ddon_client::index::SourceName::Archive(
        "missing.arc".to_owned(),
    ));
    let stamped = ddon_client_fs::stamps(&source, &query);
    assert_eq!(stamped.len(), names.len());
    assert_eq!(
        stamped
            .iter()
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>(),
        names
    );
    assert_eq!(
        ddon_client::index::ByteSource::stamps(&source, &query),
        stamped
    );
    let shared = std::sync::Arc::new(source);
    assert_eq!(
        ddon_client::index::ByteSource::stamps(&shared, &query),
        stamped
    );
}

#[test]
fn archive_paths_sorts_nested_subdirectories_deterministically() {
    let root = tempfile::tempdir().expect("tempdir");
    for dir in ["a/b", "z/y"] {
        std::fs::create_dir_all(root.path().join(dir)).expect("dir");
    }
    for file in [
        "z/y/x.arc",
        "a/b/c.arc",
        "a/b.arc",
        "a.arc",
        "a/b/ignore.txt",
    ] {
        std::fs::write(root.path().join(file), b"").expect("file");
    }
    assert_eq!(
        archive_paths(root.path()).expect("lists"),
        ["a/b/c.arc", "a/b.arc", "a.arc", "z/y/x.arc"]
            .map(PathBuf::from)
            .to_vec()
    );
}
