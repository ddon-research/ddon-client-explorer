//! The archive index over synthetic archives held in memory: lookups by path and class and by
//! resource key, the fixed order among several holders, the entries read from their stored
//! bytes alone, whole and as a stream, the tables read from the archives' first bytes alone,
//! the key collisions, the archives whose table does not read, the records a resource tree
//! keeps and leaves out, the loose files beside the archives, and the tables a cache keeps
//! under their archives' stamps.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::container::{
    Archive, Cipher, Ciphering, Entry, EntryName, IdList, ResourceArchive,
};
use ddon_client::deps::ResourceKey;
use ddon_client::dti::ResPathId;
use ddon_client::index::{
    ArchiveIndex, ByteSource, ClientBuild, Held, KeyCollision, ResourceIndex, SourceName, Stamp,
    TableCache,
};
use ddon_client::source::MemorySource;
use ddon_client::{BuildNumber, Platform};
use ddon_client_test::count::Counted;
use rstest::rstest;
use std::collections::BTreeMap;
use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};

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

/// The build the synthetic files are of.
fn build() -> ClientBuild {
    ClientBuild {
        platform: Platform::Pc,
        number: BuildNumber::new(2_030_004),
    }
}

/// A source held in memory, `.arc` files as archives and every other file as a loose file,
/// counting the bytes its reads return.
struct Folder {
    source: Counted<MemorySource>,
    taken: AtomicU64,
}

