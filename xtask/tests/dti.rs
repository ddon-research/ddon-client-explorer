//! `cargo xtask dti`: the DTI table from the extension page, written and checked.

use rstest::rstest;
use std::path::Path;
use xtask::dti::{self, SOURCE, TABLE};
use xtask::generated::Mode;

const TWO_ROWS: &str = "\
# Versions and extensions

## Extension to class

| Extension | Class | DTI id |
|---|---|---|
| `.tex` | [`rTexture`](resource-classes/rTexture.md) | `0x241f5deb` |
| `.abl` | [`rAbilityList`](resource-classes/rAbilityList.md) *(more)* | `0x46eafaf7` |
| `.noid` | [`rNoId`](resource-classes/rNoId.md) | |
";

fn rows_of(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| line.starts_with("    ("))
        .collect()
}

#[rstest]
#[case::empty("", &[])]
#[case::no_table("# Versions\n\nNo table here.\n", &[])]
#[case::two_rows_sorted_by_id_and_a_row_without_one_left_out(
    TWO_ROWS,
    &[
        "    (0x241f5deb, \"tex\", \"rTexture\"),",
        "    (0x46eafaf7, \"abl\", \"rAbilityList\"),",
    ]
)]
#[case::crlf_lines(
    "| `.tex` | [`rTexture`](p.md) | `0x241f5deb` |\r\n",
    &["    (0x241f5deb, \"tex\", \"rTexture\"),"]
)]
fn the_table_holds_each_row_with_an_id(#[case] markdown: &str, #[case] expected: &[&str]) {
    let (text, count) = dti::render(markdown).expect("the table renders");
    assert_eq!(rows_of(&text), expected);
    assert_eq!(count, expected.len());
    assert!(text.contains(&format!(
        "pub(crate) const TABLE: [(u32, &str, &str); {}] = [",
        expected.len()
    )));
    assert!(text.ends_with("];\n"));
}

#[test]
fn an_id_given_twice_is_refused() {
    let markdown = "\
| `.tex` | [`rTexture`](p.md) | `0x241f5deb` |
| `.tx2` | [`rTexture2`](p.md) | `0x241f5deb` |
";
    let error = dti::render(markdown).expect_err("a repeated id fails");
    assert_eq!(
        error.to_string(),
        "DTI id 0x241f5deb twice: rTexture and rTexture2"
    );
}

#[expect(
    clippy::expect_used,
    reason = "a test helper fails its test by panicking"
)]
fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("the folder");
    std::fs::write(path, text).expect("the file");
}

#[test]
fn a_written_table_checks_current_and_a_changed_page_does_not() {
    let root = tempfile::tempdir().expect("a scratch folder");
    let docs = root.path().join("docs");
    write(&docs.join(SOURCE), TWO_ROWS);
    write(&root.path().join(TABLE.path), "");

    dti::run(root.path(), &docs, Mode::Write).expect("the table is written");
    dti::run(root.path(), &docs, Mode::Check).expect("the written table is current");

    write(
        &docs.join(SOURCE),
        &TWO_ROWS.replace("0x46eafaf7", "0x46eafaf8"),
    );
    let error = dti::run(root.path(), &docs, Mode::Check).expect_err("the table is stale");
    assert_eq!(
        error.to_string(),
        "crates/ddon-explorer/src/dti_table.rs is not what `cargo xtask dti` writes: regenerate it"
    );
}

#[test]
fn a_missing_page_names_its_path() {
    let root = tempfile::tempdir().expect("a scratch folder");
    let error =
        dti::run(root.path(), &root.path().join("docs"), Mode::Check).expect_err("no page to read");
    assert!(error.to_string().starts_with("reading "));
    assert!(error.to_string().contains("versions-and-extensions.md"));
}

/// The committed table is what the client documentation gives; without `DDON_CLIENT_DOCS` the
/// check is unavailable, never passed.
#[test]
fn the_committed_table_is_what_the_documentation_gives() {
    let Some(docs) = std::env::var_os("DDON_CLIENT_DOCS") else {
        eprintln!("dti: unavailable (DDON_CLIENT_DOCS names no documentation folder)");
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the workspace root");
    dti::run(root, Path::new(&docs), Mode::Check).expect("the table is current");
}
