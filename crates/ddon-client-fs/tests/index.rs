//! The archive index over a fake folder of synthetic archives: lookups by path and class and by
//! resource key, the fixed order among several holders, the entries read from their stored
//! bytes alone, the tables read from the archives' first bytes alone, the key collisions, the
//! archives whose table does not read, the records a resource tree keeps and leaves out, and
//! the tables a cache keeps under their archives' stamps.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::container::{
    Archive, Cipher, Ciphering, Entry, EntryName, IdList, ResourceArchive,
};
use ddon_client::dti::ResPathId;
use ddon_client_fs::{ArchiveIndex, KeyCollision, Stamp, TableCache};
use rstest::rstest;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

const TEXTURE: u32 = 0x241f_5deb;
const RENDER_TARGET: u32 = 0x7808_ea10;
/// rArchive, whose extension `arc` no class in the catalog has.
const ARCHIVE: u32 = 0x7385_0d05;

fn cipher() -> Cipher {
    Cipher::pc().expect("the PC key suits Blowfish")
}

/// An archive of `entries` (path, class, content).
fn archive(ciphering: Ciphering, entries: &[(&str, u32, &[u8])]) -> Vec<u8> {
    let mut archive = ResourceArchive::new(ciphering);
    for &(path, type_id, data) in entries {
        let name = EntryName {
            path,
            type_id,
            quality: 2,
        };
        archive
            .entries
            .push(Entry::new(name, data).expect("the entry compresses"));
    }
    archive.relayout().expect("the archive lays out");
    Archive::Resources(archive)
        .write(&cipher())
        .expect("the archive writes")
}

/// A fake folder: each archive's bytes by its relative path, and how many bytes its reads
/// have returned.
struct Folder {
    files: BTreeMap<PathBuf, Vec<u8>>,
    read_bytes: AtomicUsize,
}

impl Folder {
    fn new(files: Vec<(&str, Vec<u8>)>) -> Self {
        Self {
            files: files
                .into_iter()
                .map(|(path, bytes)| (PathBuf::from(path), bytes))
                .collect(),
            read_bytes: AtomicUsize::new(0),
        }
    }

    fn read(&self, path: &Path, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        let bytes = self
            .files
            .get(path)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        let start = usize::try_from(offset).map_or(bytes.len(), |start| start.min(bytes.len()));
        let end = start.saturating_add(len).min(bytes.len());
        self.read_bytes.fetch_add(end - start, Ordering::Relaxed);
        Ok(bytes[start..end].to_vec())
    }

    /// How many bytes the reads have returned since the last call.
    fn take_read_bytes(&self) -> usize {
        self.read_bytes.swap(0, Ordering::Relaxed)
    }

    fn index(&self) -> ArchiveIndex {
        let paths: Vec<PathBuf> = self.files.keys().rev().cloned().collect();
        ArchiveIndex::build(
            &paths,
            &|path, offset, len| self.read(path, offset, len),
            &cipher(),
        )
    }

    /// The content of `path`'s texture as the index resolves it with `own` first.
    fn resolved(&self, path: &str, own: Option<&str>) -> Option<(String, Vec<u8>)> {
        let index = self.index();
        let holder = index.resolve(path, TEXTURE, own.map(Path::new))?;
        let content = index
            .read_entry(
                holder,
                &|path, offset, len| self.read(path, offset, len),
                &cipher(),
            )
            .expect("the entry reads");
        Some((index.archive_of(holder).display().to_string(), content))
    }
}

/// Two archives: `em/em01.arc` (ARCC) and `game_common.arc` (ARC), which share one texture
/// with other content, and an ARCS file.
fn folder() -> Folder {
    Folder::new(vec![
        (
            "em/em01.arc",
            archive(
                Ciphering::Blowfish,
                &[
                    ("em\\own_BM", TEXTURE, b"own"),
                    ("common\\shared_BM", TEXTURE, b"em's copy"),
                    ("scr\\sky\\Cube_CM", RENDER_TARGET, b"target"),
                ],
            ),
        ),
        (
            "game_common.arc",
            archive(
                Ciphering::Plain,
                &[
                    ("common\\shared_BM", TEXTURE, b"common's copy"),
                    ("common\\only_BM", TEXTURE, b"only here"),
                ],
            ),
        ),
        (
            "ids.arc",
            Archive::Ids(IdList::new(vec![7]))
                .write(&cipher())
                .expect("the list writes"),
        ),
    ])
}

