//! The workspace's architecture, one named test per rule over the crate graph
//! (`cargo metadata`) and the pure crates' sources, against the tables in
//! `xtask/architecture/`. Each rule also fails on its planted violation.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod source_rules;

use rstest::rstest;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use xtask::architecture::{
    ALLOWED_EDGES, HEAVY, LAYERS, Layer, Package, TABLE_DIR, Tables, Violation, ZERO_DEPS,
    allowed_edges, crates_of, heavy, layers, packages, zero_dependencies,
};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits in the workspace")
        .to_path_buf()
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let read = |name: &str| {
            std::fs::read_to_string(root().join(TABLE_DIR).join(name)).expect("the table reads")
        };
        Tables::parse(&read("crates.tsv"), &read("externals.tsv")).expect("the tables parse")
    })
}

/// The workspace's crates, from `cargo metadata`.
fn workspace() -> &'static [Package] {
    static PACKAGES: OnceLock<Vec<Package>> = OnceLock::new();
    PACKAGES.get_or_init(|| {
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let output = Command::new(cargo)
            .args(["metadata", "--format-version", "1", "--no-deps", "--locked"])
            .current_dir(root())
            .output()
            .expect("cargo metadata runs");
        assert!(output.status.success(), "cargo metadata: {output:?}");
        packages(&String::from_utf8(output.stdout).expect("UTF-8")).expect("the metadata parses")
    })
}

fn assert_none(violations: &[Violation]) {
    let lines: Vec<String> = violations.iter().map(ToString::to_string).collect();
    assert!(lines.is_empty(), "{}", lines.join("\n"));
}

/// Pure crates excluded from public-API source checks: proc-macros and the workspace-hack crate.
const PURE_EXCLUDED: [&str; 2] = ["ddon-schema-derive", "workspace-hack"];

fn pure_library_crates(tables: &Tables) -> Vec<&str> {
    crates_of(tables, Layer::Pure)
        .into_iter()
        .filter(|name| !PURE_EXCLUDED.contains(name))
        .collect()
}

/// Each `.rs` file under `package`'s `src`, with its text.
fn sources(package: &Package) -> &'static [(String, String)] {
    static CACHE: OnceLock<BTreeMap<String, Vec<(String, String)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        let mut map = BTreeMap::new();
        for pkg in workspace() {
            let src = pkg.dir.join("src");
            if !src.is_dir() {
                continue;
            }
            let files: Vec<(String, String)> = walkdir::WalkDir::new(src)
                .into_iter()
                .map(|entry| entry.expect("the source folder walks"))
                .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "rs"))
                .map(|entry| {
                    let text = std::fs::read_to_string(entry.path()).expect("the source reads");
                    (entry.path().display().to_string(), text)
                })
                .collect();
            map.insert(pkg.name.clone(), files);
        }
        map
    });
    cache.get(&package.name).map_or(&[], Vec::as_slice)
}

#[test]
fn each_crate_depends_only_on_the_workspace_crates_its_row_allows() {
    assert_none(&allowed_edges(tables(), workspace()));
}

#[test]
fn a_crate_depends_only_on_the_layers_its_layer_may_use() {
    assert_none(&layers(tables(), workspace()));
}

