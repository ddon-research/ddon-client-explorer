//! Live in-memory cutscene runtime for `rScheduler` events: resolves actors, models,
//! skeletons, `.lmt` motions, `.lcm` cameras, lights, optional stage geometry, and `.gmd`
//! subtitles without writing glTF files to disk, and evaluates frame-by-frame scene state.

mod load;

use super::subtitles::Subtitles;
use super::{EventError, Source, StageContext};
use ddon_client::camera_list::Cameras;
use ddon_client::event::EventRequest;
use ddon_client::model::Joint;
use ddon_client::motion_list::Motions;
use ddon_client::pose::{self, Mirror, PoseOptions, RootMode, Skeleton};
use ddon_client::scheduler::Schedule;
use glam::{Mat4, Quat, Vec3};

/// Light classification for a live event light unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightKind {
    /// Omnidirectional point light.
    Point,
    /// Cone spotlight.
    Spot,
    /// Infinite / directional light.
    Directional,
}

/// Camera cut segment on the scheduler timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveCut {
    /// Inclusive timeline start frame.
    pub start_frame: u32,
    /// Exclusive timeline end frame.
    pub end_frame: u32,
    /// Slot index inside [`LiveCamera::cameras`].
    pub slot: u16,
}

/// Resolved animated camera unit (`uOfsMotionCamera`) for live evaluation.
#[derive(Clone, Debug)]
pub struct LiveCamera {
    /// Unit name on the scheduler track.
    pub unit_name: String,
    /// Parsed `rCameraList` camera cuts.
    pub cameras: Cameras,
    /// Ordered timeline cut segments.
    pub cuts: Vec<LiveCut>,
    /// `mFrame` start offsets by timeline frame.
    pub frame_keys: Vec<(u32, f32)>,
    /// `mSpeed` multipliers by timeline frame.
    pub speed_keys: Vec<(u32, f32)>,
    /// Near clip plane in centimetres.
    pub near: f32,
    /// Optional far clip plane in centimetres.
    pub far: Option<f32>,
}

/// Resolved actor unit (`uDDOActorModel*`) with optional GLB mesh, skeleton, and `.lmt` motions.
#[derive(Clone, Debug)]
pub struct LiveActor {
    /// Unit name on the scheduler track.
    pub unit_name: String,
    /// DTI class (`uDDOActorModelPl`, `uDDOActorModel`, `uDDOActorModelEm`).
    pub class: String,
    /// Self-contained GLB model bytes ready for `ddon_render::Scene::read`.
    pub model_glb: Option<Vec<u8>>,
    /// Model skeleton joints when available.
    pub joints: Vec<Joint>,
    /// Timeline `(frame, motion_index)` triggers from `mMotionNo`.
    pub motion_keys: Vec<(u32, i32)>,
    /// Placement translation keys in centimetres.
    pub pos_keys: Vec<(u32, [f32; 3])>,
    /// Placement rotation quaternion keys `[x, y, z, w]`.
    pub rot_keys: Vec<(u32, [f32; 4])>,
    /// Placement scale `[x, y, z]`.
    pub scale: [f32; 3],
    pub(super) skeleton: Option<Skeleton>,
    pub(super) motions: Option<Motions>,
}

/// Resolved punctual/directional light unit for live evaluation.
#[derive(Clone, Debug)]
pub struct LiveLight {
    /// Unit name on the scheduler track.
    pub unit_name: String,
    /// DTI class name.
    pub class: String,
    /// Point, spot, or directional kind.
    pub kind: LightKind,
    /// Normalized linear RGB colour.
    pub color: [f32; 3],
    /// Light intensity multiplier.
    pub intensity: f32,
    /// Optional attenuation range in centimetres.
    pub range: Option<f32>,
    /// Animated world position keys in centimetres.
    pub pos_keys: Vec<(u32, [f32; 3])>,
    /// Animated orientation quaternion keys `[x, y, z, w]`.
    pub rot_keys: Vec<(u32, [f32; 4])>,
    /// Visibility (`Draw`) keys by frame.
    pub draw_keys: Vec<(u32, bool)>,
}

