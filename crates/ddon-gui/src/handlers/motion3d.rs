//! 3D motion & camera players (`rMotionList`, `rCameraList`) and 3D inspection overlays for
//! `.col` (`rObjCollision`), `.nav` (`rNavigationMesh`), `.sbc` (`rCollision`), and `.mod`
//! (`rModel`).

use super::SelectionKey;
use super::geom3d::{TriangleHit, pick_triangle};
use super::motion3d_ui;
use crate::content::{Records, Selected};
use crate::model3d::{self, Framing, Mesh};
use crate::orbit::Orbit;
use crate::state::State;
use ddon_client::Layout;
use ddon_client::camera_list::{Camera as LcmCamera, CameraList, View as LcmView};
use ddon_client::collision::{Collision, CollisionVersion, MaterialInfo};
use ddon_client::core::Resource;
use ddon_client::model::{Joint, ModelFile};
use ddon_client::motion_list::{MotionList, Motions};
use ddon_client::navigation::NavigationMesh;
use ddon_client::obj_collision::{ObjCollision, Shape};
use ddon_client::pose::{self, FRAMES_PER_SECOND, Mirror, PoseOptions, RootMode, Skeleton};
use ddon_render::Camera;
use ddon_render::glam::{Mat4, Vec2, Vec3};
use eframe::egui::{Painter, Rect, Ui};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// World-space bone segments `(parent, child)`, root translation, and joint count.
pub type PoseSegments = (Vec<(Vec3, Vec3)>, Vec3, usize);

/// Summary of one clip inside an `rMotionList` (`.lmt`).
#[derive(Debug, Clone)]
pub struct MotionClipInfo {
    /// Table index in `Motions::motions`.
    pub index: usize,
    /// Animation name in `<list>_<index:03>` format.
    pub name: String,
    /// Frame count (`frame_num`).
    pub frames: u32,
    /// Track count.
    pub tracks: usize,
    /// Joint numbers referenced by this clip's tracks.
    pub joint_nos: Vec<u8>,
}

/// Cached evaluated pose segments and world matrices for [`MotionPlayer`].
#[derive(Debug, Clone)]
struct CachedPose {
    clip: usize,
    frame_bits: u32,
    root_mode: RootMode,
    mirror: Mirror,
    bound_model: Option<usize>,
    segments: Vec<(Vec3, Vec3)>,
    root_pos: Vec3,
    unmatched: usize,
    worlds: Arc<[Mat4]>,
}

/// Interactive motion list player state.
#[derive(Debug, Clone)]
pub struct MotionPlayer {
    /// Parsed `rMotionList` data.
    pub motions: Arc<Motions>,
    /// Non-null clips in table order.
    pub clips: Vec<MotionClipInfo>,
    /// Active clip index into `clips`.
    pub active_clip: usize,
    /// Current playback frame (`0.0..=frames`).
    pub frame: f32,
    /// Whether playback is advancing.
    pub playing: bool,
    /// Whether playback loops at clip end.
    pub looping: bool,
    /// Root travel vs in-place mode.
    pub root_mode: RootMode,
    /// Whether playback is mirrored.
    pub mirror: Mirror,
    /// Bound `.mod` skeleton entry index in `Tree::entries` (`None` = synthetic skeleton).
    pub bound_model: Option<usize>,
    /// Label of the bound skeleton.
    pub bound_label: String,
    /// Bound `.mod` render mesh deformed by the active skeleton pose, if available.
    pub bound_mesh: Option<Arc<Mesh>>,
    /// Active skeleton joints.
    pub joints: Vec<Joint>,
    /// Checked `ddon_client::pose::Skeleton`.
    pub skeleton: Option<Skeleton>,
    /// Filter query for the `.mod` skeleton picker.
    pub model_filter: String,
    /// Last pose evaluation error, if any.
    pub pose_error: Option<String>,
    cached_pose: Option<CachedPose>,
}

