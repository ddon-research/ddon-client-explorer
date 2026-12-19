//! What a stage's scene draws, from the stage's dependency tree: each file, the layer it is
//! drawn in, each place it is drawn at, and any lights extracted from its schedulers.
//!
//! - **scenery:** each scheduler unit's model at its scheduler transform (`mPos`, `mAngle`,
//!   `mScale`, defaulting to the stage's origin);
//! - **objects:** each object record of the stage's layouts, drawn with its unit's object
//!   parameter record's model (`mrModel`) at the record's place ([`place::placement`]);
//! - **object collision:** the unit's `mrObjCollision`, its shapes at the record's place;
//! - **scroll collision** and **effect collision:** the stage info's `mprScrSbc` and
//!   `mprEffSbc` meshes, at the origin;
//! - **lights:** point, directional, hemisphere, and ambient lights from `light` and `effect`
//!   schedulers.
//!
//! Auxiliary non-geometry dependencies (`OmResource`, non-model scheduler units, and non-geometry
//! stage info slots) are recorded separately in [`Planned::skipped`] as
//! [`PlacementSkipKind::AuxiliaryNonGeometry`] without polluting dependency nodes with
//! `not_applied` errors.

pub mod import;
pub mod lights;
pub mod place;
pub mod scene_meshes;
pub mod sectors;
pub mod sidecar;

pub use lights::{
    SchedulerModelUnit, StageLight, StageLightKind, extract_scheduler_lights, scheduler_model_units,
};
pub use sectors::{StageSector, stage_sectors};

use crate::scene::{Frame, Instance, Part, Pose, SceneError};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, MODE_DEFAULT, ResourceKey};
use ddon_client::dti::type_id_of_class;
use ddon_client::model::ModelFile;
use ddon_client::resolve::Node;
use ddon_client::stage_layout::{SetInfo, StageLayout};
use glam::Mat4;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// What the stage's scene marks a resource it does not place with.
pub const NOT_PLACED: &str = "stage export does not place it";

/// A layer of the stage's scene, in the order the scene lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Layer {
    /// The scheduler units' models.
    Scenery,
    /// Scheduler units whose `mDrawMode` lacks `nDraw::MODE_DEFAULT` (shadow-only proxies).
    ShadowProxy,
    /// The models the layouts' object records place.
    Objects,
    /// Those objects' collision.
    ObjectCollision,
    /// The stage info's scroll collision mesh.
    ScrollCollision,
    /// The stage info's effect collision mesh.
    EffectCollision,
}

impl Layer {
    /// The five primary layers, in the scene's order.
    pub const ALL: [Self; 5] = [
        Self::Scenery,
        Self::Objects,
        Self::ObjectCollision,
        Self::ScrollCollision,
        Self::EffectCollision,
    ];

    /// Every layer including [`Self::ShadowProxy`], in display order.
    pub const ALL_WITH_PROXIES: [Self; 6] = [
        Self::Scenery,
        Self::ShadowProxy,
        Self::Objects,
        Self::ObjectCollision,
        Self::ScrollCollision,
        Self::EffectCollision,
    ];

    /// The layer's name in the scene.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Scenery => "scenery",
            Self::ShadowProxy => "shadow proxy",
            Self::Objects => "objects",
            Self::ObjectCollision => "object collision",
            Self::ScrollCollision => "scroll collision",
            Self::EffectCollision => "effect collision",
        }
    }

    /// Whether the layer draws models (the others draw collision files).
    pub const fn is_model(self) -> bool {
        matches!(self, Self::Scenery | Self::ShadowProxy | Self::Objects)
    }
}

/// One file the scene draws: how the tree names it, and each place it is drawn at.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    /// The edge the tree reaches the file by.
    pub edge: Edge,
    /// Each place it is drawn at, in the layer's space.
    pub instances: Vec<Instance>,
}

/// Every file the scene draws, by layer and by its key in the tree.
pub type Plan = BTreeMap<(Layer, ResourceKey), Drawn>;

