//! The client build a client folder holds: its platform from its native folder's name, and
//! its build number from the install folder's `dlinfo/versionlist`.

use crate::{ClientDirs, ClientFolder};
use ddon_client::{BuildNumber, ClientBuild, Platform};
use std::io;
use std::path::Path;

/// The file under the install folder that records the client's build number: eight ASCII
/// digits (`02030004`).
pub const VERSION_LIST: &str = "dlinfo/versionlist";

/// The native folder's name in a PlayStation 4 client.
const NATIVE_PS4: &str = "nativePS4";

/// What a client folder's `dlinfo/versionlist` records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionList {
    /// The build number it holds.
    Recorded(BuildNumber),
    /// The install folder holds no such file.
    Absent,
    /// The file does not read, or holds other than eight digits: why.
    Malformed(String),
}

/// Why a client folder gives no build.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BuildError {
    /// The build given disagrees with the one the folder records.
    #[error(
        "the build given, {given}, disagrees with the client folder's {VERSION_LIST}, {recorded}"
    )]
    Disagrees {
        /// The build given.
        given: BuildNumber,
        /// The build the folder records.
        recorded: BuildNumber,
    },
    /// The folder's `dlinfo/versionlist` is malformed and no build is given.
    #[error("{VERSION_LIST}: {0}")]
    Malformed(String),
}

impl ClientDirs {
    /// What the install folder's `dlinfo/versionlist` records, read through `read`.
    pub fn version_list(&self, read: impl FnOnce(&Path) -> io::Result<Vec<u8>>) -> VersionList {
        let mut file = self.install();
        file.extend(VERSION_LIST.split('/'));
        match read(&file) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(bytes.trim_ascii());
                text.parse().map_or_else(
                    |error| VersionList::Malformed(format!("{error}")),
                    VersionList::Recorded,
                )
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => VersionList::Absent,
            Err(error) => VersionList::Malformed(error.to_string()),
        }
    }

    /// The client's platform: the PlayStation 4 client's where the native folder is named
    /// `nativePS4` (any case), else the Windows client's (`nativePC`).
    pub fn platform(&self) -> Platform {
        let ps4 = self
            .native
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case(NATIVE_PS4));
        if ps4 { Platform::Ps4 } else { Platform::Pc }
    }

    /// The client's build: its platform, and the build number `given` or else the one its
    /// `dlinfo/versionlist` records (read through `read`), none where neither gives one.
    /// Refused where `given` disagrees with the recorded number, and where the file is
    /// malformed and nothing is given.
    pub fn build(
        &self,
        read: impl FnOnce(&Path) -> io::Result<Vec<u8>>,
        given: Option<BuildNumber>,
    ) -> Result<ClientBuild, BuildError> {
        let number = match (self.version_list(read), given) {
            (VersionList::Recorded(recorded), Some(given)) if recorded != given => {
                return Err(BuildError::Disagrees { given, recorded });
            }
            (VersionList::Recorded(recorded), _) => Some(recorded),
            (VersionList::Absent, given) => given,
            (VersionList::Malformed(_), Some(given)) => Some(given),
            (VersionList::Malformed(why), None) => return Err(BuildError::Malformed(why)),
        };
        Ok(ClientBuild {
            platform: self.platform(),
            number,
        })
    }
}

impl ClientFolder {
    /// The build of the client folder, as [`ClientDirs::build`] gives it; `None` where no
    /// folder is available.
    pub fn build(
        &self,
        read: impl FnOnce(&Path) -> io::Result<Vec<u8>>,
        given: Option<BuildNumber>,
    ) -> Result<Option<ClientBuild>, BuildError> {
        match self {
            Self::Available(dirs) => dirs.build(read, given).map(Some),
            Self::Unavailable(_) => Ok(None),
        }
    }
}
