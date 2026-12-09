//! The client's files on disk as a byte source: its archives under the `rom` folder and the
//! loose files of its native folder, each read by its name, a range or a stream at a time.

use crate::ClientDirs;
use crate::archives::ARCHIVE_EXTENSION;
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

    fn direct_path(&self, name: &SourceName) -> Option<(PathBuf, Option<&Path>, bool)> {
        match name {
            SourceName::Archive(path) => self
                .rom
                .as_deref()
                .map(|rom| (direct_under(rom, path), Some(rom), has_dotdot(path))),
            SourceName::NativeArchive(path) => self
                .folder
                .as_deref()
                .map(|folder| (direct_under(folder, path), Some(folder), has_dotdot(path))),
            SourceName::Loose(path) => match self.folder.as_deref() {
                Some(folder) => Some((direct_under(folder, path), Some(folder), has_dotdot(path))),
                None => Some((PathBuf::from(path), None, true)),
            },
        }
    }

    fn open_file(&self, name: &SourceName) -> io::Result<File> {
        let (direct, base, skip_ci) = self.direct_path(name).ok_or_else(|| no_folder(name))?;
        match File::open(&direct) {
            Ok(file) => Ok(file),
            Err(error) if error.kind() == io::ErrorKind::NotFound && !skip_ci => {
                if let Some(folder) = base
                    && let Some(resolved) = resolve_ci_under(folder, name.path())
                {
                    File::open(resolved)
                } else {
                    Err(error)
                }
            }
            Err(error) => Err(error),
        }
    }

    /// Every archive and loose file of an indexed extension under the source's folder outside
    /// its `rom` folder.
    fn native_entries(&self) -> io::Result<Vec<SourceName>> {
        let Some(folder) = &self.folder else {
            return Ok(Vec::new());
        };
        let rom = self.rom.as_deref();
        let mut names = Vec::new();
        collect_slashed(folder, "", rom, &mut names, &|rel, ext| {
            if ext.eq_ignore_ascii_case(ARCHIVE_EXTENSION) {
                Some(SourceName::NativeArchive(rel))
            } else if is_loose_extension(ext) {
                Some(SourceName::Loose(rel))
            } else {
                None
            }
        })?;
        Ok(names)
    }

    fn rom_archives(&self) -> io::Result<Vec<SourceName>> {
        let Some(rom) = &self.rom else {
            return Ok(Vec::new());
        };
        let mut names = Vec::new();
        collect_slashed(rom, "", None, &mut names, &|rel, ext| {
            ext.eq_ignore_ascii_case(ARCHIVE_EXTENSION)
                .then_some(SourceName::Archive(rel))
        })?;
        Ok(names)
    }
}

fn collect_slashed<F>(
    dir: &Path,
    rel: &str,
    skip: Option<&Path>,
    out: &mut Vec<SourceName>,
    classify: &F,
) -> io::Result<()>
where
    F: Fn(String, &str) -> Option<SourceName> + Sync,
{
    let mut subdirs = Vec::new();
    let entries = std::fs::read_dir(dir)
        .map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", dir.display())))?;
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if skip.is_some_and(|s| path == s) {
            continue;
        }
        let file_type = entry.file_type()?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        let child_rel = if rel.is_empty() {
            name_str.into_owned()
        } else {
            format!("{rel}/{name_str}")
        };
        if file_type.is_dir() {
            subdirs.push((path, child_rel));
        } else if file_type.is_file()
            && let Some(ext) = Path::new(&name)
                .extension()
                .and_then(std::ffi::OsStr::to_str)
            && let Some(item) = classify(child_rel, ext)
        {
            out.push(item);
        }
    }
    if !subdirs.is_empty() {
        let nested: io::Result<Vec<Vec<SourceName>>> = subdirs
            .par_iter()
            .map(|(sub_dir, sub_rel)| {
                let mut local = Vec::new();
                collect_slashed(sub_dir, sub_rel, skip, &mut local, classify)?;
                Ok(local)
            })
            .collect();
        for chunk in nested? {
            out.extend(chunk);
        }
    }
    Ok(())
}

impl ByteSource for FsSource {
    fn read_range(&self, name: &SourceName, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        read_from_file(self.open_file(name)?, offset, len)
    }

    fn stamp(&self, name: &SourceName) -> Option<Stamp> {
        let (direct, base, skip_ci) = self.direct_path(name)?;
        let metadata = match std::fs::metadata(&direct) {
            Ok(meta) => meta,
            Err(_) if !skip_ci => {
                let resolved = resolve_ci_under(base?, name.path())?;
                std::fs::metadata(resolved).ok()?
            }
            Err(_) => return None,
        };
        metadata.is_file().then(|| stamp_of(&metadata))
    }

    fn stamps(&self, names: &[SourceName]) -> Vec<(SourceName, Stamp)> {
        stamps(self, names)
    }

    fn names(&self) -> io::Result<Vec<SourceName>> {
        let (rom, native) = rayon::join(|| self.rom_archives(), || self.native_entries());
        let mut names = rom?;
        names.extend(native?);
        names.sort_unstable();
        Ok(names)
    }

    fn stream<'a>(
        &'a self,
        name: &SourceName,
        offset: u64,
        len: u64,
    ) -> io::Result<Box<dyn Read + Send + 'a>> {
        let mut file = self.open_file(name)?;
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

fn direct_under(folder: &Path, name: &str) -> PathBuf {
    let mut direct = folder.to_path_buf();
    for part in name
        .split(['/', '\\'])
        .filter(|part| !part.is_empty() && *part != ".")
    {
        direct.push(part);
    }
    direct
}

fn has_dotdot(name: &str) -> bool {
    name.split(['/', '\\']).any(|part| part == "..")
}

/// `folder` joined with each `/` or `\`-separated part of `name`, falling back to ASCII
/// case-insensitive directory lookup when the exact path does not exist.
fn resolve_under(folder: &Path, name: &str) -> PathBuf {
    let direct = direct_under(folder, name);
    if has_dotdot(name) || direct.exists() {
        return direct;
    }
    resolve_ci_under(folder, name).unwrap_or(direct)
}

fn resolve_ci_under(folder: &Path, name: &str) -> Option<PathBuf> {
    let mut current = folder.to_path_buf();
    let mut empty = true;
    for part in name
        .split(['/', '\\'])
        .filter(|part| !part.is_empty() && *part != ".")
    {
        empty = false;
        let candidate = current.join(part);
        if candidate.exists() {
            current = candidate;
            continue;
        }
        current = find_ci_child(&current, part)?;
    }
    (!empty).then_some(current)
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

/// The error of a name the source has no folder for.
fn no_folder(name: &SourceName) -> io::Error {
    io::Error::new(
        io::ErrorKind::NotFound,
        format!("no folder holds {name} in this source"),
    )
}

/// Reads up to `len` bytes at `offset` of the file at `path`: fewer only where the file ends.
pub fn read_range(path: &Path, offset: u64, len: usize) -> io::Result<Vec<u8>> {
    read_from_file(File::open(path)?, offset, len)
}

fn read_from_file(mut file: File, offset: u64, len: usize) -> io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = Vec::with_capacity(len);
    file.take(u64::try_from(len).unwrap_or(u64::MAX))
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}
