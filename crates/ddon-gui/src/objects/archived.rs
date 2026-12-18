//! A resource found as the game finds it by name: the archive list file `ala\NN` that holds the
//! tag of the archive's name (`rArchiveListArray`: the file `mTagId & SPLIT_MASK` names, the tag
//! the name's jamcrc), the archive that tag names, and the record of the tag's node whose
//! `mSearchId` is the jamcrc of the resource's `RES_ID_` name.

use crate::content::Records;
use crate::tree::Tree;
use ddon_client::Layout;
use ddon_client::archive_list::{ArchiveListArray, ArchiveListNode, tag_id};
use ddon_client::core::{JAMCRC, Resource};
use ddon_client::deps::ResourceKey;
use ddon_client::dti::ResPathId;
use ddon_client::enemy;
use ddon_client::index::Holder;
use std::collections::BTreeMap;

/// An archive found by its name's tag: the list file that holds the tag, the archive's path,
/// and the tag's nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tagged {
    /// The name the tag is the jamcrc of.
    pub name: String,
    /// The archive list file that holds the tag (`ala\NN`).
    pub list: String,
    /// The archive's path under `rom`, as the tag names it (`\` between folders, no `.arc`).
    pub arc_path: String,
    /// The tag's nodes, one a resource of the archive.
    pub nodes: Vec<ArchiveListNode>,
}

/// The client's archive lists, each read once as it is first asked for.
pub struct ArchiveLists<'r> {
    records: &'r Records,
    /// Each list file read, by its path, or why it did not read; each list's tags by their id.
    read: BTreeMap<String, Result<BTreeMap<u32, Tagged>, String>>,
}

impl<'r> ArchiveLists<'r> {
    /// The archive lists of `records`, none read yet.
    pub const fn new(records: &'r Records) -> Self {
        Self {
            records,
            read: BTreeMap::new(),
        }
    }

    /// The archive list file that holds the tag of `name`.
    pub fn list_path(name: &str) -> String {
        enemy::list_path(tag_id(name))
    }

    /// The archive the tag of `name` names.
    ///
    /// # Errors
    ///
    /// The list file that would hold the tag does not read, or holds no such tag.
    pub fn archive(&mut self, name: &str) -> Result<Tagged, String> {
        let tag = tag_id(name);
        let list = Self::list_path(name);
        let tags = self
            .read
            .entry(list.clone())
            .or_insert_with(|| read_list(self.records, &list))
            .as_ref()
            .map_err(|why| format!("{name}: its archive list {list}: {why}"))?;
        let found = tags
            .get(&tag)
            .ok_or_else(|| format!("{name}: {list} holds no tag 0x{tag:08x}"))?;
        Ok(Tagged {
            name: name.to_owned(),
            ..found.clone()
        })
    }

    /// Whether a list holds the tag of `name`.
    pub fn holds(&mut self, name: &str) -> bool {
        self.archive(name).is_ok()
    }
}

/// The tags of the archive list file `list`, by their id.
fn read_list(records: &Records, list: &str) -> Result<BTreeMap<u32, Tagged>, String> {
    let key = ResourceKey::of_class(ArchiveListArray::CLASS, list)
        .ok_or_else(|| format!("{} has no DTI id", ArchiveListArray::CLASS))?;
    let bytes = records
        .resolver()
        .lookup(&key)
        .bytes
        .map_err(|e| e.to_string())?;
    let read = ArchiveListArray::read(&bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let found = read
        .list()
        .ok_or_else(|| "a version with no layout here".to_owned())?;
    Ok(found
        .tags
        .iter()
        .filter_map(|tag| {
            let arc_path = found.arc_path(tag)?;
            Some((
                tag.tag_id,
                Tagged {
                    name: String::new(),
                    list: list.to_owned(),
                    arc_path: String::from_utf8_lossy(arc_path.as_bytes()).into_owned(),
                    nodes: found.nodes(tag).to_vec(),
                },
            ))
        })
        .collect())
}

/// A resource of a tagged archive: its node's record, and the tree's record that shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    /// The record.
    pub holder: Holder,
    /// Its place in [`Tree::entries`], where the tree shows it.
    pub entry: Option<usize>,
}

impl Tagged {
    /// The node whose `mSearchId` is the jamcrc of `res_id`.
    pub fn node(&self, res_id: &str) -> Option<ArchiveListNode> {
        let search = JAMCRC.checksum(res_id.as_bytes());
        self.nodes
            .iter()
            .find(|node| node.search_id == search)
            .copied()
    }

    /// The record of `node` in the tag's archive.
    pub fn holder(&self, records: &Records, node: ArchiveListNode) -> Option<Holder> {
        records
            .index
            .holders_of_key(ResPathId(node.res_id))
            .iter()
            .find(|holder| same_archive(records.index.archive_of(holder), &self.arc_path))
            .copied()
    }

    /// The resource `res_id` names in the tag's archive.
    ///
    /// # Errors
    ///
    /// The tag has no node of that name, or its archive no record of the node's resource.
    pub fn resource(&self, records: &Records, tree: &Tree, res_id: &str) -> Result<Found, String> {
        let node = self
            .node(res_id)
            .ok_or_else(|| format!("{}: the tag names no {res_id}", self.name))?;
        let holder = self.holder(records, node).ok_or_else(|| {
            format!(
                "{}: {res_id} (0x{:016x}) is not in {}",
                self.name, node.res_id, self.arc_path
            )
        })?;
        Ok(Found {
            holder,
            entry: tree.record(records.index.archive_of(&holder), holder.record),
        })
    }
}

/// Whether the archive `archive` (its path under `rom`, with or without `.arc`) is the one
/// `arc_path` names (`\` or `/` between folders, with or without `.arc`), in any ASCII case.
pub fn same_archive(archive: &str, arc_path: &str) -> bool {
    strip_suffix_ignore_ascii_case(archive, ".arc")
        .replace('\\', "/")
        .eq_ignore_ascii_case(&strip_suffix_ignore_ascii_case(arc_path, ".arc").replace('\\', "/"))
}

pub(crate) fn strip_prefix_ignore_ascii_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    text.as_bytes()
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
        .then(|| &text[prefix.len()..])
}

pub(crate) fn strip_suffix_ignore_ascii_case<'a>(text: &'a str, suffix: &str) -> &'a str {
    let tail = text.len().saturating_sub(suffix.len());
    if text
        .as_bytes()
        .get(tail..)
        .is_some_and(|end| end.eq_ignore_ascii_case(suffix.as_bytes()))
    {
        &text[..tail]
    } else {
        text
    }
}