impl MotionPlayer {
    /// Builds a [`MotionPlayer`] from `bytes` with list stem `stem`.
    ///
    /// # Errors
    ///
    /// Returns an explanation if the file fails to parse or is an unsupported version.
    pub fn from_bytes(stem: &str, bytes: &[u8]) -> Result<Self, String> {
        let list = MotionList::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
        let MotionList::V67(motions) = list else {
            return Err("rMotionList version has no layout here".to_owned());
        };
        let mut clips = Vec::new();
        for (idx, slot) in motions.motions.iter().enumerate() {
            if slot.is_none() {
                continue;
            }
            if let Ok(Some(motion)) = motions.motion(idx) {
                let tracks = motion.tracks().unwrap_or_default();
                let mut joint_set = BTreeSet::new();
                for t in &tracks {
                    joint_set.insert(t.jnt_no);
                }
                clips.push(MotionClipInfo {
                    index: idx,
                    name: format!("{stem}_{idx:03}"),
                    frames: motion.frame_num,
                    tracks: tracks.len(),
                    joint_nos: joint_set.into_iter().collect(),
                });
            }
        }
        let mut player = Self {
            motions: Arc::new(motions),
            clips,
            active_clip: 0,
            frame: 0.0,
            playing: false,
            looping: true,
            root_mode: RootMode::Travel,
            mirror: Mirror::Off,
            bound_model: None,
            bound_label: "Synthetic track skeleton".to_owned(),
            bound_mesh: None,
            joints: Vec::new(),
            skeleton: None,
            model_filter: String::new(),
            pose_error: None,
            cached_pose: None,
        };
        player.rebuild_synthetic_skeleton();
        Ok(player)
    }

    /// Active clip info.
    #[must_use]
    pub fn current_clip(&self) -> Option<&MotionClipInfo> {
        self.clips.get(self.active_clip)
    }

    /// Advances playback by `dt` seconds when playing.
    pub fn advance(&mut self, dt: f32) {
        if !self.playing {
            return;
        }
        let Some(clip) = self.current_clip() else {
            return;
        };
        #[expect(clippy::cast_precision_loss, reason = "frame counts fit in f32")]
        let max_frame = clip.frames.max(1) as f32;
        self.frame += dt.max(0.0) * FRAMES_PER_SECOND;
        if self.frame >= max_frame {
            if self.looping {
                self.frame %= max_frame;
            } else {
                self.frame = max_frame;
                self.playing = false;
            }
        }
    }

    /// Binds a `.mod` skeleton from `joints` with display `label`.
    pub fn bind_joints(&mut self, entry: Option<usize>, label: String, joints: Vec<Joint>) {
        self.bound_model = entry;
        self.bound_label = label;
        self.bound_mesh = None;
        self.skeleton = Skeleton::new(&joints).ok();
        self.joints = joints;
        self.pose_error = None;
        self.cached_pose = None;
    }

    /// Binds a `.mod` skeleton and its optional renderable mesh.
    pub fn bind_model(
        &mut self,
        entry: usize,
        label: String,
        joints: Vec<Joint>,
        mesh: Option<Arc<Mesh>>,
    ) {
        self.bind_joints(Some(entry), label, joints);
        self.bound_mesh = mesh;
    }

    /// Rebuilds a synthetic hierarchical skeleton from the active clip's joint numbers so
    /// motion playback works even before a `.mod` is bound.
    pub fn rebuild_synthetic_skeleton(&mut self) {
        let nos = self
            .current_clip()
            .map_or(&[][..], |c| c.joint_nos.as_slice());
        let joints: Vec<Joint> = nos
            .iter()
            .enumerate()
            .map(|(i, &no)| Joint {
                no,
                parent: if i == 0 {
                    255
                } else {
                    u8::try_from(i - 1).unwrap_or(255)
                },
                symmetry: no,
                reserved: 0,
                radius: 4.0,
                length: 14.0,
                offset: if i == 0 {
                    [0.0, 20.0, 0.0]
                } else {
                    [0.0, 14.0, 0.0]
                },
                local: Mat4::IDENTITY.to_cols_array(),
                inverse: Mat4::IDENTITY.to_cols_array(),
            })
            .collect();
        self.bind_joints(None, "Synthetic track skeleton".to_owned(), joints);
    }

