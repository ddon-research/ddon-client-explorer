//! The archive index's cache: stamps, version checks, unchanged detection, and 64-byte path
//! preservation across `TableCache::write` and `TableCache::read`.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::container::{
    Archive, Cipher, Ciphering, Entry, EntryName, IdList, ResourceArchive,
};
use ddon_client::index::{
    ArchiveIndex, ByteSource, ClientBuild, Rescan, SourceName, Stamp, TableCache,
};
use ddon_client::source::MemorySource;
use ddon_client::{BuildNumber, Platform};
use ddon_client_test::count::Counted;
use rstest::rstest;
use std::time::Duration;

const TEXTURE: u32 = 0x241f_5deb;
const RENDER_TARGET: u32 = 0x7808_ea10;
const COMMON: &str = "game_common.arc";

fn cipher() -> Cipher {
    Cipher::pc().expect("the PC key suits Blowfish")
}

fn build() -> ClientBuild {
    ClientBuild {
        platform: Platform::Pc,
        number: BuildNumber::new(2_030_004),
    }
}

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

struct Folder {
    source: Counted<MemorySource>,
}

impl Folder {
    fn new(files: Vec<(&str, Vec<u8>)>) -> Self {
        let files = files.into_iter().map(|(path, bytes)| {
            let is_arc = std::path::Path::new(path)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("arc"));
            let name = if is_arc {
                SourceName::Archive(path.to_owned())
            } else {
                SourceName::Loose(path.to_owned())
            };
            (name, bytes)
        });
        Self {
            source: Counted::new(MemorySource::new(build(), files)),
        }
    }

    fn take_read_bytes(&self) -> u64 {
        self.source.bytes_read()
    }

    fn names(&self) -> Vec<SourceName> {
        let mut names = self.source.names().expect("the names list");
        names.reverse();
        names
    }

    fn stamped(&self, modified: u64) -> Vec<(SourceName, Stamp)> {
        self.names()
            .into_iter()
            .map(|name| {
                let stamp = Stamp {
                    modified: Some(Duration::from_secs(modified)),
                    ..self.source.stamp(&name).expect("the file is held")
                };
                (name, stamp)
            })
            .collect()
    }
}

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
            COMMON,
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

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

fn listed(index: &ArchiveIndex) -> Vec<(String, String, u32)> {
    index
        .entries()
        .map(|holder| {
            let archive = index.archive_of(holder).to_owned();
            (archive, holder.info.path_text(), holder.info.type_id)
        })
        .collect()
}

#[derive(Debug, Clone, Copy)]
enum Change {
    NoCache,
    Nothing,
    Resized,
    Touched,
    Removed,
    Added,
}

#[rstest]
#[case::no_cache(Change::NoCache, 0, 3, 3, [&["em/em01.arc", COMMON, "ids.arc"][..], &[], &[]])]
#[case::nothing_changed(Change::Nothing, 3, 0, 3, [&[][..], &[], &[]])]
#[case::an_archive_resized(Change::Resized, 2, 1, 3, [&[][..], &[], &["em/em01.arc"]])]
#[case::an_archive_touched(Change::Touched, 2, 1, 3, [&[][..], &[], &["em/em01.arc"]])]
#[case::an_archive_gone(Change::Removed, 2, 0, 2, [&[][..], &[COMMON], &[]])]
#[case::an_archive_added(Change::Added, 2, 1, 3, [&[COMMON][..], &[], &[]])]
fn a_cached_table_is_taken_while_its_archive_s_stamp_holds(
    #[case] change: Change,
    #[case] reused: usize,
    #[case] read: usize,
    #[case] cached: usize,
    #[case] rescan: [&[&str]; 3],
) {
    let folder = folder();
    let mut before = folder.stamped(1);
    if matches!(change, Change::Added) {
        before.retain(|(name, _)| name.path() != COMMON);
    }
    let first = ArchiveIndex::build_cached(
        &folder.source,
        &before,
        &cipher(),
        TableCache::default(),
        build(),
    );
    let old = match change {
        Change::NoCache => TableCache::default(),
        _ => TableCache::read(&first.cache.write().expect("the cache writes"))
            .expect("the cache reads back"),
    };
    let mut stamped = folder.stamped(1);
    for (name, stamp) in &mut stamped {
        match change {
            Change::Resized if name.path() == "em/em01.arc" => stamp.size += 1,
            Change::Touched if name.path() == "em/em01.arc" => {
                stamp.modified = Some(Duration::from_secs(2));
            }
            _ => {}
        }
    }
    if matches!(change, Change::Removed) {
        stamped.retain(|(name, _)| name.path() != COMMON);
    }
    let before_bytes = folder.take_read_bytes();
    let built = ArchiveIndex::build_cached(&folder.source, &stamped, &cipher(), old, build());
    assert_eq!((built.reused, built.read), (reused, read));
    assert_eq!(built.cache.names().len(), cached);
    let [added, removed, changed] = rescan;
    assert_eq!(
        built.rescan,
        Rescan {
            added: owned(added),
            removed: owned(removed),
            changed: owned(changed),
        }
    );
    if read == 0 {
        assert_eq!(folder.take_read_bytes(), before_bytes);
    }
    assert_eq!(
        built.cache_unchanged(),
        matches!(change, Change::Nothing),
        "change={change:?}"
    );
    let names: Vec<SourceName> = stamped.into_iter().map(|(name, _)| name).collect();
    let direct = ArchiveIndex::build(&folder.source, &names, &cipher(), build());
    assert_eq!(listed(&built.index), listed(&direct));
    assert_eq!(built.index.id_lists(), direct.id_lists());
    assert_eq!(built.index.client_build(), build());
}

