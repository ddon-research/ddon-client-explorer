//! The client's archive index: every archive's table, read from a prefix of its file through a
//! [`ByteSource`], keyed by each entry's path and class and by its resource key, so an entry is
//! found and read without reading a whole archive; and the loose files beside the archives.
//!
//! A path is compared without ASCII case, as the client's paths are. A key several archives
//! hold resolves in a fixed order: the archive the caller names first, then the archives in
//! sorted name order.

mod cache;
mod entry;
mod stage;
mod stage_tree;
mod storage;
mod tree;

pub use cache::{CacheError, CachedBuild, Rescan, TableCache};
pub use ddon_client_api::{ByteSource, ClientBuild, ResourceIndex, SourceName, Stamp};
pub use entry::EntryReader;
pub use stage::{ObjectTableError, layouts, object_table, stage_infos};
pub(crate) use stage_tree::stage_name;
pub use stage_tree::{
    STAGE_LIST, STAGE_NAMES, StageLayouts, StageTree, StageTreeError, resolve_stage_layouts,
    stage_layout_count, stage_tree, stage_tree_with,
};
pub use tree::TreeEntries;

use crate::container::{
    ArchiveTable, Cipher, Ciphering, ContainerError, PATH_SIZE, ResourceInfo,
    entry_content_in_place,
};
use crate::deps::ResourceKey;
use crate::dti::{ResPathId, extension_of};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry as MapEntry;
use std::io;
use std::thread;

/// How many of a file's first bytes a table read asks for before it knows the table's length.
const FIRST_READ: usize = 0x1_0000;

/// The non-DTI extensions of loose files beside the archives that the index lists: sound
/// streams (`.sngw`), the effect file (`.mfx`), shader packages (`.spkg`) and help (`.hlp`).
pub const LOOSE_EXTENSIONS: [&str; 4] = ["sngw", "mfx", "spkg", "hlp"];

/// Whether `extension` (without the dot, any ASCII case) is a loose resource file's
/// extension: a DTI resource extension (other than `.arc`) or one of [`LOOSE_EXTENSIONS`].
pub fn is_loose_extension(extension: &str) -> bool {
    let lower = extension.to_ascii_lowercase();
    if lower == "arc" {
        return false;
    }
    LOOSE_EXTENSIONS.contains(&lower.as_str()) || crate::dti::type_id_of(&lower).is_some()
}

/// One record of an indexed archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Holder {
    /// The archive's place in [`ArchiveIndex::archives`].
    pub archive: usize,
    /// The record's place in the archive's table.
    pub record: usize,
    /// The record.
    pub info: ResourceInfo,
}

/// What holds a resource: a record of an archive, or a loose file beside the archives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Held {
    /// A record of an indexed archive.
    Record(Holder),
    /// A loose file, by its name under the native folder.
    Loose(String),
}

/// Two or more paths whose records share a resource key.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeyCollision {
    /// The key.
    pub key: ResPathId,
    /// The paths, lower-cased and sorted.
    pub paths: Vec<String>,
}

/// An archive whose table did not read.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unindexed {
    /// The archive, by its name under `rom`.
    pub archive: String,
    /// Why.
    pub why: String,
}

/// Why an indexed entry could not be read.
#[derive(Debug, thiserror::Error)]
pub enum EntryError {
    /// The archive's file did not read.
    #[error("{archive}: {error}")]
    Io {
        /// The archive.
        archive: String,
        /// The error.
        #[source]
        error: io::Error,
    },
    /// The entry's stored bytes did not decipher or inflate.
    #[error("{archive}: {path}: {error}")]
    Content {
        /// The archive.
        archive: String,
        /// The entry's path.
        path: String,
        /// The error.
        #[source]
        error: ContainerError,
    },
}

