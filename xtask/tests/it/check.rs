//! `check`'s plan, which holds no client suite with or without a client folder and leaves the
//! API documentation to `release-check` and the milestone run, and
//! `conformance`'s: the suite listed, then every test in release or the tests the filters
//! name in debug, a refusal for a filter that names no test, and an `unavailable` line naming
//! why for each way the folder can be missing. The test run with and without a GPU.

use ddon_client_fs::{ClientDirs, ClientFolder, Unavailable};
use rstest::rstest;
use std::path::{Path, PathBuf};
use xtask::check::{
    ConformanceStep, DRAWING_TESTS, Gpu, Selection, Step, Suite, TestRun, check_plan,
    conformance_packages, conformance_packages_for, conformance_step, conformance_steps,
    coverage_commands, release_plan, test_commands, test_run,
};
use xtask::scope::ScopedPlan;

#[rstest]
#[case::present(false, Gpu::Present)]
#[case::absent(true, Gpu::Absent)]
fn gpu_follows_the_no_gpu_flag(#[case] no_gpu: bool, #[case] expected: Gpu) {
    assert_eq!(Gpu::of(no_gpu), expected);
}

#[rstest]
#[case::with_a_gpu_every_test_runs(Gpu::Present, TestRun { args: vec![], line: None })]
#[case::without_one_each_drawing_test_is_skipped_and_unavailable(
    Gpu::Absent,
    TestRun {
        args: DRAWING_TESTS.iter().flat_map(|name| ["--skip".to_owned(), (*name).to_owned()]).collect(),
        line: Some("unavailable: the drawing tests need a working graphics adapter (2 skipped)".to_owned()),
    }
)]
fn the_drawing_tests_run_only_with_a_gpu(#[case] gpu: Gpu, #[case] expected: TestRun) {
    assert_eq!(test_run(gpu), expected);
}

/// The folder `named` resolves to when `c/nativePC` and its `rom` are the only directories.
fn resolved(named: &str) -> ClientFolder {
    let folder = ClientFolder::resolve(Some(named.into()), |path| {
        path == Path::new("c/nativePC") || path == Path::new("c/nativePC/rom")
    });
    assert_eq!(
        folder,
        ClientFolder::Available(ClientDirs {
            native: PathBuf::from("c/nativePC"),
            rom: PathBuf::from("c/nativePC/rom"),
        })
    );
    folder
}

#[rstest]
#[case::folder_set(resolved("c/nativePC"), "the milestone run")]
#[case::folder_unset(
    ClientFolder::Unavailable(Unavailable::NotNamed),
    "the milestone run, with DDON_CLIENT_DIR naming the client folder"
)]
fn check_plans_no_client_suite(#[case] folder: ClientFolder, #[case] ending: &str) {
    let plan = check_plan(&folder);
    assert_eq!(
        plan.steps,
        [
            Step::Schemas,
            Step::Hakari,
            Step::Lint,
            Step::Deny,
            Step::XtaskTests,
            Step::Coverage,
        ]
    );
    let names: Vec<&str> = plan.steps.iter().map(|step| step.name()).collect();
    assert_eq!(
        names,
        [
            "schemas",
            "hakari",
            "lint",
            "deny",
            "xtask-tests",
            "coverage"
        ]
    );
    assert!(
        plan.closing
            .starts_with("check ran no client suite: `cargo xtask conformance <family>...`"),
        "{}",
        plan.closing
    );
    assert!(plan.closing.ends_with(ending), "{}", plan.closing);
}

/// What the suite's binary prints for `--list`.
const EVERY: &str = "the_classes_with_files_and_no_reader_are_the_listed_ones: test\n\
     texture::every_texture_decodes: test\n\
     texture::mips::case_1_one: test\n\
     texture_paths::every_path_resolves: test\n\
     stage::every_stage_reads: test\n\
     stage::stage_200_reads: test\n\
     \n\
     6 tests, 0 benchmarks\n";

/// What it prints for `--list --ignored`, with the line ends of a Windows console.
const MILESTONE: &str = "texture::every_texture_decodes: test\r\n\
     texture_paths::every_path_resolves: test\r\n\
     stage::every_stage_reads: test\r\n\
     \r\n\
     3 tests, 0 benchmarks\r\n";

/// What cargo lists and then runs for `filters`, as lines: the two listings, the run's first
/// line, and the run's arguments. A refusal is its message.
fn conformance(folder: &ClientFolder, filters: &[&str]) -> Result<Vec<String>, String> {
    let filters: Vec<String> = filters.iter().map(|&filter| filter.to_owned()).collect();
    let packages = ["ddon-cli".to_owned(), "ddon-schema".to_owned()];
    let listing = match conformance_step(folder, &filters, &packages) {
        ConformanceStep::List(listing) => listing,
        ConformanceStep::Unavailable(line) => return Err(line),
    };
    let suite = Suite::listed(EVERY, MILESTONE);
    let selection =
        Selection::of(&filters, &suite, &packages).map_err(|error| error.to_string())?;
    Ok(vec![
        listing.every.join(" "),
        listing.milestone.join(" "),
        selection.line,
        selection.cargo.join(" "),
    ])
}

