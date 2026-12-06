//! `pack` and `replace` through the CLI's `run`, over archives the container crate writes in a
//! temporary folder of each test's own: an extracted archive packs back to its bytes from its
//! folder and manifest alone, a replaced or edited entry inflates to its new file, and each
//! input they cannot use is refused by name.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::container::{
    Archive, Cipher, Ciphering, Entry, EntryName, IdList, ResourceArchive, STORED_ALIGNMENT,
};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use flate2::Compression;
use flate2::write::ZlibEncoder;
use rstest::rstest;
use std::io::Write;
use std::path::Path;
use tempfile::TempDir;

const TEXTURE: u32 = 0x241f_5deb;
/// A type id the DTI table does not know, extracted as `.0badf00d`.
const UNKNOWN: u32 = 0x0bad_f00d;

/// Where a record's offset lies: the header, then 0x50 bytes per record, the offset last.
const OFFSET_IN_RECORD: usize = 0x4c;

fn cipher() -> Cipher {
    Cipher::pc().expect("the PC key suits Blowfish")
}

/// How the test archive's entries lie in its file and are stored.
#[derive(Debug, Clone, Copy)]
enum Layout {
    /// As a relayout places them, each compressed the client's way.
    Packed,
    /// Eight zero bytes before the last entry, which a relayout closes.
    Holed,
    /// Packed, the texture's stream written by another compressor than the client's.
    KeptStream,
}

/// The texture's content in every test archive.
fn texture() -> Vec<u8> {
    b"texture bytes".repeat(40)
}

/// An archive of three entries: a texture, a table and one of a type the table does not know.
/// The table's folder differs from the texture's only in case, which a file system that ignores
/// case makes one folder.
fn archive(ciphering: Ciphering) -> ResourceArchive {
    let mut archive = ResourceArchive::new(ciphering);
    for (path, type_id, data) in [
        ("ui\\icon", TEXTURE, &b"texture bytes"[..]),
        ("UI\\table", 0x4046_f1e1, &b"table bytes"[..]),
        ("misc\\blob.v2", UNKNOWN, &b"opaque bytes"[..]),
    ] {
        let name = EntryName {
            path,
            type_id,
            quality: 2,
        };
        let entry = Entry::new(name, &data.repeat(40)).expect("a short path");
        archive.entries.push(entry);
    }
    archive.relayout().expect("it fits");
    archive
}

/// The texture stored as zlib's fastest level writes it, padded as the client pads a stream.
fn foreign_texture() -> Entry {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(&texture()).expect("in memory");
    let mut stored = encoder.finish().expect("in memory");
    stored.resize(stored.len().next_multiple_of(STORED_ALIGNMENT), 0);
    let name = EntryName {
        path: "ui\\icon",
        type_id: TEXTURE,
        quality: 2,
    };
    let entry = Entry::with_stream(name, &texture(), stored).expect("it inflates to the texture");
    assert!(!entry.recompresses_to_stored(&texture()));
    entry
}