/// Why an archive table could not be read from its file prefix.
#[derive(Debug, thiserror::Error)]
pub enum TableError {
    /// Reading the archive prefix failed.
    #[error("{0}")]
    Io(#[from] io::Error),
    /// Parsing the archive table header failed.
    #[error("{0}")]
    Container(#[from] ContainerError),
}

/// An archive's table as its file's first bytes hold it: the table, and those bytes.
#[derive(Debug, Clone)]
pub struct TableRead {
    /// The table.
    pub table: ArchiveTable,
    /// The file's first bytes, up to the table's end.
    pub bytes: Vec<u8>,
}

/// An indexed archive: its source name and whether its data is enciphered.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Indexed {
    source: SourceName,
    ciphering: Ciphering,
}

use storage::{
    KeySpan, Span, Staging, compact, normalize_loose, to_usize, with_lower_ascii,
    with_normalized_loose,
};

/// Every resource archive's records, by path and class and by resource key, the loose files
/// beside them, and the client build they are of.
#[derive(Debug, Clone)]
pub struct ArchiveIndex {
    build: ClientBuild,
    archives: Vec<Indexed>,
    loose: Vec<String>,
    loose_by_norm: Vec<(String, u32)>,
    holders: Vec<Holder>,
    key_overflow: Vec<Holder>,
    by_path: BTreeMap<String, Span>,
    by_key: BTreeMap<ResPathId, KeySpan>,
    collisions: Vec<KeyCollision>,
    unindexed: Vec<Unindexed>,
    id_lists: usize,
    record_count: usize,
    staging: Option<Box<Staging>>,
}

impl ArchiveIndex {
    /// The index of `names` (in any order) as `source` holds them, of the client build
    /// `build`: each archive's table read from a prefix of its file, on as many threads as the
    /// machine runs; each loose file listed. ARCS files hold no entries and are counted; an
    /// archive whose table does not read is listed in [`ArchiveIndex::unindexed`].
    pub fn build(
        source: &dyn ByteSource,
        names: &[SourceName],
        cipher: &Cipher,
        build: ClientBuild,
    ) -> Self {
        let (archives, loose) = split(names);
        let tables = parallel(&archives, |archive| {
            read_table_source(source, archive, cipher).map(|read| read.table)
        });
        Self::from_source_tables(build, archives, tables, loose)
    }

    /// The index of the archives `sorted` (sorted names under `rom`), each with its table or
    /// why it did not read, and of the loose files `loose`.
    pub fn from_tables(
        build: ClientBuild,
        sorted: Vec<String>,
        tables: Vec<Result<ArchiveTable, TableError>>,
        loose: Vec<String>,
    ) -> Self {
        let sorted = sorted.into_iter().map(SourceName::Archive).collect();
        Self::from_source_tables(build, sorted, tables, loose)
    }

    pub(crate) fn from_source_tables(
        build: ClientBuild,
        sorted: Vec<SourceName>,
        tables: Vec<Result<ArchiveTable, TableError>>,
        loose: Vec<String>,
    ) -> Self {
        let mut index = Self::empty(build, loose);
        for (source, table) in sorted.into_iter().zip(tables) {
            match table {
                Ok(ArchiveTable::Resources {
                    ciphering, records, ..
                }) => index.add_records(source, ciphering, records.into_iter()),
                Ok(ArchiveTable::Ids(_)) => index.add_id_list(),
                Err(why) => index.add_unindexed(&source, why.to_string()),
            }
        }
        index.finish();
        index
    }

    pub(crate) fn empty(build: ClientBuild, mut loose: Vec<String>) -> Self {
        if !loose.is_sorted() {
            loose.sort();
        }
        let mut loose_by_norm: Vec<(String, u32)> = loose
            .iter()
            .enumerate()
            .filter_map(|(idx, name)| Some((normalize_loose(name), u32::try_from(idx).ok()?)))
            .collect();
        loose_by_norm.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        Self {
            build,
            archives: Vec::new(),
            loose,
            loose_by_norm,
            holders: Vec::new(),
            key_overflow: Vec::new(),
            by_path: BTreeMap::new(),
            by_key: BTreeMap::new(),
            collisions: Vec::new(),
            unindexed: Vec::new(),
            id_lists: 0,
            record_count: 0,
            staging: None,
        }
    }

