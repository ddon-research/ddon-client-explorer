//! What a stage's scene draws, from the stage's dependency tree: each file, the layer it is
//! drawn in, and each place it is drawn at.
//!
//! - **scenery:** each scheduler unit's model at the stage's origin, its vertices in the
//!   stage's space;
//! - **objects:** each object record of the stage's layouts, drawn with its unit's object
//!   parameter record's model (`mrModel`) at the record's place ([`place::placement`]);
//! - **object collision:** the unit's `mrObjCollision`, its shapes at the record's place;
//! - **scroll collision** and **effect collision:** the stage info's `mprScrSbc` and
//!   `mprEffSbc` meshes, at the origin.
//!
//! What the scene does not place is marked not applied on its node, by cause: a member of the
//! stage info no layer draws, an object resource other than the model and the object
//! collision, a scheduler unit's resource that is not a model, and a placement whose model or
//! record is missing.

pub mod place;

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

/// What the scene draws, and each layout whose records the objects layer places.
#[derive(Clone, Debug, PartialEq)]
pub struct Planned<T> {
    /// Every file drawn.
    pub drawn: Plan,
    /// Each layout with a record placed.
    pub layouts: Vec<PlacedLayout<T>>,
}

/// A layout's records, and what its reader keeps beside them.
pub type LayoutRead<T> = Result<(Vec<SetInfo>, T), String>;

/// What the scene draws from the stage's `tree`, each layout's records read through
/// `layouts`; every node the scene does not place marked not applied.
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
    let mut plan = Plan::new();
    let mut placed_layouts = Vec::new();
    let model = type_id_of_class(ModelFile::CLASS);
    for member in &mut tree.children {
        if member.status().missing() {
            continue;
        }
        match member.edge.clone() {
            Some(Edge::Scheduler { role }) => {
                let draw_modes = scheduler_draw_modes(&member.key);
                let mut lines = Vec::new();
                for unit in &mut member.children {
                    let Some(Edge::SchedulerUnit { name, .. }) = unit.edge.clone() else {
                        continue;
                    };
                    if unit.key.type_id() != model {
                        unit.not_applied.push(NOT_PLACED.to_owned());
                    } else if unit.status().missing() {
                        lines.push(format!("unit {name}: not placed: {} is missing", unit.key));
                    } else {
                        // `uBaseModel::uBaseModel` defaults `mDrawMode` to 7 (`MODE_DEFAULT` set).
                        let draw_mode = draw_modes.get(&name).copied().unwrap_or(7);
                        let layer = if draw_mode & MODE_DEFAULT == 0 {
                            Layer::ShadowProxy
                        } else {
                            Layer::Scenery
                        };
                        let instance = Instance {
                            name: name.clone(),
                            matrix: Mat4::IDENTITY.to_cols_array(),
                            extras: Some(json!({ "unit": name, "scheduler": role })),
                        };
                        draw(&mut plan, layer, unit, instance);
                    }
                }
                member.not_applied.extend(lines);
            }
            Some(Edge::Collision { role, .. }) => {
                let layer = if role == "eff" {
                    Layer::EffectCollision
                } else {
                    Layer::ScrollCollision
                };
                let name = stem(&member.key);
                let instance = Instance {
                    name,
                    matrix: Mat4::IDENTITY.to_cols_array(),
                    extras: Some(json!({ "collision": role })),
                };
                draw(&mut plan, layer, member, instance);
            }
            Some(Edge::LayoutFile { .. }) => match layouts(&member.key) {
                Ok((records, held)) => {
                    let placed = place_records(&mut plan, member, &records);
                    if !placed.is_empty() {
                        placed_layouts.push(PlacedLayout {
                            file: path_text(&member.key),
                            held,
                            placed,
                        });
                    }
                }
                Err(why) => member.not_applied.push(format!("not placed: {why}")),
            },
            _ => member.not_applied.push(NOT_PLACED.to_owned()),
        }
    }
    Planned {
        drawn: plan,
        layouts: placed_layouts,
    }
}

/// The records of the layout (rStageLayout) `bytes`.
///
/// # Errors
///
/// The layout does not read, or its version has no layout here.
pub fn records(bytes: &[u8]) -> Result<Vec<SetInfo>, String> {
    match StageLayout::read(bytes, Layout::Pc) {
        Ok(StageLayout::V117(set_infos)) => Ok(set_infos.records),
        Ok(StageLayout::Unknown { version, .. }) => {
            Err(format!("layout version {version} has no layout here"))
        }
        Err(error) => Err(error.to_string()),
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

/// The object records of the layout `layout` placed: each drawn with its unit's model and
/// object collision; each other resource of a unit marked not applied. The `mID` of each
/// record the objects layer draws.
fn place_records(plan: &mut Plan, layout: &mut Node, records: &[SetInfo]) -> Vec<i32> {
    let file = path_text(&layout.key);
    let mut placed = Vec::new();
    let mut units: BTreeMap<i32, Unit> = BTreeMap::new();
    for (at, unit) in layout.children.iter_mut().enumerate() {
        let Some(Edge::LayoutUnit { id }) = unit.edge else {
            continue;
        };
        let mut found = Unit {
            at,
            ..Unit::default()
        };
        for (index, child) in unit.children.iter_mut().enumerate() {
            match child.edge {
                Some(Edge::OmModel) => found.model = Some(index),
                Some(Edge::OmCollision) => found.collision = Some(index),
                _ => child.not_applied.push(NOT_PLACED.to_owned()),
            }
        }
        units.insert(id, found);
    }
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
            lines.push(format!(
                "record {}: not placed: object {unit_id} has no object parameter record",
                record.id
            ));
            continue;
        }
        let child = |index: Option<usize>| index.and_then(|index| unit_node.children.get(index));
        if let Some(model) = child(unit.model) {
            if model.status().missing() {
                lines.push(format!(
                    "record {}: not placed: its model {} is missing",
                    record.id, model.key
                ));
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
