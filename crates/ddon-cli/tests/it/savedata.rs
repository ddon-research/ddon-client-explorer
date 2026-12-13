//! `savedata export` and `savedata import`: a local save file written as a JSON document and
//! built again from it byte for byte, and a file that does not read refused.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use rstest::rstest;
use std::path::Path;
use tempfile::TempDir;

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

/// A save file of one `TYPE_U32` entry, `DATA_VERSION`, with `tail` after it; its digest is
/// left zero.
fn save(tail: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for word in [1_u32, 0x100_001A, 4] {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    bytes.extend_from_slice(&[0; 20]);
    bytes.extend_from_slice(&20_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u32.to_le_bytes());
    bytes.extend_from_slice(&[0; 24]);
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    bytes.extend_from_slice(&0x48_u32.to_le_bytes());
    bytes.extend_from_slice(&0x48AC_518B_u32.to_le_bytes());
    bytes.extend_from_slice(&4_u32.to_le_bytes());
    bytes.extend_from_slice(&0x100_001A_u64.to_le_bytes());
    bytes.extend_from_slice(tail);
    bytes
}

#[rstest]
#[case::without_a_tail(save(&[]))]
#[case::with_a_tail(save(&[0x5A; 96]))]
fn an_unedited_export_imports_to_the_same_file(#[case] bytes: Vec<u8>) {
    let folder = TempDir::new().expect("a temporary folder");
    let file = folder.path().join("savedata.dat");
    std::fs::write(&file, &bytes).expect("a file");
    let json = folder.path().join("out").join("savedata.json");
    let (exported, out) = run_args(&["savedata", "export", text(&file), "--out", text(&json)]);
    assert!(exported.is_ok(), "{exported:?}\n{out}");
    assert!(
        out.contains("entry\tDATA_VERSION\tTYPE_U32\t0x100001a"),
        "{out}"
    );
    assert!(out.contains("digest differs"), "{out}");
    let built = folder.path().join("built.dat");
    let (imported, out) = run_args(&["savedata", "import", text(&json), "--out", text(&built)]);
    assert!(imported.is_ok(), "{imported:?}\n{out}");
    assert_eq!(std::fs::read(&built).expect("the built file"), bytes);
}

#[rstest]
#[case::export_of_a_truncated_file("export", b"\x01\x00\x00\x00".as_slice())]
#[case::import_of_a_document_without_its_file("import", b"{}".as_slice())]
fn an_input_that_does_not_read_is_refused(#[case] command: &str, #[case] bytes: &[u8]) {
    let folder = TempDir::new().expect("a temporary folder");
    let input = folder.path().join("input");
    std::fs::write(&input, bytes).expect("a file");
    let output = folder.path().join("output");
    let (result, _) = run_args(&["savedata", command, text(&input), "--out", text(&output)]);
    assert!(matches!(result, Err(Failure::Refused(_))), "{result:?}");
    assert!(!output.exists());
}
