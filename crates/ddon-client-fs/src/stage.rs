//! A stage's place in the client's archives: its stage info's entry, the layouts beside its
//! archive, and the object parameter table its layouts' object units are records of.
//!
//! A stage's archive is the one that holds its stage info (rStageInfo); its layouts are every
//! entry of the archives in the `lot` folder beside that archive.

use crate::index::{ArchiveIndex, Holder};
use crate::resolve::Resolver;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, Need, OM_PARAM, Reference, ResourceKey};
use ddon_client::dti::type_id_of_class;
use ddon_client::om_param::{OmParamTable, Table};
use ddon_client::stage_info::StageInfo;
use std::path::Path;

/// Every stage info entry of the index, by path.
pub fn stage_infos(index: &ArchiveIndex) -> Vec<&Holder> {
    let class = type_id_of_class(StageInfo::CLASS);
    index
        .entries()
        .filter(|holder| Some(holder.info.type_id) == class)
        .collect()
}

/// Each entry of the archives in the `lot` folder beside the stage's archive `own`, as a
/// layout file the stage loads.
pub fn layouts(index: &ArchiveIndex, own: &Path) -> Vec<Reference> {
    let folder = own.parent().map(|parent| parent.join("lot"));
    let archives: Vec<usize> = index
        .archives()
        .iter()
        .enumerate()
        .filter(|(_, archive)| archive.parent() == folder.as_deref())
        .map(|(place, _)| place)
        .collect();
    index
        .entries()
        .filter(|holder| archives.contains(&holder.archive))
        .map(|holder| Reference {
            edge: Edge::LayoutFile {
                archive: index
                    .archive_of(holder)
                    .to_string_lossy()
                    .replace('\\', "/"),
            },
            key: ResourceKey::Path {
                type_id: holder.info.type_id,
                path: holder.info.path_text(),
            },
            need: Need::Required,
        })
        .collect()
}

/// The object parameter table as `resolver` finds it, or why it does not read.
pub fn object_table(resolver: &Resolver<'_>) -> Result<Table, String> {
    let key = ResourceKey::of_class(OmParamTable::CLASS, OM_PARAM)
        .ok_or_else(|| format!("{} has no DTI id", OmParamTable::CLASS))?;
    let bytes = resolver.lookup(&key).bytes?;
    match OmParamTable::read(&bytes, Layout::Pc) {
        Ok(OmParamTable::V56(table)) => Ok(table),
        Ok(OmParamTable::Unknown { version, .. }) => {
            Err(format!("{key}: version {version} has no layout here"))
        }
        Err(error) => Err(format!("{key}: {error}")),
    }
}