#[rstest]
#[case::no_filter_is_every_test_in_release(
    &[],
    [
        "test --release --locked --all-features -p ddon-cli -p ddon-schema --test conformance -- --list",
        "test --release --locked --all-features -p ddon-cli -p ddon-schema --test conformance -- --list --ignored",
        "conformance: every test, the milestone run: 6 tests in release, 3 of them milestone rows",
        "test --release --locked --all-features -p ddon-cli -p ddon-schema --test conformance -- --nocapture --include-ignored",
    ]
)]
#[case::one_family_is_its_module_alone_in_debug(
    &["texture"],
    [
        "test --locked --all-features -p ddon-cli -p ddon-schema --test conformance -- --list",
        "test --locked --all-features -p ddon-cli -p ddon-schema --test conformance -- --list --ignored",
        "conformance: 1 of 6 tests in debug: texture; 1 milestone rows of theirs wait for the \
         run with no filter",
        "test --locked --all-features -p ddon-cli -p ddon-schema --test conformance -- --nocapture texture::",
    ]
)]
#[case::two_families_in_the_order_named(
    &["stage", "texture_paths"],
    [
        "test --locked --all-features -p ddon-cli -p ddon-schema --test conformance -- --list",
        "test --locked --all-features -p ddon-cli -p ddon-schema --test conformance -- --list --ignored",
        "conformance: 1 of 6 tests in debug: stage texture_paths; 2 milestone rows of theirs \
         wait for the run with no filter",
        "test --locked --all-features -p ddon-cli -p ddon-schema --test conformance -- --nocapture stage:: texture_paths::",
    ]
)]
#[case::a_part_of_a_test_s_name(
    &["no_reader"],
    [
        "test --locked --all-features -p ddon-cli -p ddon-schema --test conformance -- --list",
        "test --locked --all-features -p ddon-cli -p ddon-schema --test conformance -- --list --ignored",
        "conformance: 1 of 6 tests in debug: no_reader; 0 milestone rows of theirs wait for the \
         run with no filter",
        "test --locked --all-features -p ddon-cli -p ddon-schema --test conformance -- --nocapture no_reader",
    ]
)]
#[case::a_family_and_a_part_of_a_name(
    &["texture_paths", "200"],
    [
        "test --locked --all-features -p ddon-cli -p ddon-schema --test conformance -- --list",
        "test --locked --all-features -p ddon-cli -p ddon-schema --test conformance -- --list --ignored",
        "conformance: 1 of 6 tests in debug: texture_paths 200; 1 milestone rows of theirs wait \
         for the run with no filter",
        "test --locked --all-features -p ddon-cli -p ddon-schema --test conformance -- --nocapture texture_paths:: 200",
    ]
)]
fn conformance_lists_the_suite_and_runs_what_the_filters_name(
    #[case] filters: &[&str],
    #[case] lines: [&str; 4],
    #[values("c/nativePC", "c/nativePC/rom")] named: &str,
) {
    assert_eq!(
        conformance(&resolved(named), filters),
        Ok(lines.map(str::to_owned).to_vec())
    );
}

#[rstest]
#[case::unknown_alone(&["textures"], "`textures`")]
#[case::unknown_after_a_family(&["stage", "main"], "`main`")]
fn a_filter_that_names_no_test_is_refused_with_the_families(
    #[case] filters: &[&str],
    #[case] unknown: &str,
) {
    let refusal = conformance(&resolved("c/nativePC"), filters).expect_err("refused");
    assert!(refusal.starts_with(unknown), "{refusal}");
    assert!(
        refusal.ends_with("the families: stage, texture, texture_paths"),
        "{refusal}"
    );
}

#[rstest]
#[case::not_named(Unavailable::NotNamed, "DDON_CLIENT_DIR is not set")]
#[case::not_a_directory(Unavailable::NotADirectory(PathBuf::from("x")), "x is not a directory")]
#[case::no_rom(
    Unavailable::NoRom { child: PathBuf::from("x/rom"), named: PathBuf::from("x") },
    "no rom folder"
)]
fn an_unavailable_folder_says_why_and_lists_nothing(
    #[case] reason: Unavailable,
    #[case] why: &str,
    #[values(&[], &["texture"])] filters: &[&str],
) {
    let line = conformance(&ClientFolder::Unavailable(reason), filters).expect_err("unavailable");
    assert!(line.starts_with("conformance: unavailable ("), "{line}");
    assert!(line.contains(why), "{line}");
    assert!(line.contains("did not run"), "{line}");
}

