//! The archive index's cache: each archive's table bytes kept under the stamp its source gives
//! (its size and the time it last changed), so an index of the same client reads only the
//! tables of the archives that changed, and names the archives added, removed and changed
//! since the cache was written.

use super::{
    ArchiveIndex, ByteSource, ClientBuild, SourceName, Stamp, parallel, read_table_source,
};
use crate::container::{ArchiveTable, Cipher};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The cache file's first bytes, which name its format and its version.
const MAGIC: &[u8; 8] = b"DDONIDX3";

/// One archive's cached table: its file's first bytes, which hold the table, under the stamp
/// they were read at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Cached {
    stamp: Stamp,
    table: Vec<u8>,
}

/// The tables of a client's archives, by archive source name, and the names of its loose
/// files.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableCache {
    archives: BTreeMap<SourceName, Cached>,
    loose: Vec<String>,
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

    /// The archives the cache holds a table of, and the loose files it lists, each sorted.
    pub fn names(&self) -> Vec<SourceName> {
        let archives = self.archives.keys().cloned();
        let loose = self.loose.iter().cloned().map(SourceName::Loose);
        archives.chain(loose).collect()
    }

    /// Whether the cache holds no table.
    pub fn is_empty(&self) -> bool {
        self.archives.is_empty()
    }
}

/// The archives a rescan finds different from the cache it began with, by name under `rom`,
/// each list sorted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rescan {
    /// The archives the cache held no table of.
    pub added: Vec<String>,
    /// The archives the cache held a table of that the source no longer holds.
    pub removed: Vec<String>,
    /// The archives whose stamp differs from the cached table's.
    pub changed: Vec<String>,
}

/// An index built over a cache: the index, the cache of its tables, how many tables came from
/// the old cache and how many were read, and how the archives differ from the old cache's.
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
    /// The archives added, removed and changed since the old cache.
    pub rescan: Rescan,
}

/// An archive to index over a cache: its source name, its stamp, and the table the cache
/// holds under the same stamp.
struct Pending {
    source: SourceName,
    stamp: Stamp,
    cached: Option<Cached>,
}

impl ArchiveIndex {
    /// The index of `stamped` (each archive or loose file as `source` holds it, with the stamp
    /// the source gives it, in any order), of the client build `build`: a table `cache` holds
    /// under the same stamp is moved out of it, and every other is read through `source` from
    /// a prefix of its file, on as many threads as the machine runs. The returned cache holds
    /// the table of every archive whose table read, and no other archive.
    pub fn build_cached(
        source: &dyn ByteSource,
        stamped: &[(SourceName, Stamp)],
        cipher: &Cipher,
        mut cache: TableCache,
        build: ClientBuild,
    ) -> CachedBuild {
        let mut rescan = Rescan::default();
        let mut loose = Vec::new();
        let mut pending = Vec::new();
        for (name, stamp) in stamped {
            match name {
                SourceName::Archive(_) | SourceName::NativeArchive(_) => {}
                SourceName::Loose(path) => {
                    loose.push(path.clone());
                    continue;
                }
            }
            let path = name.path().to_owned();
            let cached = match cache.archives.remove(name) {
                None => {
                    rescan.added.push(path);
                    None
                }
                Some(cached) if cached.stamp == *stamp => Some(cached),
                Some(_) => {
                    rescan.changed.push(path);
                    None
                }
            };
            pending.push(Pending {
                source: name.clone(),
                stamp: *stamp,
                cached,
            });
        }
        rescan.removed = cache
            .archives
            .into_keys()
            .map(|name| name.path().to_owned())
            .collect();
        rescan.added.sort();
        rescan.changed.sort();
        pending.sort_by(|a, b| a.source.cmp(&b.source));
        let tables = parallel(&pending, |archive| {
            let kept = archive.cached.as_ref().and_then(|cached| {
                let table = ArchiveTable::read(&cached.table, cipher).ok()?;
                Some((table, cached.clone(), true))
            });
            match kept {
                Some(kept) => Ok(kept),
                None => read_table_source(source, &archive.source, cipher).map(|read| {
                    let cached = Cached {
                        stamp: archive.stamp,
                        table: read.bytes,
                    };
                    (read.table, cached, false)
                }),
            }
        });
        loose.sort();
        let mut fresh = TableCache {
            archives: BTreeMap::new(),
            loose: loose.clone(),
        };
        let (mut reused, mut read_tables) = (0, 0);
        let mut sources = Vec::with_capacity(pending.len());
        let mut indexed = Vec::with_capacity(pending.len());
        for (archive, table) in pending.into_iter().zip(tables) {
            indexed.push(table.map(|(table, cached, from_cache)| {
                if from_cache {
                    reused += 1;
                } else {
                    read_tables += 1;
                }
                fresh.archives.insert(archive.source.clone(), cached);
                table
            }));
            sources.push(archive.source);
        }
        CachedBuild {
            index: Self::from_source_tables(build, sources, indexed, loose),
            cache: fresh,
            reused,
            read: read_tables,
            rescan,
        }
    }
}
