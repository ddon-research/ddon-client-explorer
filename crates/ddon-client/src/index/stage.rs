//! A stage's place in the client's archives: its stage info's entry, the layouts beside its
//! archive, and the object parameter table its layouts' object units are records of.
//!
//! A stage's archive is the one that holds its stage info (rStageInfo); its layouts are every
//! entry of the archives in the `lot` folder beside that archive.

use super::{ArchiveIndex, Holder};
use crate::core::Resource;
use crate::deps::{Edge, Need, OM_PARAM, Reference, ResourceKey};
use crate::dti::type_id_of_class;
use crate::om_param::{OmParamTable, Table};
use crate::resolve::{LookupError, Resolver};
use crate::stage_info::StageInfo;

/// Why the object parameter table (`obj\om\pmparam`) could not be read.
#[derive(Debug, thiserror::Error)]
pub enum ObjectTableError {
    /// `rOmParamTable` had no registered DTI id.
    #[error("{class} has no DTI id")]
    MissingDtiId {
        /// Class name.
        class: &'static str,
    },
    /// Looking up `obj\om\pmparam` failed.
    #[error("{0}")]
    Lookup(#[from] LookupError),
    /// The file's version has no supported layout.
    #[error("{key}: version {version} has no layout here")]
    UnsupportedVersion {
        /// Resource key of the object parameter table.
        key: ResourceKey,
        /// Resource version found.
        version: u16,
    },
    /// Parsing the object parameter table failed.
    #[error("{key}: {source}")]
    Parse {
        /// Resource key of the object parameter table.
        key: ResourceKey,
        /// Underlying schema error.
        #[source]
        source: crate::Error,
    },
}

/// Every stage info entry of the index, by path.
pub fn stage_infos(index: &ArchiveIndex) -> Vec<&Holder> {
    let class = type_id_of_class(StageInfo::CLASS);
    index
        .entries()
        .filter(|holder| Some(holder.info.type_id) == class)
        .collect()
}

/// Each entry of the archives in the `lot` folder beside the stage's archive `own` (a name
/// under `rom`), as a layout file the stage loads.
pub fn layouts(index: &ArchiveIndex, own: &str) -> Vec<Reference> {
    let parent = folder_of(own);
    let folder = if parent.is_empty() {
        "lot".to_owned()
    } else {
        format!("{parent}/lot")
    };
    let archives: Vec<usize> = index
        .archives()
        .iter()
        .enumerate()
        .filter(|(_, archive)| folder_of(archive) == folder)
        .map(|(place, _)| place)
        .collect();
    index
        .entries()
        .filter(|holder| archives.contains(&holder.archive))
        .map(|holder| Reference {
            edge: Edge::LayoutFile {
                archive: index.archive_of(holder).to_owned(),
            },
            key: ResourceKey::Path {
                type_id: holder.info.type_id,
                path: holder.info.path_text(),
            },
            need: Need::Required,
        })
        .collect()
}

/// The folder an archive's name lies in: its name up to the last `/` or `\`, in ASCII lower
/// case, empty for none.
fn folder_of(name: &str) -> String {
    let normalized = name.replace('\\', "/");
    normalized
        .rsplit_once('/')
        .map_or_else(String::new, |(folder, _)| folder.to_ascii_lowercase())
}

/// The object parameter table as `resolver` finds it, read in its archives' build, or why it
/// does not read.
pub fn object_table(resolver: &Resolver<'_>) -> Result<Table, ObjectTableError> {
    let key = ResourceKey::of_class(OmParamTable::CLASS, OM_PARAM).ok_or(
        ObjectTableError::MissingDtiId {
            class: OmParamTable::CLASS,
        },
    )?;
    let bytes = resolver.lookup(&key).bytes?;
    let layout = resolver
        .archives
        .as_ref()
        .map_or(crate::Layout::Pc, |archives| {
            archives.index.client_build().layout()
        });
    match OmParamTable::read(&bytes, layout) {
        Ok(OmParamTable::V56(table)) => Ok(table),
        Ok(OmParamTable::V54(_)) => Err(ObjectTableError::UnsupportedVersion { key, version: 54 }),
        Ok(OmParamTable::Unknown { version, .. }) => {
            Err(ObjectTableError::UnsupportedVersion { key, version })
        }
        Err(source) => Err(ObjectTableError::Parse { key, source }),
    }
}