    /// Evaluates and caches the current pose's bone segments, root placement, and joint world
    /// matrices.
    pub fn evaluate_pose(&mut self) -> Option<(PoseSegments, Arc<[Mat4]>)> {
        let frame_bits = self.frame.to_bits();
        if let Some(cached) = &self.cached_pose
            && cached.clip == self.active_clip
            && cached.frame_bits == frame_bits
            && cached.root_mode == self.root_mode
            && cached.mirror == self.mirror
            && cached.bound_model == self.bound_model
        {
            return Some((
                (cached.segments.clone(), cached.root_pos, cached.unmatched),
                Arc::clone(&cached.worlds),
            ));
        }
        let clip = self.current_clip()?;
        let skeleton = self.skeleton.as_ref()?;
        let motion = match self.motions.motion(clip.index) {
            Ok(Some(m)) => m,
            Ok(None) => return None,
            Err(error) => {
                self.pose_error = Some(error.to_string());
                return None;
            }
        };
        let options = PoseOptions {
            root: self.root_mode,
            start_frame: 0.0,
            mirror: self.mirror,
        };
        match pose::evaluate(skeleton, &motion, self.frame, &options) {
            Ok(evaluated) => {
                self.pose_error = None;
                let mut segments = Vec::new();
                for (idx, joint) in self.joints.iter().enumerate() {
                    let Some(world) = evaluated.worlds.get(idx) else {
                        continue;
                    };
                    let pos = world.w_axis.truncate();
                    let parent_idx = usize::from(joint.parent);
                    if let Some(parent_world) = evaluated.worlds.get(parent_idx) {
                        segments.push((parent_world.w_axis.truncate(), pos));
                    } else {
                        segments.push((evaluated.placement.translation, pos));
                    }
                }
                let root_pos = evaluated.placement.translation;
                let unmatched = evaluated.unmatched.len();
                let worlds: Arc<[Mat4]> = Arc::from(evaluated.worlds);
                self.cached_pose = Some(CachedPose {
                    clip: self.active_clip,
                    frame_bits,
                    root_mode: self.root_mode,
                    mirror: self.mirror,
                    bound_model: self.bound_model,
                    segments: segments.clone(),
                    root_pos,
                    unmatched,
                    worlds: Arc::clone(&worlds),
                });
                Some(((segments, root_pos, unmatched), worlds))
            }
            Err(error) => {
                self.pose_error = Some(error.to_string());
                None
            }
        }
    }

    /// Evaluates the current pose's world-space bone segments `(parent_pos, child_pos)` and
    /// root placement matrix.
    pub fn evaluate_segments(&mut self) -> Option<PoseSegments> {
        self.evaluate_pose().map(|(segments, _)| segments)
    }

    /// World-space joint matrices for deforming [`Self::bound_mesh`], if a model is bound.
    pub fn current_pose_worlds(&mut self) -> Option<Arc<[Mat4]>> {
        self.bound_mesh.as_ref()?;
        self.evaluate_pose().map(|(_, worlds)| worlds)
    }
}

/// Interactive camera cut player state (`rCameraList`, `.lcm`).
#[derive(Debug, Clone)]
pub struct CameraPlayer {
    /// Cut display names (`<list>_<slot:03>`).
    pub names: Vec<String>,
    /// Parsed camera cuts.
    pub cameras: Vec<LcmCamera>,
    /// Active cut index.
    pub active_cut: usize,
    /// Current frame.
    pub frame: f32,
    /// Whether playback is advancing.
    pub playing: bool,
    /// Whether playback loops.
    pub looping: bool,
    /// Whether to snap the 3D viewport orbit to preview from the active cut camera.
    pub preview_from_cut: bool,
}

impl CameraPlayer {
    /// Builds a [`CameraPlayer`] from `bytes` with list stem `stem`.
    ///
    /// # Errors
    ///
    /// Returns an explanation if the file fails to parse or is an unsupported version.
    pub fn from_bytes(stem: &str, bytes: &[u8]) -> Result<Self, String> {
        let list = CameraList::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
        let CameraList::V5(cams) = list else {
            return Err("rCameraList version has no layout here".to_owned());
        };
        let names = cams
            .cameras
            .iter()
            .map(|c| format!("{stem}_{:03}", c.slot))
            .collect();
        Ok(Self {
            names,
            cameras: cams.cameras,
            active_cut: 0,
            frame: 0.0,
            playing: false,
            looping: true,
            preview_from_cut: false,
        })
    }

    /// Active camera cut.
    #[must_use]
    pub fn current(&self) -> Option<&LcmCamera> {
        self.cameras.get(self.active_cut)
    }

    /// Evaluates the active cut at [`Self::frame`].
    #[must_use]
    pub fn current_view(&self) -> Option<LcmView> {
        self.current()?.view(self.frame).ok()
    }

    /// Advances playback by `dt` seconds when playing.
    pub fn advance(&mut self, dt: f32) {
        if !self.playing {
            return;
        }
        let Some(cut) = self.current() else {
            return;
        };
        #[expect(clippy::cast_precision_loss, reason = "frame counts fit in f32")]
        let max_frame = cut.frame_num.saturating_sub(1).max(1) as f32;
        self.frame += dt.max(0.0) * FRAMES_PER_SECOND;
        if self.frame >= max_frame {
            if self.looping {
                self.frame %= max_frame;
            } else {
                self.frame = max_frame;
                self.playing = false;
            }
        }
    }
}

