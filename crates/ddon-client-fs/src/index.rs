//! The client's archive index: every archive's table, read from a prefix of its file, keyed by
//! each entry's path and class and by its resource key, so an entry is found and read without
//! reading a whole archive.
//!
//! A path is compared without ASCII case, as the client's paths are. A key several archives
//! hold resolves in a fixed order: the archive the caller names first, then the archives in
//! sorted path order.

use ddon_client::container::{
    ArchiveTable, Cipher, Ciphering, ContainerError, ResourceInfo, entry_content,
};
use ddon_client::dti::ResPathId;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

/// How many of a file's first bytes a table read asks for before it knows the table's length.
const FIRST_READ: usize = 0x1_0000;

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
    /// The archive, relative to the folder the index was built over.
    pub archive: PathBuf,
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
        error: ContainerError,
    },
}

/// Reads up to `len` bytes at `offset` of the archive at a path relative to the indexed
/// folder: fewer only where the file ends.
pub type ReadRange<'a> = dyn Fn(&Path, u64, usize) -> io::Result<Vec<u8>> + Sync + 'a;

/// An indexed archive: its path and whether its data is enciphered.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Indexed {
    path: PathBuf,
    ciphering: Ciphering,
}

/// Every resource archive's records, by path and class and by resource key.
#[derive(Debug, Clone, Default)]
pub struct ArchiveIndex {
    archives: Vec<Indexed>,
    by_path: BTreeMap<(String, u32), Vec<Holder>>,
    by_key: BTreeMap<ResPathId, Vec<Holder>>,
    collisions: Vec<KeyCollision>,
    unindexed: Vec<Unindexed>,
    id_lists: usize,
}

impl ArchiveIndex {
    /// The index of `archives` (relative to a folder, in any order), each table read through
    /// `read` from a prefix of its file, one archive per thread. ARCS files hold no entries and
    /// are counted; an archive whose table does not read is listed in
    /// [`ArchiveIndex::unindexed`].
    pub fn build(archives: &[PathBuf], read: &ReadRange<'_>, cipher: &Cipher) -> Self {
        let mut sorted = archives.to_vec();
        sorted.sort();
        let tables: Vec<Result<ArchiveTable, String>> = sorted
            .par_iter()
            .map(|archive| table(archive, read, cipher).map(|(table, _)| table))
            .collect();
        Self::from_tables(sorted, tables)
    }

    /// The index of the archives at `sorted` (sorted paths), each with its table or why it did
    /// not read.
    pub(crate) fn from_tables(
        sorted: Vec<PathBuf>,
        tables: Vec<Result<ArchiveTable, String>>,
    ) -> Self {
        let mut index = Self::default();
        for (path, table) in sorted.into_iter().zip(tables) {
            match table {
                Ok(ArchiveTable::Resources {
                    ciphering, records, ..
                }) => index.add(path, ciphering, records),
                Ok(ArchiveTable::Ids(_)) => index.id_lists += 1,
                Err(why) => index.unindexed.push(Unindexed { archive: path, why }),
            }
        }
        index.collisions = index.find_collisions();
        index
    }

    fn add(&mut self, path: PathBuf, ciphering: Ciphering, records: Vec<ResourceInfo>) {
        let archive = self.archives.len();
        self.archives.push(Indexed { path, ciphering });
        for (record, info) in records.into_iter().enumerate() {
            let holder = Holder {
                archive,
                record,
                info,
            };
            self.by_path
                .entry((info.path_text().to_ascii_lowercase(), info.type_id))
                .or_default()
                .push(holder);
            self.by_key
                .entry(info.resource_key())
                .or_default()
                .push(holder);
        }
    }

    fn find_collisions(&self) -> Vec<KeyCollision> {
        self.by_key
            .iter()
            .filter_map(|(key, holders)| {
                let mut paths: Vec<String> = holders
                    .iter()
                    .map(|holder| holder.info.path_text().to_ascii_lowercase())
                    .collect();
                paths.sort();
                paths.dedup();
                (paths.len() > 1).then_some(KeyCollision { key: *key, paths })
            })
            .collect()
    }

    /// Every indexed record, by path (without ASCII case) and class, then in archive order.
    pub fn entries(&self) -> impl Iterator<Item = &Holder> {
        self.by_path.values().flatten()
    }

    /// The indexed archives' paths, sorted: a [`Holder::archive`] is a place in it.
    pub fn archives(&self) -> Vec<&Path> {
        self.archives
            .iter()
            .map(|archive| archive.path.as_path())
            .collect()
    }

    /// The path of the archive `holder` is in.
    pub fn archive_of(&self, holder: &Holder) -> &Path {
        self.archives
            .get(holder.archive)
            .map_or_else(|| Path::new(""), |archive| archive.path.as_path())
    }

    /// How many records the index holds.
    pub fn records(&self) -> usize {
        self.by_path.values().map(Vec::len).sum()
    }

