//! A generated file's two routes: write it, or check that the committed one is what the
//! generator writes.

use anyhow::{Context as _, Result, bail};
use std::path::Path;

/// Whether to write the generated file or to check the committed one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Write the generated file.
    Write,
    /// Check that the committed file is what the generator gives, writing nothing.
    Check,
}

/// A generated file: where it goes under the workspace root, and the task that writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target<'a> {
    /// The file's path under the workspace root, with `/` separators.
    pub path: &'a str,
    /// The `cargo xtask` task that writes it, named in a failed check.
    pub task: &'a str,
}

/// Writes `text` to `target` under `root`, or, in [`Mode::Check`], fails unless the committed
/// file holds exactly `text` (line endings aside).
pub fn emit(root: &Path, target: Target<'_>, text: &str, mode: Mode) -> Result<()> {
    let path = root.join(target.path);
    match mode {
        Mode::Write => {
            std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))
        }
        Mode::Check => {
            let committed = std::fs::read_to_string(&path)
                .with_context(|| format!("reading {}", path.display()))?;
            if committed.replace("\r\n", "\n") != text {
                bail!(
                    "{} is not what `cargo xtask {}` writes: regenerate it",
                    target.path,
                    target.task
                );
            }
            Ok(())
        }
    }
}
