//! The client's files on disk as a byte source: its archives under the `rom` folder and the
//! loose files of its native folder, each read by its name, a range or a stream at a time.

use crate::ClientDirs;
use crate::archives::{ARCHIVE_EXTENSION, archive_paths};
use ddon_client::index::{ByteSource, SourceName, Stamp, is_loose_extension};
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

    /// The file on disk `name` is, where the source has a folder for its kind, matching ASCII
    /// case-insensitively on case-sensitive file systems.
    pub fn path(&self, name: &SourceName) -> Option<PathBuf> {
        match name {
            SourceName::Archive(path) => self.rom.as_deref().map(|rom| resolve_under(rom, path)),
            SourceName::NativeArchive(path) => self
                .folder
                .as_deref()
                .map(|folder| resolve_under(folder, path)),
            SourceName::Loose(path) => Some(
                self.folder
                    .as_deref()
                    .map_or_else(|| PathBuf::from(path), |folder| resolve_under(folder, path)),
            ),
        }
    }

    fn file(&self, name: &SourceName) -> io::Result<PathBuf> {
        self.path(name).ok_or_else(|| no_folder(name))
    }

    /// Every archive and loose file of an indexed extension under the source's folder outside
    /// its `rom` folder.
    fn native_entries(&self) -> io::Result<Vec<SourceName>> {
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
            if !entry.file_type().is_file() {
                continue;
            }
            let Some(extension) = entry.path().extension().and_then(std::ffi::OsStr::to_str) else {
                continue;
            };
            let Ok(relative) = entry.path().strip_prefix(folder) else {
                continue;
            };
            if extension.eq_ignore_ascii_case(ARCHIVE_EXTENSION) {
                names.push(SourceName::NativeArchive(slashed(relative)));
            } else if is_loose_extension(extension) {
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
        names.extend(self.native_entries()?);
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
        self.path(name)
            .map_or_else(|| name.path().to_owned(), |path| path.display().to_string())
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

/// `folder` joined with each `/` or `\`-separated part of `name`, falling back to ASCII
/// case-insensitive directory lookup when the exact path does not exist.
fn resolve_under(folder: &Path, name: &str) -> PathBuf {
    let parts: Vec<&str> = name
        .split(['/', '\\'])
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    let mut direct = folder.to_path_buf();
    direct.extend(&parts);
    if parts.is_empty() || parts.contains(&"..") || direct.exists() {
        return direct;
    }
    let mut current = folder.to_path_buf();
    for part in parts {
        let candidate = current.join(part);
        if candidate.exists() {
            current = candidate;
            continue;
        }
        let Some(found) = find_ci_child(&current, part) else {
            return direct;
        };
        current = found;
    }
    current
}

fn find_ci_child(dir: &Path, target: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut matches: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.eq_ignore_ascii_case(target))
        })
        .map(|entry| entry.path())
        .collect();
    matches.sort();
    matches.into_iter().next()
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
