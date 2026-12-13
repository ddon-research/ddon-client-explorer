//! Delta scoping for `cargo xtask check`, `lint`, and `coverage`: maps changed files or
//! explicit `-p <crate>` filters to the minimal workspace steps and crates required during
//! inner-loop development while leaving full unfiltered `cargo xtask check` untouched.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

/// Which parts of `check`, `lint`, and `coverage` a scoped run executes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedPlan {
    /// Non-`xtask` workspace crates under `crates/` to clippy and measure coverage for.
    pub crates: Vec<String>,
    /// Whether committed JSON Schemas under `crates/ddon-cli/schemas` should be checked.
    pub schemas: bool,
    /// Whether `hakari` and `cargo-deny` should run.
    pub manifests: bool,
    /// Whether `xtask`'s own unit and architecture tests should run.
    pub xtask_tests: bool,
}

impl ScopedPlan {
    /// Whether `cargo clippy` should run.
    #[must_use]
    pub fn clippy(&self) -> bool {
        !self.crates.is_empty() || self.xtask_tests
    }

    /// Whether `cargo llvm-cov` should run.
    #[must_use]
    pub fn coverage(&self) -> bool {
        !self.crates.is_empty()
    }

    /// Derives a minimal check plan from explicit `-p <crate>` filters and/or repository-relative
    /// changed file paths.
    pub fn from_inputs(explicit: &[String], changed_paths: &[String]) -> Self {
        let mut crates = BTreeSet::new();
        let mut schemas = false;
        let mut manifests = false;
        let mut xtask_tests = false;

        for name in explicit {
            if name == "xtask" {
                xtask_tests = true;
            } else if name != "workspace-hack" {
                crates.insert(name.clone());
            }
            if matches!(name.as_str(), "ddon-schema" | "ddon-client") {
                schemas = true;
            }
        }

        for raw in changed_paths {
            let path = raw.replace('\\', "/");
            if path == "Cargo.toml"
                || path == "Cargo.lock"
                || path == "deny.toml"
                || path.ends_with("/Cargo.toml")
                || path.starts_with("xtask/architecture/")
            {
                manifests = true;
            }
            if path == "xtask" || path.starts_with("xtask/") {
                xtask_tests = true;
                continue;
            }
            if let Some(rest) = path.strip_prefix("crates/")
                && let Some((krate, _)) = rest.split_once('/')
            {
                if krate == "workspace-hack" {
                    manifests = true;
                } else {
                    crates.insert(krate.to_owned());
                    if matches!(krate, "ddon-schema" | "ddon-client") {
                        schemas = true;
                    }
                }
            }
        }

        let crates: Vec<String> = crates.into_iter().collect();
        Self {
            crates,
            schemas,
            manifests,
            xtask_tests,
        }
    }
}

/// Lists repository-relative paths changed relative to `base` (committed diff plus staged,
/// unstaged, and untracked working-tree files).
pub fn changed_paths(root: &Path, base: &str) -> anyhow::Result<Vec<String>> {
    let mut paths = BTreeSet::new();
    let diff = Command::new("git")
        .args(["diff", "--name-only", base])
        .current_dir(root)
        .output()?;
    anyhow::ensure!(
        diff.status.success(),
        "`git diff --name-only {base}` failed ({})",
        diff.status
    );
    for line in String::from_utf8_lossy(&diff.stdout).lines() {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            paths.insert(trimmed.to_owned());
        }
    }
    let untracked = Command::new("git")
        .args(["ls-files", "--others", "--exclude-standard"])
        .current_dir(root)
        .output()?;
    if untracked.status.success() {
        for line in String::from_utf8_lossy(&untracked.stdout).lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                paths.insert(trimmed.to_owned());
            }
        }
    }
    Ok(paths.into_iter().collect())
}
