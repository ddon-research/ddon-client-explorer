//! The archive index over a fake folder of synthetic archives: lookups by path and class and by
//! resource key, the fixed order among several holders, the entries read from their stored
//! bytes, the key collisions, and the archives whose table does not read.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::container::{
    Archive, Cipher, Ciphering, Entry, EntryName, IdList, ResourceArchive,
};
use ddon_client::dti::ResPathId;
use ddon_client_fs::{ArchiveIndex, KeyCollision};
use rstest::rstest;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

const TEXTURE: u32 = 0x241f_5deb;
const RENDER_TARGET: u32 = 0x7808_ea10;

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

/// A fake folder: each archive's bytes by its relative path.
struct Folder(BTreeMap<PathBuf, Vec<u8>>);

impl Folder {
    fn new(files: Vec<(&str, Vec<u8>)>) -> Self {
        Self(
            files
                .into_iter()
                .map(|(path, bytes)| (PathBuf::from(path), bytes))
                .collect(),
        )
    }

    fn read(&self, path: &Path, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        let bytes = self
            .0
            .get(path)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        let start = usize::try_from(offset).map_or(bytes.len(), |start| start.min(bytes.len()));
        let end = start.saturating_add(len).min(bytes.len());
        Ok(bytes[start..end].to_vec())
    }

    fn index(&self) -> ArchiveIndex {
        let paths: Vec<PathBuf> = self.0.keys().rev().cloned().collect();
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
