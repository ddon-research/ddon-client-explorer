//! Every archive of the client folder, extracted into a temporary folder of its own and packed
//! again from that folder and its manifest alone, through the CLI: each one gives back the
//! file's own bytes, with its version, its layout, the streams its entries keep and an ARCS
//! file's ids. A large archive's table reads from its first bytes alone, and each entry from its
//! stored bytes alone.

use crate::support::{PC, rom, run_cli, shown, walked};
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::index::{ArchiveIndex, ByteSource, Holder, SourceName};
use ddon_client::model::ModelFile;
use ddon_client::source::MemorySource;
use ddon_client::{catalog, dti};
use ddon_client_fs::FsSource;
use ddon_client_test::count::Counted;
use ddon_export::document::{self, TextForm, Views};
use rayon::prelude::*;
use rstest::rstest;
use std::path::{Path, PathBuf};

/// The source a row reads an archive through.
#[derive(Debug, Clone, Copy)]
enum Through {
    /// The archive's file in the client folder, read a range at a time.
    Folder,
    /// The archive's bytes held in memory, as a file dropped on a viewer is.
    Memory,
}

#[rstest]
#[case::from_the_folder(Through::Folder)]
#[case::from_memory(Through::Memory)]
fn a_model_s_document_reads_straight_from_its_archive(#[case] through: Through) {
    let Some(rom) = rom() else {
        return;
    };
    let archive = "om/om502612.arc";
    let name = SourceName::Archive(archive.to_owned());
    let source: Counted<Box<dyn ByteSource>> = Counted::new(match through {
        Through::Folder => Box::new(FsSource::archives(&rom)),
        Through::Memory => {
            let bytes = std::fs::read(rom.join(archive)).expect("the archive reads");
            Box::new(MemorySource::new(PC, [(name.clone(), bytes)]))
        }
    });
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let index = ArchiveIndex::build(&source, &[name], &cipher, PC);
    let table = source.bytes_read();
    let class = catalog::by_class(ModelFile::CLASS).expect("rModel is in the catalog");
    let type_id = dti::type_id_of_class(ModelFile::CLASS).expect("rModel has a DTI id");
    let holder = index
        .entries()
        .find(|holder| holder.info.type_id == type_id)
        .expect("the archive holds a model");
    let bytes = index
        .read_entry(holder, &source, &cipher)
        .expect("the model's entry reads");
    let read = source.bytes_read();
    assert_eq!(read - table, u64::from(holder.info.datasize));
    let exported = document::export_viewed(
        class,
        &bytes,
        PC,
        TextForm::Json,
        "m.pixels",
        &Views::default(),
    )
    .expect("the model's document exports");
    assert!(exported.document.starts_with(b"{"), "a JSON document");
    let size = std::fs::metadata(rom.join(archive))
        .expect("the archive is in the folder")
        .len();
    eprintln!(
        "conformance: {archive}: {} read through {through:?} as a {}-byte document, {read} of \
         {size} bytes read",
        holder.info.path_text(),
        exported.document.len()
    );
}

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
    let source = Counted::new(FsSource::archives(&rom));
    let mut taken = 0;
    let mut read_bytes = || {
        let read = source.bytes_read();
        let since = read - taken;
        taken = read;
        since
    };
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let names = [SourceName::Archive(archive.to_owned())];
    let index = ArchiveIndex::build(&source, &names, &cipher, PC);
    assert_eq!(index.unindexed(), []);
    let table = read_bytes();
    eprintln!(
        "conformance: {archive}: {} records, table read from {table} of {size} bytes",
        index.records()
    );
    assert!(table * 1000 < size);
    let by_size = |holder: &&Holder| holder.info.datasize;
    let largest = index.entries().max_by_key(by_size).expect("a record");
    let smallest = index.entries().min_by_key(by_size).expect("a record");
    for holder in [largest, smallest] {
        let content = index
            .read_entry(holder, &source, &cipher)
            .expect("the entry inflates to its orgsize with its Adler-32");
        let stored = read_bytes();
        assert_eq!(stored, u64::from(holder.info.datasize));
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
