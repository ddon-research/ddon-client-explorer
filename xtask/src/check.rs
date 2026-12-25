//! What `cargo xtask check` runs, which is no suite that reads the client folder, and what
//! `cargo xtask conformance` runs of the client conformance suites: the tests its filters name,
//! or every one of them.

use anyhow::{Result, bail};
use ddon_client_fs::{CLIENT_DIR_VAR, ClientFolder};
use std::collections::BTreeSet;
use std::path::Path;

/// The test target, in each crate that has one, that reads the client folder.
pub const CONFORMANCE_TARGET: &str = "conformance";

/// The crates of `packages` (each a name and its folder) whose tests hold a conformance suite
/// (`tests/conformance/main.rs`), by name: `exists` says whether a file is there.
pub fn conformance_packages(
    packages: &[(String, std::path::PathBuf)],
    exists: impl Fn(&Path) -> bool,
) -> Vec<String> {
    let mut found: Vec<String> = packages
        .iter()
        .filter(|(_, dir)| exists(&dir.join("tests").join(CONFORMANCE_TARGET).join("main.rs")))
        .map(|(name, _)| name.clone())
        .collect();
    found.sort();
    found
}

/// Restricts conformance packages to those owning at least one exact family in `filters` when
/// every filter names a discovered family module across the workspace; otherwise falls back to
/// all conformance packages so substring filters and error listings keep full coverage.
pub fn conformance_packages_for(
    packages: &[(String, std::path::PathBuf)],
    filters: &[String],
    read: impl Fn(&Path) -> Option<String>,
    exists: impl Fn(&Path) -> bool,
) -> Vec<String> {
    let all = conformance_packages(packages, &exists);
    if filters.is_empty() {
        return all;
    }
    let mut by_pkg: Vec<(String, BTreeSet<String>)> = Vec::new();
    let mut known_families = BTreeSet::new();
    for (name, dir) in packages {
        if !all.contains(name) {
            continue;
        }
        let main = dir.join("tests").join(CONFORMANCE_TARGET).join("main.rs");
        let mut fams = read(&main).map_or_default(|src| families_in_source(&src));
        for filter in filters {
            let file = dir
                .join("tests")
                .join(CONFORMANCE_TARGET)
                .join(format!("{filter}.rs"));
            let nested = dir
                .join("tests")
                .join(CONFORMANCE_TARGET)
                .join(filter)
                .join("mod.rs");
            if exists(&file) || exists(&nested) {
                fams.insert(filter.clone());
            }
        }
        known_families.extend(fams.iter().cloned());
        by_pkg.push((name.clone(), fams));
    }
    if !filters.iter().all(|filter| known_families.contains(filter)) {
        return all;
    }
    let matched: Vec<String> = by_pkg
        .into_iter()
        .filter(|(_, fams)| filters.iter().any(|filter| fams.contains(filter)))
        .map(|(name, _)| name)
        .collect();
    if matched.is_empty() { all } else { matched }
}

/// Extracts declared family module names from a `tests/conformance/main.rs` source string.
fn families_in_source(source: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut in_macro = false;
    for raw_line in source.lines() {
        let line = raw_line.split("//").next().unwrap_or("").trim();
        if let Some(rest) = line.strip_prefix("mod ")
            && let Some(ident) = rest.strip_suffix(';')
        {
            let ident = ident.trim();
            if is_ident(ident) && ident != "support" {
                out.insert(ident.to_owned());
            }
        }
        let mut slice = line;
        if !in_macro {
            let Some(pos) = slice.find("families!(") else {
                continue;
            };
            slice = &slice[pos + "families!(".len()..];
            in_macro = true;
        }
        if let Some(end) = slice.find(')') {
            collect_idents(&slice[..end], &mut out);
            in_macro = false;
        } else {
            collect_idents(slice, &mut out);
        }
    }
    out
}

fn collect_idents(text: &str, out: &mut BTreeSet<String>) {
    for token in text.split([',', ' ', '\t']) {
        let ident = token.trim();
        if is_ident(ident) {
            out.insert(ident.to_owned());
        }
    }
}

