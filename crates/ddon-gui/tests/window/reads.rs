//! What the window reads: a selection reads its record's stored bytes alone, the cache's
//! opening reads no record, and expanding a dependency reads that resource's record once. One
//! archive in memory shows what the same archive in a folder does, and nothing is written but
//! the cache file.

use crate::common::{MemoryCache, at_once, client_of, counted, no_repaint, synthetic};
use ddon_client::index::{ByteSource, SourceName};
use ddon_client::resolve::Status;
use ddon_client::{ClientBuild, Platform};
use ddon_client_fs::{ClientFolder, FsSource, VersionList};
use ddon_gui::client::{CacheFile, Client};
use ddon_gui::content;
use ddon_gui::state::State;
use rstest::rstest;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn opened(client: Client) -> State {
    let mut state = State::new(at_once(), no_repaint()).expect("the cipher keys");
    state.open(client);
    state.receive();
    state
}

fn entry_at(state: &State, path: &str) -> usize {
    state
        .tree
        .entries
        .iter()
        .position(|entry| entry.slashed() == path)
        .expect("the tree holds the path")
}

const MODEL: &str = "obj/m01.arc";

#[rstest]
#[case::a_texture("obj/m01/m01_BM.tex")]
#[case::a_material("obj/m01/m01.mrl")]
fn selecting_a_record_reads_its_stored_bytes_alone(#[case] path: &str) {
    let source = counted(&synthetic());
    let cache = MemoryCache::default();
    let mut state = opened(client_of(source.clone(), VersionList::Absent, Some(&cache)));
    let before = source.tallies();
    let at = entry_at(&state, path);
    state.select(at);
    state.receive();
    let stored = datasize(&state.tree.entries[at]);
    let selected = state.selected.as_ref().expect("the record is selected");
    assert_eq!(selected.stored(), stored);
    let model = SourceName::Archive(MODEL.to_owned());
    let read = source.tally(&model);
    let was = before.get(&model).copied().unwrap_or_default();
    assert_eq!(
        (read.reads - was.reads, read.bytes - was.bytes),
        (1, stored)
    );
    assert_eq!(
        source.tally(&SourceName::Archive("stage/st01.arc".to_owned())),
        before
            .get(&SourceName::Archive("stage/st01.arc".to_owned()))
            .copied()
            .unwrap_or_default(),
        "no other archive is read"
    );
}

#[test]
fn opening_from_the_cache_reads_no_record() {
    let cache = MemoryCache::default();
    let _first = opened(client_of(
        Arc::new(synthetic().source()),
        VersionList::Absent,
        Some(&cache),
    ));
    let source = counted(&synthetic());
    let state = opened(client_of(source.clone(), VersionList::Absent, Some(&cache)));
    assert_eq!(state.tree.entries.len(), 4);
    assert_eq!(source.bytes_read(), 0);
}

#[test]
fn expanding_a_dependency_reads_its_record_once() {
    let source = counted(&synthetic());
    let mut state = opened(client_of(source.clone(), VersionList::Absent, None));
    state.select(entry_at(&state, "obj/m01/m01.mrl"));
    state.receive();
    let after_select = source.tally(&SourceName::Archive(MODEL.to_owned()));
    let root = state
        .dependencies
        .as_ref()
        .expect("the dependencies are read");
    let children = root
        .children
        .clone()
        .expect("the root is expanded")
        .expect("the material's references read");
    assert_eq!(children.len(), 2);
    assert!(
        children
            .iter()
            .all(|child| child.status() == Status::Resolved)
    );
    assert_eq!(
        root.completeness().resolved,
        3,
        "the material and its two textures"
    );
    assert_eq!(
        source.tally(&SourceName::Archive(MODEL.to_owned())),
        after_select,
        "the root's references come from the bytes already read"
    );
    for at in 0..children.len() {
        state.expand(&[at]);
        state.receive();
    }
    let expanded = source.tally(&SourceName::Archive(MODEL.to_owned()));
    let textures: u64 = ["obj/m01/m01_BM.tex", "obj/m01/m01_NM.tex"]
        .iter()
        .map(|path| datasize(&state.tree.entries[entry_at(&state, path)]))
        .sum();
    assert_eq!(
        (
            expanded.reads - after_select.reads,
            expanded.bytes - after_select.bytes
        ),
        (2, textures)
    );
}

/// Writes `files` (each a path under `root` and its bytes) under `root`.
fn write_all(root: &Path, files: &[(String, Vec<u8>)]) {
    for (path, bytes) in files {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().expect("a file has a folder"))
            .expect("the folder is made");
        std::fs::write(file, bytes).expect("the file writes");
    }
}

