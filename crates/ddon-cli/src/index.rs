//! `index`: the client's archive index, as a resource tree lists it: the archives and records,
//! the records the tree keeps by extension, and each extension it leaves out with its count;
//! with a cache file, the tables of the archives whose size and time did not change come from
//! it, and the archives it lists are taken without walking the folder.

use crate::{Context, Failure};
use clap::Args;
use ddon_client::container::Cipher;
use ddon_client_fs::{ArchiveIndex, ClientFolder, TableCache};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The arguments of `index`.
#[derive(Args, Debug)]
pub(crate) struct IndexArgs {
    /// The client's native folder or its `rom` folder; without it, the `DDON_CLIENT_DIR`
    /// environment variable's.
    #[arg(long)]
    dir: Option<PathBuf>,
    /// A cache file of the archives' tables: read when it exists, and written with the
    /// index's tables.
    #[arg(long)]
    cache: Option<PathBuf>,
    /// With `--cache`, walk the folder for its archives rather than take the cache's list, so
    /// an archive added since the cache was written is indexed too.
    #[arg(long, requires = "cache")]
    rescan: bool,
}

/// Builds the index of the client folder `args` names and prints its counts.
pub(crate) fn run(
    args: &IndexArgs,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let folder = match &args.dir {
        Some(dir) => ClientFolder::resolve(Some(dir.clone().into_os_string()), context.is_dir),
        None => context.client_from_env.clone(),
    };
    let dirs = match folder {
        ClientFolder::Available(dirs) => dirs,
        ClientFolder::Unavailable(reason) => {
            return Err(Failure::Refused(format!("no client folder: {reason}")));
        }
    };
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    let read = |archive: &Path, offset: u64, len: usize| {
        ddon_client_fs::read_range(&dirs.rom.join(archive), offset, len)
    };
    let Some(cache_file) = &args.cache else {
        let archives = ddon_client_fs::archive_paths(&dirs.rom).map_err(Failure::Input)?;
        let index = ArchiveIndex::build(&archives, &read, &cipher);
        return print(&index, out);
    };
    let cache = match std::fs::read(cache_file) {
        Ok(bytes) => TableCache::read(&bytes).unwrap_or_else(|error| {
            eprintln!("{}: {error}; every table is read", cache_file.display());
            TableCache::default()
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => TableCache::default(),
        Err(error) => return Err(Failure::Input(error)),
    };
    let archives = if args.rescan || cache.is_empty() {
        ddon_client_fs::archive_paths(&dirs.rom).map_err(Failure::Input)?
    } else {
        cache.archives()
    };
    let stamped = ddon_client_fs::stamps(&dirs.rom, &archives);
    let built = ArchiveIndex::build_cached(&stamped, &read, &cipher, cache);
    let bytes = built
        .cache
        .write()
        .map_err(|error| Failure::Refused(error.to_string()))?;
    std::fs::write(cache_file, bytes)?;
    print(&built.index, out)?;
    writeln!(out, "tables\t{} cached\t{} read", built.reused, built.read)?;
    Ok(())
}

/// The index's counts, one per line, tab-separated.
fn print(index: &ArchiveIndex, out: &mut impl Write) -> Result<(), Failure> {
    let tree = index.tree_entries();
    writeln!(out, "archives\t{}", index.archives().len())?;
    writeln!(out, "id lists\t{}", index.id_lists())?;
    writeln!(out, "records\t{}", index.records())?;
    writeln!(
        out,
        "kept\t{}\t{} extensions",
        tree.kept.len(),
        tree.kept_extensions.len()
    )?;
    writeln!(
        out,
        "skipped\t{}\t{} extensions",
        tree.skipped_records(),
        tree.skipped.len()
    )?;
    for (extension, count) in &tree.skipped {
        writeln!(out, "skipped\t{extension}\t{count}")?;
    }
    for unindexed in index.unindexed() {
        writeln!(
            out,
            "unindexed\t{}\t{}",
            unindexed.archive.display(),
            unindexed.why
        )?;
    }
    Ok(())
}
