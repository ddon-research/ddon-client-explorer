//! A client's files held in memory: an archive dropped in whole, or a set of loose files, read
//! by name as a source on disk is, with nothing written anywhere.

use crate::container::Cipher;
use crate::index::{ArchiveIndex, ByteSource, ClientBuild, SourceName, Stamp};
use std::collections::BTreeMap;
use std::io;

/// Archives and loose files held in memory, by name, of one client build.
#[derive(Debug, Clone)]
pub struct MemorySource {
    build: ClientBuild,
    files: BTreeMap<SourceName, Vec<u8>>,
    by_lower: BTreeMap<SourceName, SourceName>,
}

impl MemorySource {
    /// The source of `files` (each an archive by its name under `rom`, a native archive under
    /// the native folder, or a loose file by its path), of the client build `build`; a name
    /// given twice (including differing only in ASCII case or separator) keeps its last bytes.
    pub fn new(build: ClientBuild, files: impl IntoIterator<Item = (SourceName, Vec<u8>)>) -> Self {
        let mut source = Self {
            build,
            files: BTreeMap::new(),
            by_lower: BTreeMap::new(),
        };
        for (name, bytes) in files {
            source.insert(name, bytes);
        }
        source
    }

    /// The client build the files are of.
    pub const fn client_build(&self) -> ClientBuild {
        self.build
    }

    /// Adds the file `name`, or replaces its bytes.
    pub fn insert(&mut self, name: SourceName, bytes: Vec<u8>) {
        let key = normalized(&name);
        if let Some(previous) = self.by_lower.insert(key, name.clone())
            && previous != name
        {
            self.files.remove(&previous);
        }
        self.files.insert(name, bytes);
    }

    /// The index of every archive and loose file the source holds, of its build.
    pub fn index(&self, cipher: &Cipher) -> ArchiveIndex {
        let names: Vec<SourceName> = self.files.keys().cloned().collect();
        ArchiveIndex::build(self, &names, cipher, self.build)
    }

    fn lookup(&self, name: &SourceName) -> Option<(&SourceName, &[u8])> {
        if let Some((stored, bytes)) = self.files.get_key_value(name) {
            return Some((stored, bytes.as_slice()));
        }
        let stored = self.by_lower.get(&normalized(name))?;
        self.files
            .get_key_value(stored)
            .map(|(stored, bytes)| (stored, bytes.as_slice()))
    }

    fn file(&self, name: &SourceName) -> io::Result<&[u8]> {
        self.lookup(name)
            .map(|(_, bytes)| bytes)
            .ok_or_else(|| ddon_client_api::not_found(name))
    }
}

fn normalized(name: &SourceName) -> SourceName {
    let path = name.path().replace('\\', "/").to_ascii_lowercase();
    match name {
        SourceName::Archive(_) => SourceName::Archive(path),
        SourceName::NativeArchive(_) => SourceName::NativeArchive(path),
        SourceName::Loose(_) => SourceName::Loose(path),
    }
}

impl ByteSource for MemorySource {
    fn read_range(&self, name: &SourceName, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        let file = self.file(name)?;
        let start = usize::try_from(offset).map_or(file.len(), |offset| offset.min(file.len()));
        let end = start.saturating_add(len).min(file.len());
        Ok(file.get(start..end).unwrap_or_default().to_vec())
    }

    fn stamp(&self, name: &SourceName) -> Option<Stamp> {
        let (_, file) = self.lookup(name)?;
        Some(Stamp {
            size: u64::try_from(file.len()).ok()?,
            modified: None,
        })
    }

    fn names(&self) -> io::Result<Vec<SourceName>> {
        Ok(self.files.keys().cloned().collect())
    }

    fn shown(&self, name: &SourceName) -> String {
        self.lookup(name).map_or_else(
            || name.path().to_owned(),
            |(stored, _)| stored.path().to_owned(),
        )
    }
}
