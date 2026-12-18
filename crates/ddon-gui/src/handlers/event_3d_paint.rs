//! Viewport painting and posed-scene composition helpers for [`super::event_3d`].

use super::event_3d::Event3dPlayer;
use super::geom3d::project_point;
use super::timeline::TimelineState;
use crate::model3d::part_colour;
use crate::orbit::valid_aspect;
use ddon_export::convo_graph::TimelinePreview;
use ddon_export::event::live::{EvaluatedCamera, LightKind, LiveEventFrame};
use ddon_render::glam::{Mat4, Vec3};
use ddon_render::skinning::deform_vertices;
use ddon_render::{Camera, Draw, Scene, Vertex};
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, Vec2};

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

pub(super) fn paint_ground_grid(painter: &Painter, rect: Rect, vp: Mat4) {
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

pub(super) fn paint_meshes(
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

pub(super) fn paint_skeletons(painter: &Painter, rect: Rect, vp: Mat4, eval: &LiveEventFrame) {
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

pub(super) fn paint_lights(painter: &Painter, rect: Rect, vp: Mat4, eval: &LiveEventFrame) {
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

pub(super) fn paint_camera_gizmo(painter: &Painter, rect: Rect, vp: Mat4, cam: &EvaluatedCamera) {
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

pub(super) fn paint_subtitle_banner(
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

pub(super) fn append_scene(dst: &mut Scene, src: &Scene, world: Mat4, joint_mats: &[Mat4]) {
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
