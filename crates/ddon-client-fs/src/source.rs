//! The client's files on disk as a byte source: its archives under the `rom` folder and the
//! loose files of its native folder, each read by its name, a range or a stream at a time.

use crate::ClientDirs;
use crate::archives::archive_paths;
use ddon_client::index::{ByteSource, LOOSE_EXTENSIONS, SourceName, Stamp};
use rayon::prelude::*;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Files on disk read by name: archives under a `rom` folder, and loose files under a folder
/// (the native folder of a client), or by their paths as given where the source has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FsSource {
    rom: Option<PathBuf>,
    folder: Option<PathBuf>,
}

impl FsSource {
    /// A client's files: its archives under its `rom` folder and its loose files under its
    /// native folder.
    pub fn client(dirs: &ClientDirs) -> Self {
        Self {
            rom: Some(dirs.rom.clone()),
            folder: Some(dirs.native.clone()),
        }
    }

    /// The archives under `rom`, and no loose file.
    pub fn archives(rom: impl Into<PathBuf>) -> Self {
        Self {
            rom: Some(rom.into()),
            folder: None,
        }
    }

    /// The loose files under `folder`, and no archive.
    pub fn folder(folder: impl Into<PathBuf>) -> Self {
        Self {
            rom: None,
            folder: Some(folder.into()),
        }
    }

    /// Loose files by their paths as given, and no archive.
    pub const fn files() -> Self {
        Self {
            rom: None,
            folder: None,
        }
    }

    /// The file on disk `name` is, where the source has a folder for its kind.
    pub fn path(&self, name: &SourceName) -> Option<PathBuf> {
        match name {
            SourceName::Archive(path) => self.rom.as_deref().map(|rom| under(rom, path)),
            SourceName::Loose(path) => Some(
                self.folder
                    .as_deref()
                    .map_or_else(|| PathBuf::from(path), |folder| under(folder, path)),
            ),
        }
    }

    fn file(&self, name: &SourceName) -> io::Result<PathBuf> {
        self.path(name)
            .ok_or_else(|| no_folder(name))
    }

    /// Every loose file of an indexed extension under the source's folder, but in its `rom`
    /// folder, sorted.
    fn loose(&self) -> io::Result<Vec<SourceName>> {
        let Some(folder) = &self.folder else {
            return Ok(Vec::new());
        };
        let rom = self.rom.as_deref();
        let mut names = Vec::new();
        let walk = walkdir::WalkDir::new(folder)
            .sort_by_file_name()
            .into_iter()
            .filter_entry(|entry| rom.is_none_or(|rom| entry.path() != rom));
        for entry in walk {
            let entry = entry.map_err(io::Error::other)?;
            let loose = entry.file_type().is_file()
                && entry.path().extension().is_some_and(|extension| {
                    LOOSE_EXTENSIONS
                        .iter()
                        .any(|loose| extension.eq_ignore_ascii_case(loose))
                });
            if loose && let Ok(relative) = entry.path().strip_prefix(folder) {
                names.push(SourceName::Loose(slashed(relative)));
            }
        }
        Ok(names)
    }
}

impl ByteSource for FsSource {
    fn read_range(&self, name: &SourceName, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        read_range(&self.file(name)?, offset, len)
    }

    fn stamp(&self, name: &SourceName) -> Option<Stamp> {
        let metadata = std::fs::metadata(self.path(name)?).ok()?;
        metadata.is_file().then(|| stamp_of(&metadata))
    }

    fn names(&self) -> io::Result<Vec<SourceName>> {
        let mut names: Vec<SourceName> = match &self.rom {
            Some(rom) => archive_paths(rom)?
                .iter()
                .map(|path| SourceName::Archive(slashed(path)))
                .collect(),
            None => Vec::new(),
        };
        names.extend(self.loose()?);
        names.sort();
        Ok(names)
    }

    fn stream<'a>(
        &'a self,
        name: &SourceName,
        offset: u64,
        len: u64,
    ) -> io::Result<Box<dyn Read + Send + 'a>> {
        let mut file = File::open(self.file(name)?)?;
        file.seek(SeekFrom::Start(offset))?;
        Ok(Box::new(file.take(len)))
    }

    fn shown(&self, name: &SourceName) -> String {
        self.path(name).map_or_else(
            || name.path().to_owned(),
            |path| path.display().to_string(),
        )
    }
}

/// The stamp of each of `names` that `source` holds as a file, in their order, one file per
/// thread; a file that is gone or does not stat is left out.
pub fn stamps(source: &FsSource, names: &[SourceName]) -> Vec<(SourceName, Stamp)> {
    names
        .par_iter()
        .filter_map(|name| Some((name.clone(), source.stamp(name)?)))
        .collect()
}

/// The stamp of the file whose metadata is `metadata`.
fn stamp_of(metadata: &std::fs::Metadata) -> Stamp {
    Stamp {
        size: metadata.len(),
        modified: metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok()),
    }
}

/// `folder` joined with each `/`-separated part of `name`.
fn under(folder: &Path, name: &str) -> PathBuf {
    let mut path = folder.to_path_buf();
    path.extend(name.split('/').filter(|part| !part.is_empty()));
    path
}

/// `path`'s parts joined by `/`.
pub(crate) fn slashed(path: &Path) -> String {
    path.components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// The error of a name the source has no folder for.
fn no_folder(name: &SourceName) -> io::Error {
    io::Error::new(
        io::ErrorKind::NotFound,
        format!("no folder holds {name} in this source"),
    )
}

/// Reads up to `len` bytes at `offset` of the file at `path`: fewer only where the file ends.
pub fn read_range(path: &Path, offset: u64, len: usize) -> io::Result<Vec<u8>> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = Vec::with_capacity(len);
    file.take(u64::try_from(len).unwrap_or(u64::MAX))
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}