#[rstest]
#[case::empty(Vec::new(), "not an index cache")]
#[case::another_file(b"ARC\0\x07\0\x01\0".to_vec(), "not an index cache")]
#[case::prior_version_v2(b"DDONIDX2\x00".to_vec(), "not an index cache")]
#[case::prior_version_v3(b"DDONIDX3\x00".to_vec(), "not an index cache")]
#[case::cut_short(b"DDONIDX4\x05".to_vec(), "does not decode")]
fn a_file_that_is_no_cache_is_refused(#[case] bytes: Vec<u8>, #[case] why: &str) {
    let refused = TableCache::read(&bytes)
        .map(|_| ())
        .map_err(|error| error.to_string());
    assert!(
        matches!(&refused, Err(error) if error.contains(why)),
        "{refused:?}"
    );
}

#[test]
fn table_cache_preserves_full_64_byte_paths_and_detects_loose_changes() {
    let mut full_path = [b'a'; 64];
    full_path[63] = b'z';
    let mut trailing_after_nul = [0u8; 64];
    trailing_after_nul[..4].copy_from_slice(b"ui\\x");
    trailing_after_nul[10..13].copy_from_slice(b"pad");

    let mut arc_bytes = archive(
        Ciphering::Plain,
        &[
            ("placeholder0", TEXTURE, b"p0"),
            ("placeholder1", 0x1234_5678, b"p1"),
        ],
    );
    arc_bytes[8..72].copy_from_slice(&full_path);
    arc_bytes[88..152].copy_from_slice(&trailing_after_nul);

    let source = MemorySource::new(
        build(),
        [
            (SourceName::Archive("plain.arc".to_owned()), arc_bytes),
            (
                SourceName::Loose("sound/se/a.sngw".to_owned()),
                b"OggS".to_vec(),
            ),
        ],
    );
    let names = source.names().expect("names");
    let stamped: Vec<(SourceName, Stamp)> = names
        .iter()
        .map(|name| (name.clone(), source.stamp(name).expect("stamp")))
        .collect();

    let first =
        ArchiveIndex::build_cached(&source, &stamped, &cipher(), TableCache::default(), build());
    assert!(!first.cache_unchanged());
    let decoded = TableCache::read(&first.cache.write().expect("write")).expect("read");
    let warm = ArchiveIndex::build_cached(&source, &stamped, &cipher(), decoded.clone(), build());
    assert!(warm.cache_unchanged());
    assert_eq!((warm.reused, warm.read), (1, 0));

    let direct = ArchiveIndex::build(&source, &names, &cipher(), build());
    let cached_infos: Vec<_> = warm.index.entries().map(|holder| holder.info).collect();
    let direct_infos: Vec<_> = direct.entries().map(|holder| holder.info).collect();
    assert_eq!(cached_infos, direct_infos);

    let without_loose: Vec<(SourceName, Stamp)> = stamped
        .into_iter()
        .filter(|(name, _)| !matches!(name, SourceName::Loose(_)))
        .collect();
    let loose_changed =
        ArchiveIndex::build_cached(&source, &without_loose, &cipher(), decoded, build());
    assert!(!loose_changed.cache_unchanged());
}