fn is_ident(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// `-p <crate>` for each of `packages`, then the conformance target.
fn targets(packages: &[String]) -> Vec<String> {
    let mut args = Vec::new();
    for package in packages {
        args.push("-p".to_owned());
        args.push(package.clone());
    }
    args.push("--test".to_owned());
    args.push(CONFORMANCE_TARGET.to_owned());
    args
}

/// What marks a test that walks the client folder: its `#[ignore]` reason starts with this, a
/// filtered run leaves it out, and the run with no filter includes it.
pub const MILESTONE: &str = "milestone";

/// The drawing tests skipped when `--no-gpu` is passed, by name: on a hosted Windows runner
/// D3D12 WARP (`Microsoft Basic Render Driver`) shares one `ID3D12Device` per process, so
/// tests that open and drop separate `Renderer::new()` instances can race on teardown and
/// crash with `STATUS_ACCESS_VIOLATION`, while machines without any working adapter skip live
/// pixel draws altogether. The drawing tests in `ddon-render` and `ddon-gui` that share one
/// device per process still run when a working adapter is present.
pub const DRAWING_TESTS: [&str; 2] = [
    // ddon-cli: tests/it/render.rs pixel draws.
    "a_gltf_document_is_drawn",
    "a_model_file_is_exported_in_memory_and_drawn",
];

/// Whether the machine a test run is on has a graphics device for the drawing tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gpu {
    /// It has one: every test runs.
    Present,
    /// It has none: the [`DRAWING_TESTS`] are skipped, and `unavailable`, never passed.
    Absent,
}

impl Gpu {
    /// Whether a graphics device is present from a `--no-gpu` flag.
    #[must_use]
    pub const fn of(no_gpu: bool) -> Self {
        if no_gpu { Self::Absent } else { Self::Present }
    }
}

/// What the test binaries are given for a run, and the line the run prints first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestRun {
    /// The arguments after cargo's `--`: libtest's `--skip` for each test left out.
    pub args: Vec<String>,
    /// The line that says which tests did not run, when some did not.
    pub line: Option<String>,
}

/// Crates whose test binaries open real graphics devices and must run with `--test-threads=1`
/// so adapters do not race on concurrent creation/teardown.
pub const GPU_SERIALIZED_CRATES: [&str; 1] = ["ddon-render"];

fn is_gpu_serialized(package: &str) -> bool {
    GPU_SERIALIZED_CRATES.contains(&package)
}

/// The `cargo test` commands for `xtask test`, isolating [`GPU_SERIALIZED_CRATES`] onto a
/// dedicated single-threaded invocation.
#[must_use]
pub fn test_commands() -> Vec<Vec<String>> {
    let mut main_cmd = vec!["test".to_owned(), "--workspace".to_owned()];
    for krate in GPU_SERIALIZED_CRATES {
        main_cmd.push("--exclude".to_owned());
        main_cmd.push(krate.to_owned());
    }
    main_cmd.extend(["--locked", "--", "--quiet"].map(str::to_owned));
    let mut cmds = vec![main_cmd];
    for krate in GPU_SERIALIZED_CRATES {
        cmds.push(
            [
                "test",
                "-p",
                krate,
                "--locked",
                "--",
                "--quiet",
                "--test-threads=1",
            ]
            .map(str::to_owned)
            .to_vec(),
        );
    }
    cmds
}

fn full_coverage_commands(skip_args: &[String], summary_path: &str) -> Vec<Vec<String>> {
    let mut first = vec![
        "llvm-cov".to_owned(),
        "--workspace".to_owned(),
        "--exclude".to_owned(),
        "xtask".to_owned(),
    ];
    for krate in GPU_SERIALIZED_CRATES {
        first.push("--exclude".to_owned());
        first.push(krate.to_owned());
    }
    first.extend(["--doctests", "--locked", "--no-report", "--", "--quiet"].map(str::to_owned));
    first.extend(skip_args.iter().cloned());

    let mut second = vec!["llvm-cov".to_owned(), "--no-clean".to_owned()];
    for krate in GPU_SERIALIZED_CRATES {
        second.push("-p".to_owned());
        second.push(krate.to_owned());
    }
    second.extend(
        [
            "--doctests",
            "--locked",
            "--json",
            "--summary-only",
            "--output-path",
            summary_path,
            "--",
            "--quiet",
            "--test-threads=1",
        ]
        .map(str::to_owned),
    );
    second.extend(skip_args.iter().cloned());

    // `-p <krate>` on the second run filters its own summary JSON to `<krate>` alone; a final
    // workspace-wide `report` merges every crate's profraw accumulated in the target dir.
    let report = [
        "llvm-cov",
        "report",
        "--doctests",
        "--json",
        "--summary-only",
        "--output-path",
        summary_path,
    ]
    .map(str::to_owned)
    .to_vec();
    vec![first, second, report]
}

