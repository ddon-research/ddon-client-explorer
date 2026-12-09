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
use ddon_render::glam::{Mat3, Mat4, Vec2, Vec3, Vec4};
use ddon_render::{Bounds, Scene};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

mod images;

use images::Images;
pub use images::{STAGE_IMAGE_SIDE, fit_images, fitted};

/// The stage's frame: its centimetres scaled to metres.
pub const FRAME: f32 = 0.01;

/// A stage file's built scene and the precomputed hashes of its images.
#[derive(Debug, Clone)]
pub struct BuiltScene {
    /// The scene.
    pub scene: Arc<Scene>,
    /// One content hash per image in `scene.images`, for stage image deduplication.
    pub image_hashes: Vec<u64>,
}

impl BuiltScene {
    /// Wraps `scene` and precomputes its image content hashes once.
    pub fn new(scene: Arc<Scene>) -> Self {
        let image_hashes = images::image_hashes(&scene);
        Self {
            scene,
            image_hashes,
        }
    }
}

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
    /// Cached image hashes for `built`, valid when `hashed_scene` matches `Arc::as_ptr`.
    image_hashes: Vec<u64>,
    hashed_scene: usize,
}

impl StageFile {
    /// An unbuilt stage file.
    pub const fn new(layer: Layer, key: ResourceKey, entry: Option<usize>) -> Self {
        Self {
            layer,
            key,
            entry,
            built: None,
            image_hashes: Vec::new(),
            hashed_scene: 0,
        }
    }

    /// A stage file with a pre-built scene and precomputed image hashes.
    pub fn with_scene(
        layer: Layer,
        key: ResourceKey,
        entry: Option<usize>,
        scene: Arc<Scene>,
    ) -> Self {
        let mut file = Self::new(layer, key, entry);
        file.set_built(Ok(BuiltScene::new(scene)));
        file
    }

    /// Stores `built` and its precomputed image hashes on the file.
    pub fn set_built(&mut self, built: Result<BuiltScene, String>) {
        match built {
            Ok(built) => {
                self.hashed_scene = Arc::as_ptr(&built.scene).addr();
                self.image_hashes = built.image_hashes;
                self.built = Some(Ok(built.scene));
            }
            Err(why) => {
                self.hashed_scene = 0;
                self.image_hashes.clear();
                self.built = Some(Err(why));
            }
        }
    }

    /// Cached image hashes for `scene`, if `scene` matches the allocation last hashed.
    fn cached_image_hashes(&self, scene: &Arc<Scene>) -> Option<&[u64]> {
        (self.hashed_scene == Arc::as_ptr(scene).addr()
            && self.image_hashes.len() == scene.images.len())
        .then_some(self.image_hashes.as_slice())
    }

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

/// Builds `files` in parallel using bounded scoped worker threads, reporting each built scene
/// via `on_built` and periodic UI wakeups via `on_progress`.
pub(crate) fn build_batch(
    files: &[(usize, StageFile)],
    records: &Records,
    own: &str,
    cancelled: &(dyn Fn() -> bool + Sync),
    on_built: &(dyn Fn(usize, Result<BuiltScene, String>) + Sync),
    on_progress: &(dyn Fn() + Sync),
) {
    if files.is_empty() || cancelled() {
        return;
    }
    let effect = model3d::effect(records).ok();
    if files.len() == 1 {
        let (at, file) = &files[0];
        let built =
            build(records, own, effect.as_ref(), file).map(|s| BuiltScene::new(Arc::new(s)));
        on_built(*at, built);
        return;
    }
    let workers = std::thread::available_parallelism()
        .map_or(1, std::num::NonZero::get)
        .min(files.len())
        .min(8);
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while !cancelled() {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some((at, file)) = files.get(index) else {
                        break;
                    };
                    let built = build(records, own, effect.as_ref(), file)
                        .map(|s| BuiltScene::new(Arc::new(s)));
                    on_built(*at, built);
                    let finished = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if finished == 1 || finished.is_multiple_of(8) {
                        on_progress();
                    }
                }
            });
        }
    });
}

/// Whether a debounced stage combine should run now instead of waiting for more files.
pub(crate) fn debounced_ready(
    plan: &StagePlan,
    showing: &Showing,
    has_mesh: bool,
    last_combine: Option<Instant>,
    interval: Duration,
) -> bool {
    let has_shown_pending = plan
        .files
        .iter()
        .any(|file| showing.layers.contains(&file.layer) && file.built.is_none());
    let has_shown_built = plan
        .files
        .iter()
        .any(|file| showing.layers.contains(&file.layer) && matches!(&file.built, Some(Ok(_))));
    let elapsed = last_combine.is_none_or(|last| last.elapsed() >= interval);
    !has_shown_pending || (!has_mesh && has_shown_built) || elapsed
}

