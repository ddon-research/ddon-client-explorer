//! Every archive of the client folder, extracted into a temporary folder of its own and packed
//! again from that folder and its manifest alone, through the CLI: each one gives back the
//! file's own bytes, with its version, its layout, the streams its entries keep and an ARCS
//! file's ids. A large archive's table reads from its first bytes alone, and each entry from its
//! stored bytes alone.

use crate::support::{rom, run_cli, shown, walked};
use ddon_client::container::Cipher;
use ddon_client_fs::{ArchiveIndex, Holder, read_range};
use rayon::prelude::*;
use rstest::rstest;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

#[rstest]
#[case::the_largest_archive("stage/edit/character_edit_001.arc")]
#[case::a_stage_archive("stage/st0200/st0200.arc")]
fn a_large_archive_reads_its_table_and_one_entry_alone(#[case] archive: &str) {
    let Some(rom) = rom() else {
        return;
    };
    let size = std::fs::metadata(rom.join(archive))
        .expect("the archive is in the folder")
        .len();
    let read_bytes = AtomicUsize::new(0);
    let read = |path: &Path, offset: u64, len: usize| {
        let bytes = read_range(&rom.join(path), offset, len)?;
        read_bytes.fetch_add(bytes.len(), Ordering::Relaxed);
        Ok(bytes)
    };
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let index = ArchiveIndex::build(&[PathBuf::from(archive)], &read, &cipher);
    assert_eq!(index.unindexed(), []);
    let table = read_bytes.swap(0, Ordering::Relaxed);
    eprintln!(
        "conformance: {archive}: {} records, table read from {table} of {size} bytes",
        index.records()
    );
    assert!(u64::try_from(table).expect("a count fits") * 1000 < size);
    let by_size = |holder: &&Holder| holder.info.datasize;
    let largest = index.entries().max_by_key(by_size).expect("a record");
    let smallest = index.entries().min_by_key(by_size).expect("a record");
    for holder in [largest, smallest] {
        let content = index
            .read_entry(holder, &read, &cipher)
            .expect("the entry inflates to its orgsize with its Adler-32");
        let stored = read_bytes.swap(0, Ordering::Relaxed);
        assert_eq!(
            u64::try_from(stored).expect("a count fits"),
            u64::from(holder.info.datasize)
        );
        eprintln!(
            "conformance: {archive}: {} read from its {stored} stored bytes to {} bytes",
            holder.info.path_text(),
            content.len()
        );
    }
}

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
