//! Pure scene loading, camera conversion, bounds calculation, and mesh skinning helpers for
//! [`super::event_3d`].

use crate::content::Records;
use crate::orbit::valid_aspect;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::event_list::EventName;
use ddon_client::scheduler::Scheduler;
use ddon_export::event::Source;
use ddon_export::event::live::{EvaluatedCamera, LiveEvent};
use ddon_render::glam::{Mat4, Vec3};
use ddon_render::skinning::deform_vertices;
use ddon_render::{Bounds, Camera, Draw, Image, Input, Projection, Scene, SceneError, Vertex};

pub(super) struct LoadedBundle {
    pub(super) live: LiveEvent,
    pub(super) actor_scenes: Vec<Option<Scene>>,
    pub(super) stage_scene: Option<Scene>,
    pub(super) bounds: Option<Bounds>,
}

pub(super) fn camera_from_evaluated(cam: &EvaluatedCamera, aspect: f32) -> Camera {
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

pub(super) fn build_bundle(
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
    let none = |uri: &str| {
        Err(SceneError::Resource {
            uri: uri.to_owned(),
            reason: "unexpected external URI".to_owned(),
        })
    };
    let decode = |bytes: &[u8]| -> Result<Image, SceneError> {
        let d = ddon_export::texture::decode_png(bytes)
            .map_err(|e| SceneError::ImageDecode(e.to_string()))?;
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

pub(super) fn compute_live_bounds(
    live: &LiveEvent,
    actor_scenes: &[Option<Scene>],
) -> Option<Bounds> {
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

pub(super) fn draw_verts<'a>(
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