#[rstest]
#[case::in_the_own_archive("em\\own_BM", Some("em/em01.arc"), Some(("em/em01.arc", "own")))]
#[case::only_in_another("common\\only_BM", Some("em/em01.arc"), Some(("game_common.arc", "only here")))]
#[case::in_two_the_own_first("common\\shared_BM", Some("game_common.arc"), Some(("game_common.arc", "common's copy")))]
#[case::in_two_sorted_order("common\\shared_BM", None, Some(("em/em01.arc", "em's copy")))]
#[case::any_ascii_case("COMMON\\Only_bm", None, Some(("game_common.arc", "only here")))]
#[case::own_archive_named_with_backslashes("em\\own_BM", Some("EM\\em01.arc"), Some(("em/em01.arc", "own")))]
#[case::held_as_another_class("scr\\sky\\Cube_CM", None, None)]
#[case::nowhere("common\\absent_BM", Some("em/em01.arc"), None)]
fn a_texture_resolves_in_the_fixed_order(
    #[case] path: &str,
    #[case] own: Option<&str>,
    #[case] expected: Option<(&str, &str)>,
) {
    let expected = expected.map(|(archive, content)| {
        (
            PathBuf::from(archive).display().to_string(),
            content.as_bytes().to_vec(),
        )
    });
    assert_eq!(folder().resolved(path, own), expected);
}

#[test]
fn the_index_counts_its_records_and_lists_every_class_of_a_path() {
    let index = folder().index();
    assert_eq!(index.archives().len(), 2);
    assert_eq!(index.records(), 5);
    assert_eq!(index.id_lists(), 1);
    assert_eq!(index.unindexed(), []);
    let classes: Vec<u32> = index
        .holders_of_path("scr\\sky\\cube_cm")
        .iter()
        .map(|holder| holder.info.type_id)
        .collect();
    assert_eq!(classes, [RENDER_TARGET]);
    assert_eq!(index.holders("common\\shared_BM", TEXTURE).len(), 2);
    let key = ResPathId::of(TEXTURE, b"common\\only_BM");
    assert_eq!(index.holders_of_key(key).len(), 1);
}

#[rstest]
#[case::not_an_archive(b"nope".to_vec(), "needs")]
#[case::another_magic(b"ARCX\x07\0\x01\0".to_vec(), "malformed")]
#[case::records_past_the_end(archive(Ciphering::Plain, &[("a", TEXTURE, b"x")])[..20].to_vec(), "needs")]
fn an_archive_whose_table_does_not_read_is_listed(#[case] bytes: Vec<u8>, #[case] why: &str) {
    let folder = Folder::new(vec![("bad.arc", bytes)]);
    let index = folder.index();
    let unindexed = index.unindexed();
    assert_eq!(unindexed.len(), 1);
    assert_eq!(unindexed[0].archive, PathBuf::from("bad.arc"));
    assert!(unindexed[0].why.contains(why), "{}", unindexed[0].why);
}

#[test]
fn a_table_past_the_first_read_is_read_whole() {
    let paths: Vec<String> = (0..900).map(|n| format!("many\\t{n:03}")).collect();
    let entries: Vec<(&str, u32, &[u8])> = paths
        .iter()
        .map(|path| (path.as_str(), TEXTURE, &b"x"[..]))
        .collect();
    let folder = Folder::new(vec![("many.arc", archive(Ciphering::Blowfish, &entries))]);
    let index = folder.index();
    assert_eq!(index.records(), 900);
    assert_eq!(index.holders("many\\t899", TEXTURE).len(), 1);
}

#[test]
fn two_paths_under_one_key_are_both_named() {
    // These two paths have the same CRC-32, so the same jamcrc.
    let folder = Folder::new(vec![(
        "a.arc",
        archive(
            Ciphering::Plain,
            &[
                ("tex/c8058649", TEXTURE, b"one"),
                ("tex/c16006006", TEXTURE, b"two"),
                ("tex/other", TEXTURE, b"three"),
            ],
        ),
    )]);
    let index = folder.index();
    assert_eq!(
        index.collisions(),
        [KeyCollision {
            key: ResPathId::of(TEXTURE, b"tex/c8058649"),
            paths: vec!["tex/c16006006".to_owned(), "tex/c8058649".to_owned()],
        }]
    );
    assert_eq!(
        index
            .holders_of_key(ResPathId::of(TEXTURE, b"tex/c16006006"))
            .len(),
        2
    );
}

/// `len` bytes no compressor shrinks: a xorshift sequence.
fn noise(len: usize) -> Vec<u8> {
    let mut state: u32 = 0x9e37_79b9;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state.to_le_bytes()[0]
        })
        .collect()
}

