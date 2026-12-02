//! `extract <rom> <out> [--filter glob]`: every archive entry under the client folder, or of
//! one archive, inflated into `<out>`, one folder per archive. Without a filter each archive's
//! manifest goes beside its folder, so `pack` writes the same archive again from the folder and
//! the manifest alone: an ARCS file has a manifest and no folder, and an entry whose content,
//! compressed afresh, gives other bytes keeps its stored stream in the manifest.

use crate::Failure;
use crate::pack::{KeptStream, Manifest, manifest_path};
use clap::Args;
use ddon_client::container::{Archive, Cipher, Entry};
use ddon_client_fs::{Finding, archive_paths, entry_path};
use globset::{Glob, GlobMatcher};
use rayon::prelude::*;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The arguments of `extract`.
#[derive(Args, Debug)]
pub(crate) struct ExtractArgs {
    /// The client folder (`nativePC/rom`), any folder of `.arc` files, or one `.arc` file.
    rom: PathBuf,
    /// Where the entries go: `<archive path without .arc>/<entry path>.<extension>`, and
    /// without `--filter` the manifest at `<archive path>.json`.
    out: PathBuf,
    /// Only the entries whose output path, relative to `<out>` with `/` separators, matches
    /// this glob (for example `**/*.tex` or `stage/**`).
    #[arg(long, value_parser = parse_glob)]
    filter: Option<GlobMatcher>,
}

fn parse_glob(text: &str) -> Result<GlobMatcher, String> {
    Glob::new(text)
        .map(|glob| glob.compile_matcher())
        .map_err(|error| error.to_string())
}

/// One archive's extraction.
#[derive(Default)]
struct Extracted {
    entries: usize,
    findings: Vec<Finding>,
}

pub(crate) fn run(args: &ExtractArgs, out: &mut impl Write) -> Result<(), Failure> {
    let (root, archives) = match (args.rom.is_file(), args.rom.parent(), args.rom.file_name()) {
        (true, Some(parent), Some(name)) => (parent.to_path_buf(), vec![PathBuf::from(name)]),
        _ => (
            args.rom.clone(),
            archive_paths(&args.rom).map_err(Failure::Input)?,
        ),
    };
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    let results: Vec<Extracted> = archives
        .par_iter()
        .map(|archive| extract_archive(args, &root, archive, &cipher))
        .collect();
    let mut entries = 0;
    let mut findings = Vec::new();
    for result in results {
        entries += result.entries;
        findings.extend(result.findings);
    }
    writeln!(out, "archives\t{}", archives.len())?;
    writeln!(out, "entries\t{entries}")?;
    for finding in &findings {
        writeln!(
            out,
            "finding\t{}\t{}",
            finding.archive.display(),
            finding.what
        )?;
    }
    if findings.is_empty() {
        Ok(())
    } else {
        Err(Failure::Findings(findings.len()))
    }
}

fn extract_archive(args: &ExtractArgs, root: &Path, archive: &Path, cipher: &Cipher) -> Extracted {
    let mut extracted = Extracted::default();
    let finding = |what: String| Finding {
        archive: archive.to_path_buf(),
        what,
    };
    let parsed = std::fs::read(root.join(archive))
        .map_err(|error| format!("not read: {error}"))
        .and_then(|bytes| Archive::read(&bytes, cipher).map_err(|error| error.to_string()));
    let resources = match parsed {
        Ok(Archive::Resources(resources)) => resources,
        Ok(Archive::Ids(list)) => {
            if args.filter.is_none() {
                write_manifest(args, archive, &Manifest::of_ids(&list), &mut extracted);
            }
            return extracted;
        }
        Err(what) => {
            extracted.findings.push(finding(what));
            return extracted;
        }
    };
    let mut kept = Vec::with_capacity(resources.entries.len());
    for entry in &resources.entries {
        kept.push(None);
        let relative = match entry_path(archive, entry.info()) {
            Ok(relative) => relative,
            Err(error) => {
                extracted.findings.push(finding(error.to_string()));
                continue;
            }
        };
        let slashed = relative.to_string_lossy().replace('\\', "/");
        if args
            .filter
            .as_ref()
            .is_some_and(|glob| !glob.is_match(&slashed))
        {
            continue;
        }
        match write_entry(&args.out.join(&relative), entry) {
            Ok(content) => {
                extracted.entries += 1;
                if args.filter.is_none() {
                    kept.pop();
                    kept.push(KeptStream::of(entry, &content));
                }
            }
            Err(what) => extracted
                .findings
                .push(finding(format!("{slashed}: {what}"))),
        }
    }
    if args.filter.is_none() {
        write_manifest(
            args,
            archive,
            &Manifest::of(&resources, kept),
            &mut extracted,
        );
    }
    extracted
}

/// Writes `manifest` beside the archive's folder, or records why it could not.
fn write_manifest(
    args: &ExtractArgs,
    archive: &Path,
    manifest: &Manifest,
    extracted: &mut Extracted,
) {
    let written = manifest
        .to_json()
        .map_err(|error| error.to_string())
        .and_then(|json| {
            crate::inputs::write(&manifest_path(&args.out, archive), json.as_bytes())
                .map_err(|error| error.to_string())
        });
    if let Err(what) = written {
        extracted.findings.push(Finding {
            archive: archive.to_path_buf(),
            what: format!("the manifest: {what}"),
        });
    }
}

/// Writes `entry`'s content to `path` and gives it back.
fn write_entry(path: &Path, entry: &Entry) -> Result<Vec<u8>, String> {
    let content = entry.inflate().map_err(|error| error.to_string())?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    }
    std::fs::write(path, &content.data).map_err(|error| error.to_string())?;
    Ok(content.data)
}
