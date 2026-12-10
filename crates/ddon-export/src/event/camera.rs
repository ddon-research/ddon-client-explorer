//! Animated glTF camera construction from `uOfsMotionCamera` (`mpCameraList` `.lcm`, `mCut`,
//! `mFrame`, `mSpeed`) using `rCameraList` and `ddon_export::camera::look_at`.

use super::gltf_merge::{add_scene_roots, push_nonempty_animation};
use crate::camera::look_at;
use crate::gltf_builder::{self, Builder};
use crate::motion::gltf_io::{Accessors, Keyed};
use ddon_client::Layout;
use ddon_client::camera_list::{Camera, CameraList, Cameras};
use ddon_client::core::Resource;
use ddon_client::deps::ResourceKey;
use ddon_client::dti::class_id;
use ddon_client::pose::FRAMES_PER_SECOND;
use ddon_client::resolve::Resolver;
use ddon_client::scheduler::{Schedule, Track, Unit, Value};
use gltf::json::animation::{Animation, Property};
use gltf::json::camera::{Perspective, Type};
use gltf::json::scene::UnitQuaternion;
use gltf::json::validation::Checked;
use gltf::json::{Camera as GltfCamera, Node};
use serde::Serialize;

/// Default near clipping plane in centimetres when `mNearPlane` is absent.
const DEFAULT_ZNEAR: f32 = 1.0;

/// Summary of an exported `uOfsMotionCamera` unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExportedCamera {
    pub(crate) unit_name: String,
    pub(crate) cuts: usize,
    pub(crate) frames: usize,
    pub(crate) camera_node: usize,
    pub(crate) target_node: usize,
}

#[derive(Serialize)]
struct CutMeta {
    start_frame: u32,
    end_frame: u32,
    slot: u16,
}

struct SampledCutFrame {
    timeline_frame: u32,
    eye: [f32; 3],
    target: [f32; 3],
    rotation: [f32; 4],
    yfov_rad: f32,
    aspect: f32,
}

/// Exports every `uOfsMotionCamera` unit across `schedules` into `builder`.
pub(crate) fn export_cameras(
    builder: &mut Builder,
    schedules: &[&Schedule],
    resolver: &Resolver<'_>,
    layout: Layout,
    notes: &mut Vec<String>,
) -> Vec<ExportedCamera> {
    let cam_dti = class_id("uOfsMotionCamera");
    let mut exported = Vec::new();
    for schedule in schedules {
        for unit in schedule
            .units()
            .into_iter()
            .filter(|unit| unit.dti_id == cam_dti)
        {
            if let Some(cam) =
                export_camera_unit(builder, &unit, schedule.frame_max, resolver, layout, notes)
            {
                exported.push(cam);
            }
        }
    }
    exported
}

fn export_camera_unit(
    builder: &mut Builder,
    unit: &Unit<'_>,
    frame_max: u32,
    resolver: &Resolver<'_>,
    layout: Layout,
    notes: &mut Vec<String>,
) -> Option<ExportedCamera> {
    let unit_name = unit_name(unit);
    let Some(lcm_key) = camera_list_key(unit) else {
        notes.push(format!("{unit_name}: no mpCameraList resource"));
        return None;
    };
    let cameras = match load_camera_list(&lcm_key, resolver, layout) {
        Ok(cameras) => cameras,
        Err(why) => {
            notes.push(format!("{unit_name} ({lcm_key}): {why}"));
            return None;
        }
    };
    let cuts = resolve_cut_segments(unit, &cameras, frame_max, notes, &unit_name);
    if cuts.is_empty() {
        notes.push(format!("{unit_name} ({lcm_key}): no playable camera cuts"));
        return None;
    }
    let samples = sample_cuts(unit, &cameras, &cuts, notes, &unit_name);
    let first = samples.first()?;
    let (znear, zfar) = clipping_planes(unit);
    let aspect_ratio = (first.aspect > 0.0).then_some(first.aspect);
    let lens = builder.root.push(GltfCamera {
        name: Some(unit_name.clone()),
        orthographic: None,
        perspective: Some(Perspective {
            aspect_ratio,
            yfov: first.yfov_rad,
            zfar,
            znear,
            extensions: None,
            extras: None,
        }),
        type_: Checked::Valid(Type::Perspective),
        extensions: None,
        extras: None,
    });
    let camera_node = builder
        .root
        .push(Node {
            name: Some(unit_name.clone()),
            camera: Some(lens),
            translation: Some(first.eye),
            rotation: Some(UnitQuaternion(first.rotation)),
            extras: gltf_builder::extras(&serde_json::json!({
                "ddon_class": "uOfsMotionCamera",
                "camera_list": lcm_key.to_string(),
                "cuts": cuts,
            })),
            ..Node::default()
        })
        .value();
    let target_node = builder
        .root
        .push(Node {
            name: Some(format!("{unit_name}_target")),
            translation: Some(first.target),
            ..Node::default()
        })
        .value();
    add_scene_roots(&mut builder.root, "event", &[camera_node, target_node]);
    push_camera_animation(builder, &unit_name, camera_node, target_node, &samples);
    Some(ExportedCamera {
        unit_name,
        cuts: cuts.len(),
        frames: samples.len(),
        camera_node,
        target_node,
    })
}

