//! The repository's checks (`cargo xtask <task>`): each task is the command CI runs, so a
//! clean `cargo xtask check` here is a clean CI run.

// Test code fails by panicking.
#![cfg_attr(
    test,
    expect(
        clippy::panic_in_result_fn,
        clippy::unwrap_in_result,
        reason = "test code fails by panicking"
    )
)]

mod coverage;
mod profile;
mod sizes;
mod tbl2;

use anyhow::{Context as _, Result, bail};
use clap::{Args, Parser, Subcommand};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;
use xtask::check::{
    ConformanceStep, Gpu, Selection, Step, Suite, check_plan, conformance_packages_for,
    conformance_steps, release_plan,
};
use xtask::docs_check::DocsCheckArgs;
use xtask::generated::Mode;
use xtask::guards;
use xtask::scope::{ScopedPlan, changed_paths};

/// Optional crate or git-diff delta scope for `lint`, `coverage`, and `check`.
#[derive(Args, Clone, Default)]
struct ScopeArgs {
    /// Check only these workspace crates (`-p ddon-schema`).
    #[arg(short = 'p', long = "package")]
    packages: Vec<String>,
    /// Derive changed crates and steps from `git diff --name-only <REF>` plus untracked files.
    #[arg(long, value_name = "REF", num_args = 0..=1, default_missing_value = "HEAD")]
    changed: Option<String>,
}

impl ScopeArgs {
    fn resolve(&self, root: &Path) -> Result<Option<ScopedPlan>> {
        if self.packages.is_empty() && self.changed.is_none() {
            return Ok(None);
        }
        let changed = match &self.changed {
            Some(base) => changed_paths(root, base)?,
            None => Vec::new(),
        };
        Ok(Some(ScopedPlan::from_inputs(&self.packages, &changed)))
    }
}

#[derive(Parser)]
#[command(name = "xtask", about = "ddon-client-explorer's checks")]
struct Cli {
    #[command(subcommand)]
    task: Task,
}

