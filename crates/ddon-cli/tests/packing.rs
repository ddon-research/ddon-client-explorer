//! `pack` and `replace` through the CLI's `run`, over archives the container crate writes in a
//! temporary folder of each test's own: an extracted archive packs back to its bytes, a
//! replaced entry inflates to its new file, and each input they cannot use is refused by name.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::verify::{self, Files};
use ddon_cli::{Context, Failure, run};
use ddon_client::container::{
    Archive, Cipher, Ciphering, Entry, EntryName, IdList, ResourceArchive,
};
use ddon_client_fs::{ClientFolder, Unavailable};
use rstest::rstest;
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

/// How the test archive's entries lie in its file.
#[derive(Debug, Clone, Copy)]
enum Layout {
    /// As a relayout places them.
    Packed,
    /// Eight zero bytes before the last entry, which a relayout closes.
    Holed,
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

/// The archive's file, in `layout`; a holed layout is built on a plain archive, whose records
/// are not enciphered.
fn file(ciphering: Ciphering, layout: Layout) -> Vec<u8> {
    let archive = archive(ciphering);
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
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: verify::walk,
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

#[rstest]
#[case::ciphered(Ciphering::Blowfish, Layout::Packed, true)]
#[case::plain(Ciphering::Plain, Layout::Packed, true)]
#[case::holed_layout_normalised(Ciphering::Plain, Layout::Holed, false)]
fn pack_writes_back_the_archive_extract_took_apart(
    #[case] ciphering: Ciphering,
    #[case] layout: Layout,
    #[case] identical: bool,
) {
    let bytes = file(ciphering, layout);
    let (_source, out) = extracted(&bytes);
    let manifest = out.path().join("st0100.arc.json");
    let (result, output) = pack(out.path(), &manifest);
    assert!(result.is_ok(), "{output}");
    assert_eq!(output, "entries\t3\n");
    let packed = std::fs::read(out.path().join("packed.arc")).expect("written");
    assert_eq!(packed == bytes, identical);
    assert_eq!(packed, normalised(&bytes));
}

/// A manifest with the texture and the table, the table's type left to its extension.
const BY_EXTENSION: &str = r#"{"kind": "ARCC", "entries": [
    {"path": "ui\\icon", "type_id": 606035435, "quality": 2},
    {"path": "UI\\table", "quality": 2},
    {"path": "misc\\blob.v2", "quality": 2}
]}"#;

#[test]
fn pack_takes_a_type_from_the_extension_where_the_manifest_has_none() {
    let bytes = file(Ciphering::Blowfish, Layout::Packed);
    let (_source, out) = extracted(&bytes);
    let manifest = out.path().join("by-extension.json");
    std::fs::write(&manifest, BY_EXTENSION).expect("a file");
    let (result, output) = pack(out.path(), &manifest);
    assert!(result.is_ok(), "{output}");
    let packed = std::fs::read(out.path().join("packed.arc")).expect("written");
    assert_eq!(packed, bytes);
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

#[rstest]
#[case::an_unknown_key(
    r#"{"kind": "ARCC", "entries": [], "extra": 1}"#,
    "unknown field `extra`"
)]
#[case::an_unknown_kind(r#"{"kind": "ARCS", "entries": []}"#, "unknown variant `ARCS`")]
fn pack_refuses_a_manifest_that_does_not_parse(#[case] manifest: &str, #[case] reason: &str) {
    let (_source, out) = extracted(&file(Ciphering::Blowfish, Layout::Packed));
    let path = out.path().join("bad.json");
    std::fs::write(&path, manifest).expect("a file");
    let (result, _) = pack(out.path(), &path);
    let failure = result.expect_err("the manifest does not parse");
    assert!(matches!(failure, Failure::Refused(_)), "{failure:?}");
    assert!(failure.to_string().contains(reason), "{failure}");
    assert!(failure.to_string().contains("bad.json"), "{failure}");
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
        Archive::Ids(IdList { ids: vec![1] })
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
