//! A Dragon's Dogma Online client folder.
//!
//! The crate finds the client folder (the one place the CLI and the conformance tests learn
//! where it is: its native folder and the `rom` folder in it), lists its archives, places their
//! entries' files by path and class extension, checks every archive, reads every file and
//! writes it back ([`verify`]), indexes their tables
//! by entry path and class and by resource key, caches the tables under the archives' sizes and
//! times, lists the entries a resource tree shows, and resolves the resources a file names into
//! a dependency tree; a stage's tree adds the layouts beside its archive.
//!
//! # Example
//!
//! The client folder a name gives, with the test for a directory passed in: here a file
//! system that holds the native folder `nativePC` and its `rom` folder. Naming either folder
//! gives both.
//!
//! ```
//! use ddon_client_fs::{ClientDirs, ClientFolder, Unavailable};
//! use std::path::{Path, PathBuf};
//!
//! let is_dir = |path: &Path| path == Path::new("nativePC") || path == Path::new("nativePC/rom");
//! let dirs = ClientFolder::Available(ClientDirs {
//!     native: PathBuf::from("nativePC"),
//!     rom: PathBuf::from("nativePC/rom"),
//! });
//! assert_eq!(ClientFolder::resolve(Some("nativePC".into()), is_dir), dirs);
//! assert_eq!(ClientFolder::resolve(Some("nativePC/rom".into()), is_dir), dirs);
//! assert_eq!(
//!     ClientFolder::resolve(None, is_dir),
//!     ClientFolder::Unavailable(Unavailable::NotNamed)
//! );
//! ```

mod archives;
pub mod fxc;
mod source;
pub mod verify;
mod version;
mod walk;

pub use archives::{
    ARCHIVE_EXTENSION, ArchiveReport, EscapingPath, Finding, Tally, archive_paths, entry_file,
    entry_path, relative_path, verify_archives,
};
pub use ddon_client::deps::EFFECT_FILE;
pub use ddon_client::index::{
    ArchiveIndex, CacheError, CachedBuild, EntryError, Holder, KeyCollision, Rescan, Stamp,
    TableCache, TreeEntries, Unindexed, layouts, object_table, stage_infos,
};
pub use ddon_client::resolve::{
    ClientArchives, Completeness, Lookup, Node, Origin, Pinned, Placed, Resolver, Status,
    Strictness,
};
pub use fxc::{FxcError, FxcRunner};
pub use source::{FsSource, read_range, stamps};
pub use version::{BuildError, VERSION_LIST, VersionList};
pub use walk::walk;

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

/// The environment variable that names the client folder, the game's installed files: the
/// native folder (`nativePC`) or the `rom` folder in it. Conformance tests read it, and report
/// `unavailable` without it.
pub const CLIENT_DIR_VAR: &str = "DDON_CLIENT_DIR";

/// The name of the folder in the native folder that holds the archives.
const ROM: &str = "rom";

/// Where the client folder is, or why there is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientFolder {
    /// The folders the variable or argument named.
    Available(ClientDirs),
    /// No usable directory was named: whatever needs the files is `unavailable`, never passed.
    Unavailable(Unavailable),
}

/// A client's two folders: the native folder (`nativePC`, `nativePS4`) and the `rom` folder in
/// it, which holds the archives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientDirs {
    /// The native folder: `rom`, `usershader`, `sound`, `sa` and `movie`.
    pub native: PathBuf,
    /// The `rom` folder: the archives.
    pub rom: PathBuf,
}

impl ClientDirs {
    /// The effect file, `usershader/DDOShaderPackage.mfx` in the native folder.
    pub fn effect_file(&self) -> PathBuf {
        self.native.join(EFFECT_FILE)
    }

    /// The install folder: the native folder's parent, which holds `dlinfo`.
    pub fn install(&self) -> PathBuf {
        self.native
            .parent()
            .map_or_else(PathBuf::new, Path::to_path_buf)
    }
}

/// Why no client folder is available.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unavailable {
    /// [`CLIENT_DIR_VAR`] is unset or empty.
    NotNamed,
    /// The named path is not a directory.
    NotADirectory(PathBuf),
    /// The named directory holds no `rom` folder and is not one itself.
    NoRom {
        /// The `rom` folder the named directory would hold as a native folder.
        child: PathBuf,
        /// The named directory, which is not named `rom`.
        named: PathBuf,
    },
}

impl fmt::Display for Unavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotNamed => write!(f, "{CLIENT_DIR_VAR} is not set"),
            Self::NotADirectory(path) => write!(f, "{} is not a directory", path.display()),
            Self::NoRom { child, named } => write!(
                f,
                "no {ROM} folder: {} is not a directory and {} is not named {ROM}",
                child.display(),
                named.display()
            ),
        }
    }
}

impl ClientFolder {
    /// The folder [`CLIENT_DIR_VAR`] names in this process's environment.
    pub fn from_env() -> Self {
        Self::resolve(std::env::var_os(CLIENT_DIR_VAR), Path::is_dir)
    }

    /// The folders `named` names, given how to tell a directory: the environment and the file
    /// system come in from the caller, so the rule is tested without either.
    ///
    /// A directory with a `rom` folder in it is the native folder; a directory named `rom` is
    /// the `rom` folder, and its parent the native folder.
    pub fn resolve(named: Option<OsString>, is_dir: impl Fn(&Path) -> bool) -> Self {
        let Some(path) = named.filter(|value| !value.is_empty()).map(PathBuf::from) else {
            return Self::Unavailable(Unavailable::NotNamed);
        };
        if !is_dir(&path) {
            return Self::Unavailable(Unavailable::NotADirectory(path));
        }
        let child = path.join(ROM);
        if is_dir(&child) {
            return Self::Available(ClientDirs {
                native: path,
                rom: child,
            });
        }
        if path
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case(ROM))
        {
            let native = path.parent().map_or_else(PathBuf::new, Path::to_path_buf);
            return Self::Available(ClientDirs { native, rom: path });
        }
        Self::Unavailable(Unavailable::NoRom { child, named: path })
    }

    /// The effect file in the client's native folder, or why there is no client folder.
    pub fn effect_file(&self) -> Result<PathBuf, &Unavailable> {
        match self {
            Self::Available(dirs) => Ok(dirs.effect_file()),
            Self::Unavailable(reason) => Err(reason),
        }
    }
}