/// The crates whose tests hold a conformance suite, among the workspace's: none, one, many.
#[rstest]
#[case::none(&[], &[])]
#[case::one(&["b"], &["b"])]
#[case::many_sorted(&["c", "a"], &["a", "c"])]
fn the_suites_are_the_crates_with_a_conformance_main(
    #[case] with_suite: &[&str],
    #[case] expected: &[&str],
) {
    let packages: Vec<(String, PathBuf)> = ["c", "b", "a"]
        .iter()
        .map(|name| ((*name).to_owned(), PathBuf::from("crates").join(name)))
        .collect();
    let suites: Vec<PathBuf> = with_suite
        .iter()
        .map(|name| {
            PathBuf::from("crates")
                .join(name)
                .join("tests/conformance/main.rs")
        })
        .collect();
    let found = conformance_packages(&packages, |path| {
        suites
            .iter()
            .any(|suite| path.components().eq(suite.components()))
    });
    assert_eq!(found, expected);
}

#[rstest]
#[case::check(check_plan(&ClientFolder::Unavailable(Unavailable::NotNamed)).steps, false)]
#[case::release_check(release_plan(), true)]
#[case::the_milestone_run(conformance_steps(&[]), true)]
#[case::a_change_s_conformance_gate(conformance_steps(&["shader".to_owned()]), false)]
fn the_api_documentation_is_checked_before_a_publish_and_at_a_milestone(
    #[case] steps: Vec<Step>,
    #[case] documented: bool,
) {
    assert_eq!(steps.contains(&Step::Doc), documented);
}

#[test]
fn release_check_checks_the_documentation_before_it_judges_the_packages() {
    assert_eq!(release_plan(), [Step::Doc, Step::Publish]);
    let names: Vec<&str> = release_plan().iter().map(|step| step.name()).collect();
    assert_eq!(names, ["doc", "publish"]);
}

#[rstest]
#[case::family_selects_owning_crates_only(&["shader"], &["ddon-cli", "ddon-schema"])]
#[case::macro_family_selects_cli_only(&["enrich"], &["ddon-cli"])]
#[case::substring_falls_back_to_all(&["no_reader"], &["ddon-cli", "ddon-gui", "ddon-schema"])]
#[case::empty_keeps_all(&[], &["ddon-cli", "ddon-gui", "ddon-schema"])]
fn conformance_filters_compile_only_crates_that_own_named_families(
    #[case] filters: &[&str],
    #[case] expected: &[&str],
) {
    let packages = [
        ("ddon-cli".to_owned(), PathBuf::from("crates/ddon-cli")),
        ("ddon-gui".to_owned(), PathBuf::from("crates/ddon-gui")),
        (
            "ddon-schema".to_owned(),
            PathBuf::from("crates/ddon-schema"),
        ),
    ];
    let mains = [
        (
            PathBuf::from("crates/ddon-cli/tests/conformance/main.rs"),
            "mod support;\nfamilies!(enrich, shader);\n",
        ),
        (
            PathBuf::from("crates/ddon-gui/tests/conformance/main.rs"),
            "mod window;\n",
        ),
        (
            PathBuf::from("crates/ddon-schema/tests/conformance/main.rs"),
            "families!(shader, tbl2);\n",
        ),
    ];
    let filters: Vec<String> = filters.iter().map(|&f| f.to_owned()).collect();
    let found = conformance_packages_for(
        &packages,
        &filters,
        |path| {
            mains
                .iter()
                .find(|(candidate, _)| path.components().eq(candidate.components()))
                .map(|(_, text)| (*text).to_owned())
        },
        |path| {
            mains
                .iter()
                .any(|(candidate, _)| path.components().eq(candidate.components()))
        },
    );
    assert_eq!(found, expected);
}

#[test]
fn scoped_plan_maps_changed_files_and_explicit_crates() {
    let docs_only = ScopedPlan::from_inputs(&[], &["docs/manual/features/savedata.md".into()]);
    assert_eq!(
        docs_only,
        ScopedPlan {
            crates: vec![],
            schemas: false,
            manifests: false,
            xtask_tests: false,
        }
    );
    assert!(!docs_only.clippy() && !docs_only.coverage());
    let shader = ScopedPlan::from_inputs(
        &[],
        &[
            "crates/ddon-schema/src/lib.rs".into(),
            "crates/ddon-cli/src/main.rs".into(),
        ],
    );
    assert!(shader.schemas && shader.clippy() && shader.coverage());
    assert!(!shader.manifests && !shader.xtask_tests);
    assert_eq!(shader.crates, vec!["ddon-cli", "ddon-schema"]);

    let manifest = ScopedPlan::from_inputs(&["xtask".into()], &["Cargo.toml".into()]);
    assert!(
        manifest.manifests && manifest.xtask_tests && manifest.clippy() && !manifest.coverage()
    );
}