fn push_camera_animation(
    builder: &mut Builder,
    unit_name: &str,
    camera_node: usize,
    target_node: usize,
    samples: &[SampledCutFrame],
) {
    let frames: Vec<u32> = samples.iter().map(|s| s.timeline_frame).collect();
    let eyes: Vec<f32> = samples.iter().flat_map(|s| s.eye).collect();
    let targets: Vec<f32> = samples.iter().flat_map(|s| s.target).collect();
    let rotations: Vec<f32> = samples.iter().flat_map(|s| s.rotation).collect();
    let yfov: Vec<f32> = samples.iter().map(|s| s.yfov_rad).collect();

    let mut accessors = Accessors::new(&mut builder.root, &mut builder.bin);
    let times = accessors.times(&frames);
    let mut animation = Animation {
        extensions: None,
        extras: gltf_builder::extras(&serde_json::json!({
            "yfov": { "node": camera_node, "radians": yfov },
            "frames_per_second": FRAMES_PER_SECOND,
            "frame_count": samples.len(),
        })),
        channels: Vec::new(),
        name: Some(format!("{unit_name}_camera")),
        samplers: Vec::new(),
    };
    accessors.channel(
        &mut animation,
        Keyed {
            times,
            node: camera_node,
        },
        Property::Translation,
        &eyes,
    );
    accessors.channel(
        &mut animation,
        Keyed {
            times,
            node: camera_node,
        },
        Property::Rotation,
        &rotations,
    );
    accessors.channel(
        &mut animation,
        Keyed {
            times,
            node: target_node,
        },
        Property::Translation,
        &targets,
    );
    push_nonempty_animation(&mut builder.root, animation);
}

fn unit_name(unit: &Unit<'_>) -> String {
    unit.track.track.name_text().map_or_else(
        || "camera".to_owned(),
        |t| {
            let s = String::from_utf8_lossy(t.as_bytes()).into_owned();
            if s.is_empty() { "camera".to_owned() } else { s }
        },
    )
}

fn camera_list_key(unit: &Unit<'_>) -> Option<ResourceKey> {
    let track = unit.property("mpCameraList")?;
    for key in &track.keys {
        if let Value::Resource(Some(res)) = &key.value {
            let path = String::from_utf8_lossy(res.path.as_bytes()).into_owned();
            if !path.is_empty() {
                return Some(ResourceKey::Path {
                    type_id: res.type_id,
                    path,
                });
            }
        }
    }
    None
}

fn load_camera_list(
    key: &ResourceKey,
    resolver: &Resolver<'_>,
    layout: Layout,
) -> Result<Cameras, String> {
    let bytes = resolver.lookup(key).bytes?;
    match CameraList::read(&bytes, layout) {
        Ok(CameraList::V5(cameras)) => Ok(cameras),
        Ok(CameraList::Unknown { version, .. }) => {
            Err(format!("unsupported rCameraList version {version}"))
        }
        Err(error) => Err(error.to_string()),
    }
}