fn scoped_single_coverage(
    pkgs: &[&String],
    skip_args: &[String],
    summary_path: &str,
    serialize: bool,
) -> Vec<String> {
    let mut cmd = vec!["llvm-cov".to_owned()];
    for pkg in pkgs {
        cmd.push("-p".to_owned());
        cmd.push((*pkg).clone());
    }
    cmd.extend(
        [
            "--locked",
            "--json",
            "--summary-only",
            "--output-path",
            summary_path,
            "--",
            "--quiet",
        ]
        .map(str::to_owned),
    );
    if serialize {
        cmd.push("--test-threads=1".to_owned());
    }
    cmd.extend(skip_args.iter().cloned());
    cmd
}

fn scoped_split_coverage(
    other_pkgs: &[&String],
    gpu_pkgs: &[&String],
    skip_args: &[String],
    summary_path: &str,
) -> Vec<Vec<String>> {
    let mut first = vec!["llvm-cov".to_owned()];
    for pkg in other_pkgs {
        first.push("-p".to_owned());
        first.push((*pkg).clone());
    }
    first.extend(["--locked", "--no-report", "--", "--quiet"].map(str::to_owned));
    first.extend(skip_args.iter().cloned());

    let mut second = vec!["llvm-cov".to_owned(), "--no-clean".to_owned()];
    for pkg in gpu_pkgs {
        second.push("-p".to_owned());
        second.push((*pkg).clone());
    }
    second.extend(
        [
            "--locked",
            "--json",
            "--summary-only",
            "--output-path",
            summary_path,
            "--",
            "--quiet",
            "--test-threads=1",
        ]
        .map(str::to_owned),
    );
    second.extend(skip_args.iter().cloned());

    let report = [
        "llvm-cov",
        "report",
        "--json",
        "--summary-only",
        "--output-path",
        summary_path,
    ]
    .map(str::to_owned)
    .to_vec();
    vec![first, second, report]
}

/// The `cargo llvm-cov` commands for `xtask coverage`, isolating [`GPU_SERIALIZED_CRATES`] onto
/// a second `--no-clean -- --quiet --test-threads=1` pass and merging every crate via `report`.
#[must_use]
pub fn coverage_commands(gpu: Gpu, packages: &[String], summary_path: &str) -> Vec<Vec<String>> {
    let skip_args = test_run(gpu).args;
    if packages.is_empty() {
        return full_coverage_commands(&skip_args, summary_path);
    }
    let (gpu_pkgs, other_pkgs): (Vec<&String>, Vec<&String>) =
        packages.iter().partition(|p| is_gpu_serialized(p.as_str()));
    if other_pkgs.is_empty() {
        return vec![scoped_single_coverage(
            &gpu_pkgs,
            &skip_args,
            summary_path,
            true,
        )];
    }
    if gpu_pkgs.is_empty() {
        return vec![scoped_single_coverage(
            &other_pkgs,
            &skip_args,
            summary_path,
            false,
        )];
    }
    scoped_split_coverage(&other_pkgs, &gpu_pkgs, &skip_args, summary_path)
}

/// The test run on a machine with or without a `gpu`.
pub fn test_run(gpu: Gpu) -> TestRun {
    match gpu {
        Gpu::Present => TestRun {
            args: Vec::new(),
            line: None,
        },
        Gpu::Absent => TestRun {
            args: DRAWING_TESTS
                .iter()
                .flat_map(|name| ["--skip".to_owned(), (*name).to_owned()])
                .collect(),
            line: Some(format!(
                "unavailable: the drawing tests need a working graphics adapter ({} skipped)",
                DRAWING_TESTS.len()
            )),
        },
    }
}

/// A step of `check`, `release-check` or the milestone run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The committed schemas are what the schema crate gives.
    Schemas,
    /// The workspace-hack is what `cargo hakari generate` writes, and the crates it serves depend
    /// on it.
    Hakari,
    /// The format check, clippy, the ast-grep rules and the file-size pin.
    Lint,
    /// The API documentation at `-D warnings` and the public API snapshots.
    Doc,
    /// cargo-deny.
    Deny,
    /// xtask's own unit and architecture tests.
    XtaskTests,
    /// The tests, instrumented, without the client folder.
    Coverage,
    /// The published crates' packages judged, their dry-run publish, and their builds with
    /// the oldest Rust and the lowest dependency versions they allow.
    Publish,
}

impl Step {
    /// The step's name in `check`'s lines.
    pub fn name(self) -> &'static str {
        match self {
            Self::Schemas => "schemas",
            Self::Hakari => "hakari",
            Self::Lint => "lint",
            Self::Doc => "doc",
            Self::Deny => "deny",
            Self::XtaskTests => "xtask-tests",
            Self::Coverage => "coverage",
            Self::Publish => "publish",
        }
    }
}