#[test]
fn test_commands_isolate_gpu_serialized_crates() {
    let cmds = test_commands();
    let joined: Vec<String> = cmds.iter().map(|c| c.join(" ")).collect();
    assert_eq!(
        joined,
        vec![
            "test --workspace --exclude ddon-render --locked -- --quiet",
            "test -p ddon-render --locked -- --quiet --test-threads=1",
        ]
    );
}

#[rstest]
#[case::full_workspace_gpu(
    Gpu::Present,
    &[],
    vec![
        "llvm-cov --workspace --exclude xtask --exclude ddon-render --doctests --locked --no-report -- --quiet",
        "llvm-cov --no-clean -p ddon-render --doctests --locked --json --summary-only --output-path target/coverage/summary.json -- --quiet --test-threads=1",
        "llvm-cov report --doctests --json --summary-only --output-path target/coverage/summary.json",
    ]
)]
#[case::full_workspace_no_gpu(
    Gpu::Absent,
    &[],
    vec![
        "llvm-cov --workspace --exclude xtask --exclude ddon-render --doctests --locked --no-report -- --quiet --skip a_gltf_document_is_drawn --skip a_model_file_is_exported_in_memory_and_drawn",
        "llvm-cov --no-clean -p ddon-render --doctests --locked --json --summary-only --output-path target/coverage/summary.json -- --quiet --test-threads=1 --skip a_gltf_document_is_drawn --skip a_model_file_is_exported_in_memory_and_drawn",
        "llvm-cov report --doctests --json --summary-only --output-path target/coverage/summary.json",
    ]
)]
#[case::scoped_non_gpu_only(
    Gpu::Present,
    &["ddon-export"],
    vec![
        "llvm-cov -p ddon-export --locked --json --summary-only --output-path target/coverage/summary.json -- --quiet",
    ]
)]
#[case::scoped_gpu_only(
    Gpu::Present,
    &["ddon-render"],
    vec![
        "llvm-cov -p ddon-render --locked --json --summary-only --output-path target/coverage/summary.json -- --quiet --test-threads=1",
    ]
)]
#[case::scoped_mixed(
    Gpu::Present,
    &["ddon-export", "ddon-render"],
    vec![
        "llvm-cov -p ddon-export --locked --no-report -- --quiet",
        "llvm-cov --no-clean -p ddon-render --locked --json --summary-only --output-path target/coverage/summary.json -- --quiet --test-threads=1",
        "llvm-cov report --json --summary-only --output-path target/coverage/summary.json",
    ]
)]
fn coverage_commands_serialize_gpu_crates(
    #[case] gpu: Gpu,
    #[case] pkgs: &[&str],
    #[case] expected: Vec<&str>,
) {
    let packages: Vec<String> = pkgs.iter().map(|&s| s.to_owned()).collect();
    let got: Vec<String> = coverage_commands(gpu, &packages, "target/coverage/summary.json")
        .into_iter()
        .map(|c| c.join(" "))
        .collect();
    assert_eq!(got, expected);
}

#[rstest]
#[case::empty(&[], "DDON_CLIENT_DIR")]
#[case::s1_cli(&["client_01010004"], "DDON_CLIENT_S1_DIR")]
#[case::s1_schema(&["season1"], "DDON_CLIENT_S1_DIR")]
#[case::s1_both(&["client_01010004", "season1"], "DDON_CLIENT_S1_DIR")]
#[case::s1_nested_test(&["client_01010004::build_and_archives_round_trip_on_01010004"], "DDON_CLIENT_S1_DIR")]
#[case::s2_02030010(&["client_02030010"], "DDON_CLIENT_02030010_DIR")]
#[case::mixed_routes(&["client_01010004", "client_02030010"], "DDON_CLIENT_DIR")]
#[case::s1_and_default(&["client_01010004", "model"], "DDON_CLIENT_DIR")]
fn required_client_env_var_matches_routes(#[case] filters: &[&str], #[case] expected: &str) {
    let owned: Vec<String> = filters.iter().map(|&f| f.to_owned()).collect();
    assert_eq!(xtask::check::required_client_env_var(&owned), expected);
}

#[test]
fn conformance_step_for_unavailable_names_selected_env_var() {
    let folder = ddon_client_fs::ClientFolder::Unavailable(ddon_client_fs::Unavailable::NotNamed);
    let step = xtask::check::conformance_step_for(
        &folder,
        "DDON_CLIENT_S1_DIR",
        &["client_01010004".to_owned()],
        &["ddon-cli".to_owned()],
    );
    assert!(matches!(
        step,
        ConformanceStep::Unavailable(ref line)
            if line.contains("DDON_CLIENT_S1_DIR is not set") && !line.contains("DDON_CLIENT_DIR")
    ));
}