    /// How many ARCS files the folder holds, which name no entry.
    pub fn id_lists(&self) -> usize {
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

    /// Every record of `path` (without its extension, any ASCII case) and class `type_id`, in
    /// sorted archive order.
    pub fn holders(&self, path: &str, type_id: u32) -> &[Holder] {
        self.by_path
            .get(&(path.to_ascii_lowercase(), type_id))
            .map_or(&[], Vec::as_slice)
    }

    /// Every record of `path` of any class, by class and then in sorted archive order.
    pub fn holders_of_path(&self, path: &str) -> Vec<&Holder> {
        let path = path.to_ascii_lowercase();
        self.by_path
            .range((path.clone(), 0)..=(path, u32::MAX))
            .flat_map(|(_, holders)| holders)
            .collect()
    }

    /// Every record whose resource key is `key`, in sorted archive order.
    pub fn holders_of_key(&self, key: ResPathId) -> &[Holder] {
        self.by_key.get(&key).map_or(&[], Vec::as_slice)
    }

    /// The record a file of class `type_id` extracted from the archives is: the longest tail
    /// of the file's path (without its extension) the index holds as that class, in the
    /// archive whose folder (its path without the extension) the file lies under, else the
    /// first in sorted archive order.
    pub fn find_file(&self, file: &Path, type_id: u32) -> Option<&Holder> {
        let parts: Vec<String> = file
            .with_extension("")
            .components()
            .filter_map(|component| match component {
                std::path::Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect();
        (0..parts.len()).find_map(|start| {
            let holders = self.holders(&parts.get(start..)?.join("\\"), type_id);
            let folder = parts.get(..start)?.join("/").to_ascii_lowercase();
            let under = |holder: &&Holder| {
                let archive = self
                    .archive_of(holder)
                    .with_extension("")
                    .to_string_lossy()
                    .replace('\\', "/")
                    .to_ascii_lowercase();
                folder == archive || folder.ends_with(&format!("/{archive}"))
            };
            holders.iter().find(under).or_else(|| holders.first())
        })
    }

    /// The record of `path` and `type_id` the fixed order picks: the one in `own` (an archive
    /// path as [`ArchiveIndex::archives`] has it) where it holds one, else the first in sorted
    /// archive order.
    pub fn resolve(&self, path: &str, type_id: u32, own: Option<&Path>) -> Option<&Holder> {
        let holders = self.holders(path, type_id);
        own.and_then(|own| {
            holders
                .iter()
                .find(|holder| same_path(self.archive_of(holder), own))
        })
        .or_else(|| holders.first())
    }

    /// The content of `holder`'s entry, its stored bytes read through `read`.
    pub fn read_entry(
        &self,
        holder: &Holder,
        read: &ReadRange<'_>,
        cipher: &Cipher,
    ) -> Result<Vec<u8>, EntryError> {
        let archive = self.archive_of(holder);
        let shown = archive.display().to_string();
        let ciphering = self
            .archives
            .get(holder.archive)
            .map_or(Ciphering::Plain, |indexed| indexed.ciphering);
        let (offset, len) = holder.info.stored_range();
        let stored = read(archive, offset, len).map_err(|error| EntryError::Io {
            archive: shown.clone(),
            error,
        })?;
        entry_content(&holder.info, &stored, ciphering, cipher).map_err(|error| {
            EntryError::Content {
                archive: shown,
                path: holder.info.path_text(),
                error,
            }
        })
    }
}

/// Whether two archive paths name the same file, compared without ASCII case and with either
/// separator.
fn same_path(a: &Path, b: &Path) -> bool {
    let text = |path: &Path| path.to_string_lossy().replace('\\', "/");
    text(a).eq_ignore_ascii_case(&text(b))
}

/// The table of `archive` and the file's first bytes that hold it: a first read of
/// [`FIRST_READ`] bytes, and one more of the length the table needs when it is longer.
pub(crate) fn table(
    archive: &Path,
    read: &ReadRange<'_>,
    cipher: &Cipher,
) -> Result<(ArchiveTable, Vec<u8>), String> {
    let mut len = FIRST_READ;
    loop {
        let mut prefix = read(archive, 0, len).map_err(|error| error.to_string())?;
        match ArchiveTable::read(&prefix, cipher) {
            Err(ContainerError::ShortPrefix { needed, have }) if have == len && needed > len => {
                len = needed;
            }
            Ok(table) => {
                prefix.truncate(table.byte_len());
                return Ok((table, prefix));
            }
            Err(error) => return Err(error.to_string()),
        }
    }
}

/// Reads up to `len` bytes at `offset` of the file at `path`: fewer only where the file ends.
pub fn read_range(path: &Path, offset: u64, len: usize) -> io::Result<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path)?;
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = Vec::with_capacity(len);
    file.take(u64::try_from(len).unwrap_or(u64::MAX))
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}