impl Folder {
    fn new(files: Vec<(&str, Vec<u8>)>) -> Self {
        let files = files.into_iter().map(|(path, bytes)| {
            let archive = std::path::Path::new(path)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("arc"));
            let name = if archive {
                SourceName::Archive(path.to_owned())
            } else {
                SourceName::Loose(path.to_owned())
            };
            (name, bytes)
        });
        Self {
            source: Counted::new(MemorySource::new(build(), files)),
            taken: AtomicU64::new(0),
        }
    }

    /// How many bytes the reads have returned since the last call.
    fn take_read_bytes(&self) -> usize {
        let read = self.source.bytes_read();
        let since = read - self.taken.swap(read, Ordering::Relaxed);
        usize::try_from(since).expect("a count fits")
    }

    fn names(&self) -> Vec<SourceName> {
        let mut names = self.source.names().expect("the names list");
        names.reverse();
        names
    }

    fn index(&self) -> ArchiveIndex {
        ArchiveIndex::build(&self.source, &self.names(), &cipher(), build())
    }

    /// The content of `path`'s texture as the index resolves it with `own` first.
    fn resolved(&self, path: &str, own: Option<&str>) -> Option<(String, Vec<u8>)> {
        let index = self.index();
        let holder = index.resolve(path, TEXTURE, own)?;
        let content = index
            .read_entry(holder, &self.source, &cipher())
            .expect("the entry reads");
        Some((index.archive_of(holder).to_owned(), content))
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
    let expected =
        expected.map(|(archive, content)| (archive.to_owned(), content.as_bytes().to_vec()));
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
    assert_eq!(unindexed[0].archive, "bad.arc");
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
        .read_entry(&holder, &folder.source, &cipher())
        .expect("the entry reads");
    assert_eq!(read, data);
    let stored = usize::try_from(holder.info.datasize).expect("a datasize fits");
    assert_eq!(folder.take_read_bytes(), stored);
    let cipher = cipher();
    let mut streamed = Vec::new();
    index
        .open_entry(&holder, &folder.source, &cipher)
        .expect("the entry opens")
        .read_to_end(&mut streamed)
        .expect("the entry streams");
    assert_eq!(streamed, data);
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
        .map(|holder| (index.archive_of(holder).to_owned(), holder.info.path_text()))
        .collect();
    let in_em = "em/em01.arc".to_owned();
    let in_common = "game_common.arc".to_owned();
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

#[rstest]
#[case::the_whole_entry(usize::MAX)]
#[case::a_few_bytes(16)]
#[case::none(0)]
fn a_streamed_entry_stops_where_its_reader_does(#[case] take: usize) {
    let data = noise(1 << 20);
    let folder = Folder::new(vec![(
        "big.arc",
        archive(Ciphering::Blowfish, &[("big_BM", TEXTURE, &data)]),
    )]);
    let index = folder.index();
    let holder = *index
        .holders("big_BM", TEXTURE)
        .first()
        .expect("the entry is indexed");
    let stored = usize::try_from(holder.info.datasize).expect("a datasize fits");
    folder.take_read_bytes();
    let cipher = cipher();
    let mut got = Vec::new();
    index
        .open_entry(&holder, &folder.source, &cipher)
        .expect("the entry opens")
        .take(u64::try_from(take).expect("a count fits"))
        .read_to_end(&mut got)
        .expect("the entry streams");
    assert_eq!(got, data.get(..take.min(data.len())).expect("a prefix"));
    let read = folder.take_read_bytes();
    if take < data.len() {
        assert!(read <= 0x1_0000, "{read} of {stored} stored bytes read");
    } else {
        assert_eq!(read, stored);
    }
}

#[rstest]
#[case::a_sound_stream("sound/se/a.sngw", ResourceKey::File("sound/se/a.sngw".to_owned()), true)]
#[case::any_ascii_case("sound/se/a.sngw", ResourceKey::File("SOUND\\SE\\A.SNGW".to_owned()), true)]
#[case::the_effect_file("effect/effect.mfx", ResourceKey::File("effect/effect.mfx".to_owned()), true)]
#[case::a_file_not_beside("sound/se/a.sngw", ResourceKey::File("sound/se/b.sngw".to_owned()), false)]
fn the_loose_files_beside_the_archives_are_indexed(
    #[case] file: &str,
    #[case] key: ResourceKey,
    #[case] held: bool,
) {
    let folder = Folder::new(vec![(file, b"OggS".to_vec())]);
    let index = folder.index();
    assert_eq!(index.loose(), [file.to_owned()]);
    let expected = if held {
        vec![Held::Loose(file.to_owned())]
    } else {
        Vec::new()
    };
    assert_eq!(ResourceIndex::holders(&index, &key), expected);
    assert_eq!(ResourceIndex::build(&index), build());
}

#[test]
fn native_archives_index_read_and_cache_alongside_rom_archives() {
    let rom_arc = archive(Ciphering::Blowfish, &[("ui\\a", TEXTURE, b"rom")]);
    let native_arc = archive(Ciphering::Blowfish, &[("sc\\DX9\\root", 0x1234, b"spkg")]);
    let source = MemorySource::new(
        build(),
        [
            (SourceName::Archive("ui/a.arc".to_owned()), rom_arc),
            (
                SourceName::NativeArchive("sa/DX9/root.arc".to_owned()),
                native_arc,
            ),
            (
                SourceName::Loose("system/texture/DefaultCube_CM.tex".to_owned()),
                b"cube".to_vec(),
            ),
        ],
    );
    let names = source.names().expect("names");
    let index = ArchiveIndex::build(&source, &names, &cipher(), build());
    assert_eq!(index.archives(), ["ui/a.arc", "sa/DX9/root.arc"]);
    let holder = index
        .holders("sc\\DX9\\root", 0x1234)
        .first()
        .copied()
        .expect("native archive entry indexed");
    assert_eq!(
        index.archive_source(&holder),
        Some(&SourceName::NativeArchive("sa/DX9/root.arc".to_owned()))
    );
    assert_eq!(
        index
            .read_entry(&holder, &source, &cipher())
            .expect("read native entry"),
        b"spkg"
    );
    let mut streamed = Vec::new();
    index
        .open_entry(&holder, &source, &cipher())
        .expect("open native entry")
        .read_to_end(&mut streamed)
        .expect("stream native entry");
    assert_eq!(streamed, b"spkg");

    let stamped: Vec<(SourceName, Stamp)> = names
        .iter()
        .map(|name| (name.clone(), source.stamp(name).expect("stamp")))
        .collect();
    let built =
        ArchiveIndex::build_cached(&source, &stamped, &cipher(), TableCache::default(), build());
    let cache = TableCache::read(&built.cache.write().expect("write cache")).expect("read cache");
    assert_eq!(cache.names(), names);
    let reused = ArchiveIndex::build_cached(&source, &stamped, &cipher(), cache, build());
    assert_eq!((reused.reused, reused.read), (2, 0));
}

#[rstest]
#[case::without_extension(
    "system\\texture\\DefaultCube_CM",
    "tex",
    Some("system/texture/DefaultCube_CM.tex")
)]
#[case::with_extension(
    "system/texture/DefaultCube_CM.tex",
    "tex",
    Some("system/texture/DefaultCube_CM.tex")
)]
#[case::with_upper_extension(
    "system\\texture\\DefaultCube_CM.TEX",
    "tex",
    Some("system/texture/DefaultCube_CM.TEX")
)]
#[case::different_extension(
    "system/fullbodyik/FBIKHuman.mrl",
    "mod",
    Some("system/fullbodyik/FBIKHuman.mrl.mod")
)]
#[case::empty("", "tex", None)]
#[case::escaping("../a", "tex", None)]
fn loose_name_avoids_double_extension(
    #[case] path: &str,
    #[case] ext: &str,
    #[case] expected: Option<&str>,
) {
    assert_eq!(
        ddon_client::index::loose_name(path, ext).as_deref(),
        expected
    );
}

