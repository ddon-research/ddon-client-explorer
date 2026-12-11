//! Egui controls and viewport overlay painters for 3D motion/camera players and collision,
//! navigation, and model overlays ([`super::motion3d`]).

use super::geom3d::project_point;
use super::motion3d::{
    Active3d, CameraPlayer, CollisionOverlay, EffectPlayer, ModelOverlay, MotionPlayer, NavOverlay,
    ObjCollisionOverlay, Scene3dState,
};
use crate::model3d::{Mesh, part_colour};
use crate::orbit::{AxisView, Orbit};
use crate::state::State;
use ddon_client::pose::{Mirror, RootMode};
use ddon_render::glam::{Mat4, Vec2, Vec3};
use ddon_render::{Camera, Projection};
use eframe::egui::{self, Color32, Painter, Pos2, Rect, ScrollArea, Stroke, Ui};

fn multiplier_drag(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    range: (f32, f32),
    hover: &str,
) -> bool {
    let text = ui.label(label);
    ui.add(
        egui::DragValue::new(value)
            .range(range.0..=range.1)
            .speed(0.05)
            .max_decimals(2)
            .suffix("x"),
    )
    .labelled_by(text.id)
    .on_hover_text(hover)
    .changed()
}

/// Projection toggle, axis presets, FOV, sensitivity, invert-Y, and fly speed controls.
pub(crate) fn camera_controls(orbit: &mut Orbit, ui: &mut Ui) -> bool {
    let mut moved = false;
    ui.separator();
    let mut ortho = orbit.projection == Projection::Orthographic;
    if ui
        .toggle_value(&mut ortho, "Orthographic")
        .on_hover_text("Toggle orthographic projection (5)")
        .changed()
    {
        orbit.toggle_projection();
    }
    for view in AxisView::ALL {
        if ui
            .small_button(view.label())
            .on_hover_text(format!("{} view ({})", view.label(), view.shortcut()))
            .clicked()
        {
            orbit.set_axis_view(view);
            moved = true;
        }
    }
    ui.separator();
    if orbit.projection == Projection::Perspective {
        let fov_label = ui.label("FOV");
        let mut fov = orbit.fov_degrees();
        if ui
            .add(
                egui::Slider::new(&mut fov, Orbit::FOV_DEGREES.0..=Orbit::FOV_DEGREES.1)
                    .suffix("°")
                    .max_decimals(0),
            )
            .labelled_by(fov_label.id)
            .on_hover_text("Vertical field of view in degrees")
            .changed()
        {
            orbit.set_fov_degrees(fov);
        }
    }
    let mut sensitivity = orbit.sensitivity;
    if multiplier_drag(
        ui,
        "Sensitivity",
        &mut sensitivity,
        Orbit::SENSITIVITY,
        "Orbit and look drag sensitivity multiplier",
    ) {
        orbit.set_sensitivity(sensitivity);
    }
    ui.checkbox(&mut orbit.invert_y, "Invert Y")
        .on_hover_text("Invert vertical orbit and look drag");
    ui.separator();
    let mut speed = orbit.fly_speed;
    if multiplier_drag(
        ui,
        "Fly speed",
        &mut speed,
        Orbit::FLY_SPEED,
        "Fly speed multiplier (scroll wheel while holding right mouse button to adjust)",
    ) {
        orbit.set_fly_speed(speed);
    }
    ui.label(format!("({})", orbit.fly_speed_label()));
    if (orbit.fly_speed - Orbit::DEFAULT_FLY_SPEED).abs() > 1.0e-3
        && ui
            .small_button("1x")
            .on_hover_text("Reset fly speed multiplier to 1x")
            .clicked()
    {
        orbit.set_fly_speed(Orbit::DEFAULT_FLY_SPEED);
    }
    moved
}

/// Draws a wireframe highlight box around a picked placement's world-space corners.
pub(crate) fn paint_selection_box(
    painter: &Painter,
    rect: Rect,
    camera: &Camera,
    corners: [Vec3; 8],
) {
    let clipped = painter.with_clip_rect(rect);
    let halo = Stroke::new(3.0, Color32::from_black_alpha(180));
    let highlight = Stroke::new(1.5, Color32::from_rgb(255, 200, 60));
    let to_screen = |ndc: Vec2| {
        Pos2::new(
            rect.min.x + f32::midpoint(ndc.x, 1.0) * rect.width(),
            rect.min.y + (1.0 - ndc.y) * 0.5 * rect.height(),
        )
    };
    for [a, b] in crate::stage_scene::clip_box_edges(camera.view_projection(), corners) {
        let segment = [to_screen(a), to_screen(b)];
        clipped.line_segment(segment, halo);
        clipped.line_segment(segment, highlight);
    }
}