/// A layout whose records the objects layer places: its path, what the reader of layouts
/// kept beside its records, and the `mID` of each record placed.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedLayout<T> {
    /// The layout's path.
    pub file: String,
    /// What the reader of layouts gave beside its records.
    pub held: T,
    /// The `mID` of each record the objects layer draws.
    pub placed: Vec<i32>,
}

/// Classification of a stage tree entry skipped during 3D scene placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlacementSkipKind {
    /// Auxiliary non-geometry dependency (`mrCollision*`, `mrSoundRequest`, `mrEffectProvider`,
    /// `mrMotionList`, `rNavigationMesh`, `rZone`, `rWeather*`, `mpGrass`, etc.).
    AuxiliaryNonGeometry,
    /// Deferred gameplay/actor category already marked on the dependency tree (`npc`, `enemy`,
    /// `quest flag`).
    DeferredCategory,
    /// Missing or unreadable geometry/layout resource.
    MissingFile,
}

/// One stage dependency node skipped or unplaced during scene planning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkippedPlacement {
    /// Resource key of the skipped entry.
    pub key: ResourceKey,
    /// Dependency edge leading to the entry, if any.
    pub edge: Option<Edge>,
    /// Why the entry was skipped.
    pub kind: PlacementSkipKind,
    /// Human-readable reason.
    pub reason: String,
}

/// What the scene draws, each layout whose records the objects layer places, extracted stage
/// lights, and separated unplaced/auxiliary accounting.
#[derive(Clone, Debug, PartialEq)]
pub struct Planned<T> {
    /// Every file drawn.
    pub drawn: Plan,
    /// Each layout with a record placed.
    pub layouts: Vec<PlacedLayout<T>>,
    /// Stage lights extracted from light and effect schedulers.
    pub lights: Vec<StageLight>,
    /// Skipped or unplaced entries classified by cause.
    pub skipped: Vec<SkippedPlacement>,
}

impl<T> Planned<T> {
    /// Number of skipped auxiliary non-geometry entries (`OmResource`, non-model units,
    /// non-geometry stage info slots).
    #[must_use]
    pub fn auxiliary_count(&self) -> usize {
        self.skipped
            .iter()
            .filter(|item| item.kind == PlacementSkipKind::AuxiliaryNonGeometry)
            .count()
    }

    /// Number of skipped deferred category entries (`npc`, `enemy`, `quest flag`).
    #[must_use]
    pub fn deferred_count(&self) -> usize {
        self.skipped
            .iter()
            .filter(|item| item.kind == PlacementSkipKind::DeferredCategory)
            .count()
    }

    /// Number of missing or unreadable geometry/layout entries.
    #[must_use]
    pub fn missing_count(&self) -> usize {
        self.skipped
            .iter()
            .filter(|item| item.kind == PlacementSkipKind::MissingFile)
            .count()
    }
}

