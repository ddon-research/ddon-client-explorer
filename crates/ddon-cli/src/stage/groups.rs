//! The stage's layout groups that place their objects at an offset: each group of each
//! rLayoutGroupParamList (`.gpl`) of the stage's own archive whose `mDataCommon` sets
//! `mIsParts`, where `cLayoutSetOm::createUnitOm` adds the group's `mPartsOffset` to each
//! object's position. `stage export` does not add it, so it names each such group, and
//! `stage import` moves no object of a stage that has one.

use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::dti::type_id_of_class;
use ddon_client::layout_group::LayoutGroupParamList;
use ddon_client_fs::{ArchiveIndex, ReadRange};
use std::path::Path;

/// Each group of the `.gpl` files of the archive `own` (relative to `rom`) whose objects take
/// its `mPartsOffset`, as `<path> group <mGroup>`; or why a file does not read.
pub(super) fn parts_offset_groups(
    index: &ArchiveIndex,
    read: &ReadRange<'_>,
    cipher: &Cipher,
    own: &Path,
) -> Vec<String> {
    let Some(type_id) = type_id_of_class(LayoutGroupParamList::CLASS) else {
        return Vec::new();
    };
    let mut named = Vec::new();
    for holder in index.entries() {
        if holder.info.type_id != type_id || index.archive_of(holder) != own {
            continue;
        }
        let path = holder.info.path_text();
        let list = index
            .read_entry(holder, read, cipher)
            .map_err(|error| error.to_string())
            .and_then(|bytes| {
                LayoutGroupParamList::read(&bytes, Layout::Pc).map_err(|error| error.to_string())
            });
        match list {
            Ok(list) => named.extend(
                list.list()
                    .into_iter()
                    .flat_map(|list| &list.groups)
                    .filter(|group| group.is_parts())
                    .map(|group| format!("{path} group {}", group.group())),
            ),
            Err(why) => named.push(format!("{path}: it does not read: {why}")),
        }
    }
    named.sort();
    named
}