/// Renders compact controls above the 3D canvas and advances playback when playing.
pub(crate) fn draw_controls(
    scene3d: &mut Scene3dState,
    state: &State,
    orbit: &mut Option<Orbit>,
    ui: &mut Ui,
) {
    let dt = ui.input(|i| i.stable_dt);
    let repaint_interval = std::time::Duration::from_millis(16);
    let mut changed = false;
    let mut bind_request: Option<(usize, String)> = None;
    match &mut scene3d.active {
        Some(Active3d::Motion(player)) => {
            player.advance(dt);
            if player.playing {
                ui.ctx().request_repaint_after(repaint_interval);
            }
            draw_motion_controls(player, state, &mut bind_request, ui);
        }
        Some(Active3d::Camera(player)) => {
            player.advance(dt);
            if player.playing {
                ui.ctx().request_repaint_after(repaint_interval);
            }
            draw_camera_controls(player, orbit, ui);
        }
        Some(Active3d::Collision(col)) => {
            changed = draw_collision_controls(col, ui);
        }
        Some(Active3d::Model(model)) => {
            changed = draw_model_controls(model, ui);
        }
        Some(Active3d::ObjCollision(col)) => {
            changed = draw_obj_collision_controls(col, ui);
        }
        Some(Active3d::Navigation(nav)) => {
            changed = draw_nav_controls(nav, ui);
        }
        Some(Active3d::Effect(player)) => {
            if player.advance(dt, state.records.as_ref()) || player.playing {
                ui.ctx().request_repaint_after(repaint_interval);
            }
            draw_effect_controls(player, state, ui);
        }
        None => {}
    }
    if let Some((entry_idx, label)) = bind_request
        && let Some(records) = &state.records
        && let Some(framing) = scene3d.bind_model_from_tree(entry_idx, label, &state.tree, records)
    {
        *orbit = Some(Orbit::fitting(framing));
    }
    if changed {
        scene3d.mark_filter_dirty();
    }
}

/// Paints live 3D overlays (animated skeleton, camera frustum & eye/target/up gizmo, model
/// bones, or picked collision triangle) over `rect`.
pub(crate) fn paint_overlay(
    scene3d: &mut Scene3dState,
    painter: &Painter,
    rect: Rect,
    camera: &Camera,
) {
    let vp = camera.view_projection();
    let clipped = painter.with_clip_rect(rect);
    match &mut scene3d.active {
        Some(Active3d::Motion(player)) => {
            if let Some((segments, root_pos, _)) = player.evaluate_segments() {
                let stroke = Stroke::new(2.0, Color32::from_rgb(90, 225, 255));
                for (a, b) in segments {
                    if let (Some(pa), Some(pb)) =
                        (project_point(vp, rect, a), project_point(vp, rect, b))
                    {
                        clipped.line_segment([pa, pb], stroke);
                        clipped.circle_filled(pb, 3.0, Color32::from_rgb(255, 215, 70));
                    }
                }
                if let Some(root_px) = project_point(vp, rect, root_pos) {
                    clipped.circle_stroke(
                        root_px,
                        6.0,
                        Stroke::new(2.0, Color32::from_rgb(255, 95, 95)),
                    );
                }
            }
        }
        Some(Active3d::Camera(player)) => paint_camera_overlay(&clipped, rect, vp, player),
        Some(Active3d::Collision(col)) => {
            if let Some(hit) = col.picked {
                let pts: Vec<Pos2> = hit
                    .corners
                    .iter()
                    .filter_map(|&c| project_point(vp, rect, c))
                    .collect();
                if pts.len() == 3 {
                    let stroke = Stroke::new(2.5, Color32::from_rgb(255, 210, 60));
                    clipped.line_segment([pts[0], pts[1]], stroke);
                    clipped.line_segment([pts[1], pts[2]], stroke);
                    clipped.line_segment([pts[2], pts[0]], stroke);
                }
            }
        }
        Some(Active3d::Model(model)) if model.show_bones => {
            let bone_stroke = Stroke::new(1.5, Color32::from_rgb(120, 235, 160));
            for (idx, joint) in model.joints.iter().enumerate() {
                let Some(&pos) = model.bind_positions.get(idx) else {
                    continue;
                };
                let parent = usize::from(joint.parent);
                if let Some(&ppos) = model.bind_positions.get(parent)
                    && let (Some(a), Some(b)) =
                        (project_point(vp, rect, ppos), project_point(vp, rect, pos))
                {
                    clipped.line_segment([a, b], bone_stroke);
                }
                if let Some(pt) = project_point(vp, rect, pos) {
                    let color = if model.selected_joint == Some(idx) {
                        Color32::from_rgb(255, 90, 90)
                    } else {
                        Color32::from_rgb(255, 220, 80)
                    };
                    clipped.circle_filled(pt, 2.5, color);
                }
            }
        }
        _ => {}
    }
}