/// Interactive inspection state for `.sbc` (`rCollision`) meshes.
#[derive(Debug, Clone)]
pub struct CollisionOverlay {
    /// Part indices present in the mesh.
    pub parts: Vec<usize>,
    /// Visibility map `part_index -> visible`.
    pub visible_parts: BTreeMap<usize, bool>,
    /// Collision materials table (`MaterialInfo`) with triangle counts.
    pub materials: Vec<(usize, MaterialInfo, usize)>,
    /// Last triangle picked by clicking on the 3D viewport.
    pub picked: Option<TriangleHit>,
}

impl CollisionOverlay {
    /// Builds collision overlay metadata from `.sbc` `bytes`.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let col = Collision::read(bytes, Layout::Pc).ok()?;
        let parts_data = col.parts().ok()?;
        let raw_mats = match &col.version {
            CollisionVersion::V2011120600(mesh) => mesh.materials.as_slice(),
            CollisionVersion::Unknown { .. } => &[],
        };
        let mut counts = BTreeMap::<usize, usize>::new();
        for part in &parts_data {
            for tri in &part.triangles {
                *counts.entry(usize::from(tri.material)).or_insert(0) += 1;
            }
        }
        let parts: Vec<usize> = (0..parts_data.len()).collect();
        let visible_parts = parts.iter().map(|&p| (p, true)).collect();
        let materials = raw_mats
            .iter()
            .enumerate()
            .map(|(i, m)| (i, *m, counts.get(&i).copied().unwrap_or(0)))
            .collect();
        Some(Self {
            parts,
            visible_parts,
            materials,
            picked: None,
        })
    }
}

/// Interactive inspection state for `.mod` (`rModel`) bone hierarchy and part visibility.
#[derive(Debug, Clone)]
pub struct ModelOverlay {
    /// Joints in file order.
    pub joints: Vec<Joint>,
    /// World positions of each joint in bind pose.
    pub bind_positions: Vec<Vec3>,
    /// Part numbers from `Model::parts` (or primitive indices when `parts` is empty).
    pub part_ids: Vec<usize>,
    /// Visibility map `part_id -> visible`.
    pub visible_parts: BTreeMap<usize, bool>,
    /// Whether to draw the skeleton bone overlay over the 3D viewport.
    pub show_bones: bool,
    /// Optional highlighted joint index.
    pub selected_joint: Option<usize>,
}

impl ModelOverlay {
    /// Builds model overlay metadata from `.mod` `bytes`.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let ModelFile::V210(model) = ModelFile::read(bytes, Layout::Pc).ok()? else {
            return None;
        };
        let mut bind_positions = vec![Vec3::ZERO; model.joints.len()];
        let mut worlds = vec![Mat4::IDENTITY; model.joints.len()];
        for (idx, joint) in model.joints.iter().enumerate() {
            let local = Mat4::from_translation(Vec3::from_array(joint.offset));
            let parent = usize::from(joint.parent);
            let world = if parent < idx {
                worlds[parent] * local
            } else {
                local
            };
            worlds[idx] = world;
            bind_positions[idx] = world.w_axis.truncate();
        }
        let mut part_set = BTreeSet::new();
        for (i, part) in model.parts.iter().enumerate() {
            part_set.insert(usize::try_from(part.no).unwrap_or(i));
        }
        if part_set.is_empty() {
            for i in 0..model.primitives.len() {
                part_set.insert(i);
            }
        }
        let part_ids: Vec<usize> = part_set.into_iter().collect();
        let visible_parts = part_ids.iter().map(|&p| (p, true)).collect();
        Some(Self {
            joints: model.joints,
            bind_positions,
            part_ids,
            visible_parts,
            show_bones: false,
            selected_joint: None,
        })
    }
}

/// Summary overlay for `.col` (`rObjCollision`).
#[derive(Debug, Clone)]
pub struct ObjCollisionOverlay {
    /// All parsed collision shapes.
    pub shapes: Vec<Shape>,
    /// Visibility per node index.
    pub visible_nodes: BTreeMap<usize, bool>,
}

