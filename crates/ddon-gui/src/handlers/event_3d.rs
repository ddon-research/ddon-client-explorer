//! Live 3D cutscene preview for `rScheduler` (`.sdl`) timelines: loads [`LiveEvent`] in the
//! background, evaluates posed actor meshes/skeletons, animated `.lcm` camera vs Orbit override,
//! punctual lights, optional stage geometry, and `.gmd` subtitle banner synced with
//! [`TimelineState::frame`].

use super::SelectionKey;
use super::geom3d::project_point;
use super::timeline::TimelineState;
use crate::content::{Records, Selected};
use crate::model3d::{Framing, part_colour};
use crate::orbit::{Orbit, valid_aspect};
use crate::sound::Player;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::event_list::EventName;
use ddon_client::scheduler::Scheduler;
use ddon_export::convo_graph::TimelinePreview;
use ddon_export::event::Source;
use ddon_export::event::live::{LightKind, LiveEvent, LiveEventFrame};
use ddon_render::glam::{Mat4, Vec3};
use ddon_render::skinning::deform_vertices;
use ddon_render::{Bounds, Camera, Draw, Image, Input, Projection, Scene, Vertex};
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use std::sync::mpsc::{Receiver, channel};

struct LoadedBundle {
    live: LiveEvent,
    actor_scenes: Vec<Option<Scene>>,
    stage_scene: Option<Scene>,
    bounds: Option<Bounds>,
}

/// Interactive 3D cutscene preview player paired with `rScheduler` [`TimelineState`].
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
    loading: bool,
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

fn camera_from_evaluated(cam: &ddon_export::event::live::EvaluatedCamera, aspect: f32) -> Camera {
    let (eye, tgt) = (Vec3::from_array(cam.eye), Vec3::from_array(cam.target));
    let target = if (tgt - eye).length_squared() < 1.0e-4 {
        eye + Vec3::NEG_Z
    } else {
        tgt
    };
    Camera {
        eye,
        target,
        up: Vec3::from_array(cam.up).normalize_or(Vec3::Y),
        fov_y: cam.fov_deg.clamp(5.0, 140.0).to_radians(),
        aspect: valid_aspect(aspect),
        near: cam.near.max(0.5),
        far: cam.far.unwrap_or(100_000.0).max(cam.near + 10.0),
        projection: Projection::Perspective,
    }
}

fn build_bundle(
    bytes: &[u8],
    archive: &str,
    entry_path: &str,
    records: &Records,
    layout: Layout,
    include_stage: bool,
) -> Result<LoadedBundle, String> {
    let schedule = match Scheduler::read(bytes, layout) {
        Ok(Scheduler::V22(sched)) => sched,
        Ok(Scheduler::Unknown { version, .. }) => {
            return Err(format!("unsupported rScheduler v{version}"));
        }
        Err(err) => return Err(err.to_string()),
    };
    let own = (archive != crate::state::LOOSE).then_some(archive);
    let stage_no = include_stage
        .then(|| infer_stage_no(archive, entry_path))
        .flatten();
    let src = Source {
        index: &records.index,
        source: records.source.as_ref(),
        cipher: &records.cipher,
        effect: records.effect(),
        layout,
    };
    let live = LiveEvent::from_schedules(&src, &[&schedule], own, entry_path.to_owned(), stage_no);
    let actor_scenes: Vec<Option<Scene>> = live
        .actors
        .iter()
        .map(|a| a.model_glb.as_deref().and_then(decode_glb_scene))
        .collect();
    let stage_scene = live.stage_glb.as_deref().and_then(decode_glb_scene);
    let bounds = compute_live_bounds(&live, &actor_scenes);
    Ok(LoadedBundle {
        live,
        actor_scenes,
        stage_scene,
        bounds,
    })
}

fn decode_glb_scene(glb: &[u8]) -> Option<Scene> {
    let none = |uri: &str| Err(format!("{uri}: unexpected external URI"));
    let decode = |bytes: &[u8]| -> Result<Image, String> {
        let d = ddon_export::texture::decode_png(bytes).map_err(|e| e.to_string())?;
        Ok(Image {
            width: d.width(),
            height: d.height(),
            pixels: d.into_raw(),
        })
    };
    Scene::read(&Input {
        document: glb,
        file: &none,
        decode: &decode,
    })
    .ok()
}