#[derive(Subcommand, Clone)]
enum Task {
    /// Format every crate.
    Fmt,
    /// The format check, clippy at `-D warnings`, ast-grep's rules and the file-size pin.
    Lint {
        #[command(flatten)]
        scope: ScopeArgs,
    },
    /// Every crate's tests, without the client folder: `DDON_CLIENT_DIR` is removed from the
    /// run's environment, so the client suites report `unavailable`.
    Test,
    /// The API documentation of every crate with every feature, its warnings refused, then
    /// `public-api --check`. The doc tests run in `coverage`. Part of `release-check` and the
    /// milestone run, not of `check`.
    Doc,
    /// The library crates' public APIs against their committed snapshots (`xtask/public-api`):
    /// an item gone or changed fails, an item added is listed. Without `--check`, writes them.
    PublicApi {
        /// Checks the snapshots, writing nothing.
        #[arg(long)]
        check: bool,
    },
    /// cargo-deny: licences, advisories, bans and sources.
    Deny,
    /// `doc`, then the crates that publish, in their order: each package's files judged
    /// (sources, manifests, licences and README only), `cargo publish --dry-run` of them all, a
    /// build with their `rust-version`, and a build against their direct dependencies' lowest
    /// allowed versions. Not part of `check`: it takes minutes.
    ReleaseCheck,
    /// The tests and doc tests, instrumented, with 80% line coverage for the workspace and each
    /// crate. The run reads no client folder: `DDON_CLIENT_DIR` is removed from its
    /// environment.
    Coverage {
        /// The machine has no GPU: the drawing tests are skipped by name, and the run says
        /// they are `unavailable`.
        #[arg(long)]
        no_gpu: bool,
        #[command(flatten)]
        scope: ScopeArgs,
    },
    /// The client conformance tests the filters name, but for the milestone rows (the tests
    /// that walk the client folder), in a debug build, when `DDON_CLIENT_DIR` names the
    /// client folder; without it they are `unavailable`, and the command says so. With no
    /// filter it runs `doc`, then every test in release, the milestone rows included: the
    /// milestone run.
    Conformance {
        /// A family (a module of a crate's `tests/conformance`, which selects that
        /// module's tests alone) or a part of a test's name.
        filters: Vec<String>,
    },
    /// `schemas --check`, `lint`, `deny`, `xtask`'s tests (unit and architecture) and `coverage`
    /// (which runs the workspace tests without the client folder): the gate. `doc` is
    /// `release-check`'s and the milestone run's. It runs no suite that reads the client folder,
    /// whatever `DDON_CLIENT_DIR` says; its last line names `conformance` for those. Each step's
    /// time is printed after it.
    Check {
        /// The machine has no GPU: the drawing tests are skipped by name, and the run says
        /// they are `unavailable`.
        #[arg(long)]
        no_gpu: bool,
        #[command(flatten)]
        scope: ScopeArgs,
    },
    /// Deletes the build outputs under the target folder that no build has used for `--days`
    /// days: each profile folder's `build/<crate>/<hash>` folders and `incremental` entries
    /// (and the older layout's `.fingerprint`, `build` and `deps` entries), which Cargo keeps for
    /// every build it has made and never deletes.
    CleanStale {
        /// The age, in days, past which an unused output is deleted.
        #[arg(long, default_value_t = xtask::clean_stale::DEFAULT_DAYS)]
        days: u64,
        /// Lists what it would delete, deleting nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Profiles CPU (`samply`), heap (`dhat`), build timings, or binary size (`cargo-bloat`).
    Profile(profile::ProfileArgs),
    /// Writes ddon-client's rTbl2 class table from a C++ source tree's headers and
    /// `loadData` bodies.
    Tbl2 {
        /// The ddon-data-s2 checkout (its `recompilation/src`).
        #[arg(long)]
        source: PathBuf,
        /// Checks that the committed table is what the sources give, writing nothing.
        #[arg(long)]
        check: bool,
    },
    /// Writes each class's document JSON Schema into the CLI's `schemas` folder.
    Schemas {
        /// Checks that the committed schemas are what the schema crate gives, writing nothing.
        #[arg(long)]
        check: bool,
    },
    /// Compares each class's field table with the client docs' class pages, both ways, and
    /// reports each disagreement with the side the declaring header supports. Fails when it
    /// finds a disagreement or a page it cannot read.
    DocsCheck(DocsCheckArgs),
    /// Checks the documentation site's sources under `docs/`: the draw.io diagrams, no
    /// project-internal mention, the hover abbreviations against the glossary, and (with
    /// `--data-docs`) each link into the client data site. `tools/docs/check.sh` runs it before
    /// the strict Zensical build.
    Site {
        /// Writes the hover abbreviations from the glossary instead of checking them.
        #[arg(long)]
        write: bool,
        /// The client data site's `docs` folder (ddon-data-s2), whose pages the links name.
        #[arg(long)]
        data_docs: Option<PathBuf>,
        /// Exports each stale diagram with this draw.io Desktop executable first, and stamps it.
        #[arg(long)]
        export: Option<PathBuf>,
    },
    /// Prints how far two pictures differ: each one's size, the pixels that differ, and the
    /// mean and largest difference per channel.
    ComparePng {
        a: PathBuf,
        b: PathBuf,
        /// Compare only this rectangle of both, `x,y,w,h`.
        #[arg(long, value_parser = xtask::compare_png::parse_region)]
        region: Option<xtask::compare_png::Region>,
    },
    /// Writes ddon-client's DTI table from the client documentation's extension table.
    Dti {
        /// The client documentation folder (its `reference/versions-and-extensions.md`).
        #[arg(long)]
        source: PathBuf,
        /// Checks that the committed table is what the documentation gives, writing nothing.
        #[arg(long)]
        check: bool,
    },
    /// Writes ddon-schema's class names by DTI id from a list of the client's class names.
    DtiNames {
        /// The names file: one qualified class or struct name per line.
        #[arg(long)]
        source: PathBuf,
        /// Checks that the committed table is what the list gives, writing nothing.
        #[arg(long)]
        check: bool,
    },
    /// Writes ddon-client's enum table, the enumerators of each enum a document's field is
    /// declared as, from a C++ source tree's headers.
    Enums {
        /// The ddon-data-s2 checkout (its `recompilation/src`).
        #[arg(long)]
        source: PathBuf,
        /// Checks that the committed table is what the headers give, writing nothing.
        #[arg(long)]
        check: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli.task) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("xtask: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(task: Task) -> Result<()> {
    let root = workspace_root()?;
    match task {
        Task::Fmt => cargo(&root, &["fmt", "--all"]),
        Task::Lint { scope } => {
            let scoped = scope.resolve(&root)?;
            lint(&root, scoped.as_ref())
        }
        Task::Test => {
            for cmd in xtask::check::test_commands() {
                let arg_refs: Vec<&str> = cmd.iter().map(String::as_str).collect();
                tool(&root, "cargo", &arg_refs, ClientEnv::Remove)?;
            }
            Ok(())
        }
        Task::Doc => doc(&root).and_then(|()| public_api(&root, Mode::Check)),
        Task::PublicApi { check } => public_api(&root, mode(check)),
        Task::Deny => cargo(&root, &["deny", "--locked", "check"]),
        Task::ReleaseCheck => {
            for planned in release_plan() {
                run_step(&root, planned, Gpu::Present, None)?;
            }
            Ok(())
        }
        Task::Coverage { no_gpu, scope } => {
            let scoped = scope.resolve(&root)?;
            run_coverage(&root, Gpu::of(no_gpu), scoped.as_ref())
        }
        Task::Conformance { filters } => conformance(&root, &filters),
        Task::Check { no_gpu, scope } => {
            let gpu = Gpu::of(no_gpu);
            let scoped = scope.resolve(&root)?;
            let plan = check_plan(&ddon_client_fs::ClientFolder::from_env());
            for planned in plan.steps {
                if let Some(delta) = &scoped
                    && !should_run(planned, delta)
                {
                    eprintln!(
                        "xtask: step {} skipped (unchanged in delta)",
                        planned.name()
                    );
                    continue;
                }
                run_step(&root, planned, gpu, scoped.as_ref())?;
            }
            eprintln!("xtask: {}", plan.closing);
            Ok(())
        }
        Task::CleanStale { days, dry_run } => clean_stale(&root, days, dry_run),
        Task::Profile(args) => profile::run(&root, args),
        Task::Tbl2 { source, check } => tbl2::run(&root, &source, mode(check)),
        Task::Schemas { check } => xtask::schemas::run(&root, mode(check)),
        Task::Dti { source, check } => xtask::dti::run(&root, &source, mode(check)),
        Task::DtiNames { source, check } => xtask::dti_names::run(&root, &source, mode(check)),
        Task::Enums { source, check } => xtask::enums::run(&root, &source, mode(check)),
        Task::DocsCheck(args) => docs_check(&args),
        Task::Site {
            write,
            data_docs,
            export,
        } => {
            if let Some(drawio) = export {
                for name in xtask::site::export(&root, &drawio)? {
                    eprintln!("xtask: site: exported and stamped {name}.svg");
                }
            }
            for line in xtask::site::run(&root, mode(!write), data_docs.as_ref())? {
                eprintln!("xtask: {line}");
            }
            Ok(())
        }
        Task::ComparePng { a, b, region } => {
            let mut out = std::io::stdout().lock();
            for line in xtask::compare_png::run(&a, &b, region)? {
                std::io::Write::write_all(&mut out, format!("{line}\n").as_bytes())?;
            }
            Ok(())
        }
    }
}

/// Runs one step of `check`, `release-check` or the milestone run, then prints its time; a
/// failure names the step.
fn should_run(planned: Step, delta: &ScopedPlan) -> bool {
    match planned {
        Step::Schemas => delta.schemas,
        Step::Hakari | Step::Deny => delta.manifests,
        Step::Lint | Step::Doc | Step::Publish => true,
        Step::XtaskTests => delta.xtask_tests,
        Step::Coverage => delta.coverage(),
    }
}

fn run_coverage(root: &Path, gpu: Gpu, scoped: Option<&ScopedPlan>) -> Result<()> {
    match scoped {
        None => coverage::run(root, gpu, &[]),
        Some(delta) if delta.crates.is_empty() => {
            eprintln!("coverage: skipped (no crates under crates/ in scope)");
            Ok(())
        }
        Some(delta) => coverage::run(root, gpu, &delta.crates),
    }
}

fn run_step(root: &Path, planned: Step, gpu: Gpu, scoped: Option<&ScopedPlan>) -> Result<()> {
    timed(planned.name(), || match planned {
        Step::Schemas => run(Task::Schemas { check: true }),
        Step::Hakari => hakari(root),
        Step::Lint => lint(root, scoped),
        Step::Doc => run(Task::Doc),
        Step::Deny => run(Task::Deny),
        Step::XtaskTests => tool(
            root,
            "cargo",
            &["test", "--locked", "-p", "xtask"],
            ClientEnv::Remove,
        ),
        Step::Coverage => run_coverage(root, gpu, scoped),
        Step::Publish => release_check(root),
    })
}

/// Runs `work`, then prints its time under `name`; a failure names it.
fn timed(name: &str, work: impl FnOnce() -> Result<()>) -> Result<()> {
    let start = Instant::now();
    let outcome = work();
    let seconds = start.elapsed().as_secs_f64();
    match outcome {
        Ok(()) => {
            eprintln!("xtask: step {name} took {seconds:.1} s");
            Ok(())
        }
        Err(error) => Err(error.context(format!("step {name} failed after {seconds:.1} s"))),
    }
}

/// The client conformance tests the `filters` name, or every test without one: the suite
/// lists its tests, the run's first line counts those selected, and cargo runs them. Without
/// the client folder, the line that says they are unavailable.
fn conformance(root: &Path, filters: &[String]) -> Result<()> {
    for planned in conformance_steps(filters) {
        run_step(root, planned, Gpu::Present, None)?;
    }
    let metadata = listed(
        root,
        &["metadata", "--format-version", "1", "--no-deps", "--locked"].map(str::to_owned),
    )?;
    let packages: Vec<(String, PathBuf)> = xtask::architecture::packages(&metadata)?
        .into_iter()
        .map(|package| (package.name, package.dir))
        .collect();
    let packages = conformance_packages_for(
        &packages,
        filters,
        |path| std::fs::read_to_string(path).ok(),
        Path::is_file,
    );
    let env_var = xtask::check::required_client_env_var(filters);
    let folder = ddon_client_fs::ClientFolder::resolve(std::env::var_os(env_var), Path::is_dir);
    let listing = match xtask::check::conformance_step_for(&folder, env_var, filters, &packages) {
        ConformanceStep::List(listing) => listing,
        ConformanceStep::Unavailable(line) => {
            eprintln!("xtask: {line}");
            return Ok(());
        }
    };
    let start = Instant::now();
    let suite = Suite::listed(
        &listed(root, &listing.every)?,
        &listed(root, &listing.milestone)?,
    );
    let selection = Selection::of(filters, &suite, &packages)?;
    eprintln!("xtask: {}", selection.line);
    let cargo: Vec<&str> = selection.cargo.iter().map(String::as_str).collect();
    let outcome = tool(root, "cargo", &cargo, ClientEnv::Inherit);
    eprintln!(
        "xtask: conformance took {:.1} s",
        start.elapsed().as_secs_f64()
    );
    outcome
}

/// What `cargo` with `args` prints to its standard output, in `root`; its build's lines pass
/// through.
fn listed(root: &Path, args: &[String]) -> Result<String> {
    eprintln!("xtask: cargo {}", args.join(" "));
    let output = Command::new("cargo")
        .args(args)
        .current_dir(root)
        .stderr(std::process::Stdio::inherit())
        .output()
        .map_err(|error| missing("cargo", error))?;
    if !output.status.success() {
        bail!("`cargo {}` failed ({})", args.join(" "), output.status);
    }
    String::from_utf8(output.stdout).context("the test list is UTF-8")
}

/// `docs-check` over the real file system, its report on stdout.
fn docs_check(args: &DocsCheckArgs) -> Result<()> {
    let files = ddon_client_fs::verify::Files {
        walk: ddon_client_fs::walk,
        read: |path| std::fs::read(path),
    };
    xtask::docs_check::run(args, &files, &mut std::io::stdout().lock())
}

/// The generators' mode from their `--check` flag.
fn mode(check: bool) -> Mode {
    if check { Mode::Check } else { Mode::Write }
}

/// `cargo doc` of every crate with every feature, a rustdoc warning refused. The doc tests run
/// once, instrumented, in `coverage`.
fn doc(root: &Path) -> Result<()> {
    let args = [
        "doc",
        "--workspace",
        "--no-deps",
        "--all-features",
        "--locked",
    ];
    eprintln!(
        "xtask: RUSTDOCFLAGS=\"-D warnings\" cargo {}",
        args.join(" ")
    );
    let status = Command::new("cargo")
        .args(args)
        .env("RUSTDOCFLAGS", "-D warnings")
        .current_dir(root)
        .status()
        .map_err(|error| missing("cargo", error))?;
    if !status.success() {
        bail!("`cargo {}` failed ({status})", args.join(" "));
    }
    Ok(())
}

/// `release-check`'s [`Step::Publish`]: the published crates' packages judged, their dry-run
/// publish, and their builds with the oldest Rust and the lowest dependency versions they
/// allow. The tree may be dirty (`--allow-dirty`): the check answers for the files as they are.
fn release_check(root: &Path) -> Result<()> {
    let metadata = listed(
        root,
        &["metadata", "--format-version", "1", "--no-deps", "--locked"].map(str::to_owned),
    )?;
    let published = xtask::release::published(&metadata)?;
    let target = serde_json::from_str::<serde_json::Value>(&metadata)?["target_directory"]
        .as_str()
        .map(PathBuf::from)
        .context("cargo metadata without `target_directory`")?
        .join("release-check");
    eprintln!(
        "xtask: publishes, in order: {} (rust-version {})",
        published.crates.join(", "),
        published.rust_version
    );
    let mut selected: Vec<&str> = Vec::new();
    for krate in &published.crates {
        selected.extend(["-p", krate.as_str()]);
    }
    let mut strays = Vec::new();
    for krate in &published.crates {
        let list = listed(
            root,
            &[
                "package",
                "--list",
                "--locked",
                "--allow-dirty",
                "-p",
                krate,
            ]
            .map(str::to_owned),
        )?;
        strays.extend(
            xtask::release::strays(&list)
                .into_iter()
                .map(|path| format!("{krate}: {path}")),
        );
    }
    if !strays.is_empty() {
        bail!(
            "files a package does not need (its manifest's `include` leaves them out): {}",
            strays.join(", ")
        );
    }
    let dry_run = [
        &["publish", "--dry-run", "--locked", "--allow-dirty"],
        &selected[..],
    ]
    .concat();
    timed("publish --dry-run", || cargo(root, &dry_run))?;
    let toolchain = format!("+{}", published.rust_version);
    let msrv_dir = target.join("msrv").display().to_string();
    let oldest = [
        &[toolchain.as_str(), "check", "--locked", "--all-features"],
        &["--target-dir", msrv_dir.as_str()][..],
        &selected[..],
    ]
    .concat();
    timed("rust-version", || cargo(root, &oldest))?;
    timed("direct-minimal-versions", || {
        minimal_versions(root, &target.join("minimal"), &selected)
    })?;
    eprintln!("xtask: unavailable: cargo semver-checks, no published version to compare with yet");
    Ok(())
}

/// The selected crates built against their direct dependencies' lowest allowed versions; the
/// lockfile is put back as it was, whatever the build's outcome.
fn minimal_versions(root: &Path, target: &Path, selected: &[&str]) -> Result<()> {
    let lock = root.join("Cargo.lock");
    let saved = std::fs::read(&lock).with_context(|| format!("reading {}", lock.display()))?;
    let target = target.display().to_string();
    let check = [
        &["check", "--all-features", "--target-dir", target.as_str()][..],
        selected,
    ]
    .concat();
    let outcome = cargo(root, &["update", "-Z", "direct-minimal-versions"])
        .and_then(|()| cargo(root, &check));
    std::fs::write(&lock, saved).with_context(|| format!("restoring {}", lock.display()))?;
    outcome
}

/// Each library crate's public API with every feature on, from `cargo public-api`, written into its snapshot or
/// checked against it.
fn public_api(root: &Path, mode: Mode) -> Result<()> {
    use xtask::public_api::{CRATES, SNAPSHOT_DIR, compare, report};
    let dir = root.join(SNAPSHOT_DIR);
    let mut failed = Vec::new();
    for krate in CRATES {
        let current = listed(
            root,
            &["public-api", "-p", krate, "--all-features", "-sss"].map(str::to_owned),
        )
        .context("`cargo public-api` lists the API; install it with `cargo install --locked cargo-public-api`")?;
        let path = dir.join(format!("{krate}.txt"));
        match mode {
            Mode::Write => {
                std::fs::create_dir_all(&dir)
                    .with_context(|| format!("creating {}", dir.display()))?;
                std::fs::write(&path, &current)
                    .with_context(|| format!("writing {}", path.display()))?;
                eprintln!("xtask: wrote {}", path.display());
            }
            Mode::Check => {
                let snapshot = std::fs::read_to_string(&path)
                    .with_context(|| format!("reading {}", path.display()))?;
                let comparison = compare(&snapshot, &current);
                for line in report(krate, &comparison) {
                    eprintln!("xtask: {line}");
                }
                if !comparison.passes() {
                    failed.push(krate);
                }
            }
        }
    }
    if !failed.is_empty() {
        bail!(
            "public API items gone from {}: a deliberate break writes the snapshots again with \
             `cargo xtask public-api`",
            failed.join(", ")
        );
    }
    Ok(())
}

/// The workspace-hack checked: `cargo hakari verify` (its features are what the workspace
/// unifies) and `cargo hakari manage-deps --dry-run` (the crates it serves depend on it). A failure names
/// the command that fixes it.
fn hakari(root: &Path) -> Result<()> {
    cargo(root, &["hakari", "verify"]).context(
        "the workspace-hack is out of date (`cargo hakari generate`), or cargo-hakari is not \
             installed (`cargo install --locked cargo-hakari`)",
    )?;
    cargo(root, &["hakari", "manage-deps", "--dry-run"])
        .context("a crate does not depend on the workspace-hack: run `cargo hakari manage-deps`")
}

/// `clean-stale`: deletes, or with `dry_run` lists, the target folder's build outputs unused
/// for `days` days, and prints how much they held.
fn clean_stale(root: &Path, days: u64, dry_run: bool) -> Result<()> {
    let metadata = listed(
        root,
        &["metadata", "--format-version", "1", "--no-deps", "--locked"].map(str::to_owned),
    )?;
    let target = serde_json::from_str::<serde_json::Value>(&metadata)?["target_directory"]
        .as_str()
        .map(PathBuf::from)
        .context("cargo metadata without `target_directory`")?;
    let age = std::time::Duration::from_secs(days.saturating_mul(24 * 60 * 60));
    let stale = xtask::clean_stale::stale(&target, std::time::SystemTime::now(), age)?;
    for path in &stale.paths {
        eprintln!("xtask: clean-stale: {}", path.display());
    }
    let verb = if dry_run { "would delete" } else { "deleted" };
    if !dry_run {
        xtask::clean_stale::remove(&stale)?;
    }
    eprintln!(
        "xtask: clean-stale: {verb} {} entries unused for {days} days, {} MiB",
        stale.paths.len(),
        stale.bytes / 1_048_576
    );
    Ok(())
}

fn lint(root: &Path, scoped: Option<&ScopedPlan>) -> Result<()> {
    cargo(root, &["fmt", "--all", "--", "--check"])?;
    match scoped {
        None => cargo(
            root,
            &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--locked",
                "--",
                "-D",
                "warnings",
            ],
        )?,
        Some(delta) if delta.clippy() => {
            let mut args = vec!["clippy".to_owned()];
            for krate in &delta.crates {
                args.push("-p".to_owned());
                args.push(krate.clone());
            }
            if delta.xtask_tests {
                args.push("-p".to_owned());
                args.push("xtask".to_owned());
            }
            args.extend([
                "--all-targets".to_owned(),
                "--locked".to_owned(),
                "--".to_owned(),
                "-D".to_owned(),
                "warnings".to_owned(),
            ]);
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            cargo(root, &refs)?;
        }
        Some(_) => eprintln!("xtask: clippy skipped (no workspace crates in delta)"),
    }
    tool(
        root,
        "ast-grep",
        &["test", "--skip-snapshot-tests", "--include-off"],
        ClientEnv::Inherit,
    )?;
    ast_grep_scan(root)?;
    sizes::check(root)
}

/// `ast-grep scan`'s findings judged against the rules' allowlists (`xtask::guards`).
fn ast_grep_scan(root: &Path) -> Result<()> {
    eprintln!("xtask: ast-grep scan --json=stream");
    let output = Command::new("ast-grep")
        .args(["scan", "--json=stream"])
        .current_dir(root)
        .output()
        .map_err(|error| missing("ast-grep", error))?;
    let stdout = String::from_utf8(output.stdout).context("ast-grep's output is UTF-8")?;
    let findings = guards::parse(&stdout)?;
    if !output.status.success() && findings.is_empty() {
        bail!(
            "`ast-grep scan` failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let verdict = guards::judge(&findings, &guards::allowlists(root)?);
    for line in guards::report(&verdict) {
        eprintln!("xtask: {line}");
    }
    if !verdict.passes() {
        bail!(
            "ast-grep: {} finding(s) and {} stale allowlist entr(ies)",
            verdict.refused.len(),
            verdict.stale.len()
        );
    }
    Ok(())
}

/// The workspace root: xtask's manifest directory's parent.
fn workspace_root() -> Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .context("xtask's manifest directory has no parent")
}

fn cargo(root: &Path, args: &[&str]) -> Result<()> {
    tool(root, "cargo", args, ClientEnv::Inherit)
}

/// How a child's environment treats the client folder variables (`DDON_CLIENT_DIR`,
/// `DDON_CLIENT_02030010_DIR`, `DDON_CLIENT_S1_DIR`).
#[derive(Debug, Clone, Copy)]
enum ClientEnv {
    /// The child inherits the variable as it is.
    Inherit,
    /// The child runs without it, so the client suites report `unavailable` at once.
    Remove,
}

/// Runs `program` in `root`, its output passed through; a missing tool names how to install it.
fn tool(root: &Path, program: &str, args: &[&str], client: ClientEnv) -> Result<()> {
    let mut command = Command::new(program);
    command.args(args).current_dir(root);
    let without = match client {
        ClientEnv::Inherit => "",
        ClientEnv::Remove => {
            command.env_remove(ddon_client_fs::CLIENT_DIR_VAR);
            for route in xtask::check::CLIENT_ENV_ROUTES {
                command.env_remove(route.env_var);
            }
            " (without the client folder)"
        }
    };
    eprintln!("xtask: {program} {}{without}", args.join(" "));
    let status = command.status().map_err(|error| missing(program, error))?;
    if !status.success() {
        // A cargo subcommand that is not installed fails here too (`no such command`).
        bail!(
            "`{program} {}` failed ({status}); the tools: cargo-deny, cargo-llvm-cov, ast-grep, cargo-hakari",
            args.join(" ")
        );
    }
    Ok(())
}

/// A tool that could not start; a missing one names how to install it.
fn missing(program: &str, error: std::io::Error) -> anyhow::Error {
    if error.kind() == ErrorKind::NotFound {
        anyhow::anyhow!(
            "`{program}` is not on PATH: install it with `cargo install --locked {program}`"
        )
    } else {
        anyhow::Error::new(error).context(format!("starting `{program}`"))
    }
}
