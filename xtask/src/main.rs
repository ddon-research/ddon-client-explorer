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
mod sizes;
mod tbl2;

use anyhow::{Context as _, Result, bail};
use clap::{Parser, Subcommand};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;
use xtask::check::{ConformanceStep, conformance_step};
use xtask::docs_check::DocsCheckArgs;
use xtask::generated::Mode;
use xtask::guards;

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
    Lint,
    /// Every crate's tests.
    Test,
    /// cargo-deny: licences, advisories, bans and sources.
    Deny,
    /// The tests, instrumented, with 80% line coverage for the workspace and each crate. The
    /// run reads no client folder: `DDON_CLIENT_DIR` is removed from its environment.
    Coverage,
    /// The client conformance suites in release, when `DDON_CLIENT_DIR` names the client
    /// folder; without it they are `unavailable`, and the step says so.
    Conformance,
    /// `schemas --check`, `lint`, `deny`, `coverage` (which runs the tests without the client
    /// folder) and `conformance` (the client suites in release, when `DDON_CLIENT_DIR` names
    /// the folder): the whole gate. Each step's time is printed after it.
    Check,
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
    /// Prints how far two pictures differ: each one's size, the pixels that differ, and the
    /// mean and largest difference per channel.
    ComparePng { a: PathBuf, b: PathBuf },
    /// Writes ddon-client's DTI table from the client documentation's extension table.
    Dti {
        /// The client documentation folder (its `reference/versions-and-extensions.md`).
        #[arg(long)]
        source: PathBuf,
        /// Checks that the committed table is what the documentation gives, writing nothing.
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
        Task::Lint => lint(&root),
        Task::Test => cargo(&root, &["test", "--workspace", "--locked"]),
        Task::Deny => cargo(&root, &["deny", "--locked", "check"]),
        Task::Coverage => coverage::run(&root),
        Task::Conformance => conformance(&root),
        Task::Check => [
            ("schemas", Task::Schemas { check: true }),
            ("lint", Task::Lint),
            ("deny", Task::Deny),
            ("coverage", Task::Coverage),
            ("conformance", Task::Conformance),
        ]
        .into_iter()
        .try_for_each(|(name, task)| step(name, task)),
        Task::Tbl2 { source, check } => tbl2::run(&root, &source, mode(check)),
        Task::Schemas { check } => xtask::schemas::run(&root, mode(check)),
        Task::Dti { source, check } => xtask::dti::run(&root, &source, mode(check)),
        Task::DocsCheck(args) => docs_check(&args),
        Task::ComparePng { a, b } => {
            let mut out = std::io::stdout().lock();
            for line in xtask::compare_png::run(&a, &b)? {
                std::io::Write::write_all(&mut out, format!("{line}\n").as_bytes())?;
            }
            Ok(())
        }
    }
}

/// Runs one step of `check`, then prints its time; a failure names the step.
fn step(name: &str, task: Task) -> Result<()> {
    let start = Instant::now();
    let outcome = run(task);
    let seconds = start.elapsed().as_secs_f64();
    match outcome {
        Ok(()) => {
            eprintln!("xtask: step {name} took {seconds:.1} s");
            Ok(())
        }
        Err(error) => Err(error.context(format!("step {name} failed after {seconds:.1} s"))),
    }
}

/// The client conformance suites in release, or the line that says they are unavailable.
fn conformance(root: &Path) -> Result<()> {
    match conformance_step(&ddon_client_fs::ClientFolder::from_env()) {
        ConformanceStep::Run(args) => {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            tool(root, "cargo", &args, ClientEnv::Inherit)
        }
        ConformanceStep::Unavailable(line) => {
            eprintln!("xtask: {line}");
            Ok(())
        }
    }
}

/// `docs-check` over the real file system, its report on stdout.
fn docs_check(args: &DocsCheckArgs) -> Result<()> {
    let files = ddon_cli::verify::Files {
        walk: ddon_cli::verify::walk,
        read: |path| std::fs::read(path),
    };
    xtask::docs_check::run(args, &files, &mut std::io::stdout().lock())
}

/// The generators' mode from their `--check` flag.
fn mode(check: bool) -> Mode {
    if check { Mode::Check } else { Mode::Write }
}

fn lint(root: &Path) -> Result<()> {
    cargo(root, &["fmt", "--all", "--", "--check"])?;
    cargo(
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
    )?;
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

/// How a child's environment treats the client folder's variable, `DDON_CLIENT_DIR`.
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
            " (without the client folder)"
        }
    };
    eprintln!("xtask: {program} {}{without}", args.join(" "));
    let status = command.status().map_err(|error| missing(program, error))?;
    if !status.success() {
        // A cargo subcommand that is not installed fails here too (`no such command`).
        bail!(
            "`{program} {}` failed ({status}); the tools: cargo-deny, cargo-llvm-cov, ast-grep",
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