/// The archive's file, in `layout`; a holed layout is built on a plain archive, whose records
/// are not enciphered.
fn file(ciphering: Ciphering, layout: Layout) -> Vec<u8> {
    let mut archive = archive(ciphering);
    if let Layout::KeptStream = layout {
        archive.entries[0] = foreign_texture();
        archive.relayout().expect("it fits");
    }
    let last = archive.entries.last().expect("three entries");
    let offset = usize::try_from(last.info().offset).expect("it fits");
    let mut bytes = Archive::Resources(archive.clone())
        .write(&cipher())
        .expect("it writes");
    if let Layout::Holed = layout {
        bytes.splice(offset..offset, [0; 8]);
        let record = 8 + 2 * 0x50 + OFFSET_IN_RECORD;
        let moved = u32::try_from(offset + 8).expect("it fits").to_le_bytes();
        bytes.splice(record..record + 4, moved);
    }
    bytes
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

/// A folder holding `st0100.arc`, and the folder `extract` filled from it.
fn extracted(bytes: &[u8]) -> (TempDir, TempDir) {
    let source = tempfile::tempdir().expect("a temporary folder");
    std::fs::write(source.path().join("st0100.arc"), bytes).expect("a file");
    let out = tempfile::tempdir().expect("a temporary folder");
    let arc = source.path().join("st0100.arc");
    let (result, output) = run_args(&["extract", text(&arc), text(out.path())]);
    assert!(result.is_ok(), "{output}");
    (source, out)
}

/// `pack` over the extraction in `out`, with the manifest at `manifest`, to `out/packed.arc`.
fn pack(out: &Path, manifest: &Path) -> (Result<(), Failure>, String) {
    let folder = out.join("st0100");
    let packed = out.join("packed.arc");
    run_args(&[
        "pack",
        text(&folder),
        "--manifest",
        text(manifest),
        "--out",
        text(&packed),
    ])
}

/// The archive's bytes as a relayout normalises them.
fn normalised(bytes: &[u8]) -> Vec<u8> {
    let mut archive = Archive::read(bytes, &cipher()).expect("it reads");
    if let Archive::Resources(resources) = &mut archive {
        resources.relayout().expect("it fits");
    }
    archive.write(&cipher()).expect("it writes")
}

/// An ARCS file of two ids, the second past 2^53, which a JSON number would round.
fn ids() -> Vec<u8> {
    Archive::Ids(IdList::new(vec![1, 0x0123_4567_89ab_cdef]))
        .write(&cipher())
        .expect("it writes")
}

#[rstest]
#[case::ciphered(file(Ciphering::Blowfish, Layout::Packed), "entries\t3\n")]
#[case::plain(file(Ciphering::Plain, Layout::Packed), "entries\t3\n")]
#[case::holed(file(Ciphering::Plain, Layout::Holed), "entries\t3\n")]
#[case::kept_stream(file(Ciphering::Blowfish, Layout::KeptStream), "entries\t3\n")]
#[case::ids(ids(), "ids\t2\n")]
fn pack_writes_back_the_archive_extract_took_apart(#[case] bytes: Vec<u8>, #[case] report: &str) {
    let (_source, out) = extracted(&bytes);
    let manifest = out.path().join("st0100.arc.json");
    let (result, output) = pack(out.path(), &manifest);
    assert!(result.is_ok(), "{output}");
    assert_eq!(output, report);
    let packed = std::fs::read(out.path().join("packed.arc")).expect("written");
    assert_eq!(packed, bytes);
}

#[test]
fn an_edited_file_under_a_kept_stream_is_compressed_afresh() {
    let bytes = file(Ciphering::Blowfish, Layout::KeptStream);
    let (_source, out) = extracted(&bytes);
    let edited = b"an edited texture".repeat(30);
    std::fs::write(out.path().join("st0100/ui/icon.tex"), &edited).expect("a file");
    let (result, output) = pack(out.path(), &out.path().join("st0100.arc.json"));
    assert!(result.is_ok(), "{output}");
    let packed = std::fs::read(out.path().join("packed.arc")).expect("written");
    let read = match Archive::read(&packed, &cipher()) {
        Ok(Archive::Resources(read)) => Some(read),
        _ => None,
    }
    .expect("a resource archive");
    let icon = &read.entries[0];
    assert_eq!(icon.inflate().expect("it inflates").data, edited);
    assert!(icon.recompresses_to_stored(&edited));
}

/// A manifest with the texture and the table, the table's type left to its extension, and no
/// version, offset or kept stream.
const BY_EXTENSION: &str = r#"{"kind": "ARCC", "entries": [
    {"path": "ui\\icon", "type_id": 606035435, "quality": 2},
    {"path": "UI\\table", "quality": 2},
    {"path": "misc\\blob.v2", "quality": 2}
]}"#;

/// The same, plain, as a manifest of a holed archive written before offsets were kept.
const HOLED_WITHOUT_OFFSETS: &str = r#"{"kind": "ARC", "entries": [
    {"path": "ui\\icon", "type_id": 606035435, "quality": 2},
    {"path": "UI\\table", "type_id": 1078391265, "quality": 2},
    {"path": "misc\\blob.v2", "type_id": 195948557, "quality": 2}
]}"#;

#[rstest]
#[case::a_type_from_the_extension(Ciphering::Blowfish, Layout::Packed, BY_EXTENSION)]
#[case::holes_laid_out_afresh(Ciphering::Plain, Layout::Holed, HOLED_WITHOUT_OFFSETS)]
fn a_manifest_without_the_new_fields_packs_the_archive_laid_out_afresh(
    #[case] ciphering: Ciphering,
    #[case] layout: Layout,
    #[case] manifest: &str,
) {
    let bytes = file(ciphering, layout);
    let (_source, out) = extracted(&bytes);
    let path = out.path().join("old.json");
    std::fs::write(&path, manifest).expect("a file");
    let (result, output) = pack(out.path(), &path);
    assert!(result.is_ok(), "{output}");
    let packed = std::fs::read(out.path().join("packed.arc")).expect("written");
    assert_eq!(packed, normalised(&bytes));
}

