//! A stage's whole dependency tree, through the client's archive index.
//!
//! The stage list (`scr\stage_list`, rStageList) holds the stage by its number and the index of
//! its name in the stage names' messages (`ui\00_message\common\stage_list`, rGUIMessage). The
//! stage info is the rStageInfo entry whose `mStageNo` is the number; its archive is the
//! stage's own, looked in first. The tree walks what the stage info names, and beside it each
//! entry of the archives in the `lot` folder beside the stage's archive: its layouts.

use super::stage::{ObjectTableError, layouts, object_table, stage_infos};
use super::{ArchiveIndex, ByteSource, Holder};
use crate::Layout;
use crate::core::Resource;
use crate::deps::{Edge, Need, Reading, Reference, ResourceKey};
use crate::dti::type_id_of_class;
use crate::gui_message::GuiMessage;
use crate::resolve::{ClientArchives, LookupError, Node, Resolver};
use crate::scheduler::Scheduler;
use crate::shader::Effect;
use crate::stage_info::StageInfo;
use crate::stage_list::{Info, StageList};

/// Why resolving a stage's dependency tree failed.
#[derive(Debug, thiserror::Error)]
pub enum StageTreeError {
    /// A required resource class had no registered DTI id.
    #[error("{class} has no DTI id")]
    MissingDtiId {
        /// Class name.
        class: &'static str,
    },
    /// Looking up the stage list failed.
    #[error("the stage list: {0}")]
    StageListLookup(#[source] LookupError),
    /// The stage list's version has no supported layout.
    #[error("the stage list's version {version} has no layout here")]
    UnsupportedStageListVersion {
        /// Stage list version found.
        version: u32,
    },
    /// Parsing the stage list failed.
    #[error("the stage list: {0}")]
    StageListParse(#[source] crate::Error),
    /// The requested stage number was not present in the stage list.
    #[error("no stage {0} in the stage list")]
    MissingStageInList(u32),
    /// No `rStageInfo` archive entry matched the stage number.
    #[error("no stage info of stage {0}")]
    MissingStageInfo(u32),
    /// Reading the object parameter table failed.
    #[error("the object parameter table: {0}")]
    ObjectTable(#[from] ObjectTableError),
}

/// The stage list's path in the archives.
pub const STAGE_LIST: &str = "scr\\stage_list";
/// The stage names' message file's path in the archives.
pub const STAGE_NAMES: &str = "ui\\00_message\\common\\stage_list";

/// Whether [`stage_tree_with`] resolves a stage's layout archives (`lot`) and object table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StageLayouts {
    /// Resolve every layout archive beside the stage's archive (`lot`) and the object table.
    #[default]
    Include,
    /// Defer layout archives and object table resolution for fast scenery-first loading.
    Skip,
}

/// A stage's dependency tree: its number, its name, its stage info's key, its own archive and
/// the tree.
#[derive(Clone, Debug)]
pub struct StageTree {
    /// The stage's number (`mStageNo`).
    pub number: u32,
    /// Its name in the stage names' messages, where it reads.
    pub name: Option<String>,
    /// Its stage info's key, the tree's root.
    pub root: ResourceKey,
    /// The archive that holds its stage info, as the index names it.
    pub own: String,
    /// What the stage info names, and its layouts.
    pub tree: Node,
}

/// Counts layout entries in the `lot` folder beside `own` using the archive index alone (no I/O).
#[must_use]
pub fn stage_layout_count(index: &ArchiveIndex, own: &str) -> usize {
    layouts(index, own).len()
}

/// The dependency tree of stage `number`, its archives read through `archives` (whose own
/// archive this sets) and loose files through `native`; the textures' slots named where
/// `effect` reads.
///
/// # Errors
///
/// The stage list or the stage's record in it, its stage info or the object parameter table
/// does not read.
pub fn stage_tree(
    archives: ClientArchives<'_>,
    native: Option<&dyn ByteSource>,
    effect: Option<&Effect>,
    number: u32,
) -> Result<StageTree, StageTreeError> {
    stage_tree_with(archives, native, effect, number, StageLayouts::Include)
}

/// The dependency tree of stage `number`, optionally deferring layout archives (`lot`) and
/// object parameter resolution when `layouts_mode` is [`StageLayouts::Skip`].
///
/// # Errors
///
/// The stage list, the stage's record in it, its stage info, or (when `layouts_mode` is
/// [`StageLayouts::Include`]) the object parameter table does not read.
pub fn stage_tree_with(
    mut archives: ClientArchives<'_>,
    native: Option<&dyn ByteSource>,
    effect: Option<&Effect>,
    number: u32,
    layouts_mode: StageLayouts,
) -> Result<StageTree, StageTreeError> {
    archives.own = None;
    let (index, source, cipher) = (archives.index, archives.source, archives.cipher);
    let mut resolver = Resolver {
        native,
        archives: Some(archives),
        ..Resolver::default()
    };
    let stage = listed(&resolver, number)?;
    let name = name(&resolver, stage.message_id);
    let info = stage_infos(index)
        .into_iter()
        .find(|holder| is_stage(holder, index, source, cipher, number))
        .ok_or(StageTreeError::MissingStageInfo(number))?;
    let own = index.archive_of(info);
    let (layout_refs, objects) = match layouts_mode {
        StageLayouts::Include => {
            let refs = layouts(index, own);
            let table = object_table(&resolver)?;
            (refs, Some(table))
        }
        StageLayouts::Skip => (Vec::new(), None),
    };
    let sectors = sibling_sector_archives(index, own);
    let mut more = layout_refs;
    more.extend(sector_scheduler_refs(index, &sectors));
    resolver.loaded = sectors;
    if let Some(archives) = &mut resolver.archives {
        archives.own = Some(own);
    }
    let reading = Reading {
        layout: Layout::Pc,
        effect,
        objects: objects.as_ref(),
    };
    let root = ResourceKey::of_class(StageInfo::CLASS, &info.info.path_text()).ok_or(
        StageTreeError::MissingDtiId {
            class: StageInfo::CLASS,
        },
    )?;
    let tree = resolver.tree_with(&root, more, &reading);
    Ok(StageTree {
        number,
        name,
        root,
        own: own.to_owned(),
        tree,
    })
}

/// Resolves and appends the stage's layout archives (`lot`) onto an existing [`StageTree`] built
/// with [`StageLayouts::Skip`]; idempotent if layouts are already present.
///
/// # Errors
///
/// The object parameter table (`obj\om\pmparam`) does not read.
pub fn resolve_stage_layouts(
    mut archives: ClientArchives<'_>,
    native: Option<&dyn ByteSource>,
    effect: Option<&Effect>,
    tree: &mut StageTree,
) -> Result<(), StageTreeError> {
    archives.own = None;
    let index = archives.index;
    let mut resolver = Resolver {
        native,
        archives: Some(archives),
        ..Resolver::default()
    };
    let objects = object_table(&resolver)?;
    resolver.loaded = sibling_sector_archives(index, &tree.own);
    if let Some(archives) = &mut resolver.archives {
        archives.own = Some(&tree.own);
    }
    let pending: Vec<_> = layouts(index, &tree.own)
        .into_iter()
        .filter(|reference| {
            !tree.tree.children.iter().any(|existing| {
                matches!(existing.edge, Some(Edge::LayoutFile { .. }))
                    && existing.key == reference.key
            })
        })
        .collect();
    if pending.is_empty() {
        return Ok(());
    }
    let reading = Reading {
        layout: Layout::Pc,
        effect,
        objects: Some(&objects),
    };
    resolver.append_children(&mut tree.tree, pending, &reading);
    Ok(())
}

/// Whether `holder` is the stage info of stage `number`.
fn is_stage(
    holder: &Holder,
    index: &super::ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &crate::container::Cipher,
    number: u32,
) -> bool {
    let Ok(bytes) = index.read_entry(holder, source, cipher) else {
        return false;
    };
    match StageInfo::read(&bytes, Layout::Pc) {
        Ok(StageInfo::V81(info)) => u32::try_from(info.stage_no) == Ok(number),
        Ok(StageInfo::V74(info)) => u32::try_from(info.stage_no) == Ok(number),
        _ => false,
    }
}

/// The stage's name in the stage names' messages, where the stage list and message file read.
pub(crate) fn stage_name(resolver: &Resolver<'_>, number: u32) -> Option<String> {
    let stage = listed(resolver, number).ok()?;
    name(resolver, stage.message_id)
}

/// The record of stage `number` in the stage list.
fn listed(resolver: &Resolver<'_>, number: u32) -> Result<Info, StageTreeError> {
    let key = ResourceKey::of_class(StageList::CLASS, STAGE_LIST).ok_or(
        StageTreeError::MissingDtiId {
            class: StageList::CLASS,
        },
    )?;
    let bytes = resolver
        .lookup(&key)
        .bytes
        .map_err(StageTreeError::StageListLookup)?;
    match StageList::read(&bytes, Layout::Pc) {
        Ok(StageList::V34(list)) => list
            .by_stage_no(number)
            .copied()
            .ok_or(StageTreeError::MissingStageInList(number)),
        Ok(StageList::V26(list)) => list
            .by_stage_no(number)
            .map(|info| Info {
                stage_no: info.stage_no,
                stage_type: info.stage_type,
                recommend_level: info.recommend_level,
                message_id: info.message_id,
                version: 0,
            })
            .ok_or(StageTreeError::MissingStageInList(number)),
        Ok(StageList::Unknown { version, .. }) => {
            Err(StageTreeError::UnsupportedStageListVersion { version })
        }
        Err(error) => Err(StageTreeError::StageListParse(error)),
    }
}

/// The stage's name: message `message_id` of the stage names, where it reads.
fn name(resolver: &Resolver<'_>, message_id: u32) -> Option<String> {
    let bytes = resolver
        .lookup(&ResourceKey::of_class(GuiMessage::CLASS, STAGE_NAMES)?)
        .bytes
        .ok()?;
    let GuiMessage::V10302(package) = GuiMessage::read(&bytes, Layout::Pc).ok()? else {
        return None;
    };
    let message = package.messages.get(usize::try_from(message_id).ok()?)?;
    Some(String::from_utf8_lossy(message.as_bytes()).into_owned())
}

/// Discovers sibling sector archives (`<stem>_<digits>.arc`) in the same folder as `own`.
fn sibling_sector_archives(index: &ArchiveIndex, own: &str) -> Vec<String> {
    let split = |archive: &str| -> (String, String) {
        let norm = archive.replace('\\', "/");
        let (folder, file) = norm.rsplit_once('/').unwrap_or(("", &norm));
        let stem = file
            .strip_suffix(".arc")
            .or_else(|| file.strip_suffix(".ARC"))
            .unwrap_or(file);
        (folder.to_ascii_lowercase(), stem.to_owned())
    };
    let (own_folder, own_stem) = split(own);
    let prefix = format!("{}_", own_stem.to_ascii_lowercase());
    let mut found: Vec<(Option<u32>, String)> = index
        .archives()
        .iter()
        .filter_map(|archive| {
            let (folder, stem) = split(archive);
            if folder != own_folder {
                return None;
            }
            let lower_stem = stem.to_ascii_lowercase();
            let suffix = lower_stem.strip_prefix(&prefix)?;
            if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            Some((suffix.parse::<u32>().ok(), (*archive).to_owned()))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, archive)| archive).collect()
}

/// Collects `rScheduler` references from sibling sector archives (`*_m*.sdl` -> `model`,
/// `*_l*.sdl` -> `light`, `*_f*.sdl` -> `filter`).
fn sector_scheduler_refs(index: &ArchiveIndex, sectors: &[String]) -> Vec<Reference> {
    let Some(scheduler_type) = type_id_of_class(Scheduler::CLASS) else {
        return Vec::new();
    };
    let sector_indices: Vec<usize> = index
        .archives()
        .iter()
        .enumerate()
        .filter(|(_, name)| sectors.iter().any(|sector| sector == *name))
        .map(|(idx, _)| idx)
        .collect();
    if sector_indices.is_empty() {
        return Vec::new();
    }
    let role_of = |path: &str| -> &'static str {
        let stem = path.rsplit(['\\', '/']).next().unwrap_or(path);
        if let Some((_, tag)) = stem.rsplit_once('_') {
            let bytes = tag.as_bytes();
            if bytes.first().is_some_and(|b| matches!(b, b'l' | b'L'))
                && bytes[1..].iter().all(u8::is_ascii_digit)
            {
                return "light";
            }
            if bytes.first().is_some_and(|b| matches!(b, b'f' | b'F'))
                && bytes[1..].iter().all(u8::is_ascii_digit)
            {
                return "filter";
            }
        }
        "model"
    };
    index
        .entries()
        .filter(|holder| {
            holder.info.type_id == scheduler_type && sector_indices.contains(&holder.archive)
        })
        .map(|holder| {
            let path = holder.info.path_text();
            let role = role_of(&path).to_owned();
            Reference {
                edge: Edge::Scheduler { role },
                key: ResourceKey::Path {
                    type_id: holder.info.type_id,
                    path,
                },
                need: Need::Required,
            }
        })
        .collect()
}
