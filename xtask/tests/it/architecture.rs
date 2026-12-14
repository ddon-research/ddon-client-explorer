//! The workspace's architecture, one named test per rule over the crate graph
//! (`cargo metadata`) and the pure crates' sources, against the tables in
//! `xtask/architecture/`. Each rule also fails on its planted violation.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use rstest::rstest;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use xtask::architecture::{
    ALLOWED_EDGES, FS_CRATE, FS_LIBRARY, HEAVY, LAYERS, Layer, NO_PATH_API, PURE_SOURCES, Package,
    TABLE_DIR, Tables, Violation, allowed_edges, crates_of, file_system_source, heavy, layers,
    packages, path_api, pure_source,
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

#[test]
fn a_pure_crate_touches_no_file_system_environment_process_or_network() {
    let tables = tables();
    let pure = crates_of(tables, Layer::Pure);
    assert!(!pure.is_empty(), "crates.tsv names no pure crate");
    let mut violations = Vec::new();
    for package in workspace()
        .iter()
        .filter(|package| pure.contains(&package.name.as_str()))
    {
        for (file, text) in sources(package) {
            violations.extend(pure_source(file, text).expect("the source parses"));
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
#[case::a_std_glob("use std::*; fn f() { let _ = fs::read(\"a\"); }", "std::*")]
#[case::an_aliased_std(
    "use std as s; fn f() { let _ = s::fs::read(\"a\"); }",
    "std::fs::read"
)]
#[case::a_self_aliased_std(
    "use std::{self as s}; fn f() { let _ = s::env::var(\"A\"); }",
    "std::env::var"
)]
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
#[case::an_aliased_io_use("use std as s; use s::io::Read;")]
#[case::an_io_glob("use std::io::*;")]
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

#[rstest]
#[case::the_file_system("use std::fs;", "std::fs")]
#[case::the_environment("fn f() { let _ = std::env::var(\"A\"); }", "std::env::var")]
#[case::a_process("fn f(_: std::process::Command) {}", "std::process::Command")]
fn the_schema_touches_no_file_system_environment_or_process(
    #[case] source: &str,
    #[case] path: &str,
) {
    let tables = tables();
    let pure = crates_of(tables, Layer::Pure);
    assert!(pure.contains(&"ddon-schema") && pure.contains(&"ddon-schema-api"));
    let found = pure_source("crates/ddon-schema/src/lib.rs", source).expect("the source parses");
    assert!(
        found.iter().any(|violation| violation.rule == PURE_SOURCES
            && violation.what.ends_with(&format!("names {path}"))),
        "{found:?}"
    );
}

/// The library crates whose public API names no file-system path: the schema, the client, the
/// client's ports and the export.
const PATHLESS: [&str; 4] = [
    "ddon-schema",
    "ddon-client",
    "ddon-client-api",
    "ddon-export",
];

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
fn a_pure_crate_s_public_api_names_no_path_or_path_buf() {
    let tables = tables();
    let pure = crates_of(tables, Layer::Pure);
    let mut violations = Vec::new();
    for package in workspace()
        .iter()
        .filter(|package| PATHLESS.contains(&package.name.as_str()))
    {
        assert!(
            pure.contains(&package.name.as_str()),
            "{} is pure",
            package.name
        );
        for (file, text) in sources(package) {
            violations.extend(path_api(file, text).expect("the source parses"));
        }
    }
    assert_none(&violations);
}

#[test]
fn only_ddon_client_fs_among_the_library_crates_touches_the_file_system() {
    let tables = tables();
    let mut library = crates_of(tables, Layer::Pure);
    library.extend(crates_of(tables, Layer::Adapter));
    assert!(library.contains(&FS_CRATE));
    let mut violations = Vec::new();
    for package in workspace()
        .iter()
        .filter(|package| library.contains(&package.name.as_str()))
    {
        for (file, text) in sources(package) {
            violations
                .extend(file_system_source(&package.name, file, text).expect("the source parses"));
        }
    }
    assert_none(&violations);
}

