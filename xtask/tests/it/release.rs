//! `cargo xtask release-check`: which crates publish, in what order, and which packaged files
//! are strays.

use rstest::rstest;
use serde_json::{Value, json};
use xtask::release::{published, strays};

/// Whether a package publishes.
#[derive(Clone, Copy)]
enum Publish {
    Yes,
    No,
}

/// A package of `cargo metadata`'s output, with its dependencies' names and kinds.
fn package(
    name: &str,
    publish: Publish,
    rust_version: Option<&str>,
    dependencies: &[(&str, Option<&str>)],
) -> Value {
    json!({
        "name": name,
        "publish": match publish { Publish::Yes => Value::Null, Publish::No => json!([]) },
        "rust_version": rust_version,
        "dependencies": dependencies
            .iter()
            .map(|(name, kind)| json!({ "name": name, "kind": kind }))
            .collect::<Vec<_>>(),
    })
}

fn metadata(packages: &[Value]) -> String {
    json!({ "packages": packages }).to_string()
}

const RV: Option<&str> = Some("1.89");

#[rstest]
#[case::one(vec![package("a", Publish::Yes, RV, &[])], &["a"])]
#[case::a_dependency_first(
    vec![package("a", Publish::Yes, RV, &[("b", None)]), package("b", Publish::Yes, RV, &[])],
    &["b", "a"]
)]
#[case::a_build_dependency_first(
    vec![
        package("a", Publish::Yes, RV, &[("b", Some("build"))]),
        package("b", Publish::Yes, RV, &[]),
    ],
    &["b", "a"]
)]
#[case::a_dev_dependency_cycle_ignored(
    vec![
        package("a", Publish::Yes, RV, &[("b", Some("dev"))]),
        package("b", Publish::Yes, RV, &[("a", None)]),
    ],
    &["a", "b"]
)]
#[case::unpublished_left_out(
    vec![package("a", Publish::Yes, RV, &[("t", None)]), package("t", Publish::No, None, &[])],
    &["a"]
)]
#[case::third_party_ignored(vec![package("a", Publish::Yes, RV, &[("serde", None)])], &["a"])]
fn the_published_crates_in_order(#[case] packages: Vec<Value>, #[case] order: &[&str]) {
    let published = published(&metadata(&packages)).expect("it reads");
    assert_eq!(published.crates, order);
    assert_eq!(published.rust_version, "1.89");
}

#[rstest]
#[case::none_publishes(vec![package("t", Publish::No, None, &[])], "no workspace crate publishes")]
#[case::no_rust_version(
    vec![package("a", Publish::Yes, None, &[])],
    "a publishes without a `rust-version`"
)]
#[case::rust_versions_differ(
    vec![package("a", Publish::Yes, RV, &[]), package("b", Publish::Yes, Some("1.90"), &[])],
    "differ"
)]
#[case::a_cycle(
    vec![
        package("a", Publish::Yes, RV, &[("b", None)]),
        package("b", Publish::Yes, RV, &[("a", None)]),
    ],
    "cycle"
)]
fn the_published_crates_refused(#[case] packages: Vec<Value>, #[case] message: &str) {
    let error = published(&metadata(&packages)).expect_err("it is refused");
    assert!(error.to_string().contains(message), "{error}");
}

#[rstest]
#[case::empty("", &[])]
#[case::the_allowed_files(
    "Cargo.toml\nCargo.toml.orig\nCargo.lock\n.cargo_vcs_info.json\nLICENSE\nLICENSE-ZLIB\n\
     README.md\nsrc/lib.rs\n",
    &[]
)]
#[case::windows_separators("src\\core\\binary.rs\r\n", &[])]
#[case::a_test("src/lib.rs\ntests/it/main.rs\n", &["tests/it/main.rs"])]
#[case::a_data_file_under_src("src/table.bin\n", &["src/table.bin"])]
#[case::a_file_at_the_root("notes.txt\nsrc/lib.rs\n", &["notes.txt"])]
fn the_packaged_files_judged(#[case] list: &str, #[case] stray: &[&str]) {
    assert_eq!(strays(list), stray);
}
