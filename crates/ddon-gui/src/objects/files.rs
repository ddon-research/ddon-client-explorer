//! The files of a game object: a stage's dependency tree, a map's planned files, a quest's and
//! a talk's archives, an enemy's resources by its archive list's tag, an event's archive.

use super::archived::{ArchiveLists, same_archive};
use super::{Kind, Object, TALK_FOLDER};
use crate::content::Records;
use crate::field_map;
use crate::tree::Tree;
use ddon_client::archive_list::ArchiveListArray;
use ddon_client::core::{JAMCRC, Resource};
use ddon_client::deps::ResourceKey;
use ddon_client::dti::ResPathId;
use ddon_client::enemy;
use ddon_client::event_list::EventName;
use ddon_client::index::{StageTree, stage_tree};
use ddon_client::resolve::{Node, Origin};
use ddon_client::shader::Effect;
use std::collections::BTreeSet;

/// One file of an object: what it is to the object, and the tree's record that holds it,
/// `None` where it is missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// What it is: the edge the object reaches it by, and its key.
    pub label: String,
    /// The record's place in [`Tree::entries`]; `None` for a file missing, or one the tree
    /// does not show.
    pub entry: Option<usize>,
}

/// An object's files, and a line that sums them up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Files {
    /// The files, each once.
    pub files: Vec<File>,
    /// How many are found, and how many missing.
    pub summary: String,
}

/// The files of `object`.
///
/// # Errors
///
/// Its kind's files are not resolved yet, or its table does not read; each with its reason.
pub fn files(records: &Records, tree: &Tree, object: &Object) -> Result<Files, String> {
    match object.kind {
        Kind::Stage => {
            let effect = crate::model3d::effect(records).ok();
            let stage = stage(records, effect.as_ref(), &object.id)?;
            Ok(tree_files(tree, &stage.tree))
        }
        Kind::Map => {
            let stages: Vec<u32> = super::stage_maps(records)
                .into_iter()
                .filter(|(_, map)| *map == object.id)
                .map(|(stage, _)| stage)
                .collect();
            Ok(field_map::plan(records, tree, &object.id, &stages)?.files)
        }
        Kind::Quest => {
            let folder = format!("quest/q{}", object.id);
            Ok(archives_files(tree, |archive| {
                archive == format!("{folder}.arc") || archive.starts_with(&format!("{folder}/"))
            }))
        }
        Kind::Dialog => {
            let path = format!("{TALK_FOLDER}{}", object.id);
            let archives: BTreeSet<usize> = tree
                .entries
                .iter()
                .filter(|entry| entry.path == path)
                .filter_map(|entry| entry.archive)
                .collect();
            if archives.is_empty() {
                return Err(format!("{path} is not in the client"));
            }
            Ok(summed(
                tree.entries
                    .iter()
                    .enumerate()
                    .filter(|(_, entry)| entry.archive.is_some_and(|at| archives.contains(&at)))
                    .map(|(at, entry)| File {
                        label: entry.slashed(),
                        entry: Some(at),
                    })
                    .collect(),
            ))
        }
        Kind::Enemy => enemy_files(records, tree, &object.id),
        Kind::Event => {
            let archive = EventName::parse(&object.id)
                .ok_or_else(|| format!("{}: not an event's name", object.id))?
                .archive();
            Ok(archive_files(tree, &archive))
        }
        Kind::Scene | Kind::Gui => {
            let found = tree
                .entries
                .iter()
                .position(|entry| entry.slashed() == object.id);
            Ok(summed(vec![File {
                label: object.id.clone(),
                entry: found,
            }]))
        }
        Kind::Item | Kind::Npc => Err(object.kind.reason().unwrap_or_default().to_owned()),
    }
}

/// The dependency tree of the stage numbered `id`, the textures' slots named where `effect`
/// reads.
///
/// # Errors
///
/// The id is not a number, or the stage's tree does not resolve.
pub fn stage(records: &Records, effect: Option<&Effect>, id: &str) -> Result<StageTree, String> {
    let number: u32 = id
        .parse()
        .map_err(|_| format!("{id}: not a stage's number"))?;
    let resolver = records.resolver();
    let archives = resolver
        .archives
        .ok_or_else(|| "the client has no archives".to_owned())?;
    stage_tree(archives, resolver.native, effect, number)
}

