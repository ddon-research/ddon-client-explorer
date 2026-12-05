//! Opening a client: the index from the cache's list where it holds one, then a rescan of the
//! source's list; from the source's list where it holds none.

use crate::common::{BUILD, MemoryCache, client_of, synthetic};
use ddon_client::container::Cipher;
use ddon_client::index::ByteSource;
use ddon_client::{BuildNumber, Platform};
use ddon_client_fs::{ClientDirs, VersionList};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::count::Counted;
use ddon_client_test::fixture::archive::{ArchiveEntry, texture};
use ddon_gui::client::{self, BuildShown, CacheState};
use rstest::rstest;
use std::path::PathBuf;
use std::sync::Arc;

/// What happened to the client between the cache's write and the opening.
#[derive(Debug, Clone, Copy)]
enum Since {
    NoCache,
    Unchanged,
    OneChanged,
    OneAdded,
    OneRemoved,
    MalformedCache,
}

fn later(since: Since) -> SyntheticClient {
    let base = synthetic();
    match since {
        Since::NoCache | Since::Unchanged | Since::MalformedCache => base,
        Since::OneChanged => base.archive(
            "stage/st01.arc",
            &[
                ArchiveEntry {
                    path: "stage\\st01\\sky",
                    class: "rTexture",
                    bytes: texture(),
                },
                ArchiveEntry {
                    path: "stage\\st01\\ground",
                    class: "rTexture",
                    bytes: texture(),
                },
            ],
        ),
        Since::OneAdded => base.archive(
            "stage/st02.arc",
            &[ArchiveEntry {
                path: "stage\\st02\\sky",
                class: "rTexture",
                bytes: texture(),
            }],
        ),
        Since::OneRemoved => SyntheticClient::pc(BuildNumber::new(BUILD))
            .archive("obj/m01.arc", &crate::common::model_archive()),
    }
}

#[rstest]
#[case::no_cache(Since::NoCache, CacheState::Built { refused: None }, None, 2)]
#[case::an_unchanged_cache(Since::Unchanged, CacheState::Cached { changed: 0 }, Some(CacheState::Rescanned { added: 0, removed: 0, changed: 0 }), 2)]
#[case::one_changed_archive(Since::OneChanged, CacheState::Cached { changed: 1 }, Some(CacheState::Rescanned { added: 0, removed: 0, changed: 0 }), 2)]
#[case::an_added_archive(Since::OneAdded, CacheState::Cached { changed: 0 }, Some(CacheState::Rescanned { added: 1, removed: 0, changed: 0 }), 3)]
#[case::a_removed_archive(Since::OneRemoved, CacheState::Cached { changed: 0 }, Some(CacheState::Rescanned { added: 0, removed: 0, changed: 0 }), 1)]
#[case::a_malformed_cache(Since::MalformedCache, CacheState::Built { refused: Some("not an index cache".to_owned()) }, None, 2)]
fn a_client_opens_from_its_cache_and_rescans(
    #[case] since: Since,
    #[case] opened: CacheState,
    #[case] rescanned: Option<CacheState>,
    #[case] archives: usize,
) {
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let cache = MemoryCache::default();
    match since {
        Since::NoCache => {}
        Since::MalformedCache => *cache.0.lock().expect("the cache locks") = Some(b"no".to_vec()),
        _ => {
            let first = client_of(
                Arc::new(synthetic().source()),
                VersionList::Absent,
                Some(&cache),
            );
            client::open(&first, &cipher).expect("the first index builds");
        }
    }
    let source = Arc::new(Counted::new(later(since).source()));
    let client = client_of(source.clone(), VersionList::Absent, Some(&cache));
    let indexed = client::open(&client, &cipher).expect("the index builds");
    let state = match &indexed.state {
        CacheState::Built { refused: Some(_) } => CacheState::Built {
            refused: Some("not an index cache".to_owned()),
        },
        other => other.clone(),
    };
    assert_eq!(state, opened);
    assert!(cache.bytes().is_some(), "the cache is written");
    if matches!(opened, CacheState::Cached { changed: 0 }) {
        assert_eq!(source.bytes_read(), 0, "an unchanged cache reads no table");
    }
    let last = if let Some(from) = indexed.rescan_from {
        let after = client::rescan(&client, &cipher, Some(from)).expect("the rescan lists");
        assert_eq!(Some(after.state), rescanned);
        after.index
    } else {
        assert_eq!(rescanned, None);
        indexed.index
    };
    assert_eq!(last.archives().len(), archives);
}

#[rstest]
#[case::recorded(Some(b"02030004".to_vec()), "build 02030004")]
#[case::absent(None, "build absent")]
#[case::malformed(Some(b"2.3".to_vec()), "build malformed")]
fn the_build_is_named_from_the_version_list(#[case] list: Option<Vec<u8>>, #[case] shown: &str) {
    let dirs = ClientDirs {
        native: PathBuf::from("client/nativePC"),
        rom: PathBuf::from("client/nativePC/rom"),
    };
    let version = dirs.version_list(|_| list.ok_or_else(|| std::io::ErrorKind::NotFound.into()));
    let build = BuildShown::of(&version);
    assert!(build.to_string().starts_with(shown), "{build}");
    assert_eq!(dirs.platform(), Platform::Pc);
}

#[test]
fn a_build_without_a_version_list_takes_the_name_given() {
    let mut build = BuildShown::of(&VersionList::Absent);
    if let BuildShown::Absent(name) = &mut build {
        name.push_str("pc-benchmark");
    }
    assert_eq!(build.to_string(), "build absent, named pc-benchmark");
}

#[test]
fn one_archive_opens_in_memory_with_no_cache() {
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let bytes = synthetic()
        .source()
        .read(&ddon_client::index::SourceName::Archive(
            "obj/m01.arc".to_owned(),
        ))
        .expect("the archive reads");
    let indexed = client::open(&client::Client::archive("m01.arc", bytes), &cipher)
        .expect("the archive indexes");
    assert_eq!(indexed.state, CacheState::NoCache);
    assert_eq!(indexed.index.records(), 4);
}
