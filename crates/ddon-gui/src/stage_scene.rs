//! A stage drawn whole in the 3D tab, in memory: the files `stage export` places, planned from
//! the stage's dependency tree ([`ddon_export::stage::plan`]), each read as a scene once and
//! drawn at each of its places under the stage's frame, which scales its centimetres to
//! metres. Each place keeps its layer and the layout that placed it, so the layers shown and
//! the layout picked select the places drawn, and a click on the view picks a place.
//!
//! The files are built one at a time, each layer's when it is first shown, the scroll
//! collision's at once for the ground the view frames; until then a layer's places are
//! counted and not drawn. A file's images are halved to at most [`STAGE_IMAGE_SIDE`] pixels
//! a side as it is built, and an image two files hold is put on the device once.

use crate::content::Records;
use crate::model3d::{self, Kind as MeshKind, Located, Mesh};
use crate::objects::{self, Files};
use crate::orbit::Orbit;
use crate::tree::Tree;
use ddon_client::deps::ResourceKey;
use ddon_client::resolve::{Origin, Status};
use ddon_client::shader::Effect;
use ddon_export::collision;
use ddon_export::stage::{self, Layer};
use ddon_render::glam::{Mat3, Mat4, Vec2, Vec3};
use ddon_render::{Bounds, Scene};
use std::collections::BTreeSet;
use std::sync::Arc;

mod images;

use images::Images;
pub use images::{STAGE_IMAGE_SIDE, fit_images, fitted};

/// The stage's frame: its centimetres scaled to metres.
pub const FRAME: f32 = 0.01;

/// One file the stage draws, and its scene once built.
#[derive(Debug, Clone)]
pub struct StageFile {
    /// The layer it is drawn in.
    pub layer: Layer,
    /// Its key in the stage's tree.
    pub key: ResourceKey,
    /// The tree's record that holds it, where the tree shows it.
    pub entry: Option<usize>,
    /// Its scene, once built, or why it was refused.
    pub built: Option<Result<Arc<Scene>, String>>,
}

impl StageFile {
    /// The box holding its scene's vertices, once built.
    fn bounds(&self) -> Option<Bounds> {
        match &self.built {
            Some(Ok(scene)) => scene.bounds(),
            _ => None,
        }
    }
}

/// One place a file is drawn at.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// The file drawn, by its place in [`StagePlan::files`].
    pub file: usize,
    /// Its layer.
    pub layer: Layer,
    /// Where it is drawn, the stage's frame included.
    pub matrix: Mat4,
    /// Its name: the record's `mName`, or the unit's.
    pub name: String,
    /// The layout that placed it, by its path; `None` for a place no layout gave.
    pub layout: Option<String>,
    /// The layout record that placed it, by its `mID`.
    pub record: Option<i64>,
}

