//! Every archive of the client folder, extracted into a temporary folder of its own and packed
//! again from that folder and its manifest, through the CLI. A pack lays the archive out
//! afresh and compresses each entry at zlib's level 6, so it gives back the file's own bytes
//! where the file is laid out that way and each of its streams comes back from that
//! compressor; it gives the file's bytes laid out afresh where only the layout differs.

use crate::support::{run_cli, shown, walked};
use ddon_client::container::{Archive, Cipher, Recompression, check};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// How one archive's pack ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Repack {
    /// The file's own bytes.
    Identical,
    /// The file's bytes laid out afresh: the file has holes or another order of entries.
    LaidOutAfresh,
    /// Other bytes: some entry's stored stream is not the one level 6 writes, so the file
    /// keeps a stream no recompression gives back.
    KeptStreams,
    /// An ARCS file: ids, no entries to extract.
    Ids,
}

/// One archive's outcome, or what went wrong with it.
type Outcome = Result<Repack, String>;

#[test]
fn every_archive_packs_back_from_its_extraction() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let archives: Vec<&PathBuf> = paths.iter().filter(|path| is_archive(path)).collect();
    let outcomes: Vec<(String, Outcome)> = archives
        .par_iter()
        .map(|path| (shown(path, &rom), repack(path, &cipher)))
        .collect();
    let mut counts = BTreeMap::<Repack, usize>::new();
    let mut failed = Vec::new();
    for (archive, outcome) in outcomes {
        match outcome {
            Ok(repack) => *counts.entry(repack).or_default() += 1,
            Err(what) => failed.push(format!("{archive}: {what}")),
        }
    }
    eprintln!(
        "conformance: archives repacked from their extraction: {} archives, {counts:?}, {} failed",
        archives.len(),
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
fn repack(path: &Path, cipher: &Cipher) -> Outcome {
    let bytes = std::fs::read(path).map_err(|error| format!("not read: {error}"))?;
    let original = Archive::read(&bytes, cipher).map_err(|error| error.to_string())?;
    let Archive::Resources(mut afresh) = original else {
        return Ok(Repack::Ids);
    };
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
        return Ok(Repack::Identical);
    }
    afresh.relayout().map_err(|error| error.to_string())?;
    let normalised = Archive::Resources(afresh)
        .write(cipher)
        .map_err(|error| error.to_string())?;
    if packed == normalised {
        return Ok(Repack::LaidOutAfresh);
    }
    let kept = check(&bytes, cipher, Recompression::Measure)
        .not_reproduced
        .unwrap_or_default();
    if kept.is_empty() {
        let at = packed
            .iter()
            .zip(&normalised)
            .position(|(a, b)| a != b)
            .unwrap_or(packed.len().min(normalised.len()));
        Err(format!(
            "packed differs from the file laid out afresh at {at:#x}"
        ))
    } else {
        Ok(Repack::KeptStreams)
    }
}