#[rstest]
#[case::a_function_s_argument("pub fn f(_: &std::path::Path) {}", "fn f names Path")]
#[case::a_function_s_result(
    "use std::path::PathBuf; pub fn f() -> PathBuf { PathBuf::new() }",
    "fn f names PathBuf"
)]
#[case::inside_another_type("pub fn f(_: Option<&Path>) {}", "fn f names Path")]
#[case::a_public_method(
    "pub struct S; impl S { pub fn f(&self, _: &Path) {} }",
    "fn f names Path"
)]
#[case::a_trait_s_method("pub trait T { fn f(&self, _: &Path); }", "fn f names Path")]
#[case::a_trait_impl_s_method(
    "impl From<&Path> for S { fn from(_: &Path) -> Self { S } }",
    "fn from names Path"
)]
#[case::a_public_field("pub struct S { pub dir: PathBuf }", "S.dir names PathBuf")]
#[case::a_variant_s_field("pub enum E { A(PathBuf) }", "E::A.0 names PathBuf")]
#[case::in_a_public_module("pub mod m { pub fn f(_: &Path) {} }", "fn f names Path")]
#[case::a_public_type_alias("pub type Bad = std::path::PathBuf;", "type Bad names PathBuf")]
#[case::a_public_static(
    "pub static BAD: Option<std::path::PathBuf> = None;",
    "static BAD names PathBuf"
)]
#[case::a_public_const(
    "pub const BAD: Option<&std::path::Path> = None;",
    "const BAD names Path"
)]
#[case::a_public_reexport("pub use std::path::PathBuf;", "use names PathBuf")]
fn a_planted_path_fails_the_path_api_rule(#[case] source: &str, #[case] what: &str) {
    let found = path_api("src/lib.rs", source).expect("the source parses");
    assert!(
        found.iter().any(|violation| violation.rule == NO_PATH_API
            && violation.what == format!("src/lib.rs: {what}")),
        "{found:?}"
    );
}

#[rstest]
#[case::a_name_as_text("pub fn f(_: &str) {}")]
#[case::a_private_function("fn f(_: &Path) {}")]
#[case::a_crate_function("pub(crate) fn f(_: &Path) {}")]
#[case::a_private_field("pub struct S { dir: PathBuf }")]
#[case::a_private_method("pub struct S; impl S { fn f(&self, _: &Path) {} }")]
#[case::a_private_module("mod m { pub fn f(_: &Path) {} }")]
#[case::a_longer_name("pub fn f(_: &SourcePath) {}")]
fn a_pathless_api_passes(#[case] source: &str) {
    assert_none(&path_api("src/lib.rs", source).expect("the source parses"));
}

#[rstest]
#[case::the_client("ddon-client", "use std::fs;", true)]
#[case::the_schema("ddon-schema", "fn f() { let _ = std::fs::read(\"a\"); }", true)]
#[case::the_ports("ddon-client-api", "fn f(_: std::fs::File) {}", true)]
#[case::the_export(
    "ddon-export",
    "fn f() { let _ = std::fs::write(\"a\", b\"\"); }",
    true
)]
#[case::the_folder_s_adapter(FS_CRATE, "use std::fs;", false)]
#[case::no_file_system("ddon-client", "use std::io::Read;", false)]
fn a_planted_file_system_use_fails_outside_ddon_client_fs(
    #[case] package: &str,
    #[case] source: &str,
    #[case] refused: bool,
) {
    let found = file_system_source(package, "src/lib.rs", source).expect("the source parses");
    assert_eq!(
        found.iter().any(|violation| violation.rule == FS_LIBRARY),
        refused,
        "{found:?}"
    );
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
#[case::the_file_system("use std::fs;", "std::fs")]
#[case::the_environment("fn f() { let _ = std::env::var(\"A\"); }", "std::env::var")]
#[case::a_process("fn f(_: std::process::Command) {}", "std::process::Command")]
fn the_export_touches_no_file_system_environment_or_process(
    #[case] source: &str,
    #[case] path: &str,
) {
    assert!(crates_of(tables(), Layer::Pure).contains(&"ddon-export"));
    let found = pure_source("crates/ddon-export/src/lib.rs", source).expect("the source parses");
    assert!(
        found.iter().any(|violation| violation.rule == PURE_SOURCES
            && violation.what.ends_with(&format!("names {path}"))),
        "{found:?}"
    );
}