fn draw_effect_controls(player: &mut EffectPlayer, state: &State, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        let label = if player.playing { "Pause" } else { "Play" };
        if ui.button(label).clicked() {
            player.playing = !player.playing;
        }
        let mut t = player.time_secs;
        let max_t = player.duration_secs.max(0.1);
        if ui
            .add(
                egui::Slider::new(&mut t, 0.0..=max_t)
                    .suffix("s")
                    .text("Time"),
            )
            .changed()
        {
            player.playing = false;
            player.rebuild_at(state.records.as_ref(), t);
        }
        ui.label(format!(
            "{} emitters, {} billboards",
            player.emitter_count,
            player.batch.len()
        ));
    });
}

fn draw_motion_controls(
    player: &mut MotionPlayer,
    state: &State,
    bind_request: &mut Option<(usize, String)>,
    ui: &mut Ui,
) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("rMotionList ({} clips)", player.clips.len()));
        if !player.clips.is_empty() {
            draw_clip_picker(player, ui);
            let play_label = if player.playing { "Pause" } else { "Play" };
            if ui.button(play_label).clicked() {
                player.playing = !player.playing;
            }
            ui.checkbox(&mut player.looping, "Loop");
            #[expect(clippy::cast_precision_loss, reason = "frame counts fit in f32")]
            let max_frame = player
                .current_clip()
                .map_or(1.0, |c| c.frames.max(1) as f32);
            ui.add(egui::Slider::new(&mut player.frame, 0.0..=max_frame).text("Frame"));
            ui.selectable_value(&mut player.root_mode, RootMode::Travel, "Root Travel");
            ui.selectable_value(&mut player.root_mode, RootMode::InPlace, "In-Place");
            let mut mirrored = player.mirror == Mirror::On;
            if ui.checkbox(&mut mirrored, "Mirror").changed() {
                player.mirror = if mirrored { Mirror::On } else { Mirror::Off };
            }
        }
    });
    if !player.clips.is_empty() {
        draw_skeleton_picker(player, state, bind_request, ui);
    }
    if let Some(err) = &player.pose_error {
        ui.weak(format!("Pose note: {err}"));
    }
}

fn draw_clip_picker(player: &mut MotionPlayer, ui: &mut Ui) {
    if player.clips.is_empty() {
        return;
    }
    let current_name = player
        .current_clip()
        .map_or("<none>", |c| c.name.as_str())
        .to_owned();
    let mut picked_clip = None;
    egui::ComboBox::from_label("Clip")
        .selected_text(current_name)
        .show_ui(ui, |ui| {
            for (idx, clip) in player.clips.iter().enumerate() {
                let text = format!("{} ({} f, {} tracks)", clip.name, clip.frames, clip.tracks);
                if ui
                    .selectable_label(player.active_clip == idx, text)
                    .clicked()
                {
                    picked_clip = Some(idx);
                }
            }
        });
    if let Some(idx) = picked_clip {
        player.active_clip = idx;
        player.frame = 0.0;
        if player.bound_model.is_none() {
            player.rebuild_synthetic_skeleton();
        }
    }
}