/// Every node of `root` but the root itself, each file once.
pub fn tree_files(tree: &Tree, root: &Node) -> Files {
    let mut files = Vec::new();
    let mut seen = BTreeSet::new();
    let mut visit = vec![root];
    while let Some(node) = visit.pop() {
        visit.extend(node.children.iter().rev());
        let Some(edge) = &node.edge else {
            continue;
        };
        if !seen.insert(node.key.to_string()) {
            continue;
        }
        files.push(File {
            label: format!("{edge} {}", node.key),
            entry: entry_of(tree, &node.origin),
        });
    }
    summed(files)
}

/// The tree's record an origin names.
pub fn entry_of(tree: &Tree, origin: &Origin) -> Option<usize> {
    match origin {
        Origin::OwnArchive {
            archive, record, ..
        }
        | Origin::Indexed {
            archive, record, ..
        } => tree.record(archive, *record),
        Origin::Loose { file } => tree.loose(file),
        _ => None,
    }
}

/// The files of `files`, with the line that counts those found and those missing.
pub(crate) fn summed(files: Vec<File>) -> Files {
    let found = files.iter().filter(|file| file.entry.is_some()).count();
    let summary = format!("{found} files found, {} missing", files.len() - found);
    Files { files, summary }
}

/// Every record of the archive `archive` the tree shows.
fn archive_files(tree: &Tree, archive: &str) -> Files {
    archives_files(tree, |name| name == archive)
}

/// Every record the tree shows of the archives whose name `wanted` keeps.
fn archives_files(tree: &Tree, wanted: impl Fn(&str) -> bool) -> Files {
    let places: BTreeSet<usize> = tree
        .archives
        .iter()
        .enumerate()
        .filter(|(_, name)| wanted(name))
        .map(|(at, _)| at)
        .collect();
    summed(
        tree.entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.archive.is_some_and(|at| places.contains(&at)))
            .map(|(at, entry)| File {
                label: entry.slashed(),
                entry: Some(at),
            })
            .collect(),
    )
}

/// The resources of enemy `id` (`0x` and six hexadecimal digits): those its archive list's tag
/// names in the tag's archive.
fn enemy_files(records: &Records, tree: &Tree, id: &str) -> Result<Files, String> {
    let number = id
        .strip_prefix("0x")
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .ok_or_else(|| format!("{id}: not an enemy's id"))?;
    let name = enemy::archive_name(number);
    let list_path = ArchiveLists::list_path(&name);
    let key = ResourceKey::of_class(ArchiveListArray::CLASS, &list_path)
        .ok_or_else(|| format!("{} has no DTI id", ArchiveListArray::CLASS))?;
    let list_file = File {
        label: format!("archive list {key}"),
        entry: records
            .resolver()
            .lookup(&key)
            .origin
            .as_ref()
            .and_then(|origin| entry_of(tree, origin)),
    };
    let tagged = ArchiveLists::new(records).archive(&name)?;
    let mut files = vec![list_file];
    for resource in tagged.nodes.iter().map(|node| enemy::Resource {
        kind: enemy::RESOURCE_NAMES
            .iter()
            .position(|each| JAMCRC.checksum(each.as_bytes()) == node.search_id),
        node: *node,
    }) {
        let holders = records
            .index
            .holders_of_key(ResPathId(resource.node.res_id));
        let held = holders
            .iter()
            .find(|holder| same_archive(records.index.archive_of(holder), &tagged.arc_path));
        files.push(File {
            label: match held {
                Some(holder) => format!("{} {}", resource.name(), holder.info.path_text()),
                None => format!("{} 0x{:016x}", resource.name(), resource.node.res_id),
            },
            entry: held
                .and_then(|holder| tree.record(records.index.archive_of(holder), holder.record)),
        });
    }
    Ok(summed(files))
}
