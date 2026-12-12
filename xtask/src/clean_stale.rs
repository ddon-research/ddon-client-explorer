//! `cargo xtask clean-stale`: the build outputs Cargo left behind and no build has used since.
//!
//! Cargo writes each build of a crate under a new hash whenever its features, flags or
//! dependencies differ, and never deletes the old one. A profile folder is a folder of the
//! target folder, at most three levels down, that holds Cargo's `.cargo-lock` (`debug`,
//! `release`, `xtask/debug`, `llvm-cov-target/debug`). Its entries, one per build of a crate:
//! - each `build/<crate>/<hash>` folder, Cargo's layout of a build's fingerprint, outputs and
//!   build script in one folder;
//! - each entry of `.fingerprint`, `build` and `deps` named `<crate>-<hash>`, its older layout;
//! - each entry of `incremental`.
//!
//! An entry is stale when no file at or under it was written or read within the age given.
//! Nothing else under the target folder is touched: the executables at a profile folder's top,
//! `coverage`, `doc` and the package folders stay.
//!
//! A file's read time is kept only where the file system records it; where it does not, an
//! entry built long ago and still used is stale too, and the next build that needs it builds
//! it again.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result};

/// The file Cargo keeps at the top of each profile folder.
const PROFILE_MARK: &str = ".cargo-lock";

/// The folders of a profile folder whose entries are each one build of a crate.
const OUTPUTS: [&str; 4] = [".fingerprint", "build", "deps", "incremental"];

/// How deep under the target folder a profile folder may be.
const DEPTH: usize = 3;

/// The default age, in days, past which an unused output is stale.
pub const DEFAULT_DAYS: u64 = 7;

/// What a sweep found: the stale entries, oldest use first, and their size in bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stale {
    /// Each stale entry's path.
    pub paths: Vec<PathBuf>,
    /// Their size together.
    pub bytes: u64,
}

/// The profile folders under `target`, in path order.
pub fn profiles(target: &Path) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut level = vec![target.to_path_buf()];
    for _ in 0..DEPTH {
        let mut next = Vec::new();
        for folder in &level {
            for entry in read_dir(folder)? {
                if !entry.is_dir() {
                    continue;
                }
                if entry.join(PROFILE_MARK).is_file() {
                    found.push(entry);
                } else {
                    next.push(entry);
                }
            }
        }
        level = next;
    }
    found.sort();
    Ok(found)
}

/// The entries of `target`'s profile folders not used within `age` before `now`.
pub fn stale(target: &Path, now: SystemTime, age: Duration) -> Result<Stale> {
    let cutoff = now.checked_sub(age).unwrap_or(SystemTime::UNIX_EPOCH);
    let mut dated = Vec::new();
    for profile in profiles(target)? {
        for entry in builds(&profile)? {
            let used = last_use(&entry)?;
            if used < cutoff {
                dated.push((used, entry));
            }
        }
    }
    dated.sort();
    let mut bytes = 0_u64;
    for (_, path) in &dated {
        bytes = bytes.saturating_add(size(path)?);
    }
    Ok(Stale {
        paths: dated.into_iter().map(|(_, path)| path).collect(),
        bytes,
    })
}

/// The entries of `profile`, each one build of a crate, in either of Cargo's layouts.
fn builds(profile: &Path) -> Result<Vec<PathBuf>> {
    let mut entries = Vec::new();
    for output in OUTPUTS {
        let folder = profile.join(output);
        if !folder.is_dir() {
            continue;
        }
        for entry in read_dir(&folder)? {
            let crate_folder = output == "build" && entry.is_dir() && !ends_in_hash(&entry);
            if crate_folder {
                entries.extend(read_dir(&entry)?.into_iter().filter(|build| build.is_dir()));
            } else {
                entries.push(entry);
            }
        }
    }
    Ok(entries)
}

/// Whether `path`'s name ends in `-` and a 16-digit hexadecimal hash, as `syn-0123456789abcdef`.
fn ends_in_hash(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.rsplit_once('-'))
        .is_some_and(|(_, hash)| hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Deletes each of `stale`'s entries.
pub fn remove(stale: &Stale) -> Result<()> {
    for path in &stale.paths {
        if path.is_dir() {
            std::fs::remove_dir_all(path)
        } else {
            std::fs::remove_file(path)
        }
        .with_context(|| format!("deleting {}", path.display()))?;
    }
    Ok(())
}

/// The latest time a file at or under `path` was written or read; a folder holding no file, its
/// own. A folder's own times change as entries are added, so only files date a folder.
fn last_use(path: &Path) -> Result<SystemTime> {
    match latest_file(path)? {
        Some(latest) => Ok(latest),
        None => used(path),
    }
}

/// The latest use of a file at or under `path`, if there is one.
fn latest_file(path: &Path) -> Result<Option<SystemTime>> {
    if !path.is_dir() {
        return used(path).map(Some);
    }
    let mut latest = None;
    for entry in read_dir(path)? {
        latest = latest.max(latest_file(&entry)?);
    }
    Ok(latest)
}

/// The later of `path`'s write and read times; its write time where no read time is kept.
fn used(path: &Path) -> Result<SystemTime> {
    let metadata =
        std::fs::symlink_metadata(path).with_context(|| format!("reading {}", path.display()))?;
    let written = metadata
        .modified()
        .with_context(|| format!("the write time of {}", path.display()))?;
    Ok(metadata
        .accessed()
        .map_or(written, |read| read.max(written)))
}

/// The bytes of `path` and everything under it.
fn size(path: &Path) -> Result<u64> {
    let metadata =
        std::fs::symlink_metadata(path).with_context(|| format!("reading {}", path.display()))?;
    if !metadata.is_dir() {
        return Ok(metadata.len());
    }
    let mut total = 0_u64;
    for entry in read_dir(path)? {
        total = total.saturating_add(size(&entry)?);
    }
    Ok(total)
}

/// The paths of `folder`'s entries.
fn read_dir(folder: &Path) -> Result<Vec<PathBuf>> {
    std::fs::read_dir(folder)
        .with_context(|| format!("listing {}", folder.display()))?
        .map(|entry| {
            entry
                .map(|entry| entry.path())
                .with_context(|| format!("listing {}", folder.display()))
        })
        .collect()
}
