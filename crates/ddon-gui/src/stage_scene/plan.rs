//! Stage dependency-tree planning and on-demand layout archive loading.

use super::{FRAME, Placed, StageFile, StageLayoutsState, StagePlan};
use crate::content::Records;
use crate::objects::{self, Files};
use crate::tree::Tree;
use ddon_client::deps::ResourceKey;
use ddon_client::index::{StageLayouts, StageTree, resolve_stage_layouts, stage_layout_count};
use ddon_client::resolve::Origin;
use ddon_client::shader::Effect;
use ddon_export::stage::{self, Layer, PlacementSkipKind, StageLight, StageLightKind, StageSector};
use ddon_render::glam::{Mat4, Vec3};
use ddon_render::plan::SceneLight;
use std::collections::BTreeMap;

/// Additional stage planning metadata returned alongside [`StagePlan`].
#[derive(Debug, Clone, Default)]
pub struct StagePlanMeta {
    /// Sibling sector archives discovered alongside the stage's own archive.
    pub sectors: Vec<StageSector>,
    /// Stage lights extracted from light and effect schedulers (scaled to metres).
    pub lights: Vec<SceneLight>,
    /// Number of skipped auxiliary non-geometry entries (`OmResource`, non-model units, etc.).
    pub auxiliary_count: usize,
    /// Number of skipped deferred category entries (`npc`, `enemy`, `quest flag`).
    pub deferred_count: usize,
    /// Human-readable details for auxiliary non-geometry entries.
    pub auxiliary_lines: Vec<String>,
    /// Human-readable details for deferred gameplay/actor entries.
    pub deferred_lines: Vec<String>,
}

/// Maps a [`StageLight`] into a [`SceneLight`].
#[must_use]
pub fn stage_light_to_scene_light(light: &StageLight) -> SceneLight {
    match light.kind {
        StageLightKind::Point {
            position,
            day_color,
            night_color,
            start,
            end,
        } => SceneLight::Point {
            position,
            day_color,
            night_color,
            start,
            end,
        },
        StageLightKind::Directional {
            direction,
            day_color,
            night_color,
        } => SceneLight::Directional {
            direction,
            day_color,
            night_color,
        },
        StageLightKind::Hemisphere {
            sky_day,
            ground_day,
            sky_night,
            ground_night,
        } => SceneLight::Hemisphere {
            sky_day,
            ground_day,
            sky_night,
            ground_night,
        },
        StageLightKind::Ambient {
            day_color,
            night_color,
        } => SceneLight::Ambient {
            day_color,
            night_color,
        },
    }
}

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
    let (plan, _meta, files, found) = plan_detailed(records, tree, effect, id, layouts_mode)?;
    Ok((plan, files, found))
}

/// Plans stage `id` with `layouts_mode`, returning the [`StagePlan`], Wave 14 [`StagePlanMeta`],
/// resolved [`Files`], and [`StageTree`].
///
/// # Errors
///
/// The stage's tree does not resolve.
pub fn plan_detailed(
    records: &Records,
    tree: &Tree,
    effect: Option<&Effect>,
    id: &str,
    layouts_mode: StageLayouts,
) -> Result<(StagePlan, StagePlanMeta, Files, StageTree), String> {
    let mut found = objects::stage_with(records, effect, id, layouts_mode)?;
    let (plan, meta) = plan_from_tree(records, tree, &mut found, layouts_mode);
    let files = objects::tree_files(tree, &found.tree);
    Ok((plan, meta, files, found))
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
    let (files, _) = load_layouts_detailed(records, tree, effect, stage_tree, plan)?;
    Ok(files)
}

/// Resolves deferred layout archives onto `stage_tree` and returns updated [`Files`] and
/// [`StagePlanMeta`] while preserving already-built scenery/collision files.
///
/// # Errors
///
/// The object parameter table (`obj\om\pmparam`) does not read or archives are absent.
pub fn load_layouts_detailed(
    records: &Records,
    tree: &Tree,
    effect: Option<&Effect>,
    stage_tree: &mut StageTree,
    plan: &mut StagePlan,
) -> Result<(Files, StagePlanMeta), String> {
    let resolver = records.resolver();
    let archives = resolver
        .archives
        .ok_or_else(|| "the client has no archives".to_owned())?;
    resolve_stage_layouts(archives, resolver.native, effect, stage_tree)
        .map_err(|e| e.to_string())?;
    let mut existing: BTreeMap<(Layer, ResourceKey), StageFile> = plan
        .files
        .drain(..)
        .map(|file| ((file.layer, file.key.clone()), file))
        .collect();
    let (mut rebuilt, meta) = plan_from_tree(records, tree, stage_tree, StageLayouts::Include);
    for file in &mut rebuilt.files {
        if let Some(prev) = existing.remove(&(file.layer, file.key.clone()))
            && prev.built.is_some()
        {
            *file = prev;
        }
    }
    *plan = rebuilt;
    Ok((objects::tree_files(tree, &stage_tree.tree), meta))
}

