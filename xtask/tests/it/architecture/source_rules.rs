//! Source-level and public-API architecture rule tests and their planted violations.

use super::{assert_none, pure_library_crates, root, sources, tables, workspace};
use rstest::rstest;
use xtask::architecture::{
    FS_CRATE, FS_LIBRARY, GUI_UI_FREE_MODULES, GUI_UI_FREE_PATHS, Layer, NO_PATH_API,
    NO_STRING_ERROR_API, PROCESS_ADAPTER_ONLY, PURE_SOURCES, crates_of, file_system_source,
    path_api, process_source, pure_source, string_error_api, ui_free_source,
};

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

#[test]
fn a_pure_crate_s_public_api_names_no_path_or_path_buf() {
    let tables = tables();
    let pure = pure_library_crates(tables);
    assert!(!pure.is_empty(), "crates.tsv names no pure library crate");
    let mut violations = Vec::new();
    for package in workspace()
        .iter()
        .filter(|package| pure.contains(&package.name.as_str()))
    {
        for (file, text) in sources(package) {
            violations.extend(path_api(file, text).expect("the source parses"));
        }
    }
    assert_none(&violations);
}

#[test]
fn a_library_crate_s_public_api_uses_no_string_or_vec_string_result_error() {
    let tables = tables();
    let mut library = pure_library_crates(tables);
    library.extend(crates_of(tables, Layer::Adapter));
    assert!(!library.is_empty(), "crates.tsv names no library crate");
    let mut violations = Vec::new();
    for package in workspace()
        .iter()
        .filter(|package| library.contains(&package.name.as_str()))
    {
        for (file, text) in sources(package) {
            violations.extend(string_error_api(file, text).expect("the source parses"));
        }
    }
    assert_none(&violations);
}

#[test]
fn ddon_gui_pure_logic_modules_name_no_ui_framework_crate() {
    let gui_src = root().join("crates/ddon-gui/src");
    let mut files = Vec::new();
    for rel in GUI_UI_FREE_PATHS {
        let path = gui_src.join(rel);
        assert!(
            path.is_file(),
            "missing UI-free module path: {}",
            path.display()
        );
        files.push(path);
    }
    let export_io_dir = gui_src.join("export_io");
    assert!(
        export_io_dir.is_dir(),
        "missing UI-free module directory: {}",
        export_io_dir.display()
    );
    let mut export_io_count = 0usize;
    for entry in walkdir::WalkDir::new(&export_io_dir) {
        let entry = entry.expect("export_io walks");
        if entry.path().extension().is_some_and(|ext| ext == "rs") {
            files.push(entry.path().to_path_buf());
            export_io_count += 1;
        }
    }
    assert!(export_io_count > 0, "export_io has no .rs files");
    let mut violations = Vec::new();
    for path in files {
        let text = std::fs::read_to_string(&path).expect("the source reads");
        let label = path.display().to_string();
        violations.extend(ui_free_source(&label, &text).expect("the source parses"));
    }
    assert_none(&violations);
}

