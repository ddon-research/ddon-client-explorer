//! A client the window opens, and its index: a client folder through its byte source with the
//! index cache beside it, or one archive held in memory. The index is built from the cache's
//! list of archives where the cache holds one, reading only the tables of the archives that
//! changed, and a rescan then lists the source's archives to find those a patch added.

use ddon_client::container::Cipher;
use ddon_client::index::{ArchiveIndex, ByteSource, SourceName, TableCache};
use ddon_client::source::MemorySource;
use ddon_client::{BuildNumber, ClientBuild, Platform};
use ddon_client_fs::VersionList;
use std::fmt;
use std::io;
use std::sync::Arc;

/// Reads the index cache's bytes: `NotFound` where there is none yet.
pub type ReadCache = Box<dyn Fn() -> io::Result<Vec<u8>> + Send + Sync>;
/// Writes the index cache's bytes in place of the old ones.
pub type WriteCache = Box<dyn Fn(&[u8]) -> io::Result<()> + Send + Sync>;

/// The index cache's file, read and written through the composition root.
pub struct CacheFile {
    /// Reads the cache.
    pub read: ReadCache,
    /// Writes the cache.
    pub write: WriteCache,
}

/// A client the window reads: its files, its build and what its version list records.
pub struct Client {
    /// What the window shows as the client's name: the folder or the archive.
    pub name: String,
    /// The client's archives and loose files.
    pub source: Arc<dyn ByteSource>,
    /// The client's platform and build number.
    pub build: ClientBuild,
    /// What the install folder's version list records.
    pub version: VersionList,
    /// The index cache, for a client folder; `None` for one archive.
    pub cache: Option<CacheFile>,
    /// The client folder's `rom` folder, as the commands' `--client` takes it; `None` for one
    /// archive.
    pub rom: Option<String>,
}

impl Client {
    /// The archive `name` (its file name) of `bytes`, held in memory as a client of one
    /// archive, of the Windows build with no number.
    pub fn archive(name: &str, bytes: Vec<u8>) -> Self {
        let build = ClientBuild {
            platform: Platform::Pc,
            number: None,
        };
        let source = MemorySource::new(build, [(SourceName::Archive(name.to_owned()), bytes)]);
        Self {
            name: name.to_owned(),
            source: Arc::new(source),
            build,
            version: VersionList::Absent,
            cache: None,
            rom: None,
        }
    }
}

/// The client's build as the status bar names it: the version list's number, or why there is
/// none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildShown {
    /// The version list records this build.
    Recorded(BuildNumber),
    /// The client has no version list; the name the user gives the build, empty for none.
    Absent(String),
    /// The version list does not read, and why.
    Malformed(String),
}

impl BuildShown {
    /// What `version` records.
    pub fn of(version: &VersionList) -> Self {
        match version {
            VersionList::Recorded(number) => Self::Recorded(*number),
            VersionList::Absent => Self::Absent(String::new()),
            VersionList::Malformed(why) => Self::Malformed(why.clone()),
        }
    }
}

impl fmt::Display for BuildShown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Recorded(number) => write!(f, "build {number}"),
            Self::Absent(name) if name.is_empty() => f.write_str("build absent"),
            Self::Absent(name) => write!(f, "build absent, named {name}"),
            Self::Malformed(why) => write!(f, "build malformed: {why}"),
        }
    }
}

/// Where the index's tables came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CacheState {
    /// One archive in memory: there is no cache.
    NoCache,
    /// Every table was read: there was no cache, or it did not read (and why).
    Built {
        /// Why the cache was not taken; `None` where there was none.
        refused: Option<String>,
    },
    /// The cache's list was taken, and the tables of `changed` archives were read again.
    Cached {
        /// The archives whose tables were read rather than taken from the cache.
        changed: usize,
    },
    /// The source's archives were listed again and compared with the cache.
    Rescanned {
        /// The archives the cache did not list.
        added: usize,
        /// The archives the cache listed that are gone.
        removed: usize,
        /// The archives whose size or time changed.
        changed: usize,
    },
}