fn plan_from_tree(
    records: &Records,
    tree: &Tree,
    found: &mut StageTree,
    layouts_mode: StageLayouts,
) -> (StagePlan, StagePlanMeta) {
    let sectors = stage::stage_sectors(&records.index, &found.own);
    let sector_archives: Vec<String> = sectors.iter().map(|s| s.archive.clone()).collect();
    let mut resolver = records.resolver_for(Some(&found.own));
    resolver.loaded = sector_archives;
    let layouts = |key: &ResourceKey| -> stage::LayoutRead<()> {
        let bytes = resolver.lookup(key).bytes?;
        Ok((stage::records(&bytes)?, ()))
    };
    let scheduler_bytes =
        |key: &ResourceKey| -> Option<Vec<u8>> { resolver.lookup(key).bytes.ok() };
    let planned = stage::plan_with_schedulers(&mut found.tree, &layouts, &scheduler_bytes);
    let lights: Vec<SceneLight> = planned
        .lights
        .iter()
        .map(|light| stage_light_to_scene_light(&light.scaled(FRAME)))
        .collect();
    let auxiliary_count = planned.auxiliary_count();
    let deferred_count = planned.deferred_count();
    let (missing_lines, auxiliary_lines, deferred_lines) = collect_skipped_details(planned.skipped);
    let mut files = Vec::new();
    let mut placed = Vec::new();
    let frame = Mat4::from_scale(Vec3::splat(FRAME));
    for ((layer, key), drawn) in planned.drawn {
        let file = files.len();
        let origin = resolver.locate(&key);
        let entry = objects::entry_of(tree, &origin);
        let sector = sector_for_file(&origin, entry, tree, &sectors);
        let mut stage_file = StageFile::new(layer, key, entry);
        stage_file.sector = sector;
        files.push(stage_file);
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
    let plan = StagePlan {
        number: found.number,
        own: found.own.clone(),
        files,
        placed,
        layouts,
        layouts_state,
        lines: missing_lines,
        completeness: found.tree.completeness().to_string(),
    };
    let meta = StagePlanMeta {
        sectors,
        lights,
        auxiliary_count,
        deferred_count,
        auxiliary_lines,
        deferred_lines,
    };
    (plan, meta)
}

fn collect_skipped_details(
    skipped: Vec<ddon_export::stage::SkippedPlacement>,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut missing_lines = Vec::new();
    let mut auxiliary_lines = Vec::new();
    let mut deferred_lines = Vec::new();
    for item in skipped {
        match item.kind {
            PlacementSkipKind::MissingFile => {
                missing_lines.push(format!("missing: {} ({})", item.key, item.reason));
            }
            PlacementSkipKind::AuxiliaryNonGeometry => {
                auxiliary_lines.push(format!("auxiliary: {} ({})", item.key, item.reason));
            }
            PlacementSkipKind::DeferredCategory => {
                let reason = if item.reason.is_empty() {
                    "deferred".to_owned()
                } else {
                    item.reason
                };
                deferred_lines.push(format!("deferred: {} ({reason})", item.key));
            }
        }
    }
    (missing_lines, auxiliary_lines, deferred_lines)
}

fn sector_for_file(
    origin: &Origin,
    entry: Option<usize>,
    tree: &Tree,
    sectors: &[StageSector],
) -> Option<u32> {
    if sectors.is_empty() {
        return None;
    }
    let archive = match origin {
        Origin::OwnArchive { archive, .. } | Origin::Indexed { archive, .. } => {
            Some(archive.as_str())
        }
        _ => entry
            .and_then(|idx| tree.entry(idx))
            .and_then(|item| item.archive)
            .and_then(|arc| tree.archives.get(arc).map(String::as_str)),
    }?;
    let norm = archive.replace('\\', "/");
    sectors
        .iter()
        .find(|sector| {
            sector
                .archive
                .replace('\\', "/")
                .eq_ignore_ascii_case(&norm)
        })
        .map(|sector| sector.index)
}
