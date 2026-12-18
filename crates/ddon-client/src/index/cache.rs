//! The archive index's cache: each archive's table bytes kept under the stamp its source gives
//! (its size and the time it last changed), so an index of the same client reads only the
//! tables of the archives that changed, and names the archives added, removed and changed
//! since the cache was written.

use super::{
    ArchiveIndex, ByteSource, ClientBuild, SourceName, Stamp, parallel, read_table_source,
};
use crate::container::{ArchiveTable, Cipher, Ciphering, PATH_SIZE, PackedSize, ResourceInfo};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The cache file's first bytes, which name its format and its version.
const MAGIC: &[u8; 8] = b"DDONIDX4";

/// Whether a cached resource archive's records and data are enciphered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum CachedCiphering {
    Plain,
    Blowfish,
}

impl From<Ciphering> for CachedCiphering {
    fn from(value: Ciphering) -> Self {
        match value {
            Ciphering::Plain => Self::Plain,
            Ciphering::Blowfish => Self::Blowfish,
        }
    }
}

impl From<CachedCiphering> for Ciphering {
    fn from(value: CachedCiphering) -> Self {
        match value {
            CachedCiphering::Plain => Self::Plain,
            CachedCiphering::Blowfish => Self::Blowfish,
        }
    }
}

/// Fixed-width path buffer serialized without trailing zeroes to keep cache files compact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CachedPath([u8; PATH_SIZE]);

impl Serialize for CachedPath {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let len = self
            .0
            .iter()
            .rposition(|&byte| byte != 0)
            .map_or(0, |last| last + 1);
        serializer.serialize_bytes(&self.0[..len])
    }
}

impl<'de> Deserialize<'de> for CachedPath {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct PathVisitor;
        impl serde::de::Visitor<'_> for PathVisitor {
            type Value = CachedPath;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "at most {PATH_SIZE} path bytes")
            }

            fn visit_bytes<E: serde::de::Error>(self, v: &[u8]) -> Result<Self::Value, E> {
                if v.len() > PATH_SIZE {
                    return Err(E::invalid_length(v.len(), &self));
                }
                let mut path = [0u8; PATH_SIZE];
                path[..v.len()].copy_from_slice(v);
                Ok(CachedPath(path))
            }
        }
        deserializer.deserialize_bytes(PathVisitor)
    }
}

/// One decoded archive entry record kept in the index cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct CachedRecord {
    path: CachedPath,
    type_id: u32,
    datasize: u32,
    size: [u8; 4],
    offset: u32,
}

impl CachedRecord {
    fn from_info(info: &ResourceInfo) -> Self {
        Self {
            path: CachedPath(info.path),
            type_id: info.type_id,
            datasize: info.datasize,
            size: info.size.into_bytes(),
            offset: info.offset,
        }
    }

    fn to_info(self) -> ResourceInfo {
        ResourceInfo {
            path: self.path.0,
            type_id: self.type_id,
            datasize: self.datasize,
            size: PackedSize::from_bytes(self.size),
            offset: self.offset,
        }
    }
}

/// One archive's decoded table kept in the index cache.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum CachedTable {
    Resources {
        ciphering: CachedCiphering,
        version: u16,
        records: Vec<CachedRecord>,
    },
    Ids {
        version: u16,
        ids: Vec<u64>,
    },
}

impl CachedTable {
    fn from_table(table: &ArchiveTable) -> Self {
        match table {
            ArchiveTable::Resources {
                ciphering,
                version,
                records,
            } => Self::Resources {
                ciphering: (*ciphering).into(),
                version: *version,
                records: records.iter().map(CachedRecord::from_info).collect(),
            },
            ArchiveTable::Ids(list) => Self::Ids {
                version: list.version,
                ids: list.ids.clone(),
            },
        }
    }
}

/// One archive's cached table: its decoded records under the stamp they were read at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Cached {
    stamp: Stamp,
    table: CachedTable,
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
        let mut buf =
            Vec::with_capacity(self.archives.len().saturating_mul(64).saturating_add(1024));
        buf.extend_from_slice(MAGIC);
        postcard::to_extend(self, buf).map_err(CacheError::Encode)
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
    cache_unchanged: bool,
}

