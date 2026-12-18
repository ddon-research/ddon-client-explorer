//! Live 3D cutscene preview for `rScheduler` (`.sdl`) timelines: loads [`LiveEvent`] in the
//! background, evaluates posed actor meshes/skeletons, animated `.lcm` camera vs Orbit override,
//! punctual lights, optional stage geometry, and `.gmd` subtitle banner synced with
//! [`super::timeline::TimelineState::frame`].

use super::SelectionKey;
pub use super::event_3d_paint::paint_event_3d_preview;
use super::event_3d_scene::{LoadedBundle, append_scene, build_bundle, camera_from_evaluated};
use crate::content::{Records, Selected};
use crate::model3d::Framing;
use crate::orbit::Orbit;
use ddon_client::Layout;
use ddon_export::event::live::{LiveEvent, LiveEventFrame};
use ddon_render::glam::{Mat4, Vec3};
use ddon_render::{Bounds, Camera, Scene};
use eframe::egui;
use std::sync::mpsc::{Receiver, channel};

/// Interactive 3D cutscene preview player paired with `rScheduler` [`super::timeline::TimelineState`].
#[expect(
    clippy::struct_excessive_bools,
    reason = "UI toggles for preview layers, camera mode, and loading flag"
)]
pub struct Event3dPlayer {
    key: Option<SelectionKey>,
    /// Whether to include stage geometry when loading the event.
    pub include_stage: bool,
    loaded_stage_flag: bool,
    /// When `true`, render from the evaluated `.lcm` cutscene camera; otherwise use [`Self::orbit`].
    pub use_cutscene_camera: bool,
    /// Show posed actor bone skeletons.
    pub show_skeletons: bool,
    /// Show actor triangle meshes.
    pub show_meshes: bool,
    /// Show cutscene light gizmos.
    pub show_lights: bool,
    /// Show cutscene camera frustum when orbiting freely.
    pub show_frustum: bool,
    /// Orbit camera used when [`Self::use_cutscene_camera`] is `false` or no `.lcm` camera exists.
    pub orbit: Orbit,
    /// Loaded live cutscene runtime (`None` while loading or unselected).
    pub live: Option<Result<LiveEvent, String>>,
    /// Decoded `ddon_render::Scene` per [`LiveEvent::actors`].
    pub actor_scenes: Vec<Option<Scene>>,
    /// Decoded stage context scene when [`Self::include_stage`] is active.
    pub stage_scene: Option<Scene>,
    pub(super) loading: bool,
    pending: Option<Receiver<Result<LoadedBundle, String>>>,
}

impl Default for Event3dPlayer {
    fn default() -> Self {
        let b = Bounds {
            min: Vec3::new(-200.0, 0.0, -200.0),
            max: Vec3::new(200.0, 200.0, 200.0),
        };
        Self {
            key: None,
            include_stage: false,
            loaded_stage_flag: false,
            use_cutscene_camera: true,
            show_skeletons: true,
            show_meshes: true,
            show_lights: true,
            show_frustum: true,
            orbit: Orbit::fitting(Framing {
                framed: b,
                whole: b,
            }),
            live: None,
            actor_scenes: Vec::new(),
            stage_scene: None,
            loading: false,
            pending: None,
        }
    }
}

impl Event3dPlayer {
    /// Ensures background loading of [`LiveEvent`] is active or up-to-date for `selected`.
    pub fn ensure(
        &mut self,
        selected: &Selected,
        records: Option<&Records>,
        layout: Layout,
        ctx: &egui::Context,
    ) {
        self.poll_pending();
        let key = SelectionKey::of(selected);
        if self.key.as_ref() == Some(&key) && self.loaded_stage_flag == self.include_stage {
            return;
        }
        self.key = Some(key);
        self.loaded_stage_flag = self.include_stage;
        self.live = None;
        self.actor_scenes.clear();
        self.stage_scene = None;

        let (Ok(bytes), Some(records)) = (&selected.bytes, records.cloned()) else {
            self.loading = false;
            return;
        };
        let (bytes, archive, entry_path, inc, ctx_c) = (
            bytes.clone(),
            selected.archive.clone(),
            selected.entry.slashed(),
            self.include_stage,
            ctx.clone(),
        );
        let (tx, rx) = channel();
        (self.pending, self.loading) = (Some(rx), true);
        std::thread::spawn(move || {
            let _ = tx.send(build_bundle(
                &bytes,
                &archive,
                &entry_path,
                &records,
                layout,
                inc,
            ));
            ctx_c.request_repaint();
        });
    }