impl fmt::Display for CacheState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoCache => f.write_str("in memory"),
            Self::Built { refused: None } => f.write_str("indexed"),
            Self::Built { refused: Some(why) } => write!(f, "indexed (cache refused: {why})"),
            Self::Cached { changed: 0 } => f.write_str("cached"),
            Self::Cached { changed } => write!(f, "cached, {changed} archives changed"),
            Self::Rescanned {
                added,
                removed,
                changed,
            } => write!(
                f,
                "rescanned: {added} added, {removed} removed, {changed} changed"
            ),
        }
    }
}

/// An index and where its tables came from.
pub struct Indexed {
    /// The index.
    pub index: Arc<ArchiveIndex>,
    /// Where its tables came from.
    pub state: CacheState,
    /// The cache of its tables, to begin a rescan with; `None` where no rescan follows.
    pub rescan_from: Option<TableCache>,
    /// Why the cache was not written, where it was not.
    pub unwritten: Option<String>,
}

/// The index of `client`: from its cache's list of archives where the cache holds one (a
/// rescan follows), and otherwise from the source's list (none follows), the cache written
/// with every table.
///
/// # Errors
///
/// The source's list of files does not read.
pub fn open(client: &Client, cipher: &Cipher) -> io::Result<Indexed> {
    let Some(cache_file) = &client.cache else {
        let names = client.source.names()?;
        let index = ArchiveIndex::build(client.source.as_ref(), &names, cipher, client.build);
        return Ok(Indexed {
            index: Arc::new(index),
            state: CacheState::NoCache,
            rescan_from: None,
            unwritten: None,
        });
    };
    let (cache, refused) = match (cache_file.read)() {
        Ok(bytes) => match TableCache::read(&bytes) {
            Ok(cache) => (cache, None),
            Err(error) => (TableCache::default(), Some(error.to_string())),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => (TableCache::default(), None),
        Err(error) => (TableCache::default(), Some(error.to_string())),
    };
    if cache.is_empty() {
        let names = client.source.names()?;
        let built = build(client, &names, cipher, cache);
        return Ok(Indexed {
            unwritten: written(cache_file, &built.cache),
            index: Arc::new(built.index),
            state: CacheState::Built { refused },
            rescan_from: None,
        });
    }
    let built = build(client, &cache.names(), cipher, cache);
    Ok(Indexed {
        unwritten: written(cache_file, &built.cache),
        index: Arc::new(built.index),
        state: CacheState::Cached {
            changed: built.read,
        },
        rescan_from: Some(built.cache),
    })
}

/// The index of `client` from the source's list of archives, the tables of `cache` (or else
/// of the cache file) taken where their archives did not change, and the cache written.
///
/// # Errors
///
/// The source's list of files does not read.
pub fn rescan(client: &Client, cipher: &Cipher, cache: Option<TableCache>) -> io::Result<Indexed> {
    let cache = cache.unwrap_or_else(|| {
        client
            .cache
            .as_ref()
            .and_then(|file| (file.read)().ok())
            .and_then(|bytes| TableCache::read(&bytes).ok())
            .unwrap_or_default()
    });
    let names = client.source.names()?;
    let built = build(client, &names, cipher, cache);
    let rescan = &built.rescan;
    let state = CacheState::Rescanned {
        added: rescan.added.len(),
        removed: rescan.removed.len(),
        changed: rescan.changed.len(),
    };
    Ok(Indexed {
        unwritten: client
            .cache
            .as_ref()
            .and_then(|file| written(file, &built.cache)),
        index: Arc::new(built.index),
        state,
        rescan_from: None,
    })
}

fn build(
    client: &Client,
    names: &[SourceName],
    cipher: &Cipher,
    cache: TableCache,
) -> ddon_client::index::CachedBuild {
    let stamped: Vec<_> = names
        .iter()
        .filter_map(|name| Some((name.clone(), client.source.stamp(name)?)))
        .collect();
    ArchiveIndex::build_cached(
        client.source.as_ref(),
        &stamped,
        cipher,
        cache,
        client.build,
    )
}

/// Writes `cache`; why it was not written, where it was not.
fn written(file: &CacheFile, cache: &TableCache) -> Option<String> {
    let bytes = match cache.write() {
        Ok(bytes) => bytes,
        Err(error) => return Some(error.to_string()),
    };
    (file.write)(&bytes).err().map(|error| error.to_string())
}
