//! `cargo xtask schemas [--check]`: writes each class's document schema into the CLI's
//! `schemas` folder, `<class>.schema.json`, and the mod manifest's, `mod.schema.json`, or
//! checks that the committed folder is what it writes: no schema missing, different or left
//! over.

use crate::generated::Mode;
use anyhow::{Context as _, Result, bail};
use std::collections::BTreeMap;
use std::path::Path;

/// The folder the schemas go to, under the workspace root.
pub const FOLDER: &str = "crates/ddon-cli/schemas";

/// A schema file's name after its class's.
pub const SUFFIX: &str = ".schema.json";

/// Writes or checks the schemas under `root`.
pub fn run(root: &Path, mode: Mode) -> Result<()> {
    let files = render()?;
    sync(&root.join(FOLDER), &files, mode)?;
    eprintln!(
        "schemas: {} files, {FOLDER} {}",
        files.len(),
        match mode {
            Mode::Write => "written",
            Mode::Check => "current",
        }
    );
    Ok(())
}

/// The name of the mod manifest's schema, beside the classes'.
pub const MOD_MANIFEST: &str = "mod";

/// Each class's schema and the mod manifest's, as indented JSON, by file name.
pub fn render() -> Result<BTreeMap<String, String>> {
    ddon_export::document::json_schemas()
        .into_iter()
        .chain(std::iter::once((
            MOD_MANIFEST,
            ddon_export::mod_manifest::manifest_schema(),
        )))
        .map(|(name, schema)| {
            let mut text = serde_json::to_string_pretty(&schema)
                .with_context(|| format!("writing {name}'s schema"))?;
            text.push('\n');
            Ok((format!("{name}{SUFFIX}"), text))
        })
        .collect()
}

/// Writes `files` into `folder` and removes every other schema there, or, in [`Mode::Check`],
/// fails naming each file missing, different (line endings aside) or left over.
pub fn sync(folder: &Path, files: &BTreeMap<String, String>, mode: Mode) -> Result<()> {
    let committed = committed(folder)?;
    match mode {
        Mode::Write => {
            std::fs::create_dir_all(folder)
                .with_context(|| format!("creating {}", folder.display()))?;
            for (name, text) in files {
                if committed.get(name) != Some(text) {
                    let path = folder.join(name);
                    std::fs::write(&path, text)
                        .with_context(|| format!("writing {}", path.display()))?;
                }
            }
            for name in committed.keys().filter(|name| !files.contains_key(*name)) {
                let path = folder.join(name);
                std::fs::remove_file(&path)
                    .with_context(|| format!("removing {}", path.display()))?;
            }
            Ok(())
        }
        Mode::Check => {
            let mut problems = Vec::new();
            for (name, text) in files {
                match committed.get(name) {
                    None => problems.push(format!("{name} is missing")),
                    Some(found) if found != text => problems.push(format!("{name} differs")),
                    Some(_) => {}
                }
            }
            for name in committed.keys().filter(|name| !files.contains_key(*name)) {
                problems.push(format!("{name} is no class's"));
            }
            if problems.is_empty() {
                Ok(())
            } else {
                bail!(
                    "{} is not what `cargo xtask schemas` writes ({}): regenerate it",
                    folder.display(),
                    problems.join(", ")
                )
            }
        }
    }
}

/// The schemas in `folder`, by file name, with `\n` line endings; none when it is absent.
fn committed(folder: &Path) -> Result<BTreeMap<String, String>> {
    let mut found = BTreeMap::new();
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(found),
        Err(error) => return Err(error).with_context(|| format!("reading {}", folder.display())),
    };
    for entry in entries {
        let path = entry
            .with_context(|| format!("reading {}", folder.display()))?
            .path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.ends_with(SUFFIX) {
            let text = std::fs::read_to_string(&path)
                .with_context(|| format!("reading {}", path.display()))?;
            found.insert(name.to_owned(), text.replace("\r\n", "\n"));
        }
    }
    Ok(found)
}