/// An archive of `small` one-byte textures and four textures of 1 MiB of noise each.
fn large_archive(ciphering: Ciphering, small: usize) -> Vec<u8> {
    let mut paths: Vec<String> = (0..small).map(|n| format!("small\\t{n:04}")).collect();
    let small_paths = paths.len();
    paths.extend((0..4).map(|n| format!("large\\noise{n}_BM")));
    let large = noise(1 << 20);
    let entries: Vec<(&str, u32, &[u8])> = paths
        .iter()
        .enumerate()
        .map(|(at, path)| {
            let content: &[u8] = if at < small_paths { b"x" } else { &large };
            (path.as_str(), TEXTURE, content)
        })
        .collect();
    archive(ciphering, &entries)
}

/// The bytes a table of `records` records takes: the header's 8 and 0x50 per record.
const fn table_len(records: usize) -> usize {
    8 + records * 0x50
}

#[rstest]
#[case::a_table_inside_the_first_read(Ciphering::Plain, 2, 0x1_0000)]
#[case::a_ciphered_table_inside_the_first_read(Ciphering::Blowfish, 2, 0x1_0000)]
#[case::a_table_past_the_first_read(Ciphering::Blowfish, 896, 0x1_0000 + table_len(900))]
fn a_large_archive_is_indexed_from_its_first_bytes(
    #[case] ciphering: Ciphering,
    #[case] small: usize,
    #[case] expected: usize,
) {
    let bytes = large_archive(ciphering, small);
    let size = bytes.len();
    let folder = Folder::new(vec![("large.arc", bytes)]);
    let index = folder.index();
    assert_eq!(index.records(), small + 4);
    let read = folder.take_read_bytes();
    assert_eq!(read, expected);
    assert!(read * 20 < size, "{read} of {size} bytes read");
}

/// What an entry holds.
#[derive(Debug, Clone, Copy)]
enum Content {
    /// Text that deflates to a fraction of its size.
    Compressible,
    /// Noise, which zlib keeps in stored blocks.
    Incompressible,
}

#[rstest]
#[case::compressed_in_an_arc(Ciphering::Plain, Content::Compressible)]
#[case::compressed_in_an_arcc(Ciphering::Blowfish, Content::Compressible)]
#[case::stored_in_an_arc(Ciphering::Plain, Content::Incompressible)]
#[case::stored_in_an_arcc(Ciphering::Blowfish, Content::Incompressible)]
fn one_entry_reads_from_its_stored_bytes_alone(
    #[case] ciphering: Ciphering,
    #[case] content: Content,
) {
    let data = match content {
        Content::Compressible => b"the same line again; ".repeat(4096),
        Content::Incompressible => noise(64 << 10),
    };
    let around = noise(1 << 20);
    let bytes = archive(
        ciphering,
        &[
            ("before_BM", TEXTURE, &around),
            ("entry_BM", TEXTURE, &data),
            ("after_BM", TEXTURE, &around),
        ],
    );
    let folder = Folder::new(vec![("one.arc", bytes)]);
    let index = folder.index();
    let holder = *index
        .holders("entry_BM", TEXTURE)
        .first()
        .expect("the entry is indexed");
    folder.take_read_bytes();
    let read = index
        .read_entry(
            &holder,
            &|path, offset, len| folder.read(path, offset, len),
            &cipher(),
        )
        .expect("the entry reads");
    assert_eq!(read, data);
    let stored = usize::try_from(holder.info.datasize).expect("a datasize fits");
    assert_eq!(folder.take_read_bytes(), stored);
    match content {
        Content::Compressible => assert!(stored * 10 < data.len(), "{stored}"),
        Content::Incompressible => assert!(stored > data.len(), "{stored}"),
    }
}

#[rstest]
#[case::a_catalog_class_s_extension(TEXTURE, &[("tex", 1)], &[])]
#[case::an_extension_no_catalog_class_has(ARCHIVE, &[], &[("arc", 1)])]
#[case::a_class_the_type_table_does_not_know(0x0000_0007, &[], &[("00000007", 1)])]
fn the_tree_keeps_the_catalog_s_extensions_and_counts_the_others(
    #[case] type_id: u32,
    #[case] kept: &[(&str, usize)],
    #[case] skipped: &[(&str, usize)],
) {
    let folder = Folder::new(vec![(
        "a.arc",
        archive(Ciphering::Plain, &[("entry", type_id, b"one")]),
    )]);
    let index = folder.index();
    let tree = index.tree_entries();
    let counts = |pairs: &[(&str, usize)]| -> BTreeMap<String, usize> {
        pairs
            .iter()
            .map(|&(extension, count)| (extension.to_owned(), count))
            .collect()
    };
    assert_eq!(tree.kept_extensions, counts(kept));
    assert_eq!(tree.skipped, counts(skipped));
    assert_eq!(tree.kept.len(), kept.len());
    assert_eq!(tree.skipped_records(), skipped.len());
}