fn infer_stage_no(archive: &str, entry_path: &str) -> Option<u16> {
    if let Some(ev) = EventName::of_archive(&archive.replace('\\', "/")) {
        return Some(ev.stage);
    }
    entry_path
        .split(['/', '\\', '.'])
        .find_map(|p| EventName::parse(p).map(|e| e.stage))
}

fn compute_live_bounds(live: &LiveEvent, actor_scenes: &[Option<Scene>]) -> Option<Bounds> {
    let (mut pts, f0) = (Vec::new(), live.evaluate(0.0));
    for (idx, actor) in f0.actors.iter().enumerate() {
        let p = Vec3::from_array(actor.translation);
        pts.extend([
            p + Vec3::new(-80.0, 0.0, -80.0),
            p + Vec3::new(80.0, 180.0, 80.0),
        ]);
        for &(a, b) in &actor.bone_segments {
            pts.extend([Vec3::from_array(a), Vec3::from_array(b)]);
        }
        if let Some(Some(sc)) = actor_scenes.get(idx)
            && let Some(b) = sc.bounds()
        {
            let m = Mat4::from_cols_array(&actor.world_matrix);
            pts.extend([m.transform_point3(b.min), m.transform_point3(b.max)]);
        }
    }
    if let Some(cam) = &f0.camera {
        pts.extend([Vec3::from_array(cam.eye), Vec3::from_array(cam.target)]);
    }
    Bounds::of(pts)
}

/// Renders the embedded interactive 3D Cutscene Preview panel (controls, viewport, actor meshes,
/// posed skeletons, light gizmos, camera frustum, and active subtitle banner) synced with `tl`.
pub fn paint_event_3d_preview(
    player: &mut Event3dPlayer,
    tl: &mut TimelineState,
    preview: &TimelinePreview,
    records: Option<&Records>,
    selected: Option<&Selected>,
    audio_player: &mut Player,
    ui: &mut Ui,
) {
    if let Some(sel) = selected {
        player.ensure(sel, records, Layout::Pc, ui.ctx());
    }
    draw_preview_toolbar(player, tl, preview, records, selected, audio_player, ui);
    if player.loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.weak("Resolving cutscene 3D actors, camera, and lights...");
        });
    }
    if let Some(Err(why)) = &player.live {
        ui.colored_label(
            Color32::from_rgb(240, 130, 110),
            format!("3D preview note: {why}"),
        );
    }

    let eval = player.evaluate_frame(tl.frame);
    let size = Vec2::new(
        ui.available_width().max(200.0),
        (ui.available_height() * 0.48).clamp(180.0, 320.0),
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, Color32::from_rgb(18, 22, 28));

    if response.dragged() {
        let delta = response.drag_delta();
        if delta != Vec2::ZERO {
            player.use_cutscene_camera = false;
            player.orbit.yaw -= delta.x * 0.008;
            player.orbit.pitch =
                (player.orbit.pitch + delta.y * 0.008).clamp(-Orbit::MAX_PITCH, Orbit::MAX_PITCH);
        }
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.1 {
            player.use_cutscene_camera = false;
            player.orbit.distance = (player.orbit.distance
                * (1.0 - scroll * 0.002).clamp(0.5, 2.0))
            .clamp(10.0, 100_000.0);
        }
    }

    let aspect = valid_aspect(rect.width() / rect.height());
    let camera = player.camera_for_frame(eval.as_ref(), aspect);
    let vp = camera.view_projection();

    paint_ground_grid(&painter, rect, vp);
    if let Some(frame_eval) = &eval {
        if player.show_meshes {
            paint_meshes(&painter, rect, &camera, player, frame_eval);
        }
        if player.show_skeletons {
            paint_skeletons(&painter, rect, vp, frame_eval);
        }
        if player.show_lights {
            paint_lights(&painter, rect, vp, frame_eval);
        }
        if player.show_frustum
            && !player.use_cutscene_camera
            && let Some(cut_cam) = &frame_eval.camera
        {
            paint_camera_gizmo(&painter, rect, vp, cut_cam);
        }
    }
    paint_subtitle_banner(&painter, rect, tl, preview, eval.as_ref());
}

