//! The library crates' public APIs against their committed snapshots: one item per line, as
//! `cargo public-api` lists them. A snapshot item the crate no longer has (gone, or changed,
//! which is gone and added) breaks a caller and fails the check until the snapshot is written
//! again; an item the crate added is listed, and passes, so a new module never waits on it.

use std::collections::BTreeSet;

/// The crates whose public API has a snapshot: the libraries.
pub const CRATES: [&str; 10] = [
    "ddon-schema-api",
    "ddon-schema-derive",
    "ddon-schema",
    "ddon-client-api",
    "ddon-deflate",
    "ddon-client",
    "ddon-client-fs",
    "ddon-export",
    "ddon-render-api",
    "ddon-cli",
];

/// The folder of the snapshots, under the workspace root: `<crate>.txt` each.
pub const SNAPSHOT_DIR: &str = "xtask/public-api";

/// A crate's public API against its snapshot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Comparison {
    /// The snapshot's items the crate no longer has: each fails the check.
    pub gone: Vec<String>,
    /// The crate's items the snapshot does not list: reported, never refused.
    pub added: Vec<String>,
}

impl Comparison {
    /// Whether the check passes: no item is gone.
    pub fn passes(&self) -> bool {
        self.gone.is_empty()
    }
}

/// The items of a listing, one per non-empty line.
fn items(listing: &str) -> BTreeSet<&str> {
    listing
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
        .collect()
}

/// The crate's `current` listing against its `snapshot`.
pub fn compare(snapshot: &str, current: &str) -> Comparison {
    let before = items(snapshot);
    let now = items(current);
    Comparison {
        gone: before
            .difference(&now)
            .map(|&item| item.to_owned())
            .collect(),
        added: now
            .difference(&before)
            .map(|&item| item.to_owned())
            .collect(),
    }
}

/// The lines `cargo xtask public-api --check` prints for `krate`: each item gone, then how
/// many were added.
pub fn report(krate: &str, comparison: &Comparison) -> Vec<String> {
    let gone = comparison
        .gone
        .iter()
        .map(|item| format!("public-api: {krate}: gone: {item}"));
    let added = (!comparison.added.is_empty()).then(|| {
        format!(
            "public-api: {krate}: {} item(s) added; `cargo xtask public-api` writes them into \
             {SNAPSHOT_DIR}/{krate}.txt",
            comparison.added.len()
        )
    });
    gone.chain(added).collect()
}