    pub(crate) fn add_id_list(&mut self) {
        self.id_lists += 1;
    }

    pub(crate) fn add_unindexed(&mut self, source: &SourceName, why: String) {
        self.unindexed.push(Unindexed {
            archive: source.path().to_owned(),
            why,
        });
    }

    pub(crate) fn finish(&mut self) {
        if let Some(staging) = self.staging.take() {
            let raw = std::mem::take(&mut self.holders);
            let compacted = compact(raw, *staging);
            self.holders = compacted.holders;
            self.key_overflow = compacted.key_overflow;
            self.by_path = compacted.by_path;
            self.by_key = compacted.by_key;
        }
        self.collisions = self.find_collisions();
    }

    pub(crate) fn add_records(
        &mut self,
        source: SourceName,
        ciphering: Ciphering,
        records: impl Iterator<Item = ResourceInfo>,
    ) {
        let archive = self.archives.len();
        self.archives.push(Indexed { source, ciphering });
        let staging = self.staging.get_or_insert_with(Box::default);
        for (record, info) in records.enumerate() {
            let Ok(idx) = u32::try_from(self.holders.len()) else {
                break;
            };
            self.record_count += 1;
            self.holders.push(Holder {
                archive,
                record,
                info,
            });
            match staging.by_path.entry((lower_path(&info), info.type_id)) {
                MapEntry::Occupied(mut entry) => entry.get_mut().push(idx),
                MapEntry::Vacant(entry) => {
                    entry.insert(vec![idx]);
                }
            }
            match staging.by_key.entry(info.resource_key()) {
                MapEntry::Occupied(mut entry) => entry.get_mut().push(idx),
                MapEntry::Vacant(entry) => {
                    entry.insert(vec![idx]);
                }
            }
        }
    }

    fn key_holders(&self, span: KeySpan) -> &[Holder] {
        match span {
            KeySpan::Contiguous(span) => span.slice(&self.holders),
            KeySpan::Overflow(span) => span.slice(&self.key_overflow),
        }
    }

    fn find_collisions(&self) -> Vec<KeyCollision> {
        self.by_key
            .iter()
            .filter_map(|(key, &span)| {
                let holders = self.key_holders(span);
                let first = path_slice(&holders.first()?.info);
                if holders.len() <= 1
                    || holders[1..]
                        .iter()
                        .all(|holder| path_slice(&holder.info).eq_ignore_ascii_case(first))
                {
                    return None;
                }
                let mut paths: Vec<String> = holders
                    .iter()
                    .map(|holder| lower_path(&holder.info))
                    .collect();
                paths.sort();
                paths.dedup();
                (paths.len() > 1).then_some(KeyCollision { key: *key, paths })
            })
            .collect()
    }

    /// The client build the index is of.
    pub const fn client_build(&self) -> ClientBuild {
        self.build
    }

    /// Every indexed record, by path (without ASCII case) and class, then in archive order.
    pub fn entries(&self) -> impl Iterator<Item = &Holder> {
        self.holders.iter()
    }

    /// The indexed archives' paths, sorted: a [`Holder::archive`] is a place in it.
    pub fn archives(&self) -> Vec<&str> {
        self.archives
            .iter()
            .map(|archive| archive.source.path())
            .collect()
    }

    /// How many archives the index holds.
    pub fn archive_count(&self) -> usize {
        self.archives.len()
    }

    /// The loose files beside the archives, by their names under the native folder, sorted.
    pub fn loose(&self) -> &[String] {
        &self.loose
    }