/// Why reading a stage layout or scheduler lights failed.
#[derive(Debug, thiserror::Error)]
pub enum StageError {
    /// The file's version has no supported layout.
    #[error("{kind} version {version} has no layout here")]
    UnsupportedVersion {
        /// Resource kind (`layout` or `rScheduler`).
        kind: &'static str,
        /// Resource version found.
        version: u32,
    },
    /// Parsing the resource failed.
    #[error("{0}")]
    Schema(#[from] ddon_client::Error),
    /// Looking up a resource file failed.
    #[error("{0}")]
    Lookup(#[from] ddon_client::resolve::LookupError),
    /// A layout was omitted or failed to read through the caller's callback.
    #[error("{0}")]
    Skipped(String),
}

/// A layout's records, and what its reader keeps beside them.
pub type LayoutRead<T> = Result<(Vec<SetInfo>, T), StageError>;

/// What the scene draws from the stage's `tree`, each layout's records read through
/// `layouts`; missing geometry and unreadable layouts marked not applied.
pub fn plan<T>(tree: &mut Node, layouts: &dyn Fn(&ResourceKey) -> LayoutRead<T>) -> Planned<T> {
    plan_with_draw_modes(tree, layouts, &|_| BTreeMap::new())
}

/// What the scene draws from the stage's `tree`, reading each layout through `layouts` and each
/// scheduler's unit `mDrawMode` overrides through `scheduler_draw_modes`; units whose `mDrawMode`
/// lacks `nDraw::MODE_DEFAULT` are placed in [`Layer::ShadowProxy`].
pub fn plan_with_draw_modes<T>(
    tree: &mut Node,
    layouts: &dyn Fn(&ResourceKey) -> LayoutRead<T>,
    scheduler_draw_modes: &dyn Fn(&ResourceKey) -> BTreeMap<String, u32>,
) -> Planned<T> {
    plan_core(
        tree,
        layouts,
        SchedulerSource::DrawModes(scheduler_draw_modes),
    )
}

/// What the scene draws from the stage's `tree`, reading layouts through `layouts` and raw
/// `rScheduler` bytes through `scheduler_bytes` to extract per-unit `mDrawMode` flags, `mPos`/
/// `mAngle`/`mScale` placement transforms, and stage lights.
pub fn plan_with_schedulers<T>(
    tree: &mut Node,
    layouts: &dyn Fn(&ResourceKey) -> LayoutRead<T>,
    scheduler_bytes: &dyn Fn(&ResourceKey) -> Option<Vec<u8>>,
) -> Planned<T> {
    plan_core(tree, layouts, SchedulerSource::Bytes(scheduler_bytes))
}

#[derive(Clone, Copy)]
enum SchedulerSource<'a> {
    DrawModes(&'a dyn Fn(&ResourceKey) -> BTreeMap<String, u32>),
    Bytes(&'a dyn Fn(&ResourceKey) -> Option<Vec<u8>>),
}

fn plan_core<T>(
    tree: &mut Node,
    layouts: &dyn Fn(&ResourceKey) -> LayoutRead<T>,
    schedulers: SchedulerSource<'_>,
) -> Planned<T> {
    let mut plan = Plan::new();
    let mut placed_layouts = Vec::new();
    let mut lights = Vec::new();
    let mut skipped = Vec::new();
    let model = type_id_of_class(ModelFile::CLASS);
    for member in &mut tree.children {
        if member.status().missing() {
            skipped.push(SkippedPlacement {
                key: member.key.clone(),
                edge: member.edge.clone(),
                kind: PlacementSkipKind::MissingFile,
                reason: member.why().unwrap_or_else(|| "missing".to_owned()),
            });
            continue;
        }
        match member.edge.clone() {
            Some(Edge::Scheduler { role }) if role == "model" => {
                plan_model_scheduler(member, &role, model, &schedulers, &mut plan, &mut skipped);
            }
            Some(Edge::Scheduler { role }) if role == "light" || role == "effect" => {
                if let SchedulerSource::Bytes(read) = schedulers
                    && let Some(bytes) = read(&member.key)
                    && let Ok(found) = extract_scheduler_lights(&bytes, Layout::Pc)
                {
                    lights.extend(found);
                }
                skipped.push(SkippedPlacement {
                    key: member.key.clone(),
                    edge: member.edge.clone(),
                    kind: PlacementSkipKind::AuxiliaryNonGeometry,
                    reason: format!("{role} scheduler"),
                });
            }
            Some(Edge::Collision { role, .. }) => {
                let layer = if role == "eff" {
                    Layer::EffectCollision
                } else {
                    Layer::ScrollCollision
                };
                let instance = Instance {
                    name: stem(&member.key),
                    matrix: Mat4::IDENTITY.to_cols_array(),
                    extras: Some(json!({ "collision": role })),
                };
                draw(&mut plan, layer, member, instance);
            }
            Some(Edge::LayoutFile { .. }) => match layouts(&member.key) {
                Ok((records, held)) => {
                    let placed = place_records(&mut plan, member, &records, &mut skipped);
                    if !placed.is_empty() {
                        placed_layouts.push(PlacedLayout {
                            file: path_text(&member.key),
                            held,
                            placed,
                        });
                    }
                }
                Err(why) => {
                    let msg = format!("not placed: {why}");
                    member.not_applied.push(msg.clone());
                    skipped.push(SkippedPlacement {
                        key: member.key.clone(),
                        edge: member.edge.clone(),
                        kind: PlacementSkipKind::MissingFile,
                        reason: msg,
                    });
                }
            },
            _ => skipped.push(SkippedPlacement {
                key: member.key.clone(),
                edge: member.edge.clone(),
                kind: PlacementSkipKind::AuxiliaryNonGeometry,
                reason: "auxiliary non-geometry slot".to_owned(),
            }),
        }
    }
    Planned {
        drawn: plan,
        layouts: placed_layouts,
        lights,
        skipped,
    }
}

fn plan_model_scheduler(
    member: &mut Node,
    role: &str,
    model: Option<u32>,
    schedulers: &SchedulerSource<'_>,
    plan: &mut Plan,
    skipped: &mut Vec<SkippedPlacement>,
) {
    let raw = match schedulers {
        SchedulerSource::Bytes(read) => read(&member.key),
        SchedulerSource::DrawModes(_) => None,
    };
    let model_units = raw
        .as_deref()
        .map(|bytes| scheduler_model_units(bytes, Layout::Pc))
        .unwrap_or_default();
    let mut used = vec![false; model_units.len()];
    let draw_modes = match schedulers {
        SchedulerSource::DrawModes(modes) => modes(&member.key),
        SchedulerSource::Bytes(_) => BTreeMap::new(),
    };
    let mut lines = Vec::new();
    for unit in &mut member.children {
        let Some(Edge::SchedulerUnit { name, .. }) = unit.edge.clone() else {
            continue;
        };
        if unit.key.type_id() != model {
            skipped.push(SkippedPlacement {
                key: unit.key.clone(),
                edge: unit.edge.clone(),
                kind: PlacementSkipKind::AuxiliaryNonGeometry,
                reason: "non-model scheduler unit".to_owned(),
            });
        } else if unit.status().missing() {
            let msg = format!("unit {name}: not placed: {} is missing", unit.key);
            lines.push(msg.clone());
            skipped.push(SkippedPlacement {
                key: unit.key.clone(),
                edge: unit.edge.clone(),
                kind: PlacementSkipKind::MissingFile,
                reason: msg,
            });
        } else {
            let unit_path = path_text(&unit.key);
            let matched = take_matching_unit(&model_units, &mut used, &name, &unit_path);
            let (draw_mode, matrix) = match matched {
                Some(info) => (info.draw_mode, info.matrix),
                // `uBaseModel::uBaseModel` defaults `mDrawMode` to 7 (`MODE_DEFAULT` set).
                None => (draw_modes.get(&name).copied().unwrap_or(7), Mat4::IDENTITY),
            };
            let layer = if draw_mode & MODE_DEFAULT == 0 {
                Layer::ShadowProxy
            } else {
                Layer::Scenery
            };
            let instance = Instance {
                name: name.clone(),
                matrix: matrix.to_cols_array(),
                extras: Some(json!({ "unit": name, "scheduler": role })),
            };
            draw(plan, layer, unit, instance);
        }
    }
    member.not_applied.extend(lines);
}

fn take_matching_unit<'a>(
    units: &'a [SchedulerModelUnit],
    used: &mut [bool],
    name: &str,
    model_path: &str,
) -> Option<&'a SchedulerModelUnit> {
    if let Some((idx, unit)) = units.iter().enumerate().find(|(idx, u)| {
        !used[*idx] && u.name == name && u.model_path.eq_ignore_ascii_case(model_path)
    }) {
        used[idx] = true;
        return Some(unit);
    }
    if let Some((idx, unit)) = units
        .iter()
        .enumerate()
        .find(|(idx, u)| !used[*idx] && u.model_path.eq_ignore_ascii_case(model_path))
    {
        used[idx] = true;
        return Some(unit);
    }
    if let Some((idx, unit)) = units
        .iter()
        .enumerate()
        .find(|(idx, u)| !used[*idx] && u.name == name)
    {
        used[idx] = true;
        return Some(unit);
    }
    None
}

/// The records of the layout (rStageLayout) `bytes`.
///
/// # Errors
///
/// The layout does not read, or its version has no layout here.
pub fn records(bytes: &[u8]) -> Result<Vec<SetInfo>, StageError> {
    match StageLayout::read(bytes, Layout::Pc) {
        Ok(StageLayout::V117(set_infos)) => Ok(set_infos.records),
        Ok(StageLayout::Unknown { version, .. }) => Err(StageError::UnsupportedVersion {
            kind: "layout",
            version,
        }),
        Err(error) => Err(StageError::Schema(error)),
    }
}

/// `key`'s path, or its text for a key with no path.
pub fn path_text(key: &ResourceKey) -> String {
    match key {
        ResourceKey::Path { path, .. } => path.clone(),
        other => other.to_string(),
    }
}

/// The last segment of `key`'s path; its text for a key with no path.
pub fn stem(key: &ResourceKey) -> String {
    match key {
        ResourceKey::Path { path, .. } => path.rsplit('\\').next().unwrap_or(path).to_owned(),
        other => other.to_string(),
    }
}

/// Every node of `tree` whose key is `key` given `why` as not applied.
pub fn mark(tree: &mut Node, key: &ResourceKey, why: &str) {
    tree.visit_mut(&mut |node: &mut Node| {
        if &node.key == key && node.edge.is_some() {
            node.not_applied.push(why.to_owned());
        }
    });
}

/// Every node of `tree` whose key is `key` given the children and not-applied lines of the
/// tree its export found.
pub fn stand_for(tree: &mut Node, key: &ResourceKey, found: &Node) {
    tree.visit_mut(&mut |node: &mut Node| {
        if &node.key == key && node.edge.is_some() {
            node.children.clone_from(&found.children);
            node.not_applied.extend(found.not_applied.iter().cloned());
        }
    });
}

/// `node`'s file drawn in `layer` at `instance`.
fn draw(plan: &mut Plan, layer: Layer, node: &Node, instance: Instance) {
    let Some(edge) = node.edge.clone() else {
        return;
    };
    plan.entry((layer, node.key.clone()))
        .or_insert_with(|| Drawn {
            edge,
            instances: Vec::new(),
        })
        .instances
        .push(instance);
}

/// A layout unit's model and object collision, each its node's index among the unit's
/// children, where the record names them.
#[derive(Default)]
struct Unit {
    model: Option<usize>,
    collision: Option<usize>,
    /// The index of the unit's node among the layout's children.
    at: usize,
}

fn collect_layout_units(
    layout: &mut Node,
    skipped: &mut Vec<SkippedPlacement>,
) -> BTreeMap<i32, Unit> {
    let mut units = BTreeMap::new();
    for (at, unit) in layout.children.iter_mut().enumerate() {
        match unit.edge {
            Some(Edge::Npc { .. } | Edge::Enemy { .. } | Edge::Condition { .. }) => {
                skipped.push(SkippedPlacement {
                    key: unit.key.clone(),
                    edge: unit.edge.clone(),
                    kind: PlacementSkipKind::DeferredCategory,
                    reason: unit.not_applied.join("; "),
                });
            }
            Some(Edge::LayoutUnit { id }) => {
                let mut found = Unit {
                    at,
                    ..Unit::default()
                };
                for (index, child) in unit.children.iter_mut().enumerate() {
                    match child.edge {
                        Some(Edge::OmModel) => found.model = Some(index),
                        Some(Edge::OmCollision) => found.collision = Some(index),
                        _ => skipped.push(SkippedPlacement {
                            key: child.key.clone(),
                            edge: child.edge.clone(),
                            kind: PlacementSkipKind::AuxiliaryNonGeometry,
                            reason: "auxiliary object resource".to_owned(),
                        }),
                    }
                }
                units.insert(id, found);
            }
            _ => {}
        }
    }
    units
}

/// The object records of the layout `layout` placed: each drawn with its unit's model and
/// object collision; auxiliary resources classified into `skipped`. The `mID` of each record the
/// objects layer draws.
fn place_records(
    plan: &mut Plan,
    layout: &mut Node,
    records: &[SetInfo],
    skipped: &mut Vec<SkippedPlacement>,
) -> Vec<i32> {
    let file = path_text(&layout.key);
    let mut placed = Vec::new();
    let units = collect_layout_units(layout, skipped);
    let mut lines = Vec::new();
    for record in records {
        let Some(om) = record.info.om() else {
            continue;
        };
        let coord = &om.coord;
        let unit_id = coord.unit_id;
        let name = text_or(&coord.name, &format!("{}#{}", stem(&layout.key), record.id));
        let instance = Instance {
            name,
            matrix: place::placement(coord).to_cols_array(),
            extras: Some(json!({ "file": file, "id": record.id, "unit": unit_id })),
        };
        let Some(unit) = units.get(&unit_id) else {
            continue;
        };
        let Some(unit_node) = layout.children.get(unit.at) else {
            continue;
        };
        if unit_node.status().missing() {
            let msg = format!(
                "record {}: not placed: object {unit_id} has no object parameter record",
                record.id
            );
            lines.push(msg.clone());
            skipped.push(SkippedPlacement {
                key: unit_node.key.clone(),
                edge: unit_node.edge.clone(),
                kind: PlacementSkipKind::MissingFile,
                reason: msg,
            });
            continue;
        }
        let child = |index: Option<usize>| index.and_then(|index| unit_node.children.get(index));
        if let Some(model) = child(unit.model) {
            if model.status().missing() {
                let msg = format!(
                    "record {}: not placed: its model {} is missing",
                    record.id, model.key
                );
                lines.push(msg.clone());
                skipped.push(SkippedPlacement {
                    key: model.key.clone(),
                    edge: model.edge.clone(),
                    kind: PlacementSkipKind::MissingFile,
                    reason: msg,
                });
            } else {
                draw(plan, Layer::Objects, model, instance.clone());
                placed.push(record.id);
            }
        }
        if let Some(collision) = child(unit.collision)
            && !collision.status().missing()
        {
            draw(plan, Layer::ObjectCollision, collision, instance);
        }
    }
    layout.not_applied.extend(lines);
    placed
}

/// Assembles `parts` into one glTF scene named `frame.name`, combining every placed layer
/// under that single scene so viewers show all layers together while keeping each layer's own
/// `<frame.name> <layer>` root node scaled by `frame.matrix`.
///
/// # Errors
///
/// A part's document does not read or fails scene assembly.
pub fn assemble(parts: &[Part<'_>], pose: Pose<'_>, frame: Frame) -> Result<Vec<u8>, SceneError> {
    let scene_name = frame.name.clone();
    let bytes = crate::scene::assemble_in(parts, pose, Some(frame))?;
    combine_scenes(&bytes, &scene_name)
}

/// Merges every glTF scene in `document` into one scene named `scene_name`, preserving node
/// order.
fn combine_scenes(document: &[u8], scene_name: &str) -> Result<Vec<u8>, SceneError> {
    let mut root: Map<String, Value> = serde_json::from_slice(document)
        .map_err(|error| SceneError(format!("the stage scene does not read: {error}")))?;
    if let Some(Value::Array(scenes)) = root.get("scenes")
        && !scenes.is_empty()
    {
        let mut nodes = Vec::new();
        for scene in scenes {
            if let Some(scene_nodes) = scene.get("nodes").and_then(Value::as_array) {
                for node in scene_nodes {
                    if !nodes.contains(node) {
                        nodes.push(node.clone());
                    }
                }
            }
        }
        root.insert("scene".to_owned(), json!(0));
        root.insert(
            "scenes".to_owned(),
            json!([{ "name": scene_name, "nodes": nodes }]),
        );
    }
    serde_json::to_vec_pretty(&Value::Object(root))
        .map_err(|error| SceneError(format!("the stage scene does not write: {error}")))
}

/// `text`, or `otherwise` where it is empty.
fn text_or(text: &ddon_client::Text, otherwise: &str) -> String {
    let shown = String::from_utf8_lossy(text.as_bytes()).into_owned();
    if shown.is_empty() {
        otherwise.to_owned()
    } else {
        shown
    }
}
