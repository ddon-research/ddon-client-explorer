//! The repository's checks (`cargo xtask <task>`): each task is the command CI runs, so a
//! clean `cargo xtask check` here is a clean CI run.

mod coverage;
mod sizes;
mod tbl2;

use anyhow::{Context as _, Result, bail};
use clap::{Parser, Subcommand};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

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
    /// The format check, clippy at `-D warnings`, typos and the file-size pin.
    Lint,
    /// Every crate's tests.
    Test,
    /// cargo-deny: licences, advisories, bans and sources.
    Deny,
    /// The tests, instrumented, with 80% line coverage for the workspace and each crate.
    Coverage,
    /// `lint`, `deny` and `coverage` (which runs the tests): the whole gate.
    Check,
    /// Writes ddon-schema's rTbl2 class table from the reconstruction's sources.
    Tbl2 {
        /// The ddon-data-s2 checkout (its `recompilation/src`).
        #[arg(long)]
        source: PathBuf,
        /// Checks that the committed table is what the sources give, writing nothing.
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
        Task::Check => [Task::Lint, Task::Deny, Task::Coverage]
            .into_iter()
            .try_for_each(run),
        Task::Tbl2 { source, check } => {
            let mode = if check {
                tbl2::Mode::Check
            } else {
                tbl2::Mode::Write
            };
            tbl2::run(&root, &source, mode)
        }
    }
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
    tool(root, "typos", &["--config", "typos.toml"])?;
    sizes::check(root)
}

/// The workspace root: xtask's manifest directory's parent.
fn workspace_root() -> Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .context("xtask's manifest directory has no parent")
}

fn cargo(root: &Path, args: &[&str]) -> Result<()> {
    tool(root, "cargo", args)
}

/// Runs `program` in `root`, its output passed through; a missing tool names how to install it.
fn tool(root: &Path, program: &str, args: &[&str]) -> Result<()> {
    eprintln!("xtask: {program} {}", args.join(" "));
    let status = match Command::new(program).args(args).current_dir(root).status() {
        Ok(status) => status,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let package = if program == "typos" {
                "typos-cli"
            } else {
                program
            };
            bail!("`{program}` is not on PATH: install it with `cargo install --locked {package}`")
        }
        Err(error) => return Err(error).with_context(|| format!("starting `{program}`")),
    };
    if !status.success() {
        // A cargo subcommand that is not installed fails here too (`no such command`).
        bail!(
            "`{program} {}` failed ({status}); the tools: cargo-deny, cargo-llvm-cov, typos-cli",
            args.join(" ")
        );
    }
    Ok(())
}