#[rstest]
#[case::an_unknown_extension(
    &["ui/new.zzz"][..],
    r#"{"path": "ui\\new", "quality": 2},"#,
    "st0100/ui/new\tthe extension `.zzz` names no class: give the entry a type_id"
)]
#[case::two_files_of_one_path(
    &["ui/new.tex", "ui/new.mod"][..],
    r#"{"path": "ui\\new", "quality": 2},"#,
    "st0100/ui/new\tseveral files have this path: give the entry a type_id"
)]
#[case::a_file_no_entry_lists(
    &["ui/extra.tex"][..],
    "",
    "st0100/ui/extra.tex\tno manifest entry lists it: list it, or move it out of the folder"
)]
#[case::an_entry_with_no_file(
    &[][..],
    r#"{"path": "ui\\none", "type_id": 606035435, "quality": 2},"#,
    "st0100/ui/none.tex\tno such file, or another entry took it"
)]
#[case::an_untyped_entry_with_no_file(
    &[][..],
    r#"{"path": "ui\\none", "quality": 2},"#,
    "st0100/ui/none\tno file has this path; give the entry its file"
)]
#[case::a_path_out_of_the_folder(
    &[][..],
    r#"{"path": "..\\up", "type_id": 606035435, "quality": 2},"#,
    "st0100/../up\tthe entry path `../up` names no file inside the output folder"
)]
#[case::a_quality_past_three_bits(
    &["ui/new.tex"][..],
    r#"{"path": "ui\\new", "quality": 8},"#,
    "st0100/ui/new\t8 does not fit RESOURCE_INFO.quality"
)]
#[case::a_kept_stream_not_in_base64(
    &["ui/new.tex"][..],
    r#"{"path": "ui\\new", "quality": 2, "stream": {"sha256": "279b8a60f444fa8b6275687ce7e44363d97f72f88e4a3285baf0d9ed812e4061", "zlib": "!"}},"#,
    "st0100/ui/new\tthe kept stream is not base64: Invalid symbol 33, offset 0."
)]
#[case::a_kept_stream_of_other_content(
    &["ui/new.tex"][..],
    r#"{"path": "ui\\new", "quality": 2, "stream": {"sha256": "279b8a60f444fa8b6275687ce7e44363d97f72f88e4a3285baf0d9ed812e4061", "zlib": "eJzLL8lILQIABnQCIw=="}},"#,
    "st0100/ui/new\tthe stored stream inflates to other bytes than the entry's content"
)]
fn pack_refuses_an_entry_it_cannot_build_by_name(
    #[case] added: &[&str],
    #[case] listed: &str,
    #[case] finding: &str,
) {
    let (_source, out) = extracted(&file(Ciphering::Blowfish, Layout::Packed));
    for file in added {
        std::fs::write(out.path().join("st0100").join(file), b"added").expect("a file");
    }
    let manifest = out.path().join("edited.json");
    let entries = format!(
        r#"{{"kind": "ARCC", "entries": [
            {listed}
            {{"path": "ui\\icon", "type_id": 606035435, "quality": 2}},
            {{"path": "UI\\table", "type_id": 1078391265, "quality": 2}},
            {{"path": "misc\\blob.v2", "type_id": 195948557, "quality": 2}}
        ]}}"#
    );
    std::fs::write(&manifest, entries).expect("a file");
    let (result, output) = pack(out.path(), &manifest);
    let shown = format!("finding\t{}/{finding}\n", out.path().display());
    assert_eq!(output.replace('\\', "/"), shown.replace('\\', "/"));
    assert!(matches!(result, Err(Failure::Findings(1))), "{result:?}");
    assert!(!out.path().join("packed.arc").exists());
}