/// Summary overlay for `.nav` (`rNavigationMesh`).
#[derive(Debug, Clone)]
pub struct NavOverlay {
    /// Mesh name.
    pub name: String,
    /// Vertex count.
    pub vertices: usize,
    /// Polygon node count.
    pub nodes: usize,
    /// Area count.
    pub areas: usize,
    /// Show walkable polygons.
    pub show_walkable: bool,
    /// Show disconnected polygons.
    pub show_disconnected: bool,
}

pub use super::effects_3d::EffectPlayer;

/// Active 3D handler overlay for the selected record.
#[derive(Debug, Clone)]
pub enum Active3d {
    /// `rMotionList` player.
    Motion(Box<MotionPlayer>),
    /// `rCameraList` cut player.
    Camera(Box<CameraPlayer>),
    /// `rCollision` part checklist, material legend, and triangle picker.
    Collision(Box<CollisionOverlay>),
    /// `rModel` bone hierarchy and part visibility toggles.
    Model(Box<ModelOverlay>),
    /// `rObjCollision` shape breakdown.
    ObjCollision(Box<ObjCollisionOverlay>),
    /// `rNavigationMesh` summary and layer toggles.
    Navigation(Box<NavOverlay>),
    /// Effect billboard/emitter player.
    Effect(Box<EffectPlayer>),
}

/// Persistent 3D overlay/player state owned by [`super::HandlerState`].
#[derive(Default)]
pub struct Scene3dState {
    key: Option<SelectionKey>,
    /// Active overlay for the selected 3D record.
    pub active: Option<Active3d>,
    /// Cached filtered mesh when part/node visibility hides some draws.
    filtered_mesh: Option<(u64, Arc<Mesh>)>,
    /// Revision incremented whenever a visibility toggle changes.
    filter_rev: u64,
}

impl Scene3dState {
    /// Synchronizes 3D overlay state with `selected`.
    pub fn ensure(&mut self, selected: &Selected) {
        let key = SelectionKey::of(selected);
        if self.key.as_ref() == Some(&key) {
            return;
        }
        self.key = Some(key);
        self.filtered_mesh = None;
        self.filter_rev = 0;
        let Ok(bytes) = &selected.bytes else {
            self.active = None;
            return;
        };
        let stem = selected
            .entry
            .path
            .rsplit('\\')
            .next()
            .unwrap_or(&selected.entry.path);
        self.active = match selected.entry.class {
            "rMotionList" => MotionPlayer::from_bytes(stem, bytes)
                .ok()
                .map(|p| Active3d::Motion(Box::new(p))),
            "rCameraList" => CameraPlayer::from_bytes(stem, bytes)
                .ok()
                .map(|p| Active3d::Camera(Box::new(p))),
            "rCollision" => {
                CollisionOverlay::from_bytes(bytes).map(|c| Active3d::Collision(Box::new(c)))
            }
            "rModel" => ModelOverlay::from_bytes(bytes).map(|m| Active3d::Model(Box::new(m))),
            "rObjCollision" => ObjCollision::read(bytes, Layout::Pc)
                .ok()
                .and_then(|c| c.shapes().ok())
                .map(|shapes| {
                    let visible_nodes = shapes.iter().map(|s| (s.node, true)).collect();
                    Active3d::ObjCollision(Box::new(ObjCollisionOverlay {
                        shapes,
                        visible_nodes,
                    }))
                }),
            "rNavigationMesh" => NavigationMesh::read(bytes, Layout::Pc)
                .ok()
                .and_then(|n| n.mesh().cloned())
                .map(|m| {
                    Active3d::Navigation(Box::new(NavOverlay {
                        name: String::from_utf8_lossy(m.name.as_bytes()).into_owned(),
                        vertices: m.vertices.positions.len(),
                        nodes: m.nodes.len(),
                        areas: m.path_base.areas.len(),
                        show_walkable: true,
                        show_disconnected: true,
                    }))
                }),
            "rEffectList" | "rEffectProvider" | "rEffectAnim" | "rEffect2D" | "rEffectStrip" => {
                EffectPlayer::from_bytes(selected.entry.class, Arc::clone(bytes))
                    .ok()
                    .map(|p| Active3d::Effect(Box::new(p)))
            }
            _ => None,
        };
    }