fn draw_preview_toolbar(
    player: &mut Event3dPlayer,
    tl: &mut TimelineState,
    preview: &TimelinePreview,
    records: Option<&Records>,
    selected: Option<&Selected>,
    audio_player: &mut Player,
    ui: &mut Ui,
) {
    ui.horizontal_wrapped(|ui| {
        ui.strong("3D Cutscene Preview");
        let play_text = if tl.playing { "Pause 3D" } else { "Play 3D" };
        if ui.small_button(play_text).clicked() {
            tl.toggle_play(records, selected, audio_player);
        }
        if ui.small_button("Prev").clicked() {
            tl.step_back(records, selected, audio_player);
        }
        if ui.small_button("Next").clicked() {
            tl.step_forward(records, selected, audio_player);
        }
        ui.separator();
        let has_cam = player
            .live
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .is_some_and(|l| !l.cameras.is_empty());
        ui.selectable_value(&mut player.use_cutscene_camera, true, "Cutscene Cam");
        ui.selectable_value(&mut player.use_cutscene_camera, false, "Orbit Cam");
        if ui.small_button("Frame").clicked()
            && let Some(Ok(live)) = &player.live
            && let Some(bounds) = compute_live_bounds(live, &player.actor_scenes)
        {
            player.orbit = Orbit::fitting(Framing {
                framed: bounds,
                whole: bounds,
            });
        }
        ui.checkbox(&mut player.show_meshes, "Meshes");
        ui.checkbox(&mut player.show_skeletons, "Skeletons");
        ui.checkbox(&mut player.show_lights, "Lights");
        ui.checkbox(&mut player.include_stage, "Stage");
        if let Some(Ok(live)) = &player.live {
            let tag = if has_cam { "" } else { " (orbit)" };
            ui.weak(format!(
                "{} actors, {} cams, {} lights{tag}",
                live.actors.len(),
                live.cameras.len(),
                live.lights.len()
            ));
        }
        let _ = preview.frame_max;
    });
}

fn paint_ground_grid(painter: &Painter, rect: Rect, vp: Mat4) {
    let grid = Stroke::new(1.0, Color32::from_gray(42));
    let ax = [
        Stroke::new(1.2, Color32::from_rgb(130, 55, 55)),
        Stroke::new(1.2, Color32::from_rgb(55, 85, 135)),
    ];
    for i in -5..=5 {
        #[expect(clippy::cast_precision_loss, reason = "small grid index")]
        let v = (i as f32) * 100.0;
        for (x0, z0, x1, z1, k) in [(v, -500.0, v, 500.0, 1), (-500.0, v, 500.0, v, 0)] {
            if let (Some(a), Some(b)) = (
                project_point(vp, rect, Vec3::new(x0, 0.0, z0)),
                project_point(vp, rect, Vec3::new(x1, 0.0, z1)),
            ) {
                painter.line_segment([a, b], if i == 0 { ax[k] } else { grid });
            }
        }
    }
}

struct ProjectedTri {
    depth: f32,
    pts: [Pos2; 3],
    fill: Color32,
}

struct ViewProj {
    eye: Vec3,
    vp: Mat4,
    rect: Rect,
}

fn draw_verts<'a>(
    scene: &'a Scene,
    draw_idx: usize,
    skin_mats: &[Vec<Mat4>],
    joint_mats: &[Mat4],
    posed: &'a mut Vec<Vertex>,
) -> &'a [Vertex] {
    let draw = &scene.draws[draw_idx];
    if !joint_mats.is_empty()
        && let Some(dskin) = scene.draw_skins.get(draw_idx).and_then(Option::as_ref)
        && let Some(mats) = skin_mats.get(dskin.skin)
    {
        deform_vertices(&draw.vertices, &dskin.vertices, mats, posed);
        posed.as_slice()
    } else {
        draw.vertices.as_slice()
    }
}

