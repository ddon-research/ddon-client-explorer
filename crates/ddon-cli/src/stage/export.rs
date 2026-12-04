//! `stage export <number> [--client <dir>] [--strict | --strict-applied] --out <dir>`: a stage as
//! one glTF scene, from the client's archives alone.
//!
//! The scene places the tree `stage deps` resolves. Each distinct model is exported as `model
//! export --client` exports it, into a folder under `--out` named by its path in the archives,
//! with its sidecar, and drawn at each place that names it ([`crate::scene`]'s placed parts):
//! - **scenery:** each scheduler unit's model at the stage's origin, its vertices in the
//!   stage's space;
//! - **objects:** each object record of the stage's layouts, drawn with its unit's object
//!   parameter record's model (`mrModel`) at the record's place: `T(mPosition) · Ry · Rx · Rz ·
//!   S(mScale)`, the angles of `mAngle` in radians, Z applied first
//!   (`cLayoutSetOm::createUnitOm`, `uCoord`'s order `ORDER_ZXY`);
//! - **object collision:** the unit's `mrObjCollision`, its shapes at the record's place;
//! - **scroll collision** and **effect collision:** the stage info's `mprScrSbc` and
//!   `mprEffSbc` meshes, at the origin.
//!
//! Each kind is a layer, a glTF scene of its own whose one root node `st<NNNN> <layer>` scales
//! the stage's centimetres to metres. The scene is `<out>/st<NNNN>.gltf`.
//!
//! What the scene does not place is marked not applied on its node, by cause: a member of the
//! stage info no layer draws, an object resource other than the model and the object
//! collision, a scheduler unit's resource that is not a model, a placement whose model or
//! record is missing, and a file the export refuses. The output is a line per file drawn, the
//! scene's counts, then the tree's missing and not-applied lines and the `completeness` line.

use super::resolve;
use crate::collision::{self as collision_export, ExportSource, Kind};
use crate::model::client::{self, ClientFiles, ClientModel, Found, fetch, read_model};
use crate::model::lookup::{self, StrictArgs};
use crate::model::{Container, write_files};
use crate::scene::{self, Frame, Instance, Part, Placement};
use crate::{Context, Failure, inputs};
use clap::Args;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, ResourceKey};
use ddon_client::dti::type_id_of_class;
use ddon_client::model::ModelFile;
use ddon_client::montage::color::ItemColor;
use ddon_client::stage_layout::set_info::Coord;
use ddon_client::stage_layout::{SetInfo, StageLayout};
use ddon_client_fs::{Node, Resolver};
use glam::{Mat4, Quat, Vec3};
use rayon::prelude::*;
use serde_json::json;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

/// What the stage export marks a resource it does not place with.
const NOT_PLACED: &str = "stage export does not place it";

/// `stage export`'s arguments.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// The stage's number in the stage list (`mStageNo`).
    number: u32,
    /// The client folder (its native folder or `rom`); without it, the one `DDON_CLIENT_DIR`
    /// names.
    #[arg(long)]
    client: Option<PathBuf>,
    /// The folder to write the scene and its files in.
    #[arg(long)]
    out: PathBuf,
    #[command(flatten)]
    strict: StrictArgs,
}

/// A layer of the scene, in the order the scene lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Layer {
    Scenery,
    Objects,
    ObjectCollision,
    ScrollCollision,
    EffectCollision,
}

impl Layer {
    const fn name(self) -> &'static str {
        match self {
            Self::Scenery => "scenery",
            Self::Objects => "objects",
            Self::ObjectCollision => "object collision",
            Self::ScrollCollision => "scroll collision",
            Self::EffectCollision => "effect collision",
        }
    }

    const fn is_model(self) -> bool {
        matches!(self, Self::Scenery | Self::Objects)
    }
}

/// One file the scene draws: how the tree names it, and each place it is drawn at.
struct Drawn {
    edge: Edge,
    instances: Vec<Instance>,
}

/// Every file the scene draws, by layer and by its key in the tree.
type Plan = BTreeMap<(Layer, ResourceKey), Drawn>;

/// A file written for the scene: its name, its folder from the scene, its document, and the
/// layer and places it is drawn at.
struct Written {
    name: String,
    folder: String,
    document: Vec<u8>,
    layer: Layer,
    instances: Vec<Instance>,
    /// The tree the export of a model found, to stand for the model's node.
    tree: Option<Node>,
}