#[rstest]
#[case::sngw("sngw", true)]
#[case::stqr("stqr", true)]
#[case::sbb("sbb", true)]
#[case::tex("TEX", true)]
#[case::model("mod", true)]
#[case::mrl("mrl", true)]
#[case::hlp("hlp", true)]
#[case::rtex("rtex", true)]
#[case::mfx("mfx", true)]
#[case::spkg("spkg", true)]
#[case::arc("arc", false)]
#[case::wmv("wmv", false)]
#[case::txt("txt", false)]
fn loose_extensions_include_native_resources_only(#[case] ext: &str, #[case] indexed: bool) {
    assert_eq!(ddon_client::index::is_loose_extension(ext), indexed);
}

#[test]
fn memory_source_and_resolver_match_native_loose_files_case_insensitively() {
    let native = MemorySource::new(
        build(),
        [(
            SourceName::Loose("system/texture/DefaultCube_CM.tex".to_owned()),
            b"cube-bytes".to_vec(),
        )],
    );
    assert_eq!(
        native
            .read(&SourceName::Loose(
                "SYSTEM\\TEXTURE\\DEFAULTCUBE_CM.TEX".to_owned()
            ))
            .expect("case-insensitive memory read"),
        b"cube-bytes"
    );
    let resolver = ddon_client::resolve::Resolver {
        native: Some(&native),
        ..ddon_client::resolve::Resolver::default()
    };
    for path in [
        "system\\texture\\DefaultCube_CM",
        "SYSTEM\\TEXTURE\\defaultcube_cm",
        "system/texture/DefaultCube_CM.tex",
        "SYSTEM\\TEXTURE\\DEFAULTCUBE_CM.TEX",
    ] {
        let key = ResourceKey::Path {
            type_id: TEXTURE,
            path: path.to_owned(),
        };
        let found = resolver.lookup(&key);
        assert_eq!(
            found.bytes.as_deref().ok(),
            Some(&b"cube-bytes"[..]),
            "{path}"
        );
        assert!(matches!(
            found.origin,
            Some(ddon_client::resolve::Origin::Loose { .. })
        ));
    }
}