    /// The path of the archive `holder` is in.
    pub fn archive_of(&self, holder: &Holder) -> &str {
        self.archives
            .get(holder.archive)
            .map_or("", |archive| archive.source.path())
    }

    /// The source name of the archive `holder` is in, when indexed.
    pub fn archive_source(&self, holder: &Holder) -> Option<&SourceName> {
        self.archives
            .get(holder.archive)
            .map(|archive| &archive.source)
    }

    /// How many records the index holds.
    pub fn records(&self) -> usize {
        self.record_count
    }

    /// How many ARCS files the folder holds, which name no entry.
    pub const fn id_lists(&self) -> usize {
        self.id_lists
    }

    /// The archives whose table did not read, sorted.
    pub fn unindexed(&self) -> &[Unindexed] {
        &self.unindexed
    }

    /// The keys two or more paths share, in key order.
    pub fn collisions(&self) -> &[KeyCollision] {
        &self.collisions
    }

    fn path_all_holders(&self, path: &str) -> &[Holder] {
        with_lower_ascii(path, |lower| {
            self.by_path
                .get(lower)
                .map_or(&[][..], |span| span.slice(&self.holders))
        })
    }

    /// Every record of `path` (without its extension, any ASCII case) and class `type_id`, in
    /// sorted archive order.
    pub fn holders(&self, path: &str, type_id: u32) -> &[Holder] {
        let slice = self.path_all_holders(path);
        let (Some(first), Some(last)) = (slice.first(), slice.last()) else {
            return &[];
        };
        if first.info.type_id == type_id && last.info.type_id == type_id {
            return slice;
        }
        let start = slice.partition_point(|holder| holder.info.type_id < type_id);
        let rest = slice.get(start..).unwrap_or(&[]);
        let len = rest.partition_point(|holder| holder.info.type_id == type_id);
        rest.get(..len).unwrap_or(&[])
    }

    /// Every record of `path` of any class, by class and then in sorted archive order.
    pub fn holders_of_path(&self, path: &str) -> Vec<&Holder> {
        self.path_all_holders(path).iter().collect()
    }

    /// Every record whose resource key is `key`, in sorted archive order.
    pub fn holders_of_key(&self, key: ResPathId) -> &[Holder] {
        self.by_key
            .get(&key)
            .map_or(&[], |&span| self.key_holders(span))
    }

    /// The loose file named `name` (any ASCII case, either separator), where the index lists
    /// one.
    pub fn loose_file(&self, name: &str) -> Option<&str> {
        with_normalized_loose(name, |needle| {
            let pos = self
                .loose_by_norm
                .partition_point(|(norm, _)| norm.as_str() < needle);
            self.loose_by_norm
                .get(pos)
                .filter(|(norm, _)| norm.as_str() == needle)
                .and_then(|&(_, idx)| self.loose.get(to_usize(idx)).map(String::as_str))
        })
    }

    /// The record a file of class `type_id` extracted from the archives is: the longest tail
    /// of the file's path (`/` or `\` between folders, without its extension) the index holds
    /// as that class, in the archive whose folder (its name without the extension) the file
    /// lies under, else the first in sorted archive order.
    pub fn find_file(&self, file: &str, type_id: u32) -> Option<&Holder> {
        let mut parts: Vec<&str> = file
            .split(['\\', '/'])
            .filter(|part| !part.is_empty() && *part != "." && *part != "..")
            .collect();
        let last = parts.pop()?;
        let stem = last.rsplit_once('.').map_or(last, |(stem, _)| stem);
        parts.push(stem);
        (0..parts.len()).find_map(|start| {
            let holders = self.holders(&parts.get(start..)?.join("\\"), type_id);
            let folder = parts.get(..start)?.join("/").to_ascii_lowercase();
            let under = |holder: &&Holder| {
                let archive = self.archive_of(holder);
                let archive = archive
                    .rsplit_once('.')
                    .map_or(archive, |(stem, _)| stem)
                    .to_ascii_lowercase();
                folder == archive || folder.ends_with(&format!("/{archive}"))
            };
            holders.iter().find(under).or_else(|| holders.first())
        })
    }