/// `stage export`.
pub(super) fn export(
    args: &ExportArgs,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let opened = client::open(args.client.as_ref(), context)?;
    let reader = opened.reader();
    let files = opened.files(&reader)?;
    let mut resolved = resolve(
        &opened.client,
        &reader,
        &opened.cipher,
        Some(files.effect),
        args.number,
    )?;
    resolved.line(out)?;
    let resolver = client::resolver(&files, Some(&resolved.own));
    let layouts = |key: &ResourceKey| -> Result<Vec<SetInfo>, String> {
        let bytes = resolver.lookup(key).bytes?;
        match StageLayout::read(&bytes, Layout::Pc) {
            Ok(StageLayout::V117(set_infos)) => Ok(set_infos.records),
            Ok(StageLayout::Unknown { version, .. }) => {
                Err(format!("layout version {version} has no layout here"))
            }
            Err(error) => Err(error.to_string()),
        }
    };
    let plan = plan(&mut resolved.tree, &layouts);
    let results: Vec<((Layer, ResourceKey), Result<Written, String>)> = plan
        .into_par_iter()
        .map(|((layer, key), drawn)| {
            let written = write_drawn(args, &files, &resolver, layer, &key, drawn);
            ((layer, key), written)
        })
        .collect();
    let mut written = Vec::new();
    for ((layer, key), result) in results {
        match result {
            Ok(file) => {
                writeln!(
                    out,
                    "drawn\t{}\t{}\t{}\tplaces {}",
                    layer.name(),
                    file.folder,
                    key,
                    file.instances.len()
                )?;
                if let Some(tree) = &file.tree {
                    stand_for(&mut resolved.tree, &key, tree);
                }
                written.push(file);
            }
            Err(why) => mark(&mut resolved.tree, &key, &format!("not placed: {why}")),
        }
    }
    write_scene(args, &resolved_name(args.number), &written, out)?;
    let findings = lookup::report(&resolved.tree, "stage", args.strict.strictness(), out)?;
    match findings {
        0 => Ok(()),
        count => Err(Failure::Findings(count)),
    }
}

/// The scene's name: `st` and the stage's number in four digits.
fn resolved_name(number: u32) -> String {
    format!("st{number:04}")
}

/// What the scene draws from `tree`, each layout's records read through `layouts`; every node
/// the scene does not place marked not applied.
fn plan(tree: &mut Node, layouts: &dyn Fn(&ResourceKey) -> Result<Vec<SetInfo>, String>) -> Plan {
    let mut plan = Plan::new();
    let model = type_id_of_class(ModelFile::CLASS);
    for member in &mut tree.children {
        if member.status().missing() {
            continue;
        }
        match member.edge.clone() {
            Some(Edge::Scheduler { role }) => {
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
                        let instance = Instance {
                            name: name.clone(),
                            matrix: Mat4::IDENTITY.to_cols_array(),
                            extras: Some(json!({ "unit": name, "scheduler": role })),
                        };
                        draw(&mut plan, Layer::Scenery, unit, instance);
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
                    name: name.clone(),
                    matrix: Mat4::IDENTITY.to_cols_array(),
                    extras: Some(json!({ "collision": role })),
                };
                draw(&mut plan, layer, member, instance);
            }
            Some(Edge::LayoutFile { .. }) => match layouts(&member.key) {
                Ok(records) => place_records(&mut plan, member, &records),
                Err(why) => member.not_applied.push(format!("not placed: {why}")),
            },
            _ => member.not_applied.push(NOT_PLACED.to_owned()),
        }
    }
    plan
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
/// object collision; each other resource of a unit marked not applied.
fn place_records(plan: &mut Plan, layout: &mut Node, records: &[SetInfo]) {
    let file = match &layout.key {
        ResourceKey::Path { path, .. } => path.clone(),
        other => other.to_string(),
    };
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
            matrix: placement(coord).to_cols_array(),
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
            }
        }
        if let Some(collision) = child(unit.collision)
            && !collision.status().missing()
        {
            draw(plan, Layer::ObjectCollision, collision, instance);
        }
    }
    layout.not_applied.extend(lines);
}

