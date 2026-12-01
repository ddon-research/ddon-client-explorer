//! A Dragon's Dogma Online client folder.
//!
//! The crate finds the client folder (the one place the CLI and the conformance tests learn
//! where it is), lists its archives, names their entries' classes by DTI id, and checks every
//! archive.

mod archives;
mod dti;
mod dti_table;

pub use archives::{
    ARCHIVE_EXTENSION, ArchiveReport, EscapingPath, Finding, Tally, archive_paths, entry_file,
    entry_path, relative_path, verify_archives,
};
pub use dti::{DtiClass, class_of, extension_of, type_id_of};

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

/// The environment variable that names the client folder, the game's installed files.
/// Conformance tests read it, and report `unavailable` without it.
pub const CLIENT_DIR_VAR: &str = "DDON_CLIENT_DIR";

/// Where the client folder is, or why there is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientFolder {
    /// A directory the variable or argument named.
    Available(PathBuf),
    /// No usable directory was named: whatever needs the files is `unavailable`, never passed.
    Unavailable(Unavailable),
}

/// Why no client folder is available.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unavailable {
    /// [`CLIENT_DIR_VAR`] is unset or empty.
    NotNamed,
    /// The named path is not a directory.
    NotADirectory(PathBuf),
}

impl fmt::Display for Unavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotNamed => write!(f, "{CLIENT_DIR_VAR} is not set"),
            Self::NotADirectory(path) => write!(f, "{} is not a directory", path.display()),
        }
    }
}

impl ClientFolder {
    /// The folder [`CLIENT_DIR_VAR`] names in this process's environment.
    pub fn from_env() -> Self {
        Self::resolve(std::env::var_os(CLIENT_DIR_VAR), Path::is_dir)
    }

    /// The folder `named` names, given how to tell a directory: the environment and the file
    /// system come in from the caller, so the rule is tested without either.
    pub fn resolve(named: Option<OsString>, is_dir: impl Fn(&Path) -> bool) -> Self {
        match named.filter(|value| !value.is_empty()).map(PathBuf::from) {
            None => Self::Unavailable(Unavailable::NotNamed),
            Some(path) if is_dir(&path) => Self::Available(path),
            Some(path) => Self::Unavailable(Unavailable::NotADirectory(path)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ClientFolder, Unavailable};
    use rstest::rstest;
    use std::path::{Path, PathBuf};

    /// The one directory the fake file system holds.
    const CLIENT: &str = "D:/client";

    #[rstest]
    #[case::unset(None, ClientFolder::Unavailable(Unavailable::NotNamed))]
    #[case::empty(Some(""), ClientFolder::Unavailable(Unavailable::NotNamed))]
    #[case::a_directory(Some(CLIENT), ClientFolder::Available(PathBuf::from(CLIENT)))]
    #[case::not_a_directory(
        Some("D:/client/arc.list"),
        ClientFolder::Unavailable(Unavailable::NotADirectory(PathBuf::from(
            "D:/client/arc.list"
        )))
    )]
    fn the_named_directory_is_the_client_folder(
        #[case] named: Option<&str>,
        #[case] expected: ClientFolder,
    ) {
        let is_dir = |path: &Path| path == Path::new(CLIENT);
        assert_eq!(
            ClientFolder::resolve(named.map(Into::into), is_dir),
            expected
        );
    }

    #[rstest]
    #[case::not_named(Unavailable::NotNamed, "DDON_CLIENT_DIR is not set")]
    #[case::not_a_directory(
        Unavailable::NotADirectory(PathBuf::from("D:/x")),
        "D:/x is not a directory"
    )]
    fn the_reason_names_what_to_fix(#[case] reason: Unavailable, #[case] text: &str) {
        assert_eq!(reason.to_string(), text);
    }
}
