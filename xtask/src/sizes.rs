//! The file-size pin: no `.rs` file over [`MAX_LINES`] lines. A file that grows past it is
//! split by concept, never by position.

use anyhow::{Context as _, Result, bail};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// The most lines a `.rs` file may hold.
const MAX_LINES: usize = 800;

/// The directories that hold the workspace's sources.
const SOURCE_DIRS: [&str; 2] = ["crates", "xtask"];

/// A file past the pin.
#[derive(Debug, PartialEq, Eq)]
struct Oversized {
    path: PathBuf,
    lines: usize,
}

/// The generated tables, which the pin leaves alone: no one edits them, and the generators that
/// write them are pinned like every other file.
const GENERATED: [&str; 3] = [
    crate::tbl2::TABLE,
    crate::tbl2::framed::TABLE,
    xtask::dti_names::TABLE.path,
];

/// Fails naming every `.rs` file under [`SOURCE_DIRS`] past [`MAX_LINES`].
pub(crate) fn check(root: &Path) -> Result<()> {
    let mut oversized = Vec::new();
    for dir in SOURCE_DIRS {
        let walk = WalkDir::new(root.join(dir))
            .sort_by_file_name()
            .into_iter()
            .filter_entry(|entry| entry.file_name() != "target");
        for entry in walk {
            let entry = entry.context("walking the sources")?;
            if entry
                .path()
                .extension()
                .is_none_or(|extension| extension != "rs")
            {
                continue;
            }
            if GENERATED
                .iter()
                .any(|generated| entry.path() == root.join(generated))
            {
                continue;
            }
            let text = std::fs::read_to_string(entry.path())
                .with_context(|| format!("reading {}", entry.path().display()))?;
            oversized.extend(over_the_pin(entry.path(), &text));
        }
    }
    if oversized.is_empty() {
        return Ok(());
    }
    let list: Vec<String> = oversized
        .iter()
        .map(|file| format!("{} ({} lines)", file.path.display(), file.lines))
        .collect();
    bail!(
        "{} file(s) over {MAX_LINES} lines; split each by concept: {}",
        list.len(),
        list.join(", ")
    )
}

/// `text` as an [`Oversized`] when it is past the pin.
fn over_the_pin(path: &Path, text: &str) -> Option<Oversized> {
    let lines = text.lines().count();
    (lines > MAX_LINES).then(|| Oversized {
        path: path.to_path_buf(),
        lines,
    })
}

#[cfg(test)]
mod tests {
    use super::{MAX_LINES, Oversized, over_the_pin};
    use rstest::rstest;
    use std::path::{Path, PathBuf};

    #[rstest]
    #[case::empty(0, None)]
    #[case::one(1, None)]
    #[case::at_the_pin(MAX_LINES, None)]
    #[case::one_past(MAX_LINES + 1, Some(MAX_LINES + 1))]
    fn a_file_fails_only_past_the_pin(#[case] lines: usize, #[case] expected: Option<usize>) {
        let text = "x\n".repeat(lines);
        let expected = expected.map(|lines| Oversized {
            path: PathBuf::from("a.rs"),
            lines,
        });
        assert_eq!(over_the_pin(Path::new("a.rs"), &text), expected);
    }
}
