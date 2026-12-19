//! CPU, heap, build-timing, and binary-size profiling helpers (`cargo xtask profile`).

use anyhow::{Context as _, Result, bail};
use clap::{Args, Subcommand};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

/// Subcommand arguments for `cargo xtask profile`.
#[derive(Args, Clone)]
pub(crate) struct ProfileArgs {
    #[command(subcommand)]
    command: ProfileCommand,
}

#[derive(Subcommand, Clone)]
enum ProfileCommand {
    /// Build `ddon-cli` with `--profile profiling` and record a CPU trace via `samply`.
    Cpu {
        /// Tag used for the output file under `target/profile/<name>.json.gz`.
        #[arg(long, default_value = "cpu")]
        name: String,
        /// Arguments forwarded to `ddon-client-explorer` after `--`.
        #[arg(last = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Build `ddon-cli` with `--profile profiling --features dhat-heap` and capture a DHAT trace.
    Heap {
        /// Tag used for the output file under `target/profile/<name>-dhat-heap.json`.
        #[arg(long, default_value = "heap")]
        name: String,
        /// Arguments forwarded to `ddon-client-explorer` after `--`.
        #[arg(last = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Run `cargo build --timings --locked` and print the HTML report path.
    Timings,
    /// Wrap `cargo bloat --profile profiling --crates` for a crate or the default workspace target.
    Bloat {
        /// Optional workspace crate to inspect (`-p <crate>`).
        #[arg(short = 'p', long = "package")]
        package: Option<String>,
    },
}

pub(crate) fn run(root: &Path, args: ProfileArgs) -> Result<()> {
    match args.command {
        ProfileCommand::Cpu { name, args } => run_cpu(root, &name, &args),
        ProfileCommand::Heap { name, args } => run_heap(root, &name, &args),
        ProfileCommand::Timings => run_timings(root),
        ProfileCommand::Bloat { package } => run_bloat(root, package.as_deref()),
    }
}

fn target_directory(root: &Path) -> Result<PathBuf> {
    let output = Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--no-deps", "--locked"])
        .current_dir(root)
        .stderr(Stdio::inherit())
        .output()
        .context("running `cargo metadata`")?;
    if !output.status.success() {
        bail!("`cargo metadata` failed ({})", output.status);
    }
    let metadata: serde_json::Value =
        serde_json::from_slice(&output.stdout).context("parsing `cargo metadata` JSON")?;
    metadata["target_directory"]
        .as_str()
        .map(PathBuf::from)
        .context("cargo metadata without `target_directory`")
}

fn cli_binary(target: &Path) -> PathBuf {
    target.join("profiling").join(format!(
        "ddon-client-explorer{}",
        std::env::consts::EXE_SUFFIX
    ))
}

fn validate_tag(name: &str) -> Result<&str> {
    if name.is_empty()
        || name.ends_with(['.', ' '])
        || name.chars().any(|ch| {
            ch.is_ascii_control()
                || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        })
    {
        bail!("invalid profile name `{name}`");
    }
    Ok(name)
}

fn run_cargo_status(root: &Path, args: &[&str]) -> Result<()> {
    eprintln!("xtask: cargo {}", args.join(" "));
    let status = Command::new("cargo")
        .args(args)
        .current_dir(root)
        .status()
        .context("starting `cargo`")?;
    if !status.success() {
        bail!("`cargo {}` failed ({status})", args.join(" "));
    }
    Ok(())
}

fn tool_available(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn run_cpu(root: &Path, name: &str, args: &[String]) -> Result<()> {
    let tag = validate_tag(name)?;
    if !tool_available("samply", &["--version"]) {
        eprintln!(
            "xtask: unavailable: `samply` is not installed; install it with `cargo install --locked samply`"
        );
        return Ok(());
    }
    let target = target_directory(root)?;
    let out_dir = target.join("profile");
    std::fs::create_dir_all(&out_dir).with_context(|| format!("creating {}", out_dir.display()))?;
    let out_file = out_dir.join(format!("{tag}.json.gz"));
    let build_start = Instant::now();
    run_cargo_status(
        root,
        &[
            "build",
            "--profile",
            "profiling",
            "--locked",
            "-p",
            "ddon-cli",
            "--bin",
            "ddon-client-explorer",
        ],
    )?;
    eprintln!(
        "xtask: profile cpu build took {:.1} s",
        build_start.elapsed().as_secs_f64()
    );
    let bin = cli_binary(&target);
    let record_start = Instant::now();
    let mut cmd = Command::new("samply");
    cmd.args(["record", "--save-only", "--unstable-presymbolicate", "-o"])
        .arg(&out_file)
        .arg("--")
        .arg(&bin)
        .args(args)
        .current_dir(root);
    eprintln!(
        "xtask: samply record --save-only --unstable-presymbolicate -o {} -- {} {}",
        out_file.display(),
        bin.display(),
        args.join(" ")
    );
    let status = match cmd.status() {
        Ok(status) => status,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            eprintln!(
                "xtask: unavailable: `samply` is not installed; install it with `cargo install --locked samply`"
            );
            return Ok(());
        }
        Err(error) => return Err(error).context("starting `samply`"),
    };
    eprintln!(
        "xtask: profile cpu record took {:.1} s",
        record_start.elapsed().as_secs_f64()
    );
    if !status.success() {
        bail!("`samply record` failed ({status})");
    }
    if !out_file.is_file() {
        bail!(
            "expected profile output `{}` was not created",
            out_file.display()
        );
    }
    eprintln!("xtask: profile cpu saved {}", out_file.display());
    Ok(())
}

fn run_heap(root: &Path, name: &str, args: &[String]) -> Result<()> {
    let tag = validate_tag(name)?;
    let target = target_directory(root)?;
    let out_dir = target.join("profile");
    std::fs::create_dir_all(&out_dir).with_context(|| format!("creating {}", out_dir.display()))?;
    let out_file = out_dir.join(format!("{tag}-dhat-heap.json"));
    let build_start = Instant::now();
    run_cargo_status(
        root,
        &[
            "build",
            "--profile",
            "profiling",
            "--locked",
            "--features",
            "dhat-heap",
            "-p",
            "ddon-cli",
            "--bin",
            "ddon-client-explorer",
        ],
    )?;
    eprintln!(
        "xtask: profile heap build took {:.1} s",
        build_start.elapsed().as_secs_f64()
    );
    let bin = cli_binary(&target);
    let run_start = Instant::now();
    eprintln!(
        "xtask: DHAT_OUT={} {} {}",
        out_file.display(),
        bin.display(),
        args.join(" ")
    );
    let status = Command::new(&bin)
        .args(args)
        .env("DHAT_OUT", &out_file)
        .current_dir(root)
        .status()
        .with_context(|| format!("running {}", bin.display()))?;
    eprintln!(
        "xtask: profile heap run took {:.1} s",
        run_start.elapsed().as_secs_f64()
    );
    if !status.success() {
        bail!("`{}` failed ({status})", bin.display());
    }
    if !out_file.is_file() {
        bail!(
            "expected profile output `{}` was not created",
            out_file.display()
        );
    }
    eprintln!("xtask: profile heap saved {}", out_file.display());
    Ok(())
}

fn run_timings(root: &Path) -> Result<()> {
    let target = target_directory(root)?;
    let start = Instant::now();
    run_cargo_status(root, &["build", "--timings", "--locked"])?;
    eprintln!(
        "xtask: profile timings took {:.1} s",
        start.elapsed().as_secs_f64()
    );
    let report = target.join("cargo-timings").join("cargo-timing.html");
    eprintln!("xtask: profile timings report {}", report.display());
    Ok(())
}

fn run_bloat(root: &Path, package: Option<&str>) -> Result<()> {
    if !tool_available("cargo", &["bloat", "--version"]) {
        eprintln!(
            "xtask: unavailable: `cargo-bloat` is not installed; install it with `cargo install --locked cargo-bloat`"
        );
        return Ok(());
    }
    let mut args = vec!["bloat", "--profile", "profiling", "--crates", "--locked"];
    if let Some(krate) = package {
        args.extend(["-p", krate]);
    }
    let start = Instant::now();
    run_cargo_status(root, &args)?;
    eprintln!(
        "xtask: profile bloat took {:.1} s",
        start.elapsed().as_secs_f64()
    );
    Ok(())
}