#[test]
fn only_ddon_client_fs_among_libraries_and_apps_names_process_command() {
    let tables = tables();
    let mut checked = crates_of(tables, Layer::Pure);
    checked.extend(crates_of(tables, Layer::Adapter));
    checked.extend(crates_of(tables, Layer::App));
    assert!(checked.contains(&FS_CRATE));
    let mut violations = Vec::new();
    for package in workspace()
        .iter()
        .filter(|package| checked.contains(&package.name.as_str()))
    {
        for (file, text) in sources(package) {
            violations
                .extend(process_source(&package.name, file, text).expect("the source parses"));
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

#[rstest]
#[case::result_string("pub fn f() -> Result<(), String> { Ok(()) }", true)]
#[case::result_vec_string("pub fn f() -> Result<Vec<u8>, Vec<String>> { Ok(Vec::new()) }", true)]
#[case::trait_std_result_string(
    "pub trait T { fn g() -> std::result::Result<u32, String>; }",
    true
)]
#[case::core_result_string("pub fn f() -> core::result::Result<(), String> { Ok(()) }", true)]
#[case::pub_type_alias("pub type R = Result<(), String>;", true)]
#[case::pub_struct_field("pub struct S { pub r: Result<(), String> }", true)]
#[case::pub_enum_variant_field("pub enum E { V(Result<(), Vec<String>>) }", true)]
#[case::pub_const("pub const C: Option<Result<(), String>> = None;", true)]
#[case::pub_static("pub static S: Option<Result<(), String>> = None;", true)]
#[case::impl_const("impl S { pub const C: Option<Result<(), String>> = None; }", true)]
#[case::trait_const("pub trait T { const C: Option<Result<(), String>> = None; }", true)]
#[case::trait_supertrait("pub trait T: From<Result<(), String>> {}", true)]
#[case::trait_generic_bound("pub trait T<X: Into<Result<(), Vec<String>>>> {}", true)]
#[case::impl_assoc_err_string("impl FromStr for Foo { type Err = String; }", true)]
#[case::trait_assoc_error_vec_string("pub trait T { type Error = Vec<String>; }", true)]
#[case::impl_assoc_err_typed("impl FromStr for Foo { type Err = MyError; }", false)]
#[case::trait_assoc_item_string("pub trait T { type Item = String; }", false)]
#[case::ok_string("pub fn f() -> Result<String, MyError> { Ok(String::new()) }", false)]
#[case::ok_option_vec_string(
    "pub fn f() -> Result<Option<(usize, Vec<String>)>, HlslError> { Ok(None) }",
    false
)]
#[case::private_fn("fn f() -> Result<(), String> { Ok(()) }", false)]
fn a_planted_string_error_fails_the_string_error_api_rule(
    #[case] source: &str,
    #[case] refused: bool,
) {
    let found = string_error_api("src/lib.rs", source).expect("the source parses");
    assert_eq!(
        found
            .iter()
            .any(|violation| violation.rule == NO_STRING_ERROR_API),
        refused,
        "{found:?}"
    );
}

#[rstest]
#[case::use_egui("use egui::Ui;", true)]
#[case::eframe_context("fn f(_: &eframe::egui::Context) {}", true)]
#[case::aliased_egui("use egui as ui; fn f(_: ui::Color32) {}", true)]
#[case::egui_dock("use egui_dock::DockState;", true)]
#[case::std_and_domain("use std::collections::BTreeMap; pub fn f() {}", false)]
fn a_planted_ui_import_fails_the_gui_ui_free_rule(#[case] source: &str, #[case] refused: bool) {
    let found = ui_free_source("handlers/table.rs", source).expect("the source parses");
    assert_eq!(
        found
            .iter()
            .any(|violation| violation.rule == GUI_UI_FREE_MODULES),
        refused,
        "{found:?}"
    );
}

#[rstest]
#[case::gui_command(
    "ddon-gui",
    "fn f() { let _ = std::process::Command::new(\"x\"); }",
    true
)]
#[case::cli_aliased_command(
    "ddon-cli",
    "use std::process as p; fn f() { let _ = p::Command::new(\"fxc\"); }",
    true
)]
#[case::gui_use_process_module(
    "ddon-gui",
    "use std::process; fn f() { let _ = process::Command::new(\"x\"); }",
    true
)]
#[case::gui_use_process_self(
    "ddon-gui",
    "use std::process::{self}; fn f() { process::Command::new(\"x\"); }",
    true
)]
#[case::fs_adapter(
    FS_CRATE,
    "use std::process::Command; fn f() { let _ = Command::new(\"fxc\"); }",
    false
)]
#[case::cli_exit_code("ddon-cli", "use std::process::ExitCode;", false)]
#[case::gui_process_id("ddon-gui", "fn f() -> u32 { std::process::id() }", false)]
fn a_planted_process_command_fails_outside_ddon_client_fs(
    #[case] package: &str,
    #[case] source: &str,
    #[case] refused: bool,
) {
    let found = process_source(package, "src/lib.rs", source).expect("the source parses");
    assert_eq!(
        found
            .iter()
            .any(|violation| violation.rule == PROCESS_ADAPTER_ONLY),
        refused,
        "{found:?}"
    );
}