/// What `check` does: its steps in order, and the line it ends with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckPlan {
    /// The steps, none of which reads the client folder.
    pub steps: Vec<Step>,
    /// The line that names the commands for the client suites, which `check` leaves out.
    pub closing: String,
}

/// `check`'s plan. The steps are the same with and without a client `folder`: the suites that
/// read it are `cargo xtask conformance`'s, and the closing line says how to run them. The API
/// documentation and the public API snapshots ([`Step::Doc`]) are `release-check`'s and the
/// milestone run's, never a change's gate.
pub fn check_plan(folder: &ClientFolder) -> CheckPlan {
    let with_folder = match folder {
        ClientFolder::Available(_) => String::new(),
        ClientFolder::Unavailable(_) => format!(", with {CLIENT_DIR_VAR} naming the client folder"),
    };
    CheckPlan {
        steps: vec![
            Step::Schemas,
            Step::Hakari,
            Step::Lint,
            Step::Deny,
            Step::XtaskTests,
            Step::Coverage,
        ],
        closing: format!(
            "check ran no client suite: `cargo xtask conformance <family>...` runs the families \
             a change touched, and `cargo xtask conformance` alone every row, the milestone \
             run{with_folder}"
        ),
    }
}

/// `release-check`'s steps: the API documentation and the public API snapshots, then the
/// published crates' packages and builds.
pub fn release_plan() -> Vec<Step> {
    vec![Step::Doc, Step::Publish]
}

/// The steps a conformance run takes before its tests: the milestone run (no filter) checks
/// the API documentation and the public API snapshots; a filtered run, a change's gate, none.
pub fn conformance_steps(filters: &[String]) -> Vec<Step> {
    if filters.is_empty() {
        vec![Step::Doc]
    } else {
        Vec::new()
    }
}

/// The build a conformance run uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    /// The development build, for the tests a filter names.
    Debug,
    /// The release build, for every test.
    Release,
}

impl Profile {
    /// The profile for a run with these filters: release for every test, debug for a part.
    pub fn of(filters: &[String]) -> Self {
        if filters.is_empty() {
            Self::Release
        } else {
            Self::Debug
        }
    }

    /// `cargo test` with the profile's flag.
    fn cargo_test(self) -> Vec<String> {
        let flags: &[&str] = match self {
            Self::Debug => &["test", "--locked", "--all-features"],
            Self::Release => &["test", "--release", "--locked", "--all-features"],
        };
        flags.iter().map(|&flag| flag.to_owned()).collect()
    }

    fn name(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Release => "release",
        }
    }
}

/// The conformance suite: the tests its binary lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suite {
    /// Each test's path, as the binary names it.
    pub tests: Vec<String>,
    /// Those of them a filtered run leaves out: the milestone rows.
    pub milestone: BTreeSet<String>,
}

impl Suite {
    /// The suite from its binary's `--list` output, `every` test and the ignored ones (the
    /// `milestone` rows): each `<path>: test` line.
    pub fn listed(every: &str, milestone: &str) -> Self {
        fn paths(listing: &str) -> impl Iterator<Item = String> {
            listing
                .lines()
                .filter_map(|line| line.trim().strip_suffix(": test"))
                .map(str::to_owned)
        }
        Self {
            tests: paths(every).collect(),
            milestone: paths(milestone).collect(),
        }
    }
}

/// What the conformance command does for a client folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConformanceStep {
    /// List the suite's tests, then run the [`Selection`] of them.
    List(Listing),
    /// No client folder: the suite is `unavailable`, never passed; the line says why.
    Unavailable(String),
}

/// The cargo arguments that make the suite list its tests; each run's standard output is one
/// of [`Suite::listed`]'s listings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    /// Lists every test.
    pub every: Vec<String>,
    /// Lists the milestone rows.
    pub milestone: Vec<String>,
}

/// Maps a client-folder environment variable to the conformance families that read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientEnvRoute {
    /// Environment variable naming the client folder.
    pub env_var: &'static str,
    /// Conformance family module names served by `env_var`.
    pub families: &'static [&'static str],
}

/// Alternate client-folder environment variables for non-default conformance families.
pub const CLIENT_ENV_ROUTES: &[ClientEnvRoute] = &[
    ClientEnvRoute {
        env_var: "DDON_CLIENT_S1_DIR",
        families: &["client_01010004", "season1"],
    },
    ClientEnvRoute {
        env_var: "DDON_CLIENT_02030010_DIR",
        families: &["client_02030010"],
    },
];