fn draw_skeleton_picker(
    player: &mut MotionPlayer,
    state: &State,
    bind_request: &mut Option<(usize, String)>,
    ui: &mut Ui,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(format!(
            "Skeleton: {} ({} joints)",
            player.bound_label,
            player.joints.len()
        ));
        if player.bound_model.is_some() && ui.small_button("Use synthetic").clicked() {
            player.rebuild_synthetic_skeleton();
        }
        ui.collapsing("Bind .mod skeleton", |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut player.model_filter)
                    .hint_text("Filter rModel path")
                    .desired_width(180.0),
            );
            let q = player.model_filter.trim().to_lowercase();
            ScrollArea::vertical()
                .id_salt("motion_mod_picker")
                .max_height(120.0)
                .show(ui, |ui| {
                    let mut shown = 0usize;
                    for (idx, entry) in state.tree.entries.iter().enumerate() {
                        if entry.class != "rModel" {
                            continue;
                        }
                        let path = entry.slashed();
                        if !q.is_empty() && !path.to_lowercase().contains(&q) {
                            continue;
                        }
                        if ui
                            .selectable_label(player.bound_model == Some(idx), &path)
                            .clicked()
                        {
                            *bind_request = Some((idx, path));
                        }
                        shown += 1;
                        if shown >= 50 {
                            break;
                        }
                    }
                    if shown == 0 {
                        ui.weak("No rModel entries match");
                    }
                });
        });
    });
}

fn draw_camera_controls(player: &mut CameraPlayer, orbit: &mut Option<Orbit>, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("rCameraList ({} cuts)", player.cameras.len()));
        if !player.cameras.is_empty() {
            let current = player
                .names
                .get(player.active_cut)
                .map_or("<none>", String::as_str)
                .to_owned();
            egui::ComboBox::from_label("Cut")
                .selected_text(current)
                .show_ui(ui, |ui| {
                    for (idx, (name, cam)) in player.names.iter().zip(&player.cameras).enumerate() {
                        let label =
                            format!("{name} ({} f, aspect {:.2})", cam.frame_num, cam.aspect);
                        if ui
                            .selectable_label(player.active_cut == idx, label)
                            .clicked()
                        {
                            player.active_cut = idx;
                            player.frame = 0.0;
                        }
                    }
                });
            let play_label = if player.playing { "Pause" } else { "Play" };
            if ui.button(play_label).clicked() {
                player.playing = !player.playing;
            }
            ui.checkbox(&mut player.looping, "Loop");
            #[expect(clippy::cast_precision_loss, reason = "frame counts fit in f32")]
            let max_frame = player
                .current()
                .map_or(1.0, |c| c.frame_num.saturating_sub(1).max(1) as f32);
            ui.add(egui::Slider::new(&mut player.frame, 0.0..=max_frame).text("Frame"));
            ui.checkbox(&mut player.preview_from_cut, "View from cut");
        }
    });
    if !player.cameras.is_empty()
        && let Some(view) = player.current_view()
    {
        let quat = ddon_export::camera::look_at(view.eye, view.target, view.up);
        ui.monospace(format!(
            "eye=({:.1},{:.1},{:.1}) target=({:.1},{:.1},{:.1}) up=({:.2},{:.2},{:.2}) fov={:.1}° q=({:.2},{:.2},{:.2},{:.2})",
            view.eye[0],
            view.eye[1],
            view.eye[2],
            view.target[0],
            view.target[1],
            view.target[2],
            view.up[0],
            view.up[1],
            view.up[2],
            view.fov,
            quat[0],
            quat[1],
            quat[2],
            quat[3]
        ));
        if player.preview_from_cut
            && let Some(orbit) = orbit.as_mut()
        {
            orbit.target = Vec3::from_array(view.target);
            let delta = Vec3::from_array(view.eye) - orbit.target;
            let dist = delta.length().max(1.0);
            orbit.distance = dist;
            orbit.yaw = delta.x.atan2(delta.z);
            orbit.pitch = (delta.y / dist).clamp(-0.99, 0.99).asin();
            orbit.set_fov_degrees(view.fov.clamp(Orbit::FOV_DEGREES.0, Orbit::FOV_DEGREES.1));
        }
    }
}

