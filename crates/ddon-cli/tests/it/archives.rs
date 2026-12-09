//! `extract` and `verify` through the CLI's `run`, over a folder of archives the schema writes
//! in a temporary folder of each test's own.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::container::{
    Archive, Cipher, Ciphering, Entry, EntryName, IdList, ResourceArchive,
};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use rstest::rstest;
use std::path::Path;
use tempfile::TempDir;

const TEXTURE: u32 = 0x241f_5deb;

fn cipher() -> Cipher {
    Cipher::pc().expect("the PC key suits Blowfish")
}

/// A client folder: `stage/st0100.arc` with a texture and a table, `ids.arc`, and when asked a
/// file that is not an archive.
fn client(with_bad: bool) -> TempDir {
    let root = tempfile::tempdir().expect("a temporary folder");
    let mut archive = ResourceArchive::new(Ciphering::Blowfish);
    for (path, type_id, data) in [
        ("ui\\icon", TEXTURE, &b"texture bytes"[..]),
        ("param\\table", 0x4046_f1e1, &b"table bytes"[..]),
    ] {
        let name = EntryName {
            path,
            type_id,
            quality: 2,
        };
        archive
            .entries
            .push(Entry::new(name, data).expect("a short path"));
    }
    archive.relayout().expect("it fits");
    let files = [
        ("stage/st0100.arc", Archive::Resources(archive)),
        ("ids.arc", Archive::Ids(IdList::new(vec![1]))),
    ];
    std::fs::create_dir(root.path().join("stage")).expect("a folder");
    for (name, archive) in files {
        let bytes = archive.write(&cipher()).expect("it writes");
        std::fs::write(root.path().join(name), bytes).expect("a file");
    }
    if with_bad {
        std::fs::write(root.path().join("bad.arc"), b"ARCX").expect("a file");
    }
    root
}

fn run_args(args: &[&str]) -> (Result<(), Failure>, String) {
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut out = Vec::new();
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let result = run(argv, &context, &mut out);
    (result, String::from_utf8(out).expect("UTF-8"))
}

fn text(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 temporary path")
}

#[rstest]
#[case::without_recompression(&[][..], "ARCC\t2\t2\t-\nARCS\t0\t0\t-\n")]
#[case::with_recompression(&["--recompress"][..], "ARCC\t2\t2\t2\nARCS\t0\t0\t0\n")]
fn verify_reports_each_archive_format_beside_the_classes(
    #[case] flags: &[&str],
    #[case] entries: &str,
) {
    let root = client(false);
    let mut args = vec!["verify", text(root.path())];
    args.extend(flags);
    let (result, output) = run_args(&args);
    assert!(result.is_ok(), "{output}");
    for line in [
        "rArchive\tARCC\t1\t1\t1\t-\t0\t-",
        "rArchive\tARCS\t1\t1\t1\t-\t0\t-",
        "total\t-\t2\t2\t2\t-\t0\t-",
    ] {
        assert!(
            output.lines().any(|found| found == line),
            "{line}: {output}"
        );
    }
    let archives = output
        .split_once("archive format\tentries\tinflated\treproduced\n")
        .and_then(|(_, rest)| rest.split_once("lead: "))
        .map(|(archives, _)| archives);
    assert_eq!(archives, Some(entries), "{output}");
}

#[rstest]
#[case::as_containers_only(&[][..], false)]
#[case::entries_by_class(&["--entries"][..], true)]
fn verify_reads_the_entries_by_class_when_asked(#[case] flags: &[&str], #[case] census: bool) {
    let root = client(false);
    let mut args = vec!["verify", text(root.path())];
    args.extend(flags);
    let (_, output) = run_args(&args);
    let header = output
        .lines()
        .any(|line| line.starts_with("entry\tclass\t"));
    assert_eq!(header, census, "{output}");
}

#[test]
fn verify_lists_what_it_finds_and_fails() {
    let root = client(true);
    let (result, output) = run_args(&["verify", text(root.path())]);
    assert!(matches!(result, Err(Failure::Findings(1))), "{output}");
    let unknown = output
        .lines()
        .find(|line| line.starts_with("rArchive\tunknown\t"))
        .expect("a row for the unreadable archive");
    assert!(
        unknown.starts_with("rArchive\tunknown\t1\t0\t0\t-\t0\tbad.arc: "),
        "{unknown}"
    );
    assert!(output.contains("\nfinding\tbad.arc\t"), "{output}");
}

