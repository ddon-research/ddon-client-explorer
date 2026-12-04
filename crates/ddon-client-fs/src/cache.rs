//! The archive index's cache: each archive's table bytes kept under the archive's size and the
//! time its file last changed, so an index of the same folder reads only the tables of the
//! archives that changed, and lists the folder's archives without walking its folders.

use crate::index::{ArchiveIndex, ReadRange, table};
use ddon_client::container::{ArchiveTable, Cipher};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The cache file's first bytes, which name its format and its version.
const MAGIC: &[u8; 8] = b"DDONIDX1";

/// What a cached table is kept under: its archive's size and when its file last changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    /// The file's size in bytes.
    pub size: u64,
    /// When the file last changed, from the Unix epoch; `None` where the file system keeps no
    /// such time.
    pub modified: Option<Duration>,
}

impl Stamp {
    /// The stamp of the file whose metadata is `metadata`.
    pub fn of(metadata: &std::fs::Metadata) -> Self {
        Self {
            size: metadata.len(),
            modified: metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok()),
        }
    }
}

/// The stamp of each archive in `archives` (relative to `root`) that is a file, in their order,
/// one archive per thread; an archive that is gone or does not stat is left out.
pub fn stamps(root: &Path, archives: &[PathBuf]) -> Vec<(PathBuf, Stamp)> {
    archives
        .par_iter()
        .filter_map(|archive| {
            let metadata = std::fs::metadata(root.join(archive)).ok()?;
            metadata
                .is_file()
                .then(|| (archive.clone(), Stamp::of(&metadata)))
        })
        .collect()
}

/// One archive's cached table: its file's first bytes, which hold the table, under the stamp
/// they were read at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Cached {
    stamp: Stamp,
    table: Vec<u8>,
}

/// The tables of a folder's archives, by archive path relative to the folder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableCache {
    archives: BTreeMap<PathBuf, Cached>,
}

/// Why a cache file did not read.
#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    /// The file does not begin with the cache's magic and version.
    #[error("not an index cache of this version")]
    NotACache,
    /// The file's contents did not decode.
    #[error("the index cache does not decode: {0}")]
    Malformed(postcard::Error),
    /// The cache did not encode.
    #[error("the index cache does not encode: {0}")]
    Encode(postcard::Error),
}

impl TableCache {
    /// The cache a file's bytes hold.
    pub fn read(bytes: &[u8]) -> Result<Self, CacheError> {
        let body = bytes.strip_prefix(MAGIC).ok_or(CacheError::NotACache)?;
        postcard::from_bytes(body).map_err(CacheError::Malformed)
    }

    /// The cache file's bytes.
    pub fn write(&self) -> Result<Vec<u8>, CacheError> {
        postcard::to_extend(self, MAGIC.to_vec()).map_err(CacheError::Encode)
    }

    /// The archives the cache holds a table of, sorted.
    pub fn archives(&self) -> Vec<PathBuf> {
        self.archives.keys().cloned().collect()
    }

    /// Whether the cache holds no table.
    pub fn is_empty(&self) -> bool {
        self.archives.is_empty()
    }
}

/// An index built over a cache: the index, the cache of its tables, and how many tables came
/// from the old cache and how many were read.
#[derive(Debug, Clone)]
pub struct CachedBuild {
    /// The index.
    pub index: ArchiveIndex,
    /// The tables of every archive whose table read, under the stamps given.
    pub cache: TableCache,
    /// How many tables the old cache held under the same stamp.
    pub reused: usize,
    /// How many tables were read from their files.
    pub read: usize,
}

/// Where an archive's table came from.
enum Source {
    Cache,
    File,
}

impl ArchiveIndex {
    /// The index of `archives` (relative to a folder, each with its stamp, in any order): a
    /// table `cache` holds under the same stamp is moved out of it, and every other is read
    /// through `read` from a prefix of its file, one archive per thread. The returned cache
    /// holds the table of every archive whose table read, and no other archive.
    pub fn build_cached(
        archives: &[(PathBuf, Stamp)],
        read: &ReadRange<'_>,
        cipher: &Cipher,
        mut cache: TableCache,
    ) -> CachedBuild {
        let mut sorted: Vec<(PathBuf, Stamp, Option<Cached>)> = archives
            .iter()
            .map(|(archive, stamp)| {
                let cached = cache
                    .archives
                    .remove(archive)
                    .filter(|cached| cached.stamp == *stamp);
                (archive.clone(), *stamp, cached)
            })
            .collect();
        sorted.sort_by(|a, b| a.0.cmp(&b.0));
        let tables: Vec<Result<(ArchiveTable, Cached, Source), String>> = sorted
            .par_iter_mut()
            .map(|(archive, stamp, cached)| {
                let kept = cached.take().and_then(|cached| {
                    let table = ArchiveTable::read(&cached.table, cipher).ok()?;
                    Some((table, cached, Source::Cache))
                });
                match kept {
                    Some(kept) => Ok(kept),
                    None => table(archive, read, cipher).map(|(table, bytes)| {
                        let cached = Cached {
                            stamp: *stamp,
                            table: bytes,
                        };
                        (table, cached, Source::File)
                    }),
                }
            })
            .collect();
        let mut fresh = TableCache::default();
        let (mut reused, mut read_tables) = (0, 0);
        let mut paths = Vec::with_capacity(sorted.len());
        let mut indexed = Vec::with_capacity(sorted.len());
        for ((path, _, _), table) in sorted.into_iter().zip(tables) {
            indexed.push(table.map(|(table, cached, source)| {
                match source {
                    Source::Cache => reused += 1,
                    Source::File => read_tables += 1,
                }
                fresh.archives.insert(path.clone(), cached);
                table
            }));
            paths.push(path);
        }
        CachedBuild {
            index: Self::from_tables(paths, indexed),
            cache: fresh,
            reused,
            read: read_tables,
        }
    }
}