fn paint_camera_overlay(painter: &Painter, rect: Rect, vp: Mat4, player: &CameraPlayer) {
    let Some(cam) = player.current() else {
        return;
    };
    let frames = cam.frame_num.max(1);
    let steps = frames.min(64);
    let mut prev: Option<Pos2> = None;
    let path_stroke = Stroke::new(1.5, Color32::from_rgb(100, 210, 255));
    for s in 0..steps {
        #[expect(clippy::cast_precision_loss, reason = "small sample index")]
        let f = if steps <= 1 {
            0.0
        } else {
            (s as f32) * ((frames - 1) as f32) / ((steps - 1) as f32)
        };
        if let Ok(v) = cam.view(f)
            && let Some(pt) = project_point(vp, rect, Vec3::from_array(v.eye))
        {
            if let Some(p0) = prev {
                painter.line_segment([p0, pt], path_stroke);
            }
            prev = Some(pt);
        }
    }
    let Some(view) = player.current_view() else {
        return;
    };
    let eye = Vec3::from_array(view.eye);
    let target = Vec3::from_array(view.target);
    let up = Vec3::from_array(view.up).normalize_or_zero();
    let forward = (target - eye).normalize_or_zero();
    if forward == Vec3::ZERO {
        return;
    }
    let right = forward
        .cross(if up == Vec3::ZERO { Vec3::Y } else { up })
        .normalize_or_zero();
    let true_up = right.cross(forward).normalize_or_zero();
    let depth = (target - eye).length().clamp(25.0, 250.0) * 0.35;
    let half_h = depth * (view.fov.clamp(5.0, 140.0).to_radians() * 0.5).tan();
    let aspect = if cam.aspect.is_finite() && cam.aspect > 0.1 {
        cam.aspect
    } else {
        16.0 / 9.0
    };
    let half_w = half_h * aspect;
    let center = eye + forward * depth;
    let corners = [
        center + true_up * half_h - right * half_w,
        center + true_up * half_h + right * half_w,
        center - true_up * half_h + right * half_w,
        center - true_up * half_h - right * half_w,
    ];
    let frustum_stroke = Stroke::new(2.0, Color32::from_rgb(255, 200, 60));
    if let Some(eye_px) = project_point(vp, rect, eye) {
        painter.circle_filled(eye_px, 4.5, Color32::from_rgb(70, 230, 255));
        if let Some(tgt_px) = project_point(vp, rect, target) {
            painter.line_segment(
                [eye_px, tgt_px],
                Stroke::new(1.5, Color32::from_rgb(255, 130, 70)),
            );
            painter.circle_filled(tgt_px, 4.0, Color32::from_rgb(255, 130, 70));
        }
        if let Some(up_px) = project_point(vp, rect, eye + true_up * (depth * 0.45)) {
            painter.line_segment(
                [eye_px, up_px],
                Stroke::new(2.0, Color32::from_rgb(90, 240, 120)),
            );
        }
        let proj: Vec<Option<Pos2>> = corners
            .iter()
            .map(|&c| project_point(vp, rect, c))
            .collect();
        for p in proj.iter().flatten() {
            painter.line_segment([eye_px, *p], frustum_stroke);
        }
        for i in 0..4 {
            if let (Some(a), Some(b)) = (proj[i], proj[(i + 1) % 4]) {
                painter.line_segment([a, b], frustum_stroke);
            }
        }
    }
}

fn draw_collision_controls(col: &mut CollisionOverlay, ui: &mut Ui) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        if let Some(hit) = col.picked {
            ui.strong(format!(
                "Picked: part #{}, tri #{}, mat #{}, normal=({:.2},{:.2},{:.2})",
                hit.mesh, hit.triangle, hit.material, hit.normal.x, hit.normal.y, hit.normal.z
            ));
        } else {
            ui.weak("Click a triangle on the 3D collision mesh to inspect it");
        }
    });
    if col.parts.len() > 1 || !col.materials.is_empty() {
        ui.horizontal_wrapped(|ui| {
            if col.parts.len() > 1 {
                ui.collapsing(format!("Parts ({})", col.parts.len()), |ui| {
                    ui.horizontal(|ui| {
                        if ui.small_button("All").clicked() {
                            for v in col.visible_parts.values_mut() {
                                *v = true;
                            }
                            changed = true;
                        }
                        if ui.small_button("None").clicked() {
                            for v in col.visible_parts.values_mut() {
                                *v = false;
                            }
                            changed = true;
                        }
                    });
                    for (&part, vis) in &mut col.visible_parts {
                        let c = part_colour(part);
                        ui.horizontal(|ui| {
                            let color =
                                Color32::from_rgb(to_byte(c[0]), to_byte(c[1]), to_byte(c[2]));
                            paint_swatch(ui, color);
                            if ui.checkbox(vis, format!("Part {part}")).changed() {
                                changed = true;
                            }
                        });
                    }
                });
            }
            if !col.materials.is_empty() {
                ui.collapsing(format!("Material Legend ({})", col.materials.len()), |ui| {
                    for (idx, info, tris) in &col.materials {
                        let c = part_colour(*idx);
                        let color = Color32::from_rgb(to_byte(c[0]), to_byte(c[1]), to_byte(c[2]));
                        ui.horizontal(|ui| {
                            paint_swatch(ui, color);
                            ui.monospace(format!(
                                "mat #{idx}: attr={:#x} extra={:?} ({tris} tris)",
                                info.attribute, info.attr
                            ));
                        });
                    }
                });
            }
        });
    }
    changed
}