fn paint_meshes(
    painter: &Painter,
    rect: Rect,
    camera: &Camera,
    player: &Event3dPlayer,
    eval: &LiveEventFrame,
) {
    let vp_ctx = ViewProj {
        eye: camera.eye,
        vp: camera.view_projection(),
        rect,
    };
    let mut tris = Vec::new();
    if let Some(stage) = &player.stage_scene {
        collect_scene_tris(
            stage,
            Mat4::IDENTITY,
            &[],
            [0.42, 0.48, 0.56, 1.0],
            &vp_ctx,
            &mut tris,
        );
    }
    for (idx, actor) in eval.actors.iter().enumerate() {
        let Some(Some(scene)) = player.actor_scenes.get(idx) else {
            continue;
        };
        let joints: Vec<Mat4> = actor
            .joint_worlds
            .iter()
            .map(Mat4::from_cols_array)
            .collect();
        collect_scene_tris(
            scene,
            Mat4::from_cols_array(&actor.world_matrix),
            &joints,
            part_colour(idx),
            &vp_ctx,
            &mut tris,
        );
    }
    tris.sort_by(|a, b| b.depth.total_cmp(&a.depth));
    for tri in tris {
        painter.add(egui::Shape::convex_polygon(
            tri.pts.to_vec(),
            tri.fill,
            Stroke::NONE,
        ));
    }
}

fn collect_scene_tris(
    scene: &Scene,
    world: Mat4,
    joint_mats: &[Mat4],
    base_rgb: [f32; 4],
    vp_ctx: &ViewProj,
    tris: &mut Vec<ProjectedTri>,
) {
    let light_dir = Vec3::new(0.4, 0.8, 0.4).normalize();
    let skin_mats: Vec<Vec<Mat4>> = scene
        .skins
        .iter()
        .map(|s| s.skin_matrices(joint_mats))
        .collect();
    let mut posed = Vec::new();
    for (draw_idx, draw) in scene.draws.iter().enumerate() {
        let verts = draw_verts(scene, draw_idx, &skin_mats, joint_mats, &mut posed);
        let tri_count = draw.indices.len() / 3;
        let stride = (tri_count / 600).max(1);
        for t in (0..tri_count).step_by(stride) {
            let (Some(&i0), Some(&i1), Some(&i2)) = (
                draw.indices.get(t * 3),
                draw.indices.get(t * 3 + 1),
                draw.indices.get(t * 3 + 2),
            ) else {
                continue;
            };
            let (Some(v0), Some(v1), Some(v2)) = (
                verts.get(i0 as usize),
                verts.get(i1 as usize),
                verts.get(i2 as usize),
            ) else {
                continue;
            };
            let (p0, p1, p2) = (
                world.transform_point3(Vec3::from_array(v0.position)),
                world.transform_point3(Vec3::from_array(v1.position)),
                world.transform_point3(Vec3::from_array(v2.position)),
            );
            let (Some(s0), Some(s1), Some(s2)) = (
                project_point(vp_ctx.vp, vp_ctx.rect, p0),
                project_point(vp_ctx.vp, vp_ctx.rect, p1),
                project_point(vp_ctx.vp, vp_ctx.rect, p2),
            ) else {
                continue;
            };
            let n = (p1 - p0).cross(p2 - p0).normalize_or(Vec3::Y);
            let shade = (0.45 + 0.55 * n.dot(light_dir).abs()).clamp(0.3, 1.0);
            let depth = ((p0 + p1 + p2) * (1.0 / 3.0) - vp_ctx.eye).length_squared();
            tris.push(ProjectedTri {
                depth,
                pts: [s0, s1, s2],
                fill: rgb3([base_rgb[0], base_rgb[1], base_rgb[2]], shade),
            });
        }
    }
}

fn paint_skeletons(painter: &Painter, rect: Rect, vp: Mat4, eval: &LiveEventFrame) {
    let bone = Stroke::new(2.0, Color32::from_rgb(90, 225, 255));
    for actor in &eval.actors {
        for &(a, b) in &actor.bone_segments {
            if let (Some(pa), Some(pb)) = (
                project_point(vp, rect, Vec3::from_array(a)),
                project_point(vp, rect, Vec3::from_array(b)),
            ) {
                painter.line_segment([pa, pb], bone);
                painter.circle_filled(pb, 2.5, Color32::from_rgb(255, 215, 70));
            }
        }
        if let Some(rp) = project_point(vp, rect, Vec3::from_array(actor.translation)) {
            painter.circle_stroke(rp, 5.0, Stroke::new(1.8, Color32::from_rgb(255, 95, 95)));
            painter.text(
                rp + Vec2::new(6.0, -6.0),
                Align2::LEFT_BOTTOM,
                &actor.unit_name,
                FontId::proportional(11.0),
                Color32::from_rgb(225, 240, 255),
            );
        }
    }
}