/// Loaded live event scene capable of frame-by-frame evaluation without disk I/O.
#[derive(Clone, Debug)]
pub struct LiveEvent {
    /// Event or schedule display name.
    pub name: String,
    /// Timeline frame count (`frame_max`).
    pub frame_max: u32,
    /// Resolved actors in schedule order.
    pub actors: Vec<LiveActor>,
    /// Resolved motion cameras in schedule order.
    pub cameras: Vec<LiveCamera>,
    /// Resolved light units in schedule order.
    pub lights: Vec<LiveLight>,
    /// Extracted `.gmd` subtitle cues when present.
    pub subtitles: Option<Subtitles>,
    /// Optional assembled stage GLB bytes when `StageContext::Include` was requested.
    pub stage_glb: Option<Vec<u8>>,
    /// Non-fatal resolution notes.
    pub notes: Vec<String>,
}

/// Evaluated actor transform and skeleton pose at a specific timeline frame.
#[derive(Clone, Debug)]
pub struct EvaluatedActor {
    /// Unit name.
    pub unit_name: String,
    /// DTI class name.
    pub class: String,
    /// Evaluated placement translation in centimetres.
    pub translation: [f32; 3],
    /// Evaluated placement rotation quaternion `[x, y, z, w]`.
    pub rotation: [f32; 4],
    /// Placement scale `[x, y, z]`.
    pub scale: [f32; 3],
    /// Column-major 4x4 placement world matrix.
    pub world_matrix: [f32; 16],
    /// Active motion index in the actor's `.lmt`, if triggered at or before this frame.
    pub motion_index: Option<usize>,
    /// Local frame inside the active motion clip.
    pub motion_frame: f32,
    /// Evaluated local-to-skeleton joint matrices (column-major `[f32; 16]`).
    pub joint_worlds: Vec<[f32; 16]>,
    /// World-space bone segments `(parent, child)` in centimetres for overlay rendering.
    pub bone_segments: Vec<([f32; 3], [f32; 3])>,
}

/// Evaluated camera view at a specific timeline frame.
#[derive(Clone, Debug, PartialEq)]
pub struct EvaluatedCamera {
    /// Camera unit name.
    pub unit_name: String,
    /// Active `rCameraList` cut slot.
    pub cut_slot: u16,
    /// Camera eye position in centimetres.
    pub eye: [f32; 3],
    /// Camera look-at target in centimetres.
    pub target: [f32; 3],
    /// Camera up vector.
    pub up: [f32; 3],
    /// Vertical field of view in degrees.
    pub fov_deg: f32,
    /// Cut aspect ratio.
    pub aspect: f32,
    /// Near clipping plane in centimetres.
    pub near: f32,
    /// Optional far clipping plane in centimetres.
    pub far: Option<f32>,
}

/// Evaluated light state at a specific timeline frame.
#[derive(Clone, Debug, PartialEq)]
pub struct EvaluatedLight {
    /// Light unit name.
    pub unit_name: String,
    /// DTI class name.
    pub class: String,
    /// Light kind.
    pub kind: LightKind,
    /// Evaluated world position in centimetres.
    pub position: [f32; 3],
    /// Evaluated normalized shine direction.
    pub direction: [f32; 3],
    /// RGB colour.
    pub color: [f32; 3],
    /// Intensity multiplier.
    pub intensity: f32,
    /// Optional attenuation range in centimetres.
    pub range: Option<f32>,
    /// Whether the light is enabled at this frame.
    pub visible: bool,
}

/// Evaluated cutscene snapshot at a single timeline frame.
#[derive(Clone, Debug)]
pub struct LiveEventFrame {
    /// Evaluated timeline frame.
    pub frame: f32,
    /// Evaluated actors.
    pub actors: Vec<EvaluatedActor>,
    /// Evaluated primary camera, if any cut covers `frame`.
    pub camera: Option<EvaluatedCamera>,
    /// Evaluated lights.
    pub lights: Vec<EvaluatedLight>,
    /// Active subtitle texts at `frame`.
    pub subtitles: Vec<String>,
}

impl LiveEvent {
    /// Resolves and loads an event by [`EventRequest`] from `src` into an in-memory [`LiveEvent`].
    ///
    /// # Errors
    ///
    /// Returns [`EventError`] if event resolution, schedule parsing, or stage assembly fails.
    pub fn load(
        src: &Source<'_>,
        request: &EventRequest,
        stage: StageContext,
    ) -> Result<Self, EventError> {
        load::load_event(src, request, stage)
    }

    /// Loads a [`LiveEvent`] directly from already-parsed `schedules` using `src` and optional
    /// `own_archive` / `stage_no`.
    #[must_use]
    pub fn from_schedules(
        src: &Source<'_>,
        schedules: &[&Schedule],
        own_archive: Option<&str>,
        name: String,
        stage_no: Option<u16>,
    ) -> Self {
        load::from_schedules(src, schedules, own_archive, name, stage_no)
    }