#[rstest]
#[case::verify("verify", 0)]
#[case::extract("extract", 1)]
fn a_missing_folder_fails_naming_it(#[case] command: &str, #[case] outputs: usize) {
    let root = tempfile::tempdir().expect("a temporary folder");
    let missing = root.path().join("none");
    let mut args = vec![command, text(&missing)];
    args.extend(std::iter::repeat_n(text(root.path()), outputs));
    let (result, _) = run_args(&args);
    let failure = result.expect_err("there is no folder");
    assert!(failure.to_string().contains("none"), "{failure}");
}

const ICON: (&str, &[u8]) = ("stage/st0100/ui/icon.tex", b"texture bytes");
const TABLE: (&str, &[u8]) = ("stage/st0100/param/table.ajp", b"table bytes");

/// The manifest `extract` writes beside the folder of an unfiltered extraction.
const MANIFEST: &str = "stage/st0100.arc.json";
/// The manifest of the ARCS file, which has no folder.
const IDS_MANIFEST: &str = "ids.arc.json";

#[rstest]
#[case::everything(None, &[ICON, TABLE][..], &[MANIFEST, IDS_MANIFEST][..])]
#[case::textures(Some("**/*.tex"), &[ICON][..], &[][..])]
#[case::nothing(Some("none/**"), &[][..], &[][..])]
fn extract_writes_the_entries_the_filter_takes(
    #[case] filter: Option<&str>,
    #[case] written: &[(&str, &[u8])],
    #[case] manifests: &[&str],
) {
    let count = written.len();
    let root = client(false);
    let out = tempfile::tempdir().expect("a temporary folder");
    let mut args = vec!["extract", text(root.path()), text(out.path())];
    if let Some(filter) = filter {
        args.extend(["--filter", filter]);
    }
    let (result, output) = run_args(&args);
    assert!(result.is_ok(), "{output}");
    assert_eq!(output, format!("archives\t2\nentries\t{count}\n"));
    for &(path, expected) in written {
        assert_eq!(
            std::fs::read(out.path().join(path)).expect("the entry is written"),
            expected
        );
    }
    for manifest in manifests {
        assert!(out.path().join(manifest).is_file(), "{manifest}");
    }
    let files = walk_files(out.path());
    assert_eq!(files, count + manifests.len());
}

fn walk_files(root: &Path) -> usize {
    std::fs::read_dir(root)
        .expect("the folder reads")
        .map(|entry| entry.expect("an entry").path())
        .map(|path| if path.is_dir() { walk_files(&path) } else { 1 })
        .sum()
}

#[test]
fn extract_names_an_archive_it_cannot_read_and_fails() {
    let root = client(true);
    let out = tempfile::tempdir().expect("a temporary folder");
    let (result, output) = run_args(&["extract", text(root.path()), text(out.path())]);
    assert!(matches!(result, Err(Failure::Findings(1))), "{output}");
    assert!(
        output.contains("entries\t2\nfinding\tbad.arc\t"),
        "{output}"
    );
}

#[test]
fn an_invalid_filter_is_a_usage_error() {
    let (result, _) = run_args(&["extract", "a", "b", "--filter", "a[b"]);
    assert!(matches!(result, Err(Failure::Usage(_))));
}

/// What `index` runs over: no cache file, or the one its first run wrote.
#[derive(Debug, Clone, Copy)]
enum Runs {
    /// One run, with no cache.
    Uncached,
    /// One run, writing the cache.
    First,
    /// A second run over the cache the first wrote, which lists the archives whose table read.
    Second,
    /// A second run over the cache that walks the folder again.
    Rescan,
}