/// Every file under `root`, by its path, with its bytes.
fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).expect("the folder lists") {
            let path = entry.expect("the entry reads").path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let bytes = std::fs::read(&path).expect("the file reads");
                files.insert(path, bytes);
            }
        }
    }
    files
}

fn file_cache(path: PathBuf) -> CacheFile {
    let read = path.clone();
    CacheFile {
        read: Box::new(move || std::fs::read(&read)),
        write: Box::new(move |bytes| std::fs::write(&path, bytes)),
    }
}

#[test]
fn a_folder_s_client_is_never_written_and_one_archive_reads_as_in_the_folder() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let install = scratch.path().join("install");
    let files: Vec<(String, Vec<u8>)> = synthetic()
        .install_files()
        .into_iter()
        .map(|file| (file.path, file.bytes))
        .collect();
    write_all(&install, &files);
    let cache_dir = scratch.path().join("cache");
    std::fs::create_dir_all(&cache_dir).expect("the cache folder is made");
    let before = snapshot(&install);
    let dirs = match ClientFolder::resolve(
        Some(install.join("nativePC").into_os_string()),
        Path::is_dir,
    ) {
        ClientFolder::Available(dirs) => Some(dirs),
        ClientFolder::Unavailable(_) => None,
    }
    .expect("the folder resolves");
    let folder = Client {
        name: "install".to_owned(),
        source: Arc::new(FsSource::client(&dirs)),
        build: ClientBuild {
            platform: Platform::Pc,
            number: None,
        },
        version: dirs.version_list(|path| std::fs::read(path)),
        cache: Some(file_cache(cache_dir.join("index.idx"))),
        rom: Some(dirs.rom.display().to_string()),
    };
    let mut state = opened(folder);
    assert_eq!(state.tree.entries.len(), 4);
    let at = entry_at(&state, "obj/m01/m01_BM.tex");
    state.select(at);
    state.receive();
    state.want_text();
    state.receive();
    let folder_text = state.text.clone();
    assert_eq!(snapshot(&install), before, "the client folder is unchanged");
    let written: Vec<PathBuf> = snapshot(&cache_dir).into_keys().collect();
    assert_eq!(written, [cache_dir.join("index.idx")]);

    let bytes = std::fs::read(install.join("nativePC/rom/obj/m01.arc")).expect("the archive reads");
    let mut one = opened(Client::archive("m01.arc", bytes));
    let in_folder: Vec<(String, &str)> = state
        .tree
        .entries
        .iter()
        .filter(|entry| {
            entry
                .archive
                .map(|archive| state.tree.archives[archive].as_str())
                == Some(MODEL)
        })
        .map(|entry| (entry.slashed(), entry.class))
        .collect();
    let in_memory: Vec<(String, &str)> = one
        .tree
        .entries
        .iter()
        .map(|entry| (entry.slashed(), entry.class))
        .collect();
    assert_eq!(in_memory, in_folder);
    one.select(entry_at(&one, "obj/m01/m01_BM.tex"));
    one.receive();
    one.want_text();
    one.receive();
    assert_eq!(one.text, folder_text);
    assert!(matches!(one.text, Some(Ok(_))), "{:?}", one.text);
    let source = FsSource::client(&dirs);
    assert!(source.names().is_ok());
}

#[test]
fn a_record_of_an_unknown_version_names_its_class_version_and_build_and_shows_in_hex() {
    let mut bytes = ddon_client_test::fixture::archive::texture();
    bytes[4] = 0xee;
    let client = synthetic().archive(
        "odd.arc",
        &[ddon_client_test::fixture::archive::ArchiveEntry {
            path: "odd\\tex",
            class: "rTexture",
            bytes: bytes.clone(),
        }],
    );
    let mut state = opened(client_of(
        Arc::new(client.source()),
        VersionList::Absent,
        None,
    ));
    state.select(entry_at(&state, "odd/tex.tex"));
    state.receive();
    state.want_text();
    state.receive();
    let text = state
        .text
        .clone()
        .expect("the text is read")
        .expect("an unknown version is kept as its bytes");
    for named in [
        "\"rTexture\"",
        "\"02030004\"",
        "\"Unknown\"",
        "\"version\": 8430",
    ] {
        assert!(text.contains(named), "{named} in {text}");
    }
    let selected = state.selected.as_ref().expect("the record is selected");
    let shown = selected.bytes.as_ref().expect("the bytes read");
    assert_eq!(shown.as_slice(), bytes.as_slice());
    assert!(content::hex_page(shown, 0).starts_with("00000000  54 45 58 00 ee"));
}

/// The bytes the archive stores `entry`'s record in; none for a loose file.
fn datasize(entry: &ddon_gui::tree::Entry) -> u64 {
    match &entry.held {
        ddon_client::index::Held::Record(holder) => u64::from(holder.info.datasize),
        ddon_client::index::Held::Loose(_) => 0,
    }
}