    /// Evaluates every actor transform/pose, primary camera, light, and active subtitle at `frame`.
    #[must_use]
    pub fn evaluate(&self, frame: f32) -> LiveEventFrame {
        let f = frame.max(0.0);
        let fu = frame_u32(f);
        let subtitles = self.subtitles.as_ref().map_or_else(Vec::new, |s| {
            s.cues
                .iter()
                .filter(|c| c.start_frame <= fu && fu < c.end_frame)
                .map(|c| c.text.clone())
                .collect()
        });
        LiveEventFrame {
            frame: f,
            actors: self.actors.iter().map(|a| a.evaluate(f)).collect(),
            camera: self.cameras.iter().find_map(|c| c.evaluate(f)),
            lights: self.lights.iter().map(|l| l.evaluate(f)).collect(),
            subtitles,
        }
    }
}

impl LiveActor {
    /// Evaluates placement and skeletal pose at `frame`.
    #[must_use]
    pub fn evaluate(&self, frame: f32) -> EvaluatedActor {
        let translation = sample_keys(&self.pos_keys, frame, lerp_v3).unwrap_or([0.0; 3]);
        let rotation = sample_keys(&self.rot_keys, frame, slerp_q4).unwrap_or([0.0, 0.0, 0.0, 1.0]);
        let placement = Mat4::from_scale_rotation_translation(
            Vec3::from_array(self.scale),
            Quat::from_array(rotation).normalize(),
            Vec3::from_array(translation),
        );
        let active = step_key(&self.motion_keys, frame_u32(frame));
        let pose = self.evaluate_pose(active, frame, placement);
        EvaluatedActor {
            unit_name: self.unit_name.clone(),
            class: self.class.clone(),
            translation,
            rotation,
            scale: self.scale,
            world_matrix: placement.to_cols_array(),
            motion_index: pose.motion_index,
            motion_frame: pose.motion_frame,
            joint_worlds: pose.joint_worlds,
            bone_segments: pose.bone_segments,
        }
    }

    fn evaluate_pose(
        &self,
        active: Option<(u32, i32)>,
        frame: f32,
        placement: Mat4,
    ) -> EvaluatedPose {
        let rest = || EvaluatedPose {
            motion_index: None,
            motion_frame: 0.0,
            joint_worlds: Vec::new(),
            bone_segments: rest_bone_segments(&self.joints, placement),
        };
        let Some((start_kf, raw_no)) = active else {
            return rest();
        };
        let (Some(motions), Ok(idx)) = (&self.motions, usize::try_from(raw_no)) else {
            return rest();
        };
        let Ok(Some(motion)) = motions.motion(idx) else {
            return rest();
        };
        let local_f = (frame - u32_f32(start_kf)).max(0.0) % u32_f32(motion.frame_num.max(1));
        let opts = PoseOptions {
            root: RootMode::Travel,
            start_frame: 0.0,
            mirror: Mirror::Off,
        };
        let Some(eval) = self
            .skeleton
            .as_ref()
            .and_then(|s| pose::evaluate(s, &motion, local_f, &opts).ok())
        else {
            return EvaluatedPose {
                motion_index: Some(idx),
                motion_frame: local_f,
                joint_worlds: Vec::new(),
                bone_segments: Vec::new(),
            };
        };
        let mut segs = Vec::with_capacity(self.joints.len());
        for (j, joint) in self.joints.iter().enumerate() {
            let Some(child) = eval.worlds.get(j) else {
                continue;
            };
            let c = placement.transform_point3(child.w_axis.truncate());
            let p = eval.worlds.get(usize::from(joint.parent)).map_or_else(
                || placement.transform_point3(eval.placement.translation),
                |pw| placement.transform_point3(pw.w_axis.truncate()),
            );
            segs.push((p.to_array(), c.to_array()));
        }
        let worlds = eval.worlds.iter().map(Mat4::to_cols_array).collect();
        EvaluatedPose {
            motion_index: Some(idx),
            motion_frame: local_f,
            joint_worlds: worlds,
            bone_segments: segs,
        }
    }
}

struct EvaluatedPose {
    motion_index: Option<usize>,
    motion_frame: f32,
    joint_worlds: Vec<[f32; 16]>,
    bone_segments: Vec<([f32; 3], [f32; 3])>,
}

