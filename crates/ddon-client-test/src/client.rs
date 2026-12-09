//! A synthetic client held in memory: resource archives written by the library's archive
//! writer, loose files beside them and the install folder's `dlinfo/versionlist`.

use crate::fixture::archive::{ArchiveEntry, archive_of};
use ddon_client::index::SourceName;
use ddon_client::source::MemorySource;
use ddon_client::{BuildNumber, ClientBuild, Platform};
use std::collections::BTreeMap;

/// A client's archives and loose files, built one at a time and held in memory.
#[derive(Debug, Clone)]
pub struct SyntheticClient {
    build: ClientBuild,
    files: BTreeMap<SourceName, Vec<u8>>,
}

/// One file of a synthetic client's install folder: its path under the install folder, `/`
/// between folders, and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallFile {
    /// The path under the install folder (`nativePC/rom/obj/m01.arc`, `dlinfo/versionlist`).
    pub path: String,
    /// The file's bytes.
    pub bytes: Vec<u8>,
}

impl SyntheticClient {
    /// An empty client of the build `build`.
    pub const fn new(build: ClientBuild) -> Self {
        Self {
            build,
            files: BTreeMap::new(),
        }
    }

    /// An empty client of the Windows build `number`.
    pub const fn pc(number: Option<BuildNumber>) -> Self {
        Self::new(ClientBuild {
            platform: Platform::Pc,
            number,
        })
    }

    /// The client with the resource archive `name` (its path under `rom`, `/` between
    /// folders) of `entries`, written as the client's archives are.
    #[must_use]
    pub fn archive(mut self, name: &str, entries: &[ArchiveEntry<'_>]) -> Self {
        self.files
            .insert(SourceName::Archive(name.to_owned()), archive_of(entries));
        self
    }

    /// The client with the archive `name` (its path under `rom`, `/` between folders) of
    /// `bytes`, written already.
    #[must_use]
    pub fn archive_bytes(mut self, name: &str, bytes: Vec<u8>) -> Self {
        self.files
            .insert(SourceName::Archive(name.to_owned()), bytes);
        self
    }

    /// The client with the loose file `path` (under the native folder, `/` between folders).
    #[must_use]
    pub fn loose(mut self, path: &str, bytes: Vec<u8>) -> Self {
        self.files.insert(SourceName::Loose(path.to_owned()), bytes);
        self
    }

    /// The client's build.
    pub const fn build(&self) -> ClientBuild {
        self.build
    }

    /// The client's archives and loose files as a source in memory.
    pub fn source(&self) -> MemorySource {
        MemorySource::new(self.build, self.files.clone())
    }

    /// The install folder's `dlinfo/versionlist`: the build number's eight digits, `None` for
    /// a build without a number.
    pub fn version_list(&self) -> Option<Vec<u8>> {
        self.build
            .number
            .map(|number| number.to_string().into_bytes())
    }

    /// The native folder's name: `nativePC` or `nativePS4`.
    pub const fn native(&self) -> &'static str {
        match self.build.platform {
            Platform::Pc => "nativePC",
            Platform::Ps4 => "nativePS4",
        }
    }

    /// Every file of the install folder, by its path under it, sorted: the archives under
    /// the native folder's `rom`, the loose files under the native folder and the version
    /// list. Written under a folder, they make a client folder on disk.
    pub fn install_files(&self) -> Vec<InstallFile> {
        let native = self.native();
        let mut files: Vec<InstallFile> = self
            .files
            .iter()
            .map(|(name, bytes)| InstallFile {
                path: match name {
                    SourceName::Archive(path) => format!("{native}/rom/{path}"),
                    SourceName::NativeArchive(path) | SourceName::Loose(path) => {
                        format!("{native}/{path}")
                    }
                },
                bytes: bytes.clone(),
            })
            .collect();
        if let Some(bytes) = self.version_list() {
            files.push(InstallFile {
                path: "dlinfo/versionlist".to_owned(),
                bytes,
            });
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        files
    }
}
