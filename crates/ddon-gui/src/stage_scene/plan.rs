//! Stage dependency-tree planning and on-demand layout archive loading.

use super::{FRAME, Placed, StageFile, StageLayoutsState, StagePlan};
use crate::content::Records;
use crate::objects::{self, Files};
use crate::tree::Tree;
use ddon_client::Layout;
use ddon_client::deps::{ResourceKey, scheduler_unit_draw_modes};
use ddon_client::index::{StageLayouts, StageTree, resolve_stage_layouts, stage_layout_count};
use ddon_client::resolve::Status;
use ddon_client::shader::Effect;
use ddon_export::stage::{self, Layer};
use ddon_render::glam::{Mat4, Vec3};
use std::collections::BTreeMap;

/// The stage `id`'s plan, and the files of its tree.
///
/// # Errors
///
/// The stage's tree does not resolve.
pub fn plan(
    records: &Records,
    tree: &Tree,
    effect: Option<&Effect>,
    id: &str,
) -> Result<(StagePlan, Files), String> {
    let (plan, files, _) = plan_with(records, tree, effect, id, StageLayouts::Include)?;
    Ok((plan, files))
}

/// Plans stage `id` with `layouts_mode`, returning the [`StagePlan`], its resolved [`Files`],
/// and the underlying [`StageTree`] for optional lazy layout resolution.
///
/// # Errors
///
/// The stage's tree does not resolve.
pub fn plan_with(
    records: &Records,
    tree: &Tree,
    effect: Option<&Effect>,
    id: &str,
    layouts_mode: StageLayouts,
) -> Result<(StagePlan, Files, StageTree), String> {
    let mut found = objects::stage_with(records, effect, id, layouts_mode)?;
    let plan = plan_from_tree(records, tree, &mut found, layouts_mode);
    let files = objects::tree_files(tree, &found.tree);
    Ok((plan, files, found))
}

/// Resolves deferred layout archives onto `stage_tree` and updates `plan` while preserving
/// already-built scenery/collision files.
///
/// # Errors
///
/// The object parameter table (`obj\om\pmparam`) does not read or archives are absent.
pub fn load_layouts(
    records: &Records,
    tree: &Tree,
    effect: Option<&Effect>,
    stage_tree: &mut StageTree,
    plan: &mut StagePlan,
) -> Result<Files, String> {
    let resolver = records.resolver();
    let archives = resolver
        .archives
        .ok_or_else(|| "the client has no archives".to_owned())?;
    resolve_stage_layouts(archives, resolver.native, effect, stage_tree)?;
    let mut existing: BTreeMap<(Layer, ResourceKey), StageFile> = plan
        .files
        .drain(..)
        .map(|file| ((file.layer, file.key.clone()), file))
        .collect();
    let mut rebuilt = plan_from_tree(records, tree, stage_tree, StageLayouts::Include);
    for file in &mut rebuilt.files {
        if let Some(prev) = existing.remove(&(file.layer, file.key.clone()))
            && prev.built.is_some()
        {
            *file = prev;
        }
    }
    *plan = rebuilt;
    Ok(objects::tree_files(tree, &stage_tree.tree))
}

fn plan_from_tree(
    records: &Records,
    tree: &Tree,
    found: &mut StageTree,
    layouts_mode: StageLayouts,
) -> StagePlan {
    let resolver = records.resolver_for(Some(&found.own));
    let layouts = |key: &ResourceKey| -> stage::LayoutRead<()> {
        let bytes = resolver.lookup(key).bytes?;
        Ok((stage::records(&bytes)?, ()))
    };
    let draw_modes = |key: &ResourceKey| -> BTreeMap<String, u32> {
        let Ok(bytes) = resolver.lookup(key).bytes else {
            return BTreeMap::new();
        };
        scheduler_unit_draw_modes(&bytes, Layout::Pc).unwrap_or_default()
    };
    let planned = stage::plan_with_draw_modes(&mut found.tree, &layouts, &draw_modes);
    let mut files = Vec::new();
    let mut placed = Vec::new();
    let frame = Mat4::from_scale(Vec3::splat(FRAME));
    for ((layer, key), drawn) in planned.drawn {
        let file = files.len();
        let entry = objects::entry_of(tree, &resolver.locate(&key));
        files.push(StageFile::new(layer, key, entry));
        for instance in drawn.instances {
            let extras = instance.extras.as_ref();
            placed.push(Placed {
                file,
                layer,
                matrix: frame * Mat4::from_cols_array(&instance.matrix),
                name: instance.name,
                layout: extras
                    .and_then(|extras| extras.get("file")?.as_str())
                    .map(str::to_owned),
                record: extras.and_then(|extras| extras.get("id")?.as_i64()),
            });
        }
    }
    let layouts: Vec<String> = planned
        .layouts
        .into_iter()
        .map(|layout| layout.file)
        .collect();
    let layouts_state = match layouts_mode {
        StageLayouts::Include => StageLayoutsState::Loaded,
        StageLayouts::Skip => {
            let available = stage_layout_count(&records.index, &found.own);
            if available == 0 {
                StageLayoutsState::Loaded
            } else {
                StageLayoutsState::Deferred { available }
            }
        }
    };
    StagePlan {
        number: found.number,
        own: found.own.clone(),
        files,
        placed,
        layouts,
        layouts_state,
        lines: lines(&found.tree),
        completeness: found.tree.completeness().to_string(),
    }
}

/// A line per node of `tree` missing or not applied: its path of edges, and why.
fn lines(tree: &ddon_client::resolve::Node) -> Vec<String> {
    let mut lines = Vec::new();
    for placed in tree.walk() {
        let node = placed.node;
        match node.status() {
            Status::Resolved => {}
            Status::NotApplied => {
                for what in &node.not_applied {
                    lines.push(format!("not applied: {}: {what}", placed.path));
                }
            }
            Status::RunTimeOnly | Status::Absent | Status::Unreadable => {
                let why = node.why().unwrap_or_default();
                lines.push(format!("missing: {} {}: {why}", placed.path, node.key));
            }
        }
    }
    lines
}