/// What the stage draws: its files, their places, its layouts, and each part of its tree that
/// is missing or not applied.
#[derive(Debug, Clone)]
pub struct StagePlan {
    /// The stage's number.
    pub number: u32,
    /// The archive that holds its stage info.
    pub own: String,
    /// The files drawn.
    pub files: Vec<StageFile>,
    /// Each place a file is drawn at.
    pub placed: Vec<Placed>,
    /// The layouts that place objects, by path.
    pub layouts: Vec<String>,
    /// A line per node of the tree missing or not applied.
    pub lines: Vec<String>,
    /// The tree's completeness line.
    pub completeness: String,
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
    let mut found = objects::stage(records, effect, id)?;
    let mut resolver = records.resolver();
    if let Some(archives) = &mut resolver.archives {
        archives.own = Some(&found.own);
    }
    let layouts = |key: &ResourceKey| -> stage::LayoutRead<()> {
        let bytes = resolver.lookup(key).bytes?;
        Ok((stage::records(&bytes)?, ()))
    };
    let planned = stage::plan(&mut found.tree, &layouts);
    let mut files = Vec::new();
    let mut placed = Vec::new();
    let frame = Mat4::from_scale(Vec3::splat(FRAME));
    for ((layer, key), drawn) in planned.drawn {
        let file = files.len();
        let entry = objects::entry_of(tree, &resolver.locate(&key));
        files.push(StageFile {
            layer,
            key,
            entry,
            built: None,
        });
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
    let layouts = planned
        .layouts
        .into_iter()
        .map(|layout| layout.file)
        .collect();
    let plan = StagePlan {
        number: found.number,
        own: found.own.clone(),
        files,
        placed,
        layouts,
        lines: lines(&found.tree),
        completeness: found.tree.completeness().to_string(),
    };
    Ok((plan, objects::tree_files(tree, &found.tree)))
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

/// The scene of `file`, read through the client's routes, the stage's own archive `own` first.
///
/// # Errors
///
/// The file does not read, or its export refuses it.
pub fn build(
    records: &Records,
    own: &str,
    effect: Option<&Effect>,
    file: &StageFile,
) -> Result<Scene, String> {
    let mut resolver = records.resolver();
    if let Some(archives) = &mut resolver.archives {
        archives.own = Some(own);
    }
    let key = match &file.key {
        ResourceKey::Id(id) => {
            let holder = records
                .index
                .holders_of_key(*id)
                .first()
                .ok_or_else(|| format!("no record has the resource id 0x{:016x}", id.0))?;
            ResourceKey::Path {
                type_id: holder.info.type_id,
                path: holder.info.path_text(),
            }
        }
        other => other.clone(),
    };
    let lookup = resolver.lookup(&key);
    let bytes = lookup.bytes?;
    let path = stage::path_text(&key);
    if file.layer.is_model() {
        let effect = effect.ok_or_else(|| "the client's effect file does not read".to_owned())?;
        let archive = match &lookup.origin {
            Some(Origin::OwnArchive { archive, .. } | Origin::Indexed { archive, .. }) => {
                archive.as_str()
            }
            _ => own,
        };
        let located = Located {
            path: &path,
            archive,
        };
        model3d::model_scene(&bytes, located, records, effect)
            .map(|scene| fit_images(scene, STAGE_IMAGE_SIDE))
    } else {
        let kind = if file.layer == Layer::ObjectCollision {
            collision::Kind::Object
        } else {
            collision::Kind::Mesh
        };
        let name = stage::stem(&key);
        model3d::collision_scene(&bytes, &name, kind).map(|(scene, _)| scene)
    }
}

/// What the 3D tab shows of a stage: the layers drawn, and the one layout whose objects are
/// drawn, every layout's with none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Showing {
    /// The layers drawn.
    pub layers: BTreeSet<Layer>,
    /// The layout picked, by path.
    pub layout: Option<String>,
}

impl Default for Showing {
    /// The scenery and the objects, of every layout.
    fn default() -> Self {
        Self {
            layers: BTreeSet::from([Layer::Scenery, Layer::Objects]),
            layout: None,
        }
    }
}

impl Showing {
    /// Whether `placed` is drawn.
    pub fn shows(&self, placed: &Placed) -> bool {
        self.layers.contains(&placed.layer)
            && (self.layout.is_none() || placed.layout.is_none() || placed.layout == self.layout)
    }
}

/// The places of `plan` that `showing` draws, by their place in [`StagePlan::placed`].
pub fn shown<'a>(plan: &'a StagePlan, showing: &'a Showing) -> impl Iterator<Item = usize> {
    plan.placed
        .iter()
        .enumerate()
        .filter(|(_, placed)| showing.shows(placed))
        .map(|(at, _)| at)
}

/// The files drawn where `placed` is: those of every place of the same layout record (an
/// object's model and its collision), or `placed`'s own for a place no record gave.
pub fn placed_with<'a>(
    plan: &'a StagePlan,
    placed: &'a Placed,
) -> impl Iterator<Item = &'a StageFile> {
    let mut files: Vec<usize> = plan
        .placed
        .iter()
        .filter(|other| {
            other.file == placed.file
                || (placed.record.is_some()
                    && other.record == placed.record
                    && other.layout == placed.layout)
        })
        .map(|other| other.file)
        .collect();
    files.sort_unstable();
    files.dedup();
    files.into_iter().filter_map(|file| plan.files.get(file))
}