/// A record's place: `T(mPosition) · Ry · Rx · Rz · S(mScale)` (column-major), the angles of
/// `mAngle` in radians.
fn placement(coord: &Coord) -> Mat4 {
    let [x, y, z] = coord.angle.0.map(|angle| angle.0);
    let rotation = Quat::from_rotation_y(y) * Quat::from_rotation_x(x) * Quat::from_rotation_z(z);
    Mat4::from_scale_rotation_translation(
        Vec3::from_array(coord.scale.0.map(|value| value.0)),
        rotation,
        Vec3::from_array(coord.position.0.map(|value| value.0)),
    )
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

/// The last segment of `key`'s path; its text for a key with no path.
fn stem(key: &ResourceKey) -> String {
    match key {
        ResourceKey::Path { path, .. } => path.rsplit('\\').next().unwrap_or(path).to_owned(),
        other => other.to_string(),
    }
}

/// The file of `key` exported into its folder under `--out`, drawn at `drawn`'s places.
fn write_drawn(
    args: &ExportArgs,
    files: &ClientFiles<'_>,
    resolver: &Resolver<'_>,
    layer: Layer,
    key: &ResourceKey,
    drawn: Drawn,
) -> Result<Written, String> {
    let found =
        fetch(resolver, files.client, &drawn.edge, key).map_err(|error| error.to_string())?;
    let name = found
        .path
        .rsplit('\\')
        .next()
        .unwrap_or_default()
        .to_owned();
    let folder = found.path.replace('\\', "/");
    let path = args.out.join(&folder).join(format!("{name}.gltf"));
    let (document, tree) = if layer.is_model() {
        export_model(files, &found, &name, &path)?
    } else {
        (export_collision(&found, layer, &name, &path)?, None)
    };
    Ok(Written {
        name,
        folder,
        document,
        layer,
        instances: drawn.instances,
        tree,
    })
}

/// The model of `found` exported as `model export --client` exports it and written at `path`
/// with its files: its document and the tree the export found.
fn export_model(
    files: &ClientFiles<'_>,
    found: &Found,
    name: &str,
    path: &std::path::Path,
) -> Result<(Vec<u8>, Option<Node>), String> {
    let model = read_model(found, files.layout).map_err(|error| error.to_string())?;
    let archive = found.archive.clone().unwrap_or_default();
    let part = ClientModel {
        model: &model,
        path: &found.path,
        archive: &archive,
        montage: None,
        item: ItemColor {
            model_parts: 0,
            color_no: -1,
        },
        edit: None,
        set: &[],
    };
    let (exported, tree) = client::export(files, &part, name).map_err(|error| error.to_string())?;
    write_files(path, name, &exported, &mut std::io::sink()).map_err(|error| error.to_string())?;
    Ok((exported.document, tree))
}

/// The collision file of `found` exported and written at `path` with its buffer: its
/// document.
fn export_collision(
    found: &Found,
    layer: Layer,
    name: &str,
    path: &std::path::Path,
) -> Result<Vec<u8>, String> {
    let kind = if layer == Layer::ObjectCollision {
        Kind::Object
    } else {
        Kind::Mesh
    };
    let exported = collision_export::export(&ExportSource {
        bytes: &found.bytes,
        kind,
        layout: Layout::Pc,
        stem: name,
        container: Container::Gltf,
        name,
    })
    .map_err(|error| error.0)?;
    inputs::write(path, &exported.document).map_err(|error| error.to_string())?;
    if let Some(buffer) = &exported.buffer {
        let bin = path.with_file_name(format!("{name}.bin"));
        inputs::write(&bin, buffer).map_err(|error| error.to_string())?;
    }
    Ok(exported.document)
}

/// Every node of `tree` whose key is `key` given `why` as not applied.
fn mark(tree: &mut Node, key: &ResourceKey, why: &str) {
    tree.visit_mut(&mut |node: &mut Node| {
        if &node.key == key && node.edge.is_some() {
            node.not_applied.push(why.to_owned());
        }
    });
}

/// Every node of `tree` whose key is `key` given the children and not-applied lines of the
/// tree its export found.
fn stand_for(tree: &mut Node, key: &ResourceKey, found: &Node) {
    tree.visit_mut(&mut |node: &mut Node| {
        if &node.key == key && node.edge.is_some() {
            node.children.clone_from(&found.children);
            node.not_applied.extend(found.not_applied.iter().cloned());
        }
    });
}

/// The scene of `written` at `<out>/<name>.gltf`, then its counts.
fn write_scene(
    args: &ExportArgs,
    name: &str,
    written: &[Written],
    out: &mut impl Write,
) -> Result<(), Failure> {
    let parts: Vec<Part<'_>> = written
        .iter()
        .map(|file| Part {
            name: &file.name,
            folder: &file.folder,
            document: &file.document,
            placement: Placement::Placed {
                layer: file.layer.name(),
                instances: &file.instances,
            },
            drawn: None,
        })
        .collect();
    let frame = Frame {
        name: name.to_owned(),
        matrix: Mat4::from_scale(Vec3::splat(0.01)).to_cols_array(),
    };
    let rest = |joints: &[ddon_client::character_edit::pose::SkeletonJoint]| -> Vec<Mat4> {
        joints.iter().map(|joint| joint.local).collect()
    };
    let document = scene::assemble_in(&parts, &rest, Some(frame))
        .map_err(|error| Failure::Refused(format!("{name}: {}", error.0)))?;
    let path = args.out.join(format!("{name}.gltf"));
    inputs::write(&path, &document).map_err(Failure::Output)?;
    writeln!(out, "wrote\t{}", path.display())?;
    let mut layers: BTreeMap<Layer, (usize, usize)> = BTreeMap::new();
    for file in written {
        let entry = layers.entry(file.layer).or_default();
        entry.0 += 1;
        entry.1 += file.instances.len();
    }
    for (layer, (files, places)) in layers {
        writeln!(
            out,
            "layer\t{}\tfiles {files}\tplaces {places}",
            layer.name()
        )?;
    }
    Ok(())
}