/// An empty stage plan used for NPC, enemy, and equipment 3D previews.
pub(crate) fn preview_plan(
    number: u32,
    own: String,
    layouts: Vec<String>,
    lines: Vec<String>,
    completeness: String,
) -> StagePlan {
    StagePlan {
        number,
        own,
        files: Vec::new(),
        placed: Vec::new(),
        layouts,
        lines,
        completeness,
    }
}

/// Collects unbuilt files for `showing` layers plus `Layer::ScrollCollision` not yet in `asked`.
pub(crate) fn pending_layer_files(
    plan: &StagePlan,
    showing: &Showing,
    asked: &mut BTreeSet<Layer>,
) -> Vec<Vec<(usize, StageFile)>> {
    let wanted: BTreeSet<Layer> = showing
        .layers
        .iter()
        .copied()
        .chain([Layer::ScrollCollision])
        .filter(|layer| !asked.contains(layer))
        .collect();
    let mut jobs = Vec::with_capacity(wanted.len());
    for layer in wanted {
        asked.insert(layer);
        let files: Vec<(usize, StageFile)> = plan
            .files
            .iter()
            .enumerate()
            .filter(|(_, file)| file.layer == layer && file.built.is_none())
            .map(|(at, file)| (at, file.clone()))
            .collect();
        jobs.push(files);
    }
    jobs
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
            let cached = file.cached_image_hashes(part);
            let shared: Vec<usize> = part
                .images
                .iter()
                .enumerate()
                .map(
                    |(at, image)| match cached.and_then(|hashes| hashes.get(at).copied()) {
                        Some(hash) => images.add_with_hash(&mut scene, image, hash),
                        None => images.add(&mut scene, image),
                    },
                )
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

/// The eight world-space corners of the placed scene at `index`, in bit order `(x: 1, y: 2, z: 4)`,
/// or `None` when the place or its built scene is absent.
pub fn placed_corners(plan: &StagePlan, index: usize) -> Option<[Vec3; 8]> {
    let placed = plan.placed.get(index)?;
    let local = plan.files.get(placed.file)?.bounds()?;
    let mut out = [Vec3::ZERO; 8];
    for (slot, corner) in out.iter_mut().zip(corners(local, placed.matrix)) {
        *slot = corner;
    }
    Some(out)
}

/// The world-space axis-aligned box holding the placed scene at `index`, or `None` when the
/// place or its built scene is absent.
pub fn placed_bounds(plan: &StagePlan, index: usize) -> Option<Bounds> {
    Bounds::of(placed_corners(plan, index)?)
}

/// The twelve edges of an eight-corner box indexed by `(x: 1, y: 2, z: 4)`.
pub const BOX_EDGES: [(usize, usize); 12] = [
    (0, 1),
    (2, 3),
    (4, 5),
    (6, 7),
    (0, 2),
    (1, 3),
    (4, 6),
    (5, 7),
    (0, 4),
    (1, 5),
    (2, 6),
    (3, 7),
];

/// Projects the twelve edges of `corners` through `view_projection`, clipping each segment to
/// the camera's near plane (`z >= 0`, `w > 0`) in normalized device coordinates (`[-1, 1]`, y up).
pub fn clip_box_edges(view_projection: Mat4, corners: [Vec3; 8]) -> Vec<[Vec2; 2]> {
    BOX_EDGES
        .into_iter()
        .filter_map(|(a, b)| clip_segment_ndc(view_projection, corners[a], corners[b]))
        .collect()
}

fn clip_segment_ndc(vp: Mat4, a: Vec3, b: Vec3) -> Option<[Vec2; 2]> {
    let c0 = vp * a.extend(1.0);
    let c1 = vp * b.extend(1.0);
    let mut t0 = 0.0_f32;
    let mut t1 = 1.0_f32;
    for (v0, v1) in [(c0.z, c1.z), (c0.w - 1.0e-6, c1.w - 1.0e-6)] {
        let dv = v1 - v0;
        if v0 < 0.0 && v1 < 0.0 {
            return None;
        }
        if dv.abs() <= 1.0e-12 {
            if v0 < 0.0 {
                return None;
            }
            continue;
        }
        let t = -v0 / dv;
        if v0 < 0.0 {
            t0 = t0.max(t);
        } else if v1 < 0.0 {
            t1 = t1.min(t);
        }
        if t0 > t1 {
            return None;
        }
    }
    let to_ndc = |c: Vec4| Vec2::new(c.x / c.w, c.y / c.w);
    Some([to_ndc(c0.lerp(c1, t0)), to_ndc(c0.lerp(c1, t1))])
}

/// The shown place under `at` (the cursor's place in a view of `aspect`, x and y from -1 to 1,
/// y up) as `orbit` sees the stage: the nearest triangle hit along the click ray, with a local
/// bounding-box broadphase so partially behind-camera and enclosing geometry pick cleanly.
pub fn pick(
    plan: &StagePlan,
    showing: &Showing,
    orbit: &Orbit,
    aspect: f32,
    at: Vec2,
) -> Option<usize> {
    if !at.is_finite() {
        return None;
    }
    let (ray_origin, ray_dir) = orbit.ray(at, aspect);
    if ray_dir == Vec3::ZERO {
        return None;
    }
    let mut best: Option<(f32, usize)> = None;
    for index in shown(plan, showing) {
        let placed = &plan.placed[index];
        let Some(Some(Ok(scene))) = plan.files.get(placed.file).map(|file| &file.built) else {
            continue;
        };
        let Some(local) = scene.bounds() else {
            continue;
        };
        if placed.matrix.determinant().abs() <= 1.0e-12 {
            continue;
        }
        let inv = placed.matrix.inverse();
        let local_origin = inv.transform_point3(ray_origin);
        let local_dir = inv.transform_vector3(ray_dir);
        let max_t = best.map_or(f32::INFINITY, |(t, _)| t);
        if !ray_hits_bounds(local_origin, local_dir, local, max_t) {
            continue;
        }
        for draw in &scene.draws {
            for &[i0, i1, i2] in draw.indices.as_chunks::<3>().0 {
                let (Ok(i0), Ok(i1), Ok(i2)) = (
                    usize::try_from(i0),
                    usize::try_from(i1),
                    usize::try_from(i2),
                ) else {
                    continue;
                };
                let (Some(v0), Some(v1), Some(v2)) = (
                    draw.vertices.get(i0),
                    draw.vertices.get(i1),
                    draw.vertices.get(i2),
                ) else {
                    continue;
                };
                let Some(t) = ray_triangle(
                    local_origin,
                    local_dir,
                    Vec3::from(v0.position),
                    Vec3::from(v1.position),
                    Vec3::from(v2.position),
                ) else {
                    continue;
                };
                if best.is_none_or(|(best_t, _)| t < best_t) {
                    best = Some((t, index));
                }
            }
        }
    }
    best.map(|(_, index)| index)
}

/// Slab intersection test for a ray `(origin, dir)` against `bounds` on `0 <= t <= max_t`.
fn ray_hits_bounds(origin: Vec3, dir: Vec3, bounds: Bounds, max_t: f32) -> bool {
    let pad = Vec3::splat((bounds.max - bounds.min).abs().max_element() * 1.0e-5 + 1.0e-4);
    let min = bounds.min - pad;
    let max = bounds.max + pad;
    let mut t_min = 0.0_f32;
    let mut t_max = max_t;
    for axis in 0..3 {
        let o = origin[axis];
        let d = dir[axis];
        let bmin = min[axis];
        let bmax = max[axis];
        if d.abs() <= 1.0e-12 {
            if o < bmin || o > bmax {
                return false;
            }
        } else {
            let inv = 1.0 / d;
            let mut t1 = (bmin - o) * inv;
            let mut t2 = (bmax - o) * inv;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            t_min = t_min.max(t1);
            t_max = t_max.min(t2);
            if t_min > t_max {
                return false;
            }
        }
    }
    t_max >= 0.0
}

/// Double-sided Möller-Trumbore ray-vs-triangle intersection returning positive ray `t`.
fn ray_triangle(origin: Vec3, dir: Vec3, v0: Vec3, v1: Vec3, v2: Vec3) -> Option<f32> {
    const BARY_EPS: f32 = 1.0e-6;
    let e1 = v1 - v0;
    let e2 = v2 - v0;
    let pvec = dir.cross(e2);
    let det = e1.dot(pvec);
    let norm_sq = e1.length_squared() * e2.length_squared() * dir.length_squared();
    if !norm_sq.is_finite() || norm_sq == 0.0 || det * det <= 1.0e-14 * norm_sq {
        return None;
    }
    let inv_det = 1.0 / det;
    let tvec = origin - v0;
    let u = tvec.dot(pvec) * inv_det;
    if !(-BARY_EPS..=1.0 + BARY_EPS).contains(&u) {
        return None;
    }
    let qvec = tvec.cross(e1);
    let v = dir.dot(qvec) * inv_det;
    if v < -BARY_EPS || u + v > 1.0 + BARY_EPS {
        return None;
    }
    let t = e2.dot(qvec) * inv_det;
    (t.is_finite() && t > 0.0).then_some(t)
}