/// The test archive's three entries, each at `offsets`' offset when it has one.
fn placed(offsets: [Option<u64>; 3]) -> String {
    let entries: Vec<String> = [
        r#""path": "ui\\icon", "type_id": 606035435"#,
        r#""path": "UI\\table", "type_id": 1078391265"#,
        r#""path": "misc\\blob.v2", "type_id": 195948557"#,
    ]
    .iter()
    .zip(offsets)
    .map(|(entry, offset)| match offset {
        Some(offset) => format!(r#"{{{entry}, "quality": 2, "offset": {offset}}}"#),
        None => format!(r#"{{{entry}, "quality": 2}}"#),
    })
    .collect();
    format!(r#"{{"kind": "ARCC", "entries": [{}]}}"#, entries.join(","))
}

#[rstest]
#[case::an_unknown_key(
    r#"{"kind": "ARCC", "entries": [], "extra": 1}"#.into(),
    "unknown field `extra`"
)]
#[case::an_unknown_kind(r#"{"kind": "ARCX", "entries": []}"#.into(), "unknown variant `ARCX`")]
#[case::a_version_past_16_bits(
    r#"{"kind": "ARCC", "version": 65536, "entries": []}"#.into(),
    "version: invalid value: integer `65536`"
)]
#[case::an_offset_past_32_bits(
    placed([Some(1 << 32), None, None]),
    "entries[0].offset: invalid value: integer `4294967296`"
)]
#[case::ids_in_an_arc_manifest(
    r#"{"kind": "ARC", "entries": [], "ids": []}"#.into(),
    "an ARC or ARCC manifest lists `entries`, not `ids`"
)]
#[case::entries_in_an_arcs_manifest(
    r#"{"kind": "ARCS", "entries": []}"#.into(),
    "an ARCS manifest lists `ids`, not `entries`"
)]
#[case::an_id_of_15_digits(
    r#"{"kind": "ARCS", "ids": ["123456789abcdef"]}"#.into(),
    "ids[0]: the id `123456789abcdef` is not 16 hex digits"
)]
#[case::an_id_with_a_sign(
    r#"{"kind": "ARCS", "ids": ["+23456789abcdef0"]}"#.into(),
    "ids[0]: the id `+23456789abcdef0` is not 16 hex digits"
)]
#[case::offsets_on_some_entries(
    placed([Some(0x8000), None, None]),
    "1 of 3 entries have an `offset`: give every entry one, or none"
)]
#[case::offsets_that_overlap(
    placed([Some(0x8000), Some(0x8000), Some(0x8000)]),
    "the entry `ui\\icon` at offset 32768 shares bytes that hold other data"
)]
#[case::an_offset_in_the_records(
    placed([Some(8), Some(0x8000), Some(0x9000)]),
    "the entry `ui\\icon` at offset 8 shares bytes that hold other data"
)]
fn pack_refuses_a_manifest_it_cannot_use_by_name(#[case] manifest: String, #[case] reason: &str) {
    let (_source, out) = extracted(&file(Ciphering::Blowfish, Layout::Packed));
    let path = out.path().join("bad.json");
    std::fs::write(&path, manifest).expect("a file");
    let (result, _) = pack(out.path(), &path);
    let failure = result.expect_err("the manifest is refused");
    assert!(matches!(failure, Failure::Refused(_)), "{failure:?}");
    assert!(failure.to_string().contains(reason), "{failure}");
    assert!(failure.to_string().contains("bad.json"), "{failure}");
    assert!(!out.path().join("packed.arc").exists());
}

#[rstest]
#[case::ciphered_by_slashes(Ciphering::Blowfish, "ui/icon.tex", 0)]
#[case::plain_by_backslashes(Ciphering::Plain, "ui\\icon.tex", 0)]
#[case::an_unknown_type(Ciphering::Blowfish, "misc/blob.v2.0badf00d", 2)]
fn replace_gives_the_entry_the_file_s_content(
    #[case] ciphering: Ciphering,
    #[case] entry: &str,
    #[case] index: usize,
) {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let arc = folder.path().join("st0100.arc");
    let new = folder.path().join("new.tex");
    let replaced = folder.path().join("out/replaced.arc");
    std::fs::write(&arc, file(ciphering, Layout::Packed)).expect("a file");
    let content = b"a new texture, longer than the one before it".repeat(30);
    std::fs::write(&new, &content).expect("a file");
    let (result, output) = run_args(&[
        "replace",
        text(&arc),
        entry,
        text(&new),
        "--out",
        text(&replaced),
    ]);
    assert!(result.is_ok(), "{output}");
    assert_eq!(output, "entries\t3\n");
    let written = std::fs::read(&replaced).expect("written");
    let read = match Archive::read(&written, &cipher()) {
        Ok(Archive::Resources(read)) => Some(read),
        _ => None,
    }
    .expect("a resource archive");
    assert_eq!(read.ciphering, ciphering);
    let original = archive(ciphering);
    for (position, (got, before)) in read.entries.iter().zip(&original.entries).enumerate() {
        let data = got.inflate().expect("it inflates").data;
        if position == index {
            assert_eq!(data, content);
        } else {
            assert_eq!(data, before.inflate().expect("it inflates").data);
        }
    }
}

#[rstest]
#[case::no_such_entry("ui/none.tex", "no single entry is `ui/none.tex`")]
#[case::another_extension("ui/icon.mod", "no single entry is `ui/icon.mod`")]
#[case::an_id_list("ui/icon.tex", "an ARCS file holds ids, not entries")]
fn replace_refuses_what_it_cannot_replace_by_name(#[case] entry: &str, #[case] reason: &str) {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let arc = folder.path().join("st0100.arc");
    let bytes = if reason.contains("ARCS") {
        Archive::Ids(IdList::new(vec![1]))
            .write(&cipher())
            .expect("it writes")
    } else {
        file(Ciphering::Blowfish, Layout::Packed)
    };
    std::fs::write(&arc, bytes).expect("a file");
    std::fs::write(folder.path().join("new"), b"new").expect("a file");
    let new = folder.path().join("new");
    let out = folder.path().join("out.arc");
    let (result, _) = run_args(&[
        "replace",
        text(&arc),
        entry,
        text(&new),
        "--out",
        text(&out),
    ]);
    let failure = result.expect_err("refused");
    assert!(failure.to_string().contains(reason), "{failure}");
    assert!(failure.to_string().contains("st0100.arc"), "{failure}");
    assert!(!out.exists());
}
