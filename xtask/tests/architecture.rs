//! The workspace's architecture, one named test per rule over the crate graph
//! (`cargo metadata`) and the pure crates' sources, against the tables in
//! `xtask/architecture/`. Each rule also fails on its planted violation.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use rstest::rstest;
use std::path::{Path, PathBuf};
use std::process::Command;
use xtask::architecture::{
    ALLOWED_EDGES, HEAVY, LAYERS, Layer, PURE_SOURCES, Package, TABLE_DIR, Tables, Violation,
    allowed_edges, crates_of, heavy, layers, packages, pure_source,
};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits in the workspace")
        .to_path_buf()
}

fn tables() -> Tables {
    let read = |name: &str| {
        std::fs::read_to_string(root().join(TABLE_DIR).join(name)).expect("the table reads")
    };
    Tables::parse(&read("crates.tsv"), &read("externals.tsv")).expect("the tables parse")
}

/// The workspace's crates, from `cargo metadata`.
fn workspace() -> Vec<Package> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--no-deps", "--locked"])
        .current_dir(root())
        .output()
        .expect("cargo metadata runs");
    assert!(output.status.success(), "cargo metadata: {output:?}");
    packages(&String::from_utf8(output.stdout).expect("UTF-8")).expect("the metadata parses")
}

fn assert_none(violations: &[Violation]) {
    let lines: Vec<String> = violations.iter().map(ToString::to_string).collect();
    assert!(lines.is_empty(), "{}", lines.join("\n"));
}

#[test]
fn each_crate_depends_only_on_the_workspace_crates_its_row_allows() {
    assert_none(&allowed_edges(&tables(), &workspace()));
}

#[test]
fn a_crate_depends_only_on_the_layers_its_layer_may_use() {
    assert_none(&layers(&tables(), &workspace()));
}

#[test]
fn a_heavy_third_party_crate_stays_in_the_crates_its_row_names() {
    assert_none(&heavy(&tables(), &workspace()));
}

#[test]
fn a_pure_crate_touches_no_file_system_environment_process_or_network() {
    let tables = tables();
    let pure = crates_of(&tables, Layer::Pure);
    assert!(!pure.is_empty(), "crates.tsv names no pure crate");
    let mut violations = Vec::new();
    for package in workspace()
        .iter()
        .filter(|package| pure.contains(&package.name.as_str()))
    {
        for entry in walkdir::WalkDir::new(package.dir.join("src")) {
            let entry = entry.expect("the source folder walks");
            if entry.path().extension().is_some_and(|ext| ext == "rs") {
                let text = std::fs::read_to_string(entry.path()).expect("the source reads");
                let file = entry.path().display().to_string();
                violations.extend(pure_source(&file, &text).expect("the source parses"));
            }
        }
    }
    assert_none(&violations);
}

/// A workspace of crates `a` (pure), `b` (adapter), `c` (app) and `k` (test kit), with one
/// declared dependency: `from` on `to` as `kind` (`null`, `"dev"` or `"build"`).
fn planted(from: &str, to: &str, kind: &str) -> Vec<Package> {
    let package = |name: &str| {
        let dependencies = if name == from {
            format!(r#"[{{ "name": "{to}", "kind": {kind} }}]"#)
        } else {
            "[]".to_owned()
        };
        format!(
            r#"{{ "name": "{name}", "manifest_path": "/w/{name}/Cargo.toml",
                 "dependencies": {dependencies} }}"#
        )
    };
    let all: Vec<String> = ["a", "b", "c", "k"].into_iter().map(package).collect();
    packages(&format!(r#"{{ "packages": [{}] }}"#, all.join(","))).expect("the metadata parses")
}

fn planted_tables() -> Tables {
    Tables::parse(
        "a\tpure\t-\t-\nb\tadapter\ta\tk\nc\tapp\ta b\tk\nk\ttest-kit\ta b\t-\n",
        "rayon\tb\n",
    )
    .expect("the tables parse")
}

#[rstest]
#[case::an_edge_its_row_does_not_allow("a", "b", "null", ALLOWED_EDGES, "a -> b (dependency)")]
#[case::a_dev_edge_its_row_does_not_allow(
    "a",
    "c",
    r#""dev""#,
    ALLOWED_EDGES,
    "a -> c (dev-dependency)"
)]
#[case::a_pure_crate_on_an_adapter("a", "b", "null", LAYERS, "a (pure) -> b (adapter)")]
#[case::a_library_on_an_app("b", "c", "null", LAYERS, "b (adapter) -> c (app)")]
#[case::a_build_dependency_on_an_app(
    "b",
    "c",
    r#""build""#,
    LAYERS,
    "b (adapter) -> c (app) as a build-dependency"
)]
#[case::a_test_kit_as_a_dependency(
    "c",
    "k",
    "null",
    LAYERS,
    "c (app) -> k (test-kit) as a dependency"
)]
#[case::a_heavy_crate_outside_its_adapter("a", "rayon", "null", HEAVY, "a -> rayon (dependency)")]
fn a_planted_edge_fails_its_rule(
    #[case] from: &str,
    #[case] to: &str,
    #[case] kind: &str,
    #[case] rule: &str,
    #[case] names: &str,
) {
    let tables = planted_tables();
    let workspace = planted(from, to, kind);
    let found: Vec<Violation> = [
        allowed_edges(&tables, &workspace),
        layers(&tables, &workspace),
        heavy(&tables, &workspace),
    ]
    .concat();
    assert!(
        found
            .iter()
            .any(|violation| violation.rule == rule && violation.what.contains(names)),
        "{found:?}"
    );
}

