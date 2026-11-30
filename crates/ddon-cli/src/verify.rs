//! `verify <rom> [--recompress]`: every archive under the client folder read, written back and
//! compared byte for byte, every entry inflated; a report per format.

use crate::Failure;
use clap::Args;
use ddon_container::{Cipher, Recompression};
use ddon_explorer::{archive_paths, verify_archives};
use std::io::Write;
use std::path::PathBuf;

/// The arguments of `verify`.
#[derive(Args, Debug)]
pub(crate) struct VerifyArgs {
    /// The client folder (`nativePC/rom`) or any folder of `.arc` files.
    rom: PathBuf,
    /// Also deflate every entry's content again and count the entries whose stored stream
    /// comes back; the others are listed as `kept` (they keep their stored stream).
    #[arg(long)]
    recompress: bool,
}

/// The report's columns, after the format's name.
const HEADER: &str = "format\tfiles\tidentical\tdiffers\trefused\tentries\tinflated\treproduced";

pub(crate) fn run(args: &VerifyArgs, out: &mut impl Write) -> Result<(), Failure> {
    let archives = archive_paths(&args.rom).map_err(|error| Failure::Files {
        path: args.rom.clone(),
        error,
    })?;
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    let recompression = if args.recompress {
        Recompression::Measure
    } else {
        Recompression::Skip
    };
    let read = |path: &std::path::Path| std::fs::read(args.rom.join(path));
    let report = verify_archives(&archives, read, &cipher, recompression);
    writeln!(out, "{HEADER}")?;
    for (kind, tally) in &report.kinds {
        let reproduced = tally
            .reproduced
            .map_or_else(|| "-".to_owned(), |count| count.to_string());
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{reproduced}",
            kind.map_or("unknown", |kind| kind.name()),
            tally.files,
            tally.identical,
            tally.differs,
            tally.refused,
            tally.entries,
            tally.inflated,
        )?;
    }
    for finding in &report.findings {
        writeln!(
            out,
            "finding\t{}\t{}",
            finding.archive.display(),
            finding.what
        )?;
    }
    for kept in &report.kept_streams {
        writeln!(out, "kept\t{}\t{}", kept.archive.display(), kept.what)?;
    }
    if report.passed() {
        Ok(())
    } else {
        Err(Failure::Findings(report.findings.len()))
    }
}