    /// The record of `path` and `type_id` the fixed order picks: the one in `own` (an archive
    /// name as [`ArchiveIndex::archives`] has it) where it holds one, else the first in sorted
    /// archive order.
    pub fn resolve(&self, path: &str, type_id: u32, own: Option<&str>) -> Option<&Holder> {
        let holders = self.holders(path, type_id);
        own.and_then(|own| {
            holders
                .iter()
                .find(|holder| same_archive(self.archive_of(holder), own))
        })
        .or_else(|| holders.first())
    }

    fn ciphering(&self, holder: &Holder) -> Ciphering {
        self.archives
            .get(holder.archive)
            .map_or(Ciphering::Plain, |indexed| indexed.ciphering)
    }

    /// The content of `holder`'s entry, its stored bytes read through `source`.
    pub fn read_entry(
        &self,
        holder: &Holder,
        source: &dyn ByteSource,
        cipher: &Cipher,
    ) -> Result<Vec<u8>, EntryError> {
        let name = self
            .archive_source(holder)
            .cloned()
            .unwrap_or_else(|| SourceName::Archive(String::new()));
        let archive = name.path();
        let (offset, len) = holder.info.stored_range();
        let stored = source
            .read_range(&name, offset, len)
            .map_err(|error| EntryError::Io {
                archive: archive.to_owned(),
                error,
            })?;
        entry_content_in_place(&holder.info, stored, self.ciphering(holder), cipher).map_err(
            |error| EntryError::Content {
                archive: archive.to_owned(),
                path: holder.info.path_text(),
                error,
            },
        )
    }

    /// The content of `holder`'s entry as a stream: its stored bytes read through `source` a
    /// chunk at a time as the reader asks, deciphered and inflated as they come. Dropping the
    /// reader reads no more.
    pub fn open_entry<'a>(
        &self,
        holder: &Holder,
        source: &'a dyn ByteSource,
        cipher: &'a Cipher,
    ) -> Result<EntryReader<'a>, EntryError> {
        let name = self
            .archive_source(holder)
            .cloned()
            .unwrap_or_else(|| SourceName::Archive(String::new()));
        let archive = name.path();
        let (offset, len) = holder.info.stored_range();
        let len = u64::try_from(len).unwrap_or(u64::MAX);
        let stored = source
            .stream(&name, offset, len)
            .map_err(|error| EntryError::Io {
                archive: archive.to_owned(),
                error,
            })?;
        Ok(EntryReader::new(
            stored,
            self.ciphering(holder),
            cipher,
            &holder.info,
        ))
    }
}

/// The index finds a path key in the archives (and a loose file of its name), an id key by
/// its resource key, a file key among the loose files, and a record key where its table is.
impl ResourceIndex for ArchiveIndex {
    type Key = ResourceKey;
    type Holder = Held;

    fn build(&self) -> ClientBuild {
        self.build
    }

    fn holders(&self, key: &ResourceKey) -> Vec<Held> {
        match key {
            ResourceKey::Path { type_id, path } => {
                let loose = loose_name(path, &extension_of(*type_id))
                    .and_then(|name| self.loose_file(&name))
                    .map(|name| Held::Loose(name.to_owned()));
                loose
                    .into_iter()
                    .chain(
                        Self::holders(self, path, *type_id)
                            .iter()
                            .map(|holder| Held::Record(*holder)),
                    )
                    .collect()
            }
            ResourceKey::Id(id) => self
                .holders_of_key(*id)
                .iter()
                .map(|holder| Held::Record(*holder))
                .collect(),
            ResourceKey::File(path) => self
                .loose_file(path)
                .map(|name| Held::Loose(name.to_owned()))
                .into_iter()
                .collect(),
            ResourceKey::Record { table, .. } => ResourceIndex::holders(self, table),
        }
    }
}