fn paint_swatch(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 2.0, color);
}

fn draw_model_controls(model: &mut ModelOverlay, ui: &mut Ui) -> bool {
    let show_bones = !model.joints.is_empty();
    let show_parts = model.part_ids.len() > 1;
    if !show_bones && !show_parts {
        return false;
    }
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        if show_bones {
            ui.checkbox(&mut model.show_bones, "Show skeleton bones");
            ui.collapsing(format!("Bone Hierarchy ({})", model.joints.len()), |ui| {
                ScrollArea::vertical()
                    .id_salt("model_bones")
                    .max_height(140.0)
                    .show(ui, |ui| {
                        for (idx, joint) in model.joints.iter().enumerate() {
                            let parent = if usize::from(joint.parent) < model.joints.len() {
                                format!("p={}", joint.parent)
                            } else {
                                "root".to_owned()
                            };
                            let label = format!(
                                "#{idx} no={} ({parent}) len={:.1} ofs=({:.1},{:.1},{:.1})",
                                joint.no,
                                joint.length,
                                joint.offset[0],
                                joint.offset[1],
                                joint.offset[2]
                            );
                            if ui
                                .selectable_label(model.selected_joint == Some(idx), label)
                                .clicked()
                            {
                                model.selected_joint = Some(idx);
                                model.show_bones = true;
                            }
                        }
                    });
            });
        }
        if show_parts {
            ui.collapsing(format!("Parts ({})", model.part_ids.len()), |ui| {
                for (&part, vis) in &mut model.visible_parts {
                    if ui.checkbox(vis, format!("Part {part}")).changed() {
                        changed = true;
                    }
                }
            });
        }
    });
    changed
}

fn draw_obj_collision_controls(col: &mut ObjCollisionOverlay, ui: &mut Ui) -> bool {
    let mut changed = false;
    ui.collapsing(
        format!(
            "rObjCollision shapes ({} across {} nodes)",
            col.shapes.len(),
            col.visible_nodes.len()
        ),
        |ui| {
            for (&node, vis) in &mut col.visible_nodes {
                let count = col.shapes.iter().filter(|s| s.node == node).count();
                if ui
                    .checkbox(vis, format!("Node #{node} ({count} shapes)"))
                    .changed()
                {
                    changed = true;
                }
            }
        },
    );
    changed
}

fn draw_nav_controls(nav: &mut NavOverlay, ui: &mut Ui) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!(
            "rNavigationMesh `{}`: {} vertices, {} nodes, {} areas",
            nav.name, nav.vertices, nav.nodes, nav.areas
        ));
        changed |= ui.checkbox(&mut nav.show_walkable, "Walkable").changed();
        changed |= ui
            .checkbox(&mut nav.show_disconnected, "Disconnected")
            .changed();
    });
    changed
}

/// Renders a `KHR_materials_variants` selector in the 3D toolbar when `mesh` declares variants.
pub(crate) fn variant_selector(variant: &mut Option<usize>, mesh: &Mesh, ui: &mut Ui) {
    let variants = mesh.scene.variants();
    if variants.is_empty() {
        return;
    }
    if variant.is_some_and(|idx| idx >= variants.len()) {
        *variant = None;
    }
    let selected = variant
        .and_then(|idx| variants.get(idx).map(String::as_str))
        .unwrap_or("Default")
        .to_owned();
    ui.separator();
    egui::ComboBox::from_label("Variant")
        .selected_text(selected)
        .show_ui(ui, |ui| {
            if ui.selectable_label(variant.is_none(), "Default").clicked() {
                *variant = None;
            }
            for (idx, name) in variants.iter().enumerate() {
                if ui.selectable_label(*variant == Some(idx), name).clicked() {
                    *variant = Some(idx);
                }
            }
        });
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped 0..=1 float scaled to 0..=255"
)]
fn to_byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}