impl CachedBuild {
    /// Whether the returned cache holds the exact same tables and loose files as the cache it
    /// began with, so writing it back to disk would change nothing.
    pub const fn cache_unchanged(&self) -> bool {
        self.cache_unchanged
    }
}

/// An archive to index over a cache: its source name, its stamp, and the table the cache
/// holds under the same stamp.
struct Pending {
    source: SourceName,
    stamp: Stamp,
    cached: Option<Cached>,
}

struct Partitioned {
    pending: Vec<Pending>,
    loose: Vec<String>,
    rescan: Rescan,
    old_loose: Vec<String>,
}

fn partition_stamped(stamped: &[(SourceName, Stamp)], mut cache: TableCache) -> Partitioned {
    let old_loose = std::mem::take(&mut cache.loose);
    let mut rescan = Rescan::default();
    let mut loose = Vec::new();
    let mut pending = Vec::with_capacity(stamped.len());
    for (name, stamp) in stamped {
        match name {
            SourceName::Archive(_) | SourceName::NativeArchive(_) => {}
            SourceName::Loose(path) => {
                loose.push(path.clone());
                continue;
            }
        }
        let cached = match cache.archives.remove(name) {
            None => {
                rescan.added.push(name.path().to_owned());
                None
            }
            Some(cached) if cached.stamp == *stamp => Some(cached),
            Some(_) => {
                rescan.changed.push(name.path().to_owned());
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
    if !rescan.added.is_sorted() {
        rescan.added.sort();
    }
    if !rescan.changed.is_sorted() {
        rescan.changed.sort();
    }
    if !pending.is_sorted_by(|a, b| a.source <= b.source) {
        pending.sort_by(|a, b| a.source.cmp(&b.source));
    }
    if !loose.is_sorted() {
        loose.sort();
    }
    Partitioned {
        pending,
        loose,
        rescan,
        old_loose,
    }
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
        cache: TableCache,
        build: ClientBuild,
    ) -> CachedBuild {
        let Partitioned {
            pending,
            loose,
            rescan,
            old_loose,
        } = partition_stamped(stamped, cache);
        let miss_indices: Vec<usize> = pending
            .iter()
            .enumerate()
            .filter_map(|(idx, item)| item.cached.is_none().then_some(idx))
            .collect();
        let mut misses = if miss_indices.is_empty() {
            Vec::new()
        } else {
            parallel(&miss_indices, |&idx| {
                read_table_source(source, &pending[idx].source, cipher).map(|read| read.table)
            })
        }
        .into_iter();

        let mut fresh = TableCache {
            archives: BTreeMap::new(),
            loose: loose.clone(),
        };
        let mut index = Self::empty(build, loose);
        let (mut reused, mut read_tables) = (0, 0);
        for item in pending {
            if let Some(cached) = item.cached {
                reused += 1;
                match &cached.table {
                    CachedTable::Resources {
                        ciphering, records, ..
                    } => index.add_records(
                        item.source.clone(),
                        (*ciphering).into(),
                        records.iter().copied().map(CachedRecord::to_info),
                    ),
                    CachedTable::Ids { .. } => index.add_id_list(),
                }
                fresh.archives.insert(item.source, cached);
                continue;
            }
            match misses.next() {
                Some(Ok(table)) => {
                    read_tables += 1;
                    let cached = Cached {
                        stamp: item.stamp,
                        table: CachedTable::from_table(&table),
                    };
                    fresh.archives.insert(item.source.clone(), cached);
                    match table {
                        ArchiveTable::Resources {
                            ciphering, records, ..
                        } => index.add_records(item.source, ciphering, records.into_iter()),
                        ArchiveTable::Ids(_) => index.add_id_list(),
                    }
                }
                Some(Err(why)) => index.add_unindexed(&item.source, why.to_string()),
                None => {}
            }
        }
        index.finish();
        let cache_unchanged = read_tables == 0
            && rescan.removed.is_empty()
            && rescan.changed.is_empty()
            && fresh.loose == old_loose;
        CachedBuild {
            index,
            cache: fresh,
            reused,
            read: read_tables,
            rescan,
            cache_unchanged,
        }
    }
}
