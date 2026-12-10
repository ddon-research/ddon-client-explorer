//! A stage's whole dependency tree, through the client's archive index.
//!
//! The stage list (`scr\stage_list`, rStageList) holds the stage by its number and the index of
//! its name in the stage names' messages (`ui\00_message\common\stage_list`, rGUIMessage). The
//! stage info is the rStageInfo entry whose `mStageNo` is the number; its archive is the
//! stage's own, looked in first. The tree walks what the stage info names, and beside it each
//! entry of the archives in the `lot` folder beside the stage's archive: its layouts.

use super::stage::{layouts, object_table, stage_infos};
use super::{ArchiveIndex, ByteSource, Holder};
use crate::Layout;
use crate::core::Resource;
use crate::deps::{Edge, Reading, ResourceKey};
use crate::gui_message::GuiMessage;
use crate::resolve::{ClientArchives, Node, Resolver};
use crate::shader::Effect;
use crate::stage_info::StageInfo;
use crate::stage_list::{Info, StageList};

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
) -> Result<StageTree, String> {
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
) -> Result<StageTree, String> {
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
        .ok_or_else(|| format!("no stage info of stage {number}"))?;
    let own = index.archive_of(info);
    let (layout_refs, objects) = match layouts_mode {
        StageLayouts::Include => {
            let refs = layouts(index, own);
            let table = object_table(&resolver)
                .map_err(|why| format!("the object parameter table: {why}"))?;
            (refs, Some(table))
        }
        StageLayouts::Skip => (Vec::new(), None),
    };
    if let Some(archives) = &mut resolver.archives {
        archives.own = Some(own);
    }
    let reading = Reading {
        layout: Layout::Pc,
        effect,
        objects: objects.as_ref(),
    };
    let root = ResourceKey::of_class(StageInfo::CLASS, &info.info.path_text())
        .ok_or_else(|| format!("{} has no DTI id", StageInfo::CLASS))?;
    let tree = resolver.tree_with(&root, layout_refs, &reading);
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
) -> Result<(), String> {
    archives.own = None;
    let index = archives.index;
    let mut resolver = Resolver {
        native,
        archives: Some(archives),
        ..Resolver::default()
    };
    let objects =
        object_table(&resolver).map_err(|why| format!("the object parameter table: {why}"))?;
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
    matches!(
        StageInfo::read(&bytes, Layout::Pc),
        Ok(StageInfo::V81(info)) if u32::try_from(info.stage_no) == Ok(number)
    )
}

/// The stage's name in the stage names' messages, where the stage list and message file read.
pub(crate) fn stage_name(resolver: &Resolver<'_>, number: u32) -> Option<String> {
    let stage = listed(resolver, number).ok()?;
    name(resolver, stage.message_id)
}

/// The record of stage `number` in the stage list.
fn listed(resolver: &Resolver<'_>, number: u32) -> Result<Info, String> {
    let key = ResourceKey::of_class(StageList::CLASS, STAGE_LIST)
        .ok_or_else(|| format!("{} has no DTI id", StageList::CLASS))?;
    let bytes = resolver
        .lookup(&key)
        .bytes
        .map_err(|why| format!("the stage list: {why}"))?;
    let list = match StageList::read(&bytes, Layout::Pc) {
        Ok(StageList::V34(list)) => list,
        Ok(StageList::Unknown { version, .. }) => {
            return Err(format!(
                "the stage list's version {version} has no layout here"
            ));
        }
        Err(error) => return Err(format!("the stage list: {error}")),
    };
    list.by_stage_no(number)
        .copied()
        .ok_or_else(|| format!("no stage {number} in the stage list"))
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