/// Returns the client-folder environment variable required by `filters`, defaulting to
/// [`CLIENT_DIR_VAR`] when unfiltered or when filters span multiple client folders.
pub fn required_client_env_var(filters: &[String]) -> &'static str {
    if filters.is_empty() {
        return CLIENT_DIR_VAR;
    }
    for route in CLIENT_ENV_ROUTES {
        let all_match = filters.iter().all(|filter| {
            route.families.iter().any(|family| {
                filter == family
                    || filter
                        .strip_prefix(family)
                        .is_some_and(|rest| rest.starts_with("::"))
            })
        });
        if all_match {
            return route.env_var;
        }
    }
    CLIENT_DIR_VAR
}

/// The conformance step for `folder`: the suites of `packages` listed in the `filters'`
/// profile when the folder is available, or the `unavailable` line that names `env_var`.
pub fn conformance_step_for(
    folder: &ClientFolder,
    env_var: &str,
    filters: &[String],
    packages: &[String],
) -> ConformanceStep {
    match folder {
        ClientFolder::Available(_) => {
            let mut every = Profile::of(filters).cargo_test();
            every.extend(targets(packages));
            every.extend(["--", "--list"].map(str::to_owned));
            let mut milestone = every.clone();
            milestone.push("--ignored".to_owned());
            ConformanceStep::List(Listing { every, milestone })
        }
        ClientFolder::Unavailable(reason) => {
            let shown = match reason {
                ddon_client_fs::Unavailable::NotNamed => format!("{env_var} is not set"),
                other => other.to_string(),
            };
            ConformanceStep::Unavailable(format!(
                "conformance: unavailable ({shown}); the client suite did not run: set \
                 {env_var} to run it"
            ))
        }
    }
}

/// The conformance step for `folder` using the default [`CLIENT_DIR_VAR`] variable.
pub fn conformance_step(
    folder: &ClientFolder,
    filters: &[String],
    packages: &[String],
) -> ConformanceStep {
    conformance_step_for(folder, CLIENT_DIR_VAR, filters, packages)
}

/// The conformance tests one run takes of the suite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    /// The run's first line: how many tests run of how many exist, in which build.
    pub line: String,
    /// What cargo runs.
    pub cargo: Vec<String>,
}

impl Selection {
    /// The tests `filters` name in the `suite` of `packages`' conformance targets. A filter is
    /// a family (a module of a suite, which selects the module's tests alone, in every crate
    /// whose suite has it) or a part of a test's path, and a filtered run leaves the milestone
    /// rows out. No filter selects every test, the milestone rows included. A filter that
    /// names no test is refused with the list of the families.
    pub fn of(filters: &[String], suite: &Suite, packages: &[String]) -> Result<Self> {
        let profile = Profile::of(filters);
        let families: BTreeSet<&str> = suite
            .tests
            .iter()
            .filter_map(|test| test.split_once("::").map(|(family, _)| family))
            .collect();
        // What the test binary is given: a family's filter is its module's path, which the
        // path of each of its tests starts with.
        let mut given = Vec::new();
        for filter in filters {
            if families.contains(filter.as_str()) {
                given.push(format!("{filter}::"));
            } else if suite.tests.iter().any(|test| test.contains(filter)) {
                given.push(filter.clone());
            } else {
                let families: Vec<&str> = families.into_iter().collect();
                bail!(
                    "`{filter}` is no conformance family and part of no test's name; the \
                     families: {}",
                    families.join(", ")
                );
            }
        }
        let exist = suite.tests.len();
        let mut cargo = profile.cargo_test();
        cargo.extend(targets(packages));
        cargo.extend(["--", "--nocapture"].map(str::to_owned));
        let line = if given.is_empty() {
            cargo.push("--include-ignored".to_owned());
            format!(
                "conformance: every test, the {MILESTONE} run: {exist} tests in {}, {} of them \
                 {MILESTONE} rows",
                profile.name(),
                suite.milestone.len()
            )
        } else {
            let named = suite
                .tests
                .iter()
                .filter(|test| given.iter().any(|part| test.contains(part)));
            let (left, run): (Vec<_>, Vec<_>) =
                named.partition(|test| suite.milestone.contains(*test));
            format!(
                "conformance: {} of {exist} tests in {}: {}; {} {MILESTONE} rows of theirs wait \
                 for the run with no filter",
                run.len(),
                profile.name(),
                filters.join(" "),
                left.len()
            )
        };
        cargo.extend(given);
        Ok(Self { line, cargo })
    }
}
