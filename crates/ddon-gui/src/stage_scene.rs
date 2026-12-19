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
use ddon_client::deps::ResourceKey;
use ddon_client::resolve::Origin;
use ddon_client::shader::Effect;
use ddon_export::collision;
use ddon_export::stage::{self, Layer};
use ddon_render::glam::{Mat3, Mat4, Vec2, Vec3, Vec4};
use ddon_render::plan::SceneLight;
use ddon_render::{Bounds, Scene, Texture};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

mod edit;
mod images;
mod instanced;
mod pick;
mod plan;
mod zone_overlay;

pub use edit::{
    PlacedTransform, apply_placed_transform, compose_stage_matrix, decompose_stage_matrix,
    draw_picked_transform_ui, update_placed_transform_live, write_transform_to_coord,
};
use images::Images;
pub use images::{STAGE_IMAGE_SIDE, fit_images, fitted};
pub use instanced::{InstancedStage, StageInstance};
pub use pick::pick;
pub use plan::{
    StagePlanMeta, load_layouts, load_layouts_detailed, plan, plan_detailed, plan_with,
};
pub use zone_overlay::{build_zone_wire_overlay, load_stage_zones};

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

/// Which sibling sector archives are enabled for a multi-sector stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SectorFilter {
    /// Only base-stage files (`sector.is_none()`).
    #[default]
    BaseOnly,
    /// Base stage plus one specific sibling sector archive by its index.
    One(u32),
    /// Base stage plus all discovered sibling sector archives.
    All,
}

impl SectorFilter {
    /// Whether a file belonging to `sector` (`None` = base stage) is enabled by this filter.
    #[must_use]
    pub const fn matches(self, sector: Option<u32>) -> bool {
        match (self, sector) {
            (_, None) | (Self::All, Some(_)) => true,
            (Self::BaseOnly, Some(_)) => false,
            (Self::One(wanted), Some(actual)) => wanted == actual,
        }
    }
}

#[derive(Debug)]
struct CachedSceneBvh {
    scene: Weak<Scene>,
    bvh: Option<Arc<pick::SceneBvh>>,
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
    /// Sibling sector index when the file originates from `<stage>_<NN>.arc`, else `None`.
    pub sector: Option<u32>,
    /// Its scene, once built, or why it was refused.
    pub built: Option<Result<Arc<Scene>, String>>,
    /// Cached image hashes for `built`, valid when `hashed_scene` matches `Arc::as_ptr`.
    image_hashes: Vec<u64>,
    hashed_scene: usize,
    /// Lazily built ray-picking BVH for `built`.
    bvh: Option<Arc<Mutex<Option<CachedSceneBvh>>>>,
}

impl StageFile {
    /// An unbuilt stage file.
    pub const fn new(layer: Layer, key: ResourceKey, entry: Option<usize>) -> Self {
        Self {
            layer,
            key,
            entry,
            sector: None,
            built: None,
            image_hashes: Vec::new(),
            hashed_scene: 0,
            bvh: None,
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
                self.bvh = Some(Arc::new(Mutex::new(None)));
            }
            Err(why) => {
                self.hashed_scene = 0;
                self.image_hashes.clear();
                self.built = Some(Err(why));
                self.bvh = None;
            }
        }
    }

    /// Returns the cached ray-picking BVH for `scene`, building it lazily on first query.
    fn scene_bvh(&self, scene: &Arc<Scene>) -> Option<Arc<pick::SceneBvh>> {
        let Some(slot) = &self.bvh else {
            return pick::SceneBvh::build(scene).map(Arc::new);
        };
        let weak = Arc::downgrade(scene);
        if let Ok(guard) = slot.lock()
            && let Some(cached) = guard.as_ref()
            && Weak::ptr_eq(&cached.scene, &weak)
        {
            return cached.bvh.clone();
        }
        let built = pick::SceneBvh::build(scene).map(Arc::new);
        if let Ok(mut guard) = slot.lock() {
            *guard = Some(CachedSceneBvh {
                scene: weak,
                bvh: built.clone(),
            });
        }
        built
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

/// Whether a stage's layout placement archives (`lot`) are resolved or deferred on demand.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StageLayoutsState {
    /// Layout archives are already included in [`StagePlan::files`] and [`StagePlan::placed`].
    #[default]
    Loaded,
    /// Layout archives were skipped on initial open and can be loaded on demand.
    Deferred {
        /// Number of layout entries available in the archive index.
        available: usize,
    },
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
    /// Whether layout archives are loaded or deferred.
    pub layouts_state: StageLayoutsState,
    /// A line per node of the tree missing or not applied.
    pub lines: Vec<String>,
    /// The tree's completeness line.
    pub completeness: String,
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
    build_with_loaded(records, own, &[], effect, file)
}