fn paint_lights(painter: &Painter, rect: Rect, vp: Mat4, eval: &LiveEventFrame) {
    for light in eval.lights.iter().filter(|l| l.visible) {
        let pos = Vec3::from_array(light.position);
        let color = rgb3(light.color, 1.0);
        let Some(p) = project_point(vp, rect, pos) else {
            continue;
        };
        painter.circle_filled(p, 5.0, color);
        painter.circle_stroke(p, 6.5, Stroke::new(1.2, Color32::WHITE));
        if light.kind != LightKind::Point
            && let Some(tip) =
                project_point(vp, rect, pos + Vec3::from_array(light.direction) * 60.0)
        {
            painter.line_segment([p, tip], Stroke::new(1.5, color));
        }
    }
}

fn paint_camera_gizmo(
    painter: &Painter,
    rect: Rect,
    vp: Mat4,
    cam: &ddon_export::event::live::EvaluatedCamera,
) {
    let (eye, target) = (Vec3::from_array(cam.eye), Vec3::from_array(cam.target));
    let fwd = (target - eye).normalize_or(Vec3::NEG_Z);
    let right = fwd
        .cross(Vec3::from_array(cam.up).normalize_or(Vec3::Y))
        .normalize_or(Vec3::X);
    let up = right.cross(fwd).normalize_or(Vec3::Y);
    let depth = (target - eye).length().clamp(40.0, 250.0) * 0.35;
    let hh = depth * (cam.fov_deg.clamp(5.0, 140.0).to_radians() * 0.5).tan();
    let (hw, c) = (hh * valid_aspect(cam.aspect), eye + fwd * depth);
    let corners = [
        c + up * hh - right * hw,
        c + up * hh + right * hw,
        c - up * hh + right * hw,
        c - up * hh - right * hw,
    ];
    let stroke = Stroke::new(1.8, Color32::from_rgb(255, 200, 60));
    let Some(ep) = project_point(vp, rect, eye) else {
        return;
    };
    painter.circle_filled(ep, 4.5, Color32::from_rgb(70, 230, 255));
    let proj = corners.map(|pt| project_point(vp, rect, pt));
    for i in 0..4 {
        if let Some(p) = proj[i] {
            painter.line_segment([ep, p], stroke);
        }
        if let (Some(a), Some(b)) = (proj[i], proj[(i + 1) % 4]) {
            painter.line_segment([a, b], stroke);
        }
    }
}

fn paint_subtitle_banner(
    painter: &Painter,
    rect: Rect,
    tl: &TimelineState,
    preview: &TimelinePreview,
    eval: Option<&LiveEventFrame>,
) {
    let text = eval
        .and_then(|e| (!e.subtitles.is_empty()).then(|| e.subtitles.join("\n")))
        .or_else(|| {
            let sample = preview.sample(tl.frame);
            tl.resolve_subtitle(preview, &sample).map(|s| s.display)
        });
    let Some(text) = text else { return };
    let banner = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.bottom() - 28.0),
        Vec2::new((rect.width() - 32.0).max(80.0), 36.0),
    );
    painter.rect_filled(banner, 6.0, Color32::from_black_alpha(195));
    painter.text(
        banner.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(14.0),
        Color32::from_rgb(250, 250, 235),
    );
}

fn append_scene(dst: &mut Scene, src: &Scene, world: Mat4, joint_mats: &[Mat4]) {
    let mat_offset = dst.materials.len();
    dst.materials.extend(src.materials.iter().cloned());
    let skin_mats: Vec<Vec<Mat4>> = src
        .skins
        .iter()
        .map(|s| s.skin_matrices(joint_mats))
        .collect();
    let mut posed = Vec::new();
    for (draw_idx, draw) in src.draws.iter().enumerate() {
        let base_verts = draw_verts(src, draw_idx, &skin_mats, joint_mats, &mut posed);
        let vertices: Vec<Vertex> = base_verts
            .iter()
            .map(|&v| Vertex {
                position: world
                    .transform_point3(Vec3::from_array(v.position))
                    .to_array(),
                ..v
            })
            .collect();
        dst.draws.push(Draw {
            vertices,
            indices: draw.indices.clone(),
            material: draw.material + mat_offset,
            mesh: dst.draws.len(),
        });
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped 0..=1"
)]
fn rgb3(c: [f32; 3], shade: f32) -> Color32 {
    let u = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgb(u(c[0] * shade), u(c[1] * shade), u(c[2] * shade))
}