#[rstest]
#[case::without_a_cache(Runs::Uncached, true, None)]
#[case::writing_the_cache(Runs::First, true, Some("tables\t0 cached\t2 read"))]
#[case::from_the_cache(Runs::Second, false, Some("tables\t2 cached\t0 read"))]
#[case::rescanning_over_the_cache(Runs::Rescan, true, Some("tables\t2 cached\t0 read"))]
fn index_counts_the_tree_s_records_and_reuses_its_cache(
    #[case] runs: Runs,
    #[case] lists_the_bad_archive: bool,
    #[case] tables: Option<&str>,
) {
    let root = client(true);
    let rom = root.path().join("rom");
    std::fs::create_dir(&rom).expect("a folder");
    for name in ["stage", "ids.arc", "bad.arc"] {
        std::fs::rename(root.path().join(name), rom.join(name)).expect("a move");
    }
    let cache = root.path().join("index.cache");
    let mut args = vec!["index", "--dir", text(&rom)];
    if !matches!(runs, Runs::Uncached) {
        args.extend(["--cache", text(&cache)]);
    }
    if matches!(runs, Runs::Second | Runs::Rescan) {
        let (first, output) = run_args(&args);
        assert!(first.is_ok(), "{output}");
    }
    if matches!(runs, Runs::Rescan) {
        args.push("--rescan");
    }
    let (result, output) = run_args(&args);
    assert!(result.is_ok(), "{output}");
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(
        lines[..6],
        [
            "archives\t1",
            "loose\t0",
            "id lists\t1",
            "records\t2",
            "kept\t2\t2 extensions",
            "skipped\t0\t0 extensions",
        ]
    );
    let bad = lines
        .iter()
        .any(|line| line.starts_with("unindexed\tbad.arc\t"));
    assert_eq!(bad, lists_the_bad_archive, "{output}");
    let found = lines
        .iter()
        .copied()
        .find(|line| line.starts_with("tables"));
    assert_eq!(found, tables);
    // A rescan names the archives the cache has no table of: the bad archive, whose table
    // never reads, each time.
    let added: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| line.starts_with("added\t"))
        .collect();
    let expected: &[&str] = if matches!(runs, Runs::Rescan) {
        &["added\tbad.arc"]
    } else {
        &[]
    };
    assert_eq!(added, expected);
}

#[test]
fn index_includes_native_archives_and_general_loose_files() {
    let root = client(false);
    let rom = root.path().join("rom");
    std::fs::create_dir(&rom).expect("rom");
    for name in ["stage", "ids.arc"] {
        std::fs::rename(root.path().join(name), rom.join(name)).expect("move");
    }
    std::fs::create_dir_all(root.path().join("sa/DX9")).expect("sa");
    std::fs::create_dir_all(root.path().join("system/texture")).expect("system");
    std::fs::create_dir_all(root.path().join("movie")).expect("movie");
    std::fs::write(root.path().join("sa/DX9/root.arc"), {
        let mut archive = ResourceArchive::new(Ciphering::Blowfish);
        archive.entries.push(
            Entry::new(
                EntryName {
                    path: "sc\\DX9\\root",
                    type_id: 0x0000_1234,
                    quality: 2,
                },
                b"spkg",
            )
            .expect("entry"),
        );
        archive.relayout().expect("relayout");
        Archive::Resources(archive).write(&cipher()).expect("write")
    })
    .expect("native arc");
    std::fs::write(root.path().join("system/texture/cube.tex"), b"tex").expect("tex");
    std::fs::write(root.path().join("movie/intro.wmv"), b"wmv").expect("wmv");
    std::fs::write(root.path().join("sa/DX9/log.txt"), b"txt").expect("txt");

    let (result, output) = run_args(&["index", "--dir", text(root.path())]);
    assert!(result.is_ok(), "{output}");
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(
        lines[..4],
        ["archives\t2", "loose\t1", "id lists\t1", "records\t3",],
        "{output}"
    );
}

#[test]
fn index_skips_rewriting_unchanged_cache_file() {
    let root = client(false);
    let rom = root.path().join("rom");
    std::fs::create_dir(&rom).expect("rom");
    for name in ["stage", "ids.arc"] {
        std::fs::rename(root.path().join(name), rom.join(name)).expect("move");
    }
    let cache = root.path().join("index.cache");
    let (first, out1) = run_args(&["index", "--dir", text(&rom), "--cache", text(&cache)]);
    assert!(first.is_ok(), "{out1}");
    assert!(out1.contains("tables\t0 cached\t2 read"), "{out1}");

    let original_perms = std::fs::metadata(&cache).expect("meta").permissions();
    let mut readonly_perms = original_perms.clone();
    readonly_perms.set_readonly(true);
    std::fs::set_permissions(&cache, readonly_perms).expect("readonly");

    let (second, out2) = run_args(&["index", "--dir", text(&rom), "--cache", text(&cache)]);

    std::fs::set_permissions(&cache, original_perms).expect("writable");

    assert!(second.is_ok(), "{out2}");
    assert!(out2.contains("tables\t2 cached\t0 read"), "{out2}");
}