#[rstest]
#[case::an_allowed_edge("b", "a", "null")]
#[case::a_test_kit_as_a_dev_dependency("c", "k", r#""dev""#)]
#[case::a_heavy_crate_in_its_adapter("b", "rayon", "null")]
#[case::a_heavy_crate_as_a_dev_dependency("a", "rayon", r#""dev""#)]
fn an_allowed_edge_passes_every_rule(#[case] from: &str, #[case] to: &str, #[case] kind: &str) {
    let tables = planted_tables();
    let workspace = planted(from, to, kind);
    assert_none(
        &[
            allowed_edges(&tables, &workspace),
            layers(&tables, &workspace),
            heavy(&tables, &workspace),
        ]
        .concat(),
    );
}

#[test]
fn a_crate_with_no_row_fails() {
    let tables = Tables::parse("a\tpure\t-\t-\n", "").expect("the tables parse");
    let found = allowed_edges(&tables, &planted("a", "b", "null"));
    assert!(
        found.iter().any(|violation| violation.rule == ALLOWED_EDGES
            && violation.what.starts_with("b has no row")),
        "{found:?}"
    );
}

#[rstest]
#[case::a_use_of_fs("use std::fs;", "std::fs")]
#[case::a_use_in_a_group("use std::{env, io};", "std::env")]
#[case::a_call_by_its_path("fn f() { let _ = std::fs::read(\"a\"); }", "std::fs::read")]
#[case::a_type_by_its_path("fn f(_: std::process::Command) {}", "std::process::Command")]
#[case::a_leading_colon("use ::std::net::TcpStream;", "std::net::TcpStream")]
#[case::a_glob("use std::env::*;", "std::env::*")]
fn a_planted_path_fails_the_pure_rule(#[case] source: &str, #[case] path: &str) {
    let found = pure_source("src/lib.rs", source).expect("the source parses");
    assert!(
        found.iter().any(|violation| violation.rule == PURE_SOURCES
            && violation.what.ends_with(&format!("names {path}"))),
        "{found:?}"
    );
}

#[rstest]
#[case::io("use std::io::Read;")]
#[case::a_module_named_like_one("mod fs { pub fn f() {} } use fs::f;")]
#[case::a_longer_name("use std::fsx;")]
fn a_pure_source_passes(#[case] source: &str) {
    assert_none(&pure_source("src/lib.rs", source).expect("the source parses"));
}

/// The schema crates and `ddon-client`, each declaring no dependency but `from`'s on `to`.
fn schema_planted(from: &str, to: &str) -> Vec<Package> {
    let package = |name: &str| {
        let dependencies = if name == from {
            format!(r#"[{{ "name": "{to}", "kind": null }}]"#)
        } else {
            "[]".to_owned()
        };
        format!(
            r#"{{ "name": "{name}", "manifest_path": "/w/{name}/Cargo.toml",
                 "dependencies": {dependencies} }}"#
        )
    };
    let all: Vec<String> = [
        "ddon-schema-derive",
        "ddon-schema-api",
        "ddon-schema",
        "ddon-client",
    ]
    .into_iter()
    .map(package)
    .collect();
    packages(&format!(r#"{{ "packages": [{}] }}"#, all.join(","))).expect("the metadata parses")
}

#[rstest]
#[case::the_api_on_the_schema("ddon-schema-api", "ddon-schema")]
#[case::the_api_on_the_client("ddon-schema-api", "ddon-client")]
fn the_schema_api_depends_on_no_impl_crate(#[case] from: &str, #[case] to: &str) {
    let found = allowed_edges(&tables(), &schema_planted(from, to));
    assert!(
        found.iter().any(|violation| violation.rule == ALLOWED_EDGES
            && violation.what.contains(&format!("{from} -> {to}"))),
        "{found:?}"
    );
}

#[rstest]
#[case::the_schema("ddon-schema", true)]
#[case::the_client("ddon-client", true)]
#[case::the_api("ddon-schema-api", false)]
fn only_the_schema_api_depends_on_the_derives(#[case] from: &str, #[case] refused: bool) {
    let tables = tables();
    let found = allowed_edges(&tables, &schema_planted(from, "ddon-schema-derive"));
    let edge = format!("{from} -> ddon-schema-derive");
    assert_eq!(
        found
            .iter()
            .any(|violation| violation.rule == ALLOWED_EDGES && violation.what.contains(&edge)),
        refused,
        "{found:?}"
    );
    let allowed: Vec<&str> = tables
        .crates
        .iter()
        .filter(|(_, rule)| rule.dependencies.contains("ddon-schema-derive"))
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(allowed, ["ddon-schema-api"]);
}

#[rstest]
#[case::the_file_system("use std::fs;", "std::fs")]
#[case::the_environment("fn f() { let _ = std::env::var(\"A\"); }", "std::env::var")]
#[case::a_process("fn f(_: std::process::Command) {}", "std::process::Command")]
fn the_schema_touches_no_file_system_environment_or_process(
    #[case] source: &str,
    #[case] path: &str,
) {
    let tables = tables();
    let pure = crates_of(&tables, Layer::Pure);
    assert!(pure.contains(&"ddon-schema") && pure.contains(&"ddon-schema-api"));
    let found = pure_source("crates/ddon-schema/src/lib.rs", source).expect("the source parses");
    assert!(
        found.iter().any(|violation| violation.rule == PURE_SOURCES
            && violation.what.ends_with(&format!("names {path}"))),
        "{found:?}"
    );
}