/// `info.path` up to its first NUL byte.
fn path_slice(info: &ResourceInfo) -> &[u8] {
    let end = info
        .path
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(PATH_SIZE);
    &info.path[..end]
}

/// `info`'s ASCII-lowercased path up to its first NUL byte, in one allocation.
fn lower_path(info: &ResourceInfo) -> String {
    path_slice(info)
        .iter()
        .map(|&byte| char::from(byte.to_ascii_lowercase()))
        .collect()
}

/// `names`' archives, sorted, and their loose files.
fn split(names: &[SourceName]) -> (Vec<SourceName>, Vec<String>) {
    let mut archives = Vec::new();
    let mut loose = Vec::new();
    for name in names {
        match name {
            SourceName::Archive(_) | SourceName::NativeArchive(_) => archives.push(name.clone()),
            SourceName::Loose(path) => loose.push(path.clone()),
        }
    }
    if !archives.is_sorted() {
        archives.sort();
    }
    (archives, loose)
}

/// `each` of every item, in order, the items split among as many threads as the machine runs.
pub(crate) fn parallel<T: Sync, R: Send>(items: &[T], each: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let size = items.len().div_ceil(threads).max(1);
    thread::scope(|scope| {
        let each = &each;
        let workers: Vec<_> = items
            .chunks(size)
            .map(|chunk| scope.spawn(move || chunk.iter().map(each).collect::<Vec<R>>()))
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| {
                worker
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    })
}

/// Whether two archive names name the same archive: without ASCII case, either separator.
pub(crate) fn same_archive(a: &str, b: &str) -> bool {
    a.replace('\\', "/")
        .eq_ignore_ascii_case(&b.replace('\\', "/"))
}

/// The name of the loose file of the resource at `path` (its `\` and `/` separators as
/// folders) with `extension`: `None` for a path that names no file inside a folder (empty, or
/// with `..` or a drive). When `path` already ends with `.extension` (in any ASCII case), the
/// extension is not appended again.
pub fn loose_name(path: &str, extension: &str) -> Option<String> {
    let parts: Vec<&str> = path
        .split(['\\', '/'])
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    if parts.is_empty() || parts.iter().any(|part| *part == ".." || part.contains(':')) {
        return None;
    }
    let joined = parts.join("/");
    let has_ext = !extension.is_empty()
        && joined.rsplit_once('.').is_some_and(|(stem, ext)| {
            !stem.is_empty() && !stem.ends_with('/') && ext.eq_ignore_ascii_case(extension)
        });
    if has_ext {
        Some(joined)
    } else {
        Some(format!("{joined}.{extension}"))
    }
}

/// The table of the archive `name` (under `rom`) and the file's first bytes that hold it: a
/// first read of `FIRST_READ` bytes, and one more of the length the table needs when it is
/// longer.
pub fn read_table(
    source: &dyn ByteSource,
    name: &str,
    cipher: &Cipher,
) -> Result<TableRead, TableError> {
    read_table_source(source, &SourceName::Archive(name.to_owned()), cipher)
}

/// The table of the archive `archive` and the file's first bytes that hold it.
pub(crate) fn read_table_source(
    source: &dyn ByteSource,
    archive: &SourceName,
    cipher: &Cipher,
) -> Result<TableRead, TableError> {
    let mut len = FIRST_READ;
    loop {
        let mut prefix = source.read_range(archive, 0, len)?;
        match ArchiveTable::read(&prefix, cipher) {
            Err(ContainerError::ShortPrefix { needed, have }) if have == len && needed > len => {
                len = needed;
            }
            Ok(table) => {
                prefix.truncate(table.byte_len());
                return Ok(TableRead {
                    table,
                    bytes: prefix,
                });
            }
            Err(error) => return Err(TableError::Container(error)),
        }
    }
}