fn resolve_cut_segments(
    unit: &Unit<'_>,
    cameras: &Cameras,
    frame_max: u32,
    notes: &mut Vec<String>,
    unit_name: &str,
) -> Vec<CutMeta> {
    let cut_keys = int_keys(unit.property("mCut"));
    if cut_keys.is_empty() {
        let mut cursor = 0u32;
        let mut out = Vec::new();
        for cam in &cameras.cameras {
            let len = cam.frame_num.max(1);
            out.push(CutMeta {
                start_frame: cursor,
                end_frame: cursor.saturating_add(len),
                slot: cam.slot,
            });
            cursor = cursor.saturating_add(len);
        }
        return out;
    }
    let mut segments = Vec::new();
    for (idx, &(start, raw_slot)) in cut_keys.iter().enumerate() {
        let Ok(slot) = u16::try_from(raw_slot) else {
            notes.push(format!(
                "{unit_name}: negative cut slot {raw_slot} at frame {start}"
            ));
            continue;
        };
        let Some(cam) = find_camera(cameras, slot) else {
            notes.push(format!(
                "{unit_name}: missing camera slot {slot} at frame {start}"
            ));
            continue;
        };
        let next_start = cut_keys.get(idx + 1).map(|&(f, _)| f);
        let default_end = start.saturating_add(cam.frame_num.max(1));
        let end = match next_start {
            Some(next) if next > start => next,
            _ if frame_max > start => default_end.min(frame_max),
            _ => default_end,
        };
        if end > start {
            segments.push(CutMeta {
                start_frame: start,
                end_frame: end,
                slot,
            });
        }
    }
    segments
}

fn sample_cuts(
    unit: &Unit<'_>,
    cameras: &Cameras,
    cuts: &[CutMeta],
    notes: &mut Vec<String>,
    unit_name: &str,
) -> Vec<SampledCutFrame> {
    let frame_keys = float_keys(unit.property("mFrame"));
    let speed_keys = float_keys(unit.property("mSpeed"));
    let mut out = Vec::new();
    for cut in cuts {
        let Some(cam) = find_camera(cameras, cut.slot) else {
            continue;
        };
        let base_local = float_at(&frame_keys, cut.start_frame).unwrap_or(0.0);
        let speed = match float_at(&speed_keys, cut.start_frame) {
            Some(s) if s > 0.0 => s,
            _ => 1.0,
        };
        for frame in cut.start_frame..cut.end_frame {
            #[expect(
                clippy::cast_precision_loss,
                reason = "frame offset within a cut fits in f32 exactly"
            )]
            let delta = (frame - cut.start_frame) as f32;
            let local_frame = base_local + delta * speed;
            let view = match cam.view(local_frame) {
                Ok(v) => v,
                Err(error) => {
                    notes.push(format!(
                        "{unit_name} cut {} frame {frame}: {error}",
                        cut.slot
                    ));
                    break;
                }
            };
            out.push(SampledCutFrame {
                timeline_frame: frame,
                eye: view.eye,
                target: view.target,
                rotation: look_at(view.eye, view.target, view.up),
                yfov_rad: view.fov.to_radians().max(0.01),
                aspect: cam.aspect,
            });
        }
    }
    out
}

fn find_camera(cameras: &Cameras, slot: u16) -> Option<&Camera> {
    cameras.cameras.iter().find(|cam| cam.slot == slot)
}

fn clipping_planes(unit: &Unit<'_>) -> (f32, Option<f32>) {
    let near = float_keys(unit.property("mNearPlane"))
        .first()
        .map_or(
            DEFAULT_ZNEAR,
            |&(_, v)| if v > 0.0 { v } else { DEFAULT_ZNEAR },
        );
    let far = float_keys(unit.property("mFarPlane"))
        .first()
        .and_then(|&(_, v)| (v > near).then_some(v));
    (near, far)
}

fn int_keys(track: Option<&Track>) -> Vec<(u32, i32)> {
    let Some(track) = track else {
        return Vec::new();
    };
    let mut out: Vec<(u32, i32)> = track
        .keys
        .iter()
        .filter_map(|key| match key.value {
            Value::Int(v) => Some((key.frame.unwrap_or(0), v)),
            _ => None,
        })
        .collect();
    out.sort_by_key(|(frame, _)| *frame);
    out
}

fn float_keys(track: Option<&Track>) -> Vec<(u32, f32)> {
    let Some(track) = track else {
        return Vec::new();
    };
    let mut out: Vec<(u32, f32)> = track
        .keys
        .iter()
        .filter_map(|key| match key.value {
            Value::Float(v) => Some((key.frame.unwrap_or(0), v)),
            _ => None,
        })
        .collect();
    out.sort_by_key(|(frame, _)| *frame);
    out
}

fn float_at(keys: &[(u32, f32)], frame: u32) -> Option<f32> {
    keys.iter()
        .rev()
        .find(|&&(f, _)| f <= frame)
        .map(|&(_, v)| v)
}
