//! `cargo xtask release-check`: the crates that publish to crates.io, in the order they publish,
//! and the files a crate's package may hold.

use anyhow::{Context as _, Result, bail};
use serde_json::Value;
use std::collections::BTreeSet;

/// The workspace crates that publish and the oldest Rust they build with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Published {
    /// The crates without `publish = false`, each after the workspace crates it depends on.
    pub crates: Vec<String>,
    /// Their `rust-version`, one for every published crate.
    pub rust_version: String,
}

/// The published crates of `cargo metadata --format-version 1 --no-deps`'s output, in
/// dependency order (a crate's normal and build dependencies first; a dev-dependency never
/// orders, since the package leaves out a path-only one). Fails when none publishes, when
/// their `rust-version`s differ or one has none, or when their dependencies form a cycle.
pub fn published(metadata: &str) -> Result<Published> {
    let value: Value = serde_json::from_str(metadata).context("cargo metadata's JSON")?;
    let packages = value["packages"]
        .as_array()
        .context("cargo metadata without `packages`")?;
    let mut crates = Vec::new();
    let mut versions = BTreeSet::new();
    for package in packages {
        // `publish` is null for a crate that publishes anywhere, `[]` for `publish = false`.
        if !package["publish"].is_null() {
            continue;
        }
        let name = package["name"]
            .as_str()
            .context("cargo metadata: a package without `name`")?;
        let version = package["rust_version"]
            .as_str()
            .with_context(|| format!("{name} publishes without a `rust-version`"))?;
        versions.insert(version.to_owned());
        let needs: BTreeSet<String> = package["dependencies"]
            .as_array()
            .with_context(|| format!("cargo metadata: {name} without `dependencies`"))?
            .iter()
            .filter(|dependency| dependency["kind"].as_str() != Some("dev"))
            .filter_map(|dependency| dependency["name"].as_str().map(str::to_owned))
            .collect();
        crates.push((name.to_owned(), needs));
    }
    if crates.is_empty() {
        bail!("no workspace crate publishes");
    }
    let mut versions = versions.into_iter();
    let (Some(rust_version), None) = (versions.next(), versions.next()) else {
        bail!("the published crates' `rust-version`s differ: one workspace value serves them all");
    };
    Ok(Published {
        crates: ordered(crates)?,
        rust_version,
    })
}

/// `crates` with each after the crates of the set it needs, the ready ones in name order.
fn ordered(mut crates: Vec<(String, BTreeSet<String>)>) -> Result<Vec<String>> {
    crates.sort();
    let names: BTreeSet<String> = crates.iter().map(|(name, _)| name.clone()).collect();
    let mut placed: Vec<String> = Vec::new();
    while placed.len() < crates.len() {
        let ready = crates.iter().find(|(name, needs)| {
            !placed.contains(name)
                && needs
                    .iter()
                    .all(|need| !names.contains(need) || placed.contains(need))
        });
        let Some((name, _)) = ready else {
            bail!("the published crates' dependencies form a cycle");
        };
        placed.push(name.clone());
    }
    Ok(placed)
}

/// The files of `cargo package --list`'s output that a published package does not need: all
/// but the sources under `src/`, the manifests, the lockfile, cargo's VCS note, the licence
/// files and the README.
pub fn strays(list: &str) -> Vec<String> {
    list.lines()
        .map(|line| line.trim().replace('\\', "/"))
        .filter(|path| !path.is_empty() && !allowed(path))
        .collect()
}

fn allowed(path: &str) -> bool {
    const FILES: [&str; 5] = [
        "Cargo.toml",
        "Cargo.toml.orig",
        "Cargo.lock",
        ".cargo_vcs_info.json",
        "README.md",
    ];
    FILES.contains(&path)
        || path.starts_with("LICENSE")
        || path.strip_prefix("src/").is_some_and(|source| {
            std::path::Path::new(source)
                .extension()
                .is_some_and(|ext| ext == "rs")
        })
}
