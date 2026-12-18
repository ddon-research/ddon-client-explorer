//! Camera lists written as a glTF document: per cut, a perspective camera on a node at the eye,
//! turned to look at a second node at the target, and an animation of both keyed at every
//! frame, its field of view in the animation's `extras`.

use super::sidecar::{CutMap, ListMap, Sidecar, YfovRoute};
use super::{CameraError, ExportOptions, Exported, ListSummary, look_at, views};
use crate::gltf_builder;
use crate::motion::ListSource;
use crate::motion::gltf_io::{self, Accessors, Keyed};
use ddon_client::camera_list::{Camera, CameraList, Cameras};
use ddon_client::core::Resource;
use gltf::json::animation::{Animation, Property};
use gltf::json::camera::{Perspective, Type};
use gltf::json::scene::UnitQuaternion;
use gltf::json::validation::Checked;
use gltf::json::{Index, Node, Scene};

/// The near plane of every camera, in the lists' units.
const ZNEAR: f32 = 1.0;

pub(super) fn export(
    lists: &[ListSource<'_>],
    options: &ExportOptions,
) -> Result<Exported, CameraError> {
    let mut root = gltf_builder::empty_root();
    let mut bin = Vec::new();
    let mut nodes = Vec::new();
    let mut maps = Vec::new();
    let mut summaries = Vec::new();
    {
        let mut accessors = Accessors::new(&mut root, &mut bin);
        for list in lists {
            let failed = |why: String| CameraError(format!("{}: {why}", list.path));
            let cameras = match CameraList::read(list.bytes, options.layout) {
                Ok(CameraList::V5(cameras)) => cameras,
                Ok(CameraList::Unknown { version, .. }) => {
                    return Err(failed(format!("version {version} has no layout here")));
                }
                Err(error) => return Err(failed(error.to_string())),
            };
            let mut cuts = Vec::new();
            let mut frames = 0;
            for camera in &cameras.cameras {
                let cut = cut(&mut accessors, &list.name, camera)?;
                frames += u64::from(camera.frame_num);
                nodes.extend([cut.camera_node, cut.target_node]);
                cuts.push(cut);
            }
            summaries.push(ListSummary {
                name: list.name.clone(),
                cuts: cuts.len(),
                frames,
            });
            maps.push(ListMap {
                path: list.path.clone(),
                name: list.name.clone(),
                sha256: crate::motion::sha256(list.bytes),
                cameras: Cameras::clone(&cameras),
                cuts,
            });
        }
    }
    let nodes = nodes
        .into_iter()
        .map(|node| Index::new(u32::try_from(node).unwrap_or(u32::MAX)))
        .collect();
    let scene = root.push(Scene {
        extensions: None,
        extras: None,
        name: None,
        nodes,
    });
    root.scene = Some(scene);
    let (document, buffer) = gltf_io::finish(root, bin, options.container, &options.name)
        .map_err(|error| CameraError(error.to_string()))?;
    Ok(Exported {
        document,
        buffer,
        sidecar: Sidecar {
            format: super::sidecar::FORMAT.to_owned(),
            layout: options.layout,
            yfov: YfovRoute::AnimationExtras,
            lists: maps,
        },
        lists: summaries,
    })
}

/// The cut of `camera`: its camera and target nodes and its animation.
fn cut(accessors: &mut Accessors<'_>, list: &str, camera: &Camera) -> Result<CutMap, CameraError> {
    let name = format!("{list}_{:03}", camera.slot);
    let views =
        views(camera).map_err(|error| CameraError(format!("camera {}: {error}", camera.slot)))?;
    let rotations: Vec<[f32; 4]> = views
        .iter()
        .map(|view| look_at(view.eye, view.target, view.up))
        .collect();
    let first = views
        .first()
        .ok_or_else(|| CameraError("a camera of no frames".to_owned()))?;
    let lens = accessors.root().push(gltf::json::Camera {
        name: Some(name.clone()),
        orthographic: None,
        perspective: Some(Perspective {
            aspect_ratio: Some(camera.aspect),
            yfov: first.fov.to_radians(),
            zfar: None,
            znear: ZNEAR,
            extensions: None,
            extras: None,
        }),
        type_: Checked::Valid(Type::Perspective),
        extensions: None,
        extras: None,
    });
    let camera_node = accessors
        .root()
        .push(Node {
            name: Some(name.clone()),
            camera: Some(lens),
            translation: Some(first.eye),
            rotation: rotations.first().map(|&rotation| UnitQuaternion(rotation)),
            ..Node::default()
        })
        .value();
    let target_node = accessors
        .root()
        .push(Node {
            name: Some(format!("{name}_target")),
            translation: Some(first.target),
            ..Node::default()
        })
        .value();
    let times = accessors.frame_times(views.len());
    let yfov: Vec<f32> = views.iter().map(|view| view.fov.to_radians()).collect();
    let mut animation = Animation {
        extensions: None,
        extras: gltf_builder::extras(&serde_json::json!({
            "yfov": { "node": camera_node, "radians": yfov },
            "frame_num": camera.frame_num,
            "frames_per_second": ddon_client::pose::FRAMES_PER_SECOND,
        })),
        channels: Vec::new(),
        name: Some(name.clone()),
        samplers: Vec::new(),
    };
    let on = |node: usize| Keyed { times, node };
    let eyes: Vec<f32> = views.iter().flat_map(|view| view.eye).collect();
    let targets: Vec<f32> = views.iter().flat_map(|view| view.target).collect();
    let rotations: Vec<f32> = rotations.into_iter().flatten().collect();
    accessors.channel(
        &mut animation,
        on(camera_node),
        Property::Translation,
        &eyes,
    );
    accessors.channel(
        &mut animation,
        on(camera_node),
        Property::Rotation,
        &rotations,
    );
    accessors.channel(
        &mut animation,
        on(target_node),
        Property::Translation,
        &targets,
    );
    accessors.push_animation(animation);
    Ok(CutMap {
        slot: camera.slot,
        animation: name,
        camera_node,
        target_node,
    })
}
