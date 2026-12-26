//! `catalog export`: the server's catalogue of the client's static tables, read in place
//! through the archive index: one JSON file per table and `manifest.json`; with `--check`, the
//! catalogue read again and compared with the folder's by value.

use crate::{Context, Failure};
use clap::{Args, Subcommand};
use ddon_client::container::Cipher;
use ddon_client::core::ReadContext;
use ddon_client::server_catalog::{self, Table};
use ddon_client_fs::{ClientFolder, FsSource};
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The catalogue's commands.
#[derive(Subcommand, Debug)]
pub(crate) enum CatalogCommand {
    /// Write each table of the catalogue as `<table>.json` under `--out`, its records keyed by
    /// the table's id, and `manifest.json`: the client's build and each table's files with
    /// their SHA-256. Refused for a build outside season 1 (01010004..=01020003) and season 2
    /// (02030004..=02030010).
    Export(ExportArgs),
}

/// The arguments of `catalog export`.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// The client's native folder (`nativePC`) or its `rom` folder.
    native: PathBuf,
    /// The catalogue's folder.
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// Read the client again and compare the catalogue with the one in `--out` by value,
    /// writing nothing; exits 1 on any difference.
    #[arg(long)]
    check: bool,
    /// Bypass the shared index cache.
    #[arg(long)]
    no_cache: bool,
    /// Walk the client folder to refresh the shared index cache with added archives.
    #[arg(long)]
    rescan: bool,
}

/// The manifest's file name.
const MANIFEST: &str = "manifest.json";

/// Runs `command`.
pub(crate) fn run(
    command: &CatalogCommand,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let CatalogCommand::Export(args) = command;
    let folder = ClientFolder::resolve(Some(args.native.clone().into_os_string()), context.is_dir);
    let dirs = match folder {
        ClientFolder::Available(dirs) => dirs,
        ClientFolder::Unavailable(reason) => {
            return Err(Failure::Refused(format!("no client folder: {reason}")));
        }
    };
    let build = dirs
        .build(context.files.read, None)
        .map_err(|error| Failure::Refused(error.to_string()))?;
    server_catalog::require_build(build).map_err(|error| Failure::Refused(error.to_string()))?;
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    let source = FsSource::client(&dirs);
    let mode = if crate::index::is_real_fs(context) {
        crate::index::CacheMode::from_flags(args.no_cache, args.rescan)
    } else {
        crate::index::CacheMode::Uncached
    };
    let index = crate::index::cached_index(
        &source,
        &dirs.rom,
        crate::index::CacheKind::Client,
        mode,
        &cipher,
        build,
    )?;
    let reads = server_catalog::read_all_in(&index, &source, &cipher, ReadContext::new(build));
    drop(index);
    let manifest = server_catalog::manifest(build, &reads);
    for read in &reads {
        match read {
            Ok(read) => {
                writeln!(
                    out,
                    "table\t{}\t{} records\t{} files",
                    read.table.name,
                    read.records,
                    read.sources.len()
                )?;
            }
            Err((table, error)) => writeln!(out, "refused\t{}\t{error}", table.name)?,
        }
    }
    let exported = reads.iter().filter(|read| read.is_ok()).count();
    writeln!(out, "tables\t{exported} of {}", reads.len())?;
    if args.check {
        let mut files = vec![(MANIFEST.to_owned(), manifest)];
        for read in reads.into_iter().flatten() {
            files.push((file_name(read.table), read.value));
        }
        return check(&args.out, &files, out);
    }
    std::fs::create_dir_all(&args.out)?;
    write_json(&args.out.join(MANIFEST), &manifest)?;
    drop(manifest);
    for read in reads.into_iter().flatten() {
        write_json(&args.out.join(file_name(read.table)), &read.value)?;
    }
    Ok(())
}

/// Streams `value` as pretty-printed JSON with a trailing newline to `path`.
fn write_json(path: &Path, value: &Value) -> Result<(), Failure> {
    let file = std::fs::File::create(path)?;
    let mut writer = std::io::BufWriter::new(file);
    serde_json::to_writer_pretty(&mut writer, value)
        .map_err(|error| Failure::Refused(error.to_string()))?;
    writer.write_all(b"\n")?;
    writer.flush()?;
    Ok(())
}

/// A table's file name.
fn file_name(table: &Table) -> String {
    format!("{}.json", table.name)
}

/// Compares `files` with the catalogue in `folder`, printing each difference; a finding each.
fn check(folder: &Path, files: &[(String, Value)], out: &mut impl Write) -> Result<(), Failure> {
    let mut findings = 0;
    for (name, value) in files {
        let found = match std::fs::read(folder.join(name)) {
            Ok(bytes) => serde_json::from_slice::<Value>(&bytes)
                .map_err(|error| Failure::Refused(format!("{name}: {error}")))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                writeln!(out, "differs\t{name}\tabsent")?;
                findings += 1;
                continue;
            }
            Err(error) => return Err(Failure::Input(error)),
        };
        for difference in server_catalog::differences(value, &found) {
            writeln!(out, "differs\t{name}\t{difference}")?;
            findings += 1;
        }
    }
    writeln!(out, "check\t{findings} differences")?;
    if findings == 0 {
        Ok(())
    } else {
        Err(Failure::Findings(findings))
    }
}
