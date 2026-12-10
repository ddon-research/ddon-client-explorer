//! `index`: the client's archive index, as a resource tree lists it: the archives and records,
//! the records the tree keeps by extension, and each extension it leaves out with its count;
//! with a cache file, the tables of the archives whose size and time did not change come from
//! it, and the archives it lists are taken without walking the folder.

use crate::{Context, Failure};
use clap::Args;
use ddon_client::ClientBuild;
use ddon_client::container::Cipher;
use ddon_client::index::ByteSource;
use ddon_client_fs::{ArchiveIndex, ClientFolder, FsSource, TableCache};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The arguments of `index`.
#[derive(Args, Debug)]
pub(crate) struct IndexArgs {
    /// The client's native folder or its `rom` folder; without it, the `DDON_CLIENT_DIR`
    /// environment variable's.
    #[arg(long, visible_alias = "client")]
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
    let source = FsSource::client(&dirs);
    let build = crate::client_build(&dirs)?;
    let Some(cache_file) = &args.cache else {
        let names = source.names().map_err(Failure::Input)?;
        let index = ArchiveIndex::build(&source, &names, &cipher, build);
        return print(&index, out);
    };
    let (cache, cache_loaded) = match std::fs::read(cache_file) {
        Ok(bytes) => match TableCache::read(&bytes) {
            Ok(cache) => (cache, true),
            Err(error) => {
                eprintln!("{}: {error}; every table is read", cache_file.display());
                (TableCache::default(), false)
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            (TableCache::default(), false)
        }
        Err(error) => return Err(Failure::Input(error)),
    };
    let names = if args.rescan || cache.is_empty() {
        source.names().map_err(Failure::Input)?
    } else {
        cache.names()
    };
    let stamped = ddon_client_fs::stamps(&source, &names);
    let built = ArchiveIndex::build_cached(&source, &stamped, &cipher, cache, build);
    if !cache_loaded || !built.cache_unchanged() {
        let bytes = built
            .cache
            .write()
            .map_err(|error| Failure::Refused(error.to_string()))?;
        std::fs::write(cache_file, bytes)?;
    }
    print(&built.index, out)?;
    writeln!(out, "tables\t{} cached\t{} read", built.reused, built.read)?;
    if args.rescan {
        let rescan = &built.rescan;
        for (what, archives) in [
            ("added", &rescan.added),
            ("removed", &rescan.removed),
            ("changed", &rescan.changed),
        ] {
            for archive in archives {
                writeln!(out, "{what}\t{archive}")?;
            }
        }
    }
    Ok(())
}

/// The index's counts, one per line, tab-separated.
fn print(index: &ArchiveIndex, out: &mut impl Write) -> Result<(), Failure> {
    let tree = index.tree_entries();
    writeln!(out, "archives\t{}", index.archives().len())?;
    writeln!(out, "loose\t{}", index.loose().len())?;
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
        writeln!(out, "unindexed\t{}\t{}", unindexed.archive, unindexed.why)?;
    }
    Ok(())
}

/// Which cache key namespace a command uses so `FsSource::client` and `FsSource::archives`
/// never collide.
#[derive(Clone, Copy)]
pub(crate) enum CacheKind {
    /// Full client source (`FsSource::client`), keyed by `dirs.rom` (matches the GUI).
    Client,
    /// Archives-only source (`FsSource::archives`), keyed by the archive root folder.
    Archives,
}

/// How a command uses the shared index cache.
#[derive(Clone, Copy)]
pub(crate) enum CacheMode {
    /// Reuse the cache if present, updating on stamp changes.
    Use,
    /// Walk the folder to pick up added archives, reusing matching stamps from the cache.
    Rescan,
    /// Bypass the shared cache entirely.
    Uncached,
}

impl CacheMode {
    pub(crate) const fn from_flags(no_cache: bool, rescan: bool) -> Self {
        if no_cache {
            Self::Uncached
        } else if rescan {
            Self::Rescan
        } else {
            Self::Use
        }
    }
}

/// Returns whether `context.is_dir` is the real filesystem check (not a synthetic test fake).
pub(crate) fn is_real_fs(context: &Context) -> bool {
    std::ptr::fn_addr_eq(context.is_dir, Path::is_dir as fn(&Path) -> bool)
}

/// Builds `ArchiveIndex` using the shared user cache for `folder` when available and writable,
/// falling back to uncached in-memory indexing for temp/fake paths or unwritable cache dirs.
pub(crate) fn cached_index(
    source: &FsSource,
    folder: &Path,
    kind: CacheKind,
    mode: CacheMode,
    cipher: &Cipher,
    build: ClientBuild,
) -> Result<ArchiveIndex, Failure> {
    let cache_file = match mode {
        CacheMode::Uncached => None,
        CacheMode::Use | CacheMode::Rescan => shared_cache_path(folder, kind),
    };
    let Some(cache_file) = cache_file else {
        let names = source.names().map_err(Failure::Input)?;
        return Ok(ArchiveIndex::build(source, &names, cipher, build));
    };
    let (cache, cache_loaded) = match std::fs::read(&cache_file) {
        Ok(bytes) => match TableCache::read(&bytes) {
            Ok(cache) => (cache, true),
            Err(_) => (TableCache::default(), false),
        },
        Err(_) => (TableCache::default(), false),
    };
    let names = if matches!(mode, CacheMode::Rescan) || cache.is_empty() {
        source.names().map_err(Failure::Input)?
    } else {
        cache.names()
    };
    let stamped = ddon_client_fs::stamps(source, &names);
    let built = ArchiveIndex::build_cached(source, &stamped, cipher, cache, build);
    if !cache_loaded || !built.cache_unchanged() {
        let _ = write_cache_best_effort(&cache_file, &built.cache);
    }
    Ok(built.index)
}

fn shared_cache_path(folder: &Path, kind: CacheKind) -> Option<PathBuf> {
    if is_temp_path(folder) {
        return None;
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_CACHE_HOME"))
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache").into_os_string())
        })
        .map(PathBuf::from)?;
    let name: String = folder
        .to_string_lossy()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let file = match kind {
        CacheKind::Client => format!("{name}.idx"),
        CacheKind::Archives => format!("{name}.archives.idx"),
    };
    Some(base.join("ddon-client-explorer").join("index").join(file))
}

fn is_temp_path(path: &Path) -> bool {
    let temp = std::env::temp_dir();
    if path.starts_with(&temp) {
        return true;
    }
    if let (Ok(canon_path), Ok(canon_temp)) =
        (std::fs::canonicalize(path), std::fs::canonicalize(&temp))
    {
        return canon_path.starts_with(canon_temp);
    }
    false
}

fn write_cache_best_effort(path: &Path, cache: &TableCache) -> io::Result<()> {
    let bytes = cache.write().map_err(io::Error::other)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("idx.tmp.{}", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    if let Err(error) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(error);
    }
    Ok(())
}