    /// Synchronously loads [`LiveEvent`] and decoded meshes for `selected` (useful for tests).
    pub fn load_sync(&mut self, selected: &Selected, records: Option<&Records>, layout: Layout) {
        self.key = Some(SelectionKey::of(selected));
        self.loaded_stage_flag = self.include_stage;
        self.pending = None;
        self.loading = false;
        let (Ok(bytes), Some(records)) = (&selected.bytes, records) else {
            self.live = None;
            return;
        };
        let entry_path = selected.entry.slashed();
        match build_bundle(
            bytes,
            &selected.archive,
            &entry_path,
            records,
            layout,
            self.include_stage,
        ) {
            Ok(bundle) => self.apply_bundle(bundle),
            Err(why) => self.live = Some(Err(why)),
        }
    }

    fn poll_pending(&mut self) {
        let Some(rx) = &self.pending else { return };
        match rx.try_recv() {
            Ok(res) => {
                self.pending = None;
                self.loading = false;
                match res {
                    Ok(bundle) => self.apply_bundle(bundle),
                    Err(why) => self.live = Some(Err(why)),
                }
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.pending = None;
                self.loading = false;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }

    fn apply_bundle(&mut self, bundle: LoadedBundle) {
        if let Some(bounds) = bundle.bounds {
            self.orbit = Orbit::fitting(Framing {
                framed: bounds,
                whole: bounds,
            });
        }
        self.actor_scenes = bundle.actor_scenes;
        self.stage_scene = bundle.stage_scene;
        self.live = Some(Ok(bundle.live));
    }

    /// Evaluates the loaded cutscene snapshot at integer `frame`.
    #[must_use]
    pub fn evaluate_frame(&self, frame: u32) -> Option<LiveEventFrame> {
        let Some(Ok(live)) = &self.live else {
            return None;
        };
        #[expect(clippy::cast_precision_loss, reason = "timeline frames fit in f32")]
        Some(live.evaluate(frame as f32))
    }

    /// Returns the active [`Camera`] at `eval` for `aspect`, honoring [`Self::use_cutscene_camera`].
    #[must_use]
    pub fn camera_for_frame(&self, eval: Option<&LiveEventFrame>, aspect: f32) -> Camera {
        if self.use_cutscene_camera
            && let Some(cam) = eval.and_then(|e| e.camera.as_ref())
        {
            return camera_from_evaluated(cam, aspect);
        }
        self.orbit.camera(aspect)
    }

    /// Builds a combined posed [`Scene`] of optional stage geometry and deformed actors at `eval`.
    #[must_use]
    pub fn build_frame_scene(&self, eval: &LiveEventFrame) -> Scene {
        let mut combined = Scene::default();
        if let Some(stage) = &self.stage_scene {
            append_scene(&mut combined, stage, Mat4::IDENTITY, &[]);
        }
        for (idx, actor) in eval.actors.iter().enumerate() {
            let Some(Some(sc)) = self.actor_scenes.get(idx) else {
                continue;
            };
            let jms: Vec<Mat4> = actor
                .joint_worlds
                .iter()
                .map(Mat4::from_cols_array)
                .collect();
            append_scene(
                &mut combined,
                sc,
                Mat4::from_cols_array(&actor.world_matrix),
                &jms,
            );
        }
        combined
    }
}
