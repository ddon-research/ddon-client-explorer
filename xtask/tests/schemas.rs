//! `cargo xtask schemas`: each class's document schema, written and checked.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use rstest::rstest;
use std::collections::BTreeMap;
use std::path::Path;
use xtask::generated::Mode;
use xtask::schemas::{self, SUFFIX};

fn files(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
        .collect()
}

const CURRENT: &[(&str, &str)] = &[("rA.schema.json", "{}\n"), ("rB.schema.json", "[]\n")];

fn commit(folder: &Path, pairs: &[(&str, &str)]) {
    std::fs::create_dir_all(folder).expect("a folder");
    for (name, text) in pairs {
        std::fs::write(folder.join(name), text).expect("a file");
    }
}

#[rstest]
#[case::current(CURRENT, None)]
#[case::current_with_crlf(
    &[("rA.schema.json", "{}\r\n"), ("rB.schema.json", "[]\r\n")],
    None
)]
#[case::other_files_beside(
    &[("rA.schema.json", "{}\n"), ("rB.schema.json", "[]\n"), ("README.md", "text")],
    None
)]
#[case::none(&[], Some("rA.schema.json is missing, rB.schema.json is missing"))]
#[case::one_missing(&[("rA.schema.json", "{}\n")], Some("rB.schema.json is missing"))]
#[case::one_different(
    &[("rA.schema.json", "{}\n"), ("rB.schema.json", "[1]\n")],
    Some("rB.schema.json differs")
)]
#[case::one_left_over(
    &[("rA.schema.json", "{}\n"), ("rB.schema.json", "[]\n"), ("rC.schema.json", "{}\n")],
    Some("rC.schema.json is no class's")
)]
fn check_names_each_schema_not_current(
    #[case] committed: &[(&str, &str)],
    #[case] problem: Option<&str>,
) {
    let root = tempfile::tempdir().expect("a temporary folder");
    let folder = root.path().join("schemas");
    commit(&folder, committed);
    let result = schemas::sync(&folder, &files(CURRENT), Mode::Check);
    match problem {
        None => assert!(result.is_ok(), "{result:?}"),
        Some(problem) => {
            let error = result.expect_err("the check fails").to_string();
            assert!(error.contains(problem), "{error}");
            assert!(error.contains("cargo xtask schemas"), "{error}");
        }
    }
}

#[rstest]
#[case::into_no_folder(None)]
#[case::over_stale_and_left_over(Some(
    &[("rA.schema.json", "old\n"), ("rC.schema.json", "{}\n"), ("README.md", "text")][..]
))]
fn write_leaves_exactly_the_current_schemas(#[case] committed: Option<&[(&str, &str)]>) {
    let root = tempfile::tempdir().expect("a temporary folder");
    let folder = root.path().join("schemas");
    if let Some(committed) = committed {
        commit(&folder, committed);
    }
    schemas::sync(&folder, &files(CURRENT), Mode::Write).expect("the schemas write");
    schemas::sync(&folder, &files(CURRENT), Mode::Check).expect("and are current");
    let mut names: Vec<String> = std::fs::read_dir(&folder)
        .expect("the folder lists")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name.ends_with(SUFFIX))
        .collect();
    names.sort();
    assert_eq!(names, ["rA.schema.json", "rB.schema.json"]);
}

#[test]
fn every_class_and_the_mod_manifest_have_a_schema() {
    let rendered = schemas::render().expect("the schemas render");
    let classes = ddon_client::catalog::all();
    assert_eq!(rendered.len(), classes.len() + 1);
    let manifest = &rendered[&format!("{}{SUFFIX}", schemas::MOD_MANIFEST)];
    let manifest: serde_json::Value = serde_json::from_str(manifest).expect("JSON");
    assert_eq!(manifest["title"], "ModManifest");
    for info in classes {
        let text = &rendered[&format!("{}{SUFFIX}", info.class)];
        let schema: serde_json::Value = serde_json::from_str(text).expect("JSON");
        assert_eq!(schema["title"], info.class);
        assert_eq!(schema["properties"]["class"]["const"], info.class);
    }
}