#[test]
fn the_tree_lists_its_records_by_archive_and_then_in_record_order() {
    let index = folder().index();
    let tree = index.tree_entries();
    let listed: Vec<(String, String)> = tree
        .kept
        .iter()
        .map(|holder| {
            (
                index.archive_of(holder).display().to_string(),
                holder.info.path_text(),
            )
        })
        .collect();
    let in_em = PathBuf::from("em/em01.arc").display().to_string();
    let in_common = PathBuf::from("game_common.arc").display().to_string();
    assert_eq!(
        listed,
        [
            (in_em.clone(), "em\\own_BM".to_owned()),
            (in_em.clone(), "common\\shared_BM".to_owned()),
            (in_em, "scr\\sky\\Cube_CM".to_owned()),
            (in_common.clone(), "common\\shared_BM".to_owned()),
            (in_common, "common\\only_BM".to_owned()),
        ]
    );
    assert_eq!(tree.skipped, BTreeMap::new());
}

/// What changed in the folder since its cache was written.
#[derive(Debug, Clone, Copy)]
enum Change {
    /// No cache was written.
    NoCache,
    /// Nothing.
    Nothing,
    /// `em/em01.arc`'s size.
    Resized,
    /// The time `em/em01.arc` last changed.
    Touched,
    /// `game_common.arc` is gone.
    Removed,
}

impl Folder {
    /// Each archive with a stamp of its size and the time `modified`.
    fn stamped(&self, modified: u64) -> Vec<(PathBuf, Stamp)> {
        self.files
            .iter()
            .map(|(path, bytes)| {
                let stamp = Stamp {
                    size: u64::try_from(bytes.len()).expect("a size fits"),
                    modified: Some(Duration::from_secs(modified)),
                };
                (path.clone(), stamp)
            })
            .collect()
    }
}

/// Every record of `index`: its archive, path and class, in the index's order.
fn listed(index: &ArchiveIndex) -> Vec<(PathBuf, String, u32)> {
    index
        .entries()
        .map(|holder| {
            let archive = index.archive_of(holder).to_path_buf();
            (archive, holder.info.path_text(), holder.info.type_id)
        })
        .collect()
}

#[rstest]
#[case::no_cache(Change::NoCache, 0, 3, 3)]
#[case::nothing_changed(Change::Nothing, 3, 0, 3)]
#[case::an_archive_resized(Change::Resized, 2, 1, 3)]
#[case::an_archive_touched(Change::Touched, 2, 1, 3)]
#[case::an_archive_gone(Change::Removed, 2, 0, 2)]
fn a_cached_table_is_taken_while_its_archive_s_stamp_holds(
    #[case] change: Change,
    #[case] reused: usize,
    #[case] read: usize,
    #[case] cached: usize,
) {
    let folder = folder();
    let reader = |path: &Path, offset: u64, len: usize| folder.read(path, offset, len);
    let first = ArchiveIndex::build_cached(
        &folder.stamped(1),
        &reader,
        &cipher(),
        TableCache::default(),
    );
    let old = match change {
        Change::NoCache => TableCache::default(),
        _ => TableCache::read(&first.cache.write().expect("the cache writes"))
            .expect("the cache reads back"),
    };
    let mut stamped = folder.stamped(1);
    let em = PathBuf::from("em/em01.arc");
    for (path, stamp) in &mut stamped {
        match change {
            Change::Resized if *path == em => stamp.size += 1,
            Change::Touched if *path == em => stamp.modified = Some(Duration::from_secs(2)),
            _ => {}
        }
    }
    if matches!(change, Change::Removed) {
        stamped.retain(|(path, _)| path != Path::new("game_common.arc"));
    }
    folder.take_read_bytes();
    let built = ArchiveIndex::build_cached(&stamped, &reader, &cipher(), old);
    assert_eq!((built.reused, built.read), (reused, read));
    assert_eq!(built.cache.archives().len(), cached);
    if read == 0 {
        assert_eq!(folder.take_read_bytes(), 0);
    }
    let paths: Vec<PathBuf> = stamped.into_iter().map(|(path, _)| path).collect();
    let direct = ArchiveIndex::build(&paths, &reader, &cipher());
    assert_eq!(listed(&built.index), listed(&direct));
    assert_eq!(built.index.id_lists(), direct.id_lists());
}

#[rstest]
#[case::empty(Vec::new(), "not an index cache")]
#[case::another_file(b"ARC\0\x07\0\x01\0".to_vec(), "not an index cache")]
#[case::cut_short(b"DDONIDX1\x05".to_vec(), "does not decode")]
fn a_file_that_is_no_cache_is_refused(#[case] bytes: Vec<u8>, #[case] why: &str) {
    let refused = TableCache::read(&bytes)
        .map(|_| ())
        .map_err(|error| error.to_string());
    assert!(
        matches!(&refused, Err(error) if error.contains(why)),
        "{refused:?}"
    );
}