    /// Returns `base`, a bound motion model mesh, or a cached filtered copy reflecting part/node
    /// visibility toggles.
    #[must_use]
    pub fn effective_mesh(&mut self, base: &Arc<Mesh>) -> Arc<Mesh> {
        if let Some(Active3d::Motion(player)) = &self.active
            && let Some(bound) = &player.bound_mesh
        {
            return Arc::clone(bound);
        }
        let hidden = self.hidden_mesh_ids();
        if hidden.is_empty() {
            return Arc::clone(base);
        }
        if let Some((rev, cached)) = &self.filtered_mesh
            && *rev == self.filter_rev
        {
            return Arc::clone(cached);
        }
        let scene = base.scene.retain_draws(|d| !hidden.contains(&d.mesh));
        let mesh = Arc::new(Mesh {
            kind: base.kind,
            scene,
            bounds: base.bounds,
            framed: base.framed,
            summary: base.summary.clone(),
        });
        self.filtered_mesh = Some((self.filter_rev, Arc::clone(&mesh)));
        mesh
    }

    /// World-space joint transforms for the active skinned pose, if a motion player has a
    /// bound model mesh.
    pub fn active_pose(&mut self) -> Option<Arc<[Mat4]>> {
        if let Some(Active3d::Motion(player)) = &mut self.active {
            player.current_pose_worlds()
        } else {
            None
        }
    }

    /// Active 3D billboard batch when previewing an effect resource.
    #[must_use]
    pub fn active_billboards(&self) -> Option<Arc<ddon_render::BillboardBatch>> {
        if let Some(Active3d::Effect(player)) = &self.active {
            Some(Arc::clone(&player.batch))
        } else {
            None
        }
    }

    fn hidden_mesh_ids(&self) -> BTreeSet<usize> {
        let mut hidden = BTreeSet::new();
        match &self.active {
            Some(Active3d::Collision(col)) => {
                for (&part, &vis) in &col.visible_parts {
                    if !vis {
                        hidden.insert(part);
                    }
                }
            }
            Some(Active3d::Model(m)) => {
                for (idx, (&_part, &vis)) in m.visible_parts.iter().enumerate() {
                    if !vis {
                        hidden.insert(idx);
                    }
                }
            }
            Some(Active3d::ObjCollision(col)) => {
                for (&node, &vis) in &col.visible_nodes {
                    if !vis {
                        hidden.insert(node);
                    }
                }
            }
            Some(Active3d::Navigation(nav)) => {
                if !nav.show_walkable {
                    hidden.insert(0);
                }
                if !nav.show_disconnected {
                    hidden.insert(1);
                }
            }
            _ => {}
        }
        hidden
    }

    /// Handles a primary click on the 3D canvas (triangle pick for `.sbc`).
    pub fn handle_click(&mut self, mesh: &Mesh, camera: &Camera, ndc: Vec2) {
        if let Some(Active3d::Collision(col)) = &mut self.active {
            col.picked = pick_triangle(&mesh.scene, camera, ndc);
        }
    }

    /// Marks the filtered mesh cache dirty so the next frame rebuilds visible draws.
    pub fn mark_filter_dirty(&mut self) {
        self.filter_rev = self.filter_rev.wrapping_add(1);
    }

    /// Loads an `rModel` from `tree` and binds its joints and renderable mesh to the active
    /// motion player, returning the bound mesh's framing when built.
    pub fn bind_model_from_tree(
        &mut self,
        entry_idx: usize,
        label: String,
        tree: &crate::tree::Tree,
        records: &Records,
    ) -> Option<Framing> {
        let entry = tree.entries.get(entry_idx)?;
        let bytes = records.read_held(&entry.held).ok()?;
        let ModelFile::V210(model) = ModelFile::read(&bytes, Layout::Pc).ok()? else {
            return None;
        };
        let mesh = crate::objects::build_entry_mesh(records, tree, entry_idx)
            .ok()
            .map(Arc::new);
        let framing = mesh.as_ref().map(|m| m.framing());
        if let Some(Active3d::Motion(player)) = &mut self.active {
            player.bind_model(entry_idx, label, model.joints, mesh);
        }
        framing
    }

    /// Renders compact controls above the 3D canvas and advances animation clocks when playing.
    pub fn draw_controls(&mut self, state: &State, orbit: &mut Option<Orbit>, ui: &mut Ui) {
        motion3d_ui::draw_controls(self, state, orbit, ui);
    }

    /// Paints live 3D overlays over the viewport `rect`.
    pub fn paint_overlay(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        motion3d_ui::paint_overlay(self, painter, rect, camera);
    }
}

/// Returns whether `class` is supported by the 3D viewport and overlays.
#[must_use]
pub fn shows_3d_overlay(class: &str) -> bool {
    model3d::shows(class)
}