/// The stage's mesh as `showing` draws it: each shown place's built file at its place, and a
/// line that counts what is drawn and what is still to build.
///
/// # Errors
///
/// Nothing is drawn: no place shown has a file built.
pub fn combine(plan: &StagePlan, showing: &Showing) -> Result<Mesh, String> {
    let mut scene = Scene::default();
    let mut images = Images::default();
    let mut first: Vec<Option<usize>> = vec![None; plan.files.len()];
    let (mut drawn, mut waiting, mut refused) = (0, 0, 0);
    for at in shown(plan, showing) {
        let placed = &plan.placed[at];
        let Some(file) = plan.files.get(placed.file) else {
            continue;
        };
        let part = match &file.built {
            Some(Ok(part)) => part,
            Some(Err(_)) => {
                refused += 1;
                continue;
            }
            None => {
                waiting += 1;
                continue;
            }
        };
        // A file's materials are added once, at its first place drawn; an image another file
        // added already is shared.
        let materials = *first[placed.file].get_or_insert_with(|| {
            let materials = scene.materials.len();
            let shared: Vec<usize> = part
                .images
                .iter()
                .map(|image| images.add(&mut scene, image))
                .collect();
            scene
                .materials
                .extend(part.materials.iter().cloned().map(|mut material| {
                    if let Some(texture) = &mut material.texture {
                        match shared.get(texture.image) {
                            Some(at) => texture.image = *at,
                            None => material.texture = None,
                        }
                    }
                    material
                }));
            materials
        });
        let normals = Mat3::from_mat4(placed.matrix).inverse().transpose();
        for draw in &part.draws {
            let mut draw = draw.clone();
            draw.material += materials;
            for vertex in &mut draw.vertices {
                vertex.position = placed
                    .matrix
                    .transform_point3(Vec3::from(vertex.position))
                    .into();
                vertex.normal = (normals * Vec3::from(vertex.normal))
                    .normalize_or_zero()
                    .into();
            }
            scene.draws.push(draw);
        }
        drawn += 1;
    }
    let bounds = scene.bounds().ok_or_else(|| {
        format!("nothing drawn yet: {waiting} places to build, {refused} refused")
    })?;
    let triangles: usize = scene.draws.iter().map(|draw| draw.indices.len() / 3).sum();
    let summary = format!(
        "stage {}: {drawn} places drawn, {triangles} triangles, {} images ({} shared); \
         {waiting} to build, {refused} refused",
        plan.number,
        scene.images.len(),
        images.shared,
    );
    let framed = ground(plan).unwrap_or(bounds);
    Ok(Mesh {
        kind: MeshKind::Stage,
        scene,
        bounds,
        framed,
        summary,
    })
}

/// The box holding the stage's ground: its scroll collision's places, built whether shown or
/// not; `None` before one is built.
pub fn ground(plan: &StagePlan) -> Option<Bounds> {
    Bounds::of(
        plan.placed
            .iter()
            .filter(|placed| placed.layer == Layer::ScrollCollision)
            .filter_map(|placed| {
                let local = plan.files.get(placed.file)?.bounds()?;
                Some(corners(local, placed.matrix))
            })
            .flatten(),
    )
}

/// The eight corners of `local` placed by `matrix`.
fn corners(local: Bounds, matrix: Mat4) -> impl Iterator<Item = Vec3> {
    (0..8_u8).map(move |corner| {
        let pick = |bit: u8, min: f32, max: f32| if corner & bit == 0 { min } else { max };
        matrix.transform_point3(Vec3::new(
            pick(1, local.min.x, local.max.x),
            pick(2, local.min.y, local.max.y),
            pick(4, local.min.z, local.max.z),
        ))
    })
}

/// The shown place under `at` (the cursor's place in a view of `aspect`, x and y from -1 to 1,
/// y up) as `orbit` sees the stage: of the places whose box covers `at`, the nearest.
pub fn pick(
    plan: &StagePlan,
    showing: &Showing,
    orbit: &Orbit,
    aspect: f32,
    at: Vec2,
) -> Option<usize> {
    let mut best: Option<(f32, usize)> = None;
    for index in shown(plan, showing) {
        let placed = &plan.placed[index];
        let Some(local) = plan.files.get(placed.file).and_then(StageFile::bounds) else {
            continue;
        };
        let projected: Vec<Vec3> = corners(local, placed.matrix)
            .filter_map(|corner| orbit.project(aspect, corner))
            .collect();
        if projected.len() < 8 {
            continue;
        }
        let low = projected.iter().copied().reduce(Vec3::min)?;
        let high = projected.iter().copied().reduce(Vec3::max)?;
        let covers = low.x <= at.x && at.x <= high.x && low.y <= at.y && at.y <= high.y;
        if covers && best.is_none_or(|(depth, _)| low.z < depth) {
            best = Some((low.z, index));
        }
    }
    best.map(|(_, index)| index)
}