/// The scene of `file`, read through the client's routes with `own` and `loaded` sector
/// archives searched first.
///
/// # Errors
///
/// The file does not read, or its export refuses it.
pub(crate) fn build_with_loaded(
    records: &Records,
    own: &str,
    loaded: &[String],
    effect: Option<&Effect>,
    file: &StageFile,
) -> Result<Scene, String> {
    let mut resolver = records.resolver_for(Some(own));
    if !loaded.is_empty() {
        resolver.loaded = loaded.to_vec();
    }
    let lookup = resolver.lookup(&file.key);
    let bytes = lookup.bytes.map_err(|e| e.to_string())?;
    let path = match &file.key {
        ResourceKey::Id(id) => records
            .id_path(*id, lookup.origin.as_ref())
            .unwrap_or_else(|| stage::path_text(&file.key)),
        other => stage::path_text(other),
    };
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
        model3d::model_scene_with(&bytes, located, records, effect, Some(STAGE_IMAGE_SIDE))
            .map(|scene| fit_images(scene, STAGE_IMAGE_SIDE))
    } else {
        let kind = if file.layer == Layer::ObjectCollision {
            collision::Kind::Object
        } else {
            collision::Kind::Mesh
        };
        let name = path.rsplit('\\').next().unwrap_or(&path);
        model3d::stage_collision_scene(&bytes, name, kind).map(|(scene, _)| scene)
    }
}

/// Builds `files` in parallel using bounded scoped worker threads, reporting each built scene
/// via `on_built` and periodic UI wakeups via `on_progress`.
pub(crate) fn build_batch(
    files: &[(usize, StageFile)],
    records: &Records,
    own: &str,
    loaded: &[String],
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
        let built = build_with_loaded(records, own, loaded, effect.as_ref(), file)
            .map(|s| BuiltScene::new(Arc::new(s)));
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
                    let built = build_with_loaded(records, own, loaded, effect.as_ref(), file)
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
        layouts_state: StageLayoutsState::Loaded,
        lines,
        completeness,
    }
}