impl LiveCamera {
    /// Evaluates the active camera cut view at `frame`.
    #[must_use]
    pub fn evaluate(&self, frame: f32) -> Option<EvaluatedCamera> {
        let fu = frame_u32(frame);
        let cut = self
            .cuts
            .iter()
            .find(|c| c.start_frame <= fu && fu < c.end_frame)
            .or_else(|| self.cuts.last())?;
        let cam = self.cameras.cameras.iter().find(|c| c.slot == cut.slot)?;
        let base = step_key(&self.frame_keys, cut.start_frame).map_or(0.0, |v| v.1);
        let speed = match step_key(&self.speed_keys, cut.start_frame) {
            Some((_, s)) if s > 0.0 => s,
            _ => 1.0,
        };
        let local = (base + (frame - u32_f32(cut.start_frame)).max(0.0) * speed)
            .clamp(0.0, u32_f32(cam.frame_num.saturating_sub(1)));
        let view = cam.view(local).ok()?;
        Some(EvaluatedCamera {
            unit_name: self.unit_name.clone(),
            cut_slot: cut.slot,
            eye: view.eye,
            target: view.target,
            up: view.up,
            fov_deg: view.fov,
            aspect: cam.aspect,
            near: self.near,
            far: self.far,
        })
    }
}

impl LiveLight {
    /// Evaluates light position, direction, and visibility at `frame`.
    #[must_use]
    pub fn evaluate(&self, frame: f32) -> EvaluatedLight {
        let position = sample_keys(&self.pos_keys, frame, lerp_v3).unwrap_or([0.0; 3]);
        let q =
            sample_keys(&self.rot_keys, frame, slerp_q4).map_or(Quat::IDENTITY, Quat::from_array);
        let visible = step_key(&self.draw_keys, frame_u32(frame)).is_none_or(|v| v.1);
        EvaluatedLight {
            unit_name: self.unit_name.clone(),
            class: self.class.clone(),
            kind: self.kind,
            position,
            direction: (q * Vec3::NEG_Z).normalize_or(Vec3::NEG_Y).to_array(),
            color: self.color,
            intensity: self.intensity,
            range: self.range,
            visible,
        }
    }
}

fn rest_bone_segments(joints: &[Joint], placement: Mat4) -> Vec<([f32; 3], [f32; 3])> {
    let mut worlds = vec![Mat4::IDENTITY; joints.len()];
    for (i, j) in joints.iter().enumerate() {
        let local = Mat4::from_cols_array(&j.local);
        let p = usize::from(j.parent);
        worlds[i] = if p < i { worlds[p] * local } else { local };
    }
    joints
        .iter()
        .enumerate()
        .filter_map(|(i, j)| {
            worlds.get(usize::from(j.parent)).map(|pw| {
                (
                    placement.transform_point3(pw.w_axis.truncate()).to_array(),
                    placement
                        .transform_point3(worlds[i].w_axis.truncate())
                        .to_array(),
                )
            })
        })
        .collect()
}

fn step_key<T: Copy>(keys: &[(u32, T)], frame: u32) -> Option<(u32, T)> {
    keys.iter().rev().find(|&&(f, _)| f <= frame).copied()
}

fn lerp_v3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    Vec3::from_array(a).lerp(Vec3::from_array(b), t).to_array()
}

fn slerp_q4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    Quat::from_array(a)
        .normalize()
        .slerp(Quat::from_array(b).normalize(), t)
        .to_array()
}

fn sample_keys<T: Copy>(keys: &[(u32, T)], frame: f32, lerp: impl Fn(T, T, f32) -> T) -> Option<T> {
    let first = keys.first()?;
    if frame <= u32_f32(first.0) || keys.len() == 1 {
        return Some(first.1);
    }
    for pair in keys.windows(2) {
        let (fa, fb) = (u32_f32(pair[0].0), u32_f32(pair[1].0));
        if frame <= fb && fb > fa {
            return Some(lerp(pair[0].1, pair[1].1, (frame - fa) / (fb - fa)));
        }
    }
    keys.last().map(|v| v.1)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped frame"
)]
fn frame_u32(frame: f32) -> u32 {
    frame.max(0.0).floor() as u32
}

#[expect(clippy::cast_precision_loss, reason = "timeline frames fit in f32")]
const fn u32_f32(v: u32) -> f32 {
    v as f32
}