#[test]
fn a_heavy_third_party_crate_stays_in_the_crates_its_row_names() {
    assert_none(&heavy(tables(), workspace()));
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

/// The window and the command line, the window declaring a dependency on the command line.
fn gui_on_cli() -> Vec<Package> {
    let package = |name: &str, dependencies: &str| {
        format!(
            r#"{{ "name": "{name}", "manifest_path": "/w/{name}/Cargo.toml",
                 "dependencies": {dependencies} }}"#
        )
    };
    let all = [
        package("ddon-gui", r#"[{ "name": "ddon-cli", "kind": null }]"#),
        package("ddon-cli", "[]"),
    ];
    packages(&format!(r#"{{ "packages": [{}] }}"#, all.join(","))).expect("the metadata parses")
}

#[rstest]
#[case::its_row_leaves_the_cli_out(ALLOWED_EDGES, "ddon-gui -> ddon-cli (dependency)")]
#[case::an_app_on_an_app(LAYERS, "ddon-gui (app) -> ddon-cli (app)")]
fn the_window_depends_on_the_library_and_never_on_the_command_line(
    #[case] rule: &str,
    #[case] edge: &str,
) {
    let tables = tables();
    let workspace = gui_on_cli();
    let found = [
        allowed_edges(tables, &workspace),
        layers(tables, &workspace),
    ]
    .concat();
    assert!(
        found
            .iter()
            .any(|violation| violation.rule == rule && violation.what.contains(edge)),
        "{found:?}"
    );
}

#[rstest]
#[case::the_api_on_the_schema("ddon-schema-api", "ddon-schema")]
#[case::the_api_on_the_client("ddon-schema-api", "ddon-client")]
fn the_schema_api_depends_on_no_impl_crate(#[case] from: &str, #[case] to: &str) {
    let found = allowed_edges(tables(), &schema_planted(from, to));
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
    let found = allowed_edges(tables, &schema_planted(from, "ddon-schema-derive"));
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

#[test]
fn ddon_render_api_declares_no_normal_or_build_dependencies() {
    let zero = ["ddon-render-api"];
    for name in zero {
        assert!(
            workspace().iter().any(|package| package.name == name),
            "workspace is missing {name}"
        );
    }
    assert_none(&zero_dependencies(&zero, workspace()));
}

/// The ports and the crates around them, each declaring no dependency but `from`'s on `to`.
fn ports_planted(from: &str, to: &str) -> Vec<Package> {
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
        "ddon-schema-api",
        "ddon-schema",
        "ddon-client-api",
        "ddon-client",
        "ddon-client-fs",
        "ddon-export",
        "ddon-cli",
    ]
    .into_iter()
    .map(package)
    .collect();
    packages(&format!(r#"{{ "packages": [{}] }}"#, all.join(","))).expect("the metadata parses")
}

#[rstest]
#[case::the_schema_api("ddon-schema-api", false)]
#[case::the_schema("ddon-schema", true)]
#[case::the_client("ddon-client", true)]
#[case::the_folder("ddon-client-fs", true)]
fn the_client_api_depends_only_on_the_schema_api(#[case] to: &str, #[case] refused: bool) {
    let found = allowed_edges(tables(), &ports_planted("ddon-client-api", to));
    let edge = format!("ddon-client-api -> {to}");
    assert_eq!(
        found
            .iter()
            .any(|violation| violation.rule == ALLOWED_EDGES && violation.what.contains(&edge)),
        refused,
        "{found:?}"
    );
}

#[rstest]
#[case::the_client("ddon-client", false)]
#[case::the_ports("ddon-client-api", false)]
#[case::the_folder("ddon-client-fs", true)]
#[case::the_command_line("ddon-cli", true)]
fn the_export_reads_the_client_through_its_ports_never_the_folder(
    #[case] to: &str,
    #[case] refused: bool,
) {
    let found = allowed_edges(tables(), &ports_planted("ddon-export", to));
    let edge = format!("ddon-export -> {to}");
    assert_eq!(
        found
            .iter()
            .any(|violation| violation.rule == ALLOWED_EDGES && violation.what.contains(&edge)),
        refused,
        "{found:?}"
    );
}

#[rstest]
#[case::normal_external("serde", "null", true)]
#[case::normal_workspace("workspace-hack", "null", true)]
#[case::build_dep("cc", r#""build""#, true)]
#[case::dev_dep("rstest", r#""dev""#, false)]
fn a_planted_zero_dependency_edge_fails_its_rule(
    #[case] dep: &str,
    #[case] kind: &str,
    #[case] refused: bool,
) {
    let metadata = format!(
        r#"{{ "packages": [{{ "name": "ddon-render-api", "manifest_path": "/w/r/Cargo.toml",
            "dependencies": [{{ "name": "{dep}", "kind": {kind} }}] }}] }}"#
    );
    let pkgs = packages(&metadata).expect("the metadata parses");
    let found = zero_dependencies(&["ddon-render-api"], &pkgs);
    assert_eq!(
        found.iter().any(|violation| violation.rule == ZERO_DEPS),
        refused,
        "{found:?}"
    );
}