#[test]
fn byte_source_stamps_preserves_order_and_skips_missing() {
    let source = MemorySource::new(
        build(),
        [
            (SourceName::Archive("b.arc".to_owned()), b"bbb".to_vec()),
            (SourceName::Loose("a.tex".to_owned()), b"a".to_vec()),
        ],
    );
    let query = vec![
        SourceName::Archive("b.arc".to_owned()),
        SourceName::Archive("missing.arc".to_owned()),
        SourceName::Loose("a.tex".to_owned()),
    ];
    let expected = vec![
        (
            SourceName::Archive("b.arc".to_owned()),
            Stamp {
                size: 3,
                modified: None,
            },
        ),
        (
            SourceName::Loose("a.tex".to_owned()),
            Stamp {
                size: 1,
                modified: None,
            },
        ),
    ];
    assert_eq!(source.stamps(&query), expected);
    let boxed: Box<dyn ByteSource> = Box::new(source.clone());
    assert_eq!(boxed.stamps(&query), expected);
    let shared: std::sync::Arc<MemorySource> = std::sync::Arc::new(source);
    assert_eq!(shared.stamps(&query), expected);
}

#[test]
fn archive_index_cached_counts_match_entries_and_archives() {
    let empty = ArchiveIndex::from_tables(build(), Vec::new(), Vec::new(), Vec::new());
    assert_eq!(empty.records(), 0);
    assert_eq!(empty.archive_count(), 0);

    let rom_a = archive(
        Ciphering::Plain,
        &[("ui\\a", TEXTURE, b"1"), ("ui\\b", TEXTURE, b"2")],
    );
    let rom_b = archive(Ciphering::Blowfish, &[("ui\\c", TEXTURE, b"3")]);
    let arcs = Archive::Ids(IdList::new(vec![1, 2]))
        .write(&cipher())
        .expect("ids write");
    let source = MemorySource::new(
        build(),
        [
            (SourceName::Archive("a.arc".to_owned()), rom_a),
            (SourceName::Archive("b.arc".to_owned()), rom_b),
            (SourceName::Archive("ids.arc".to_owned()), arcs),
            (SourceName::Archive("bad.arc".to_owned()), b"bad".to_vec()),
        ],
    );
    let names = source.names().expect("names");
    let index = ArchiveIndex::build(&source, &names, &cipher(), build());
    assert_eq!(index.archive_count(), index.archives().len());
    assert_eq!(index.archive_count(), 2);
    assert_eq!(index.records(), index.entries().count());
    assert_eq!(index.records(), 3);

    let stamped = source.stamps(&names);
    let cached =
        ArchiveIndex::build_cached(&source, &stamped, &cipher(), TableCache::default(), build());
    assert_eq!(cached.index.archive_count(), 2);
    assert_eq!(cached.index.records(), 3);

    let reused = ArchiveIndex::build_cached(&source, &stamped, &cipher(), cached.cache, build());
    assert_eq!(reused.index.archive_count(), 2);
    assert_eq!(reused.index.records(), 3);
}

#[test]
fn stage_layouts_match_mixed_case_and_backslash_folders() {
    let layout_arc = archive(
        Ciphering::Plain,
        &[("scr\\st0200\\lot\\s00", TEXTURE, b"l")],
    );
    let other_arc = archive(Ciphering::Plain, &[("scr\\st0200\\other", TEXTURE, b"o")]);
    let index = ArchiveIndex::from_tables(
        build(),
        vec![
            "Stage\\ST0200\\LOT\\st0200_s00.ARC".to_owned(),
            "stage/st0200/st0200.arc".to_owned(),
            "stage/st0200/other.arc".to_owned(),
        ],
        vec![
            Ok(ddon_client::container::ArchiveTable::read(&layout_arc, &cipher()).expect("lot")),
            Ok(ddon_client::container::ArchiveTable::read(&other_arc, &cipher()).expect("own")),
            Ok(ddon_client::container::ArchiveTable::read(&other_arc, &cipher()).expect("other")),
        ],
        Vec::new(),
    );
    let found = ddon_client::index::layouts(&index, "Stage\\St0200\\St0200.ARC");
    assert_eq!(found.len(), 1);
    assert!(matches!(
        &found[0].edge,
        ddon_client::deps::Edge::LayoutFile { archive }
            if archive == "Stage\\ST0200\\LOT\\st0200_s00.ARC"
    ));
}