/// Collects unbuilt files for `showing` layers plus `Layer::ScrollCollision` matching
/// `sector_filter` that are not yet in `asked`.
pub(crate) fn pending_layer_files(
    plan: &StagePlan,
    showing: &Showing,
    sector_filter: SectorFilter,
    asked: &mut BTreeSet<usize>,
) -> Vec<Vec<(usize, StageFile)>> {
    let wanted: BTreeSet<Layer> = showing
        .layers
        .iter()
        .copied()
        .chain([Layer::ScrollCollision])
        .collect();
    let mut jobs = Vec::with_capacity(wanted.len());
    for layer in wanted {
        let mut files = Vec::new();
        for (at, file) in plan.files.iter().enumerate() {
            if file.layer == layer
                && file.built.is_none()
                && sector_filter.matches(file.sector)
                && asked.insert(at)
            {
                files.push((at, file.clone()));
            }
        }
        if !files.is_empty() {
            jobs.push(files);
        }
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

/// Builds an [`InstancedStage`] and lightweight summary [`Mesh`] without vertex merging.
///
/// # Errors
///
/// Nothing is drawn yet for `showing`.
pub fn build_instanced(
    stage_id: u64,
    plan: &StagePlan,
    showing: &Showing,
) -> Result<(InstancedStage, Mesh), String> {
    build_instanced_with(stage_id, plan, showing, SectorFilter::All, &[])
}

/// Builds an [`InstancedStage`] filtered by `sector_filter` and attaches `lights` to the summary
/// mesh's [`Scene`].
///
/// # Errors
///
/// Nothing is drawn yet for `showing` and `sector_filter`.
pub fn build_instanced_with(
    stage_id: u64,
    plan: &StagePlan,
    showing: &Showing,
    sector_filter: SectorFilter,
    lights: &[SceneLight],
) -> Result<(InstancedStage, Mesh), String> {
    let (mut instanced, mut mesh) = InstancedStage::build(stage_id, plan, showing)?;
    if sector_filter != SectorFilter::All {
        instanced.instances.retain(|inst| {
            plan.placed
                .get(inst.placed_index)
                .and_then(|placed| plan.files.get(placed.file))
                .is_some_and(|file| sector_filter.matches(file.sector))
        });
        mesh = instanced.set_showing(showing)?;
    }
    mesh.scene.lights = lights.to_vec();
    Ok((instanced, mesh))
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
        let materials = *first[placed.file]
            .get_or_insert_with(|| add_file_materials(&mut scene, &mut images, file, part));
        append_placed_draws(&mut scene, part, placed.matrix, materials);
        drawn += 1;
    }
    let bounds = scene.bounds().ok_or_else(|| {
        format!("nothing drawn yet: {waiting} places to build, {refused} refused")
    })?;
    let stats = scene.stats();
    let summary = format!(
        "stage {}: {drawn} places drawn, {} triangles, {} images ({} shared); \
         {waiting} to build, {refused} refused",
        plan.number, stats.triangles, stats.images, images.shared,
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

fn add_file_materials<'a>(
    scene: &mut Scene,
    images: &mut Images<'a>,
    file: &StageFile,
    part: &'a Arc<Scene>,
) -> usize {
    let materials = scene.materials.len();
    let cached = file.cached_image_hashes(part);
    let shared: Vec<usize> = part
        .images
        .iter()
        .enumerate()
        .map(
            |(at, image)| match cached.and_then(|hashes| hashes.get(at).copied()) {
                Some(hash) => images.add_with_hash(scene, image, hash),
                None => images.add_with_hash(scene, image, images::hash_scene_image(part, at)),
            },
        )
        .collect();
    let remap = |slot: &mut Option<Texture>| {
        if let Some(texture) = slot {
            match shared.get(texture.image) {
                Some(at) => texture.image = *at,
                None => *slot = None,
            }
        }
    };
    scene
        .materials
        .extend(part.materials.iter().cloned().map(|mut material| {
            remap(&mut material.texture);
            remap(&mut material.normal_texture);
            remap(&mut material.specular_texture);
            remap(&mut material.emissive_texture);
            remap(&mut material.extended.albedo_ex_texture);
            remap(&mut material.extended.normal_ex_texture);
            remap(&mut material.extended.albedo_blend_texture);
            remap(&mut material.extended.lightmap_texture);
            material
        }));
    materials
}

fn append_placed_draws(scene: &mut Scene, part: &Scene, matrix: Mat4, material_offset: usize) {
    let linear = Mat3::from_mat4(matrix);
    let normals = linear.inverse().transpose();
    let det_sign = if linear.determinant() < 0.0 {
        -1.0
    } else {
        1.0
    };
    for draw in &part.draws {
        let mut draw = draw.clone();
        draw.material += material_offset;
        draw.skin = None;
        draw.node = None;
        draw.variant_materials.clear();
        for vertex in &mut draw.vertices {
            vertex.position = matrix.transform_point3(Vec3::from(vertex.position)).into();
            vertex.normal = (normals * Vec3::from(vertex.normal))
                .normalize_or_zero()
                .into();
            let t = (linear * Vec3::new(vertex.tangent[0], vertex.tangent[1], vertex.tangent[2]))
                .normalize_or(Vec3::X);
            vertex.tangent = [t.x, t.y, t.z, vertex.tangent[3] * det_sign];
        }
        scene.draws.push(draw);
    }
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
