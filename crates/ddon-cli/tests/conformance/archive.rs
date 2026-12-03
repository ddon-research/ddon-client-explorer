//! Every archive of the client folder, extracted into a temporary folder of its own and packed
//! again from that folder and its manifest alone, through the CLI: each one gives back the
//! file's own bytes, with its version, its layout, the streams its entries keep and an ARCS
//! file's ids.

use crate::support::{run_cli, shown, walked};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

#[test]
#[ignore = "milestone: every archive, extracted and packed"]
fn every_archive_packs_back_from_its_extraction() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let archives: Vec<&PathBuf> = paths.iter().filter(|path| is_archive(path)).collect();
    let failed: Vec<String> = archives
        .par_iter()
        .filter_map(|path| {
            repack(path)
                .err()
                .map(|what| format!("{}: {what}", shown(path, &rom)))
        })
        .collect();
    eprintln!(
        "conformance: archives repacked from their extraction: {} archives, {} identical, {} \
         failed",
        archives.len(),
        archives.len() - failed.len(),
        failed.len()
    );
    let shown = &failed[..failed.len().min(20)];
    assert!(failed.is_empty(), "{shown:#?}");
}

fn is_archive(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("arc"))
}

/// The archive at `path` extracted, packed again and compared with its bytes.
fn repack(path: &Path) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|error| format!("not read: {error}"))?;
    let scratch = tempfile::tempdir().map_err(|error| error.to_string())?;
    let out = scratch.path();
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let (extracted, report) = run_cli(&["extract", &text(path), &text(out)]);
    extracted.map_err(|failure| format!("extract: {failure}: {report}"))?;
    let name = path.file_name().map_or_default(PathBuf::from);
    let folder = out.join(name.with_extension(""));
    let manifest = out.join(format!("{}.json", name.display()));
    let packed = out.join("packed.arc.out");
    let (result, report) = run_cli(&[
        "pack",
        &text(&folder),
        "--manifest",
        &text(&manifest),
        "--out",
        &text(&packed),
    ]);
    result.map_err(|failure| format!("pack: {failure}: {report}"))?;
    let packed = std::fs::read(&packed).map_err(|error| error.to_string())?;
    if packed == bytes {
        return Ok(());
    }
    let at = packed
        .iter()
        .zip(&bytes)
        .position(|(a, b)| a != b)
        .unwrap_or(packed.len().min(bytes.len()));
    Err(format!("packed differs from the file at {at:#x}"))
}
