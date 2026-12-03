//! How far a motion list lies from the glTF document it was built from: the list exported
//! again on the rig the sidecar holds, and each animation's channels beside the document's at
//! every frame, their nodes matched by name.

use super::gltf_io::{self, Keys, PathKey, Read};
use super::sidecar::{JointMap, RigMap, Sidecar};
use super::{Container, ExportOptions, ImportFiles, ListSource, ModelDocument, RigSource};
use crate::gltf_builder;
use glam::{Quat, Vec3};
use gltf::json::scene::UnitQuaternion;
use gltf::json::{Index, Node, Scene, Skin};
use std::collections::BTreeMap;

/// Two documents' animations beside each other.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Distance {
    /// The animations both documents hold.
    pub(crate) animations: usize,
    /// The rotation and translation channels of those animations that both drive.
    pub(crate) channels: usize,
    /// The largest angle between a channel's two rotations at a frame, in degrees.
    pub(crate) rotation: f32,
    /// The largest distance between a channel's two translations at a frame.
    pub(crate) translation: f32,
}

/// The channels a comparison reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Compared {
    /// Rotations and translations: a skeleton's pose.
    Poses,
    /// Translations alone: where a camera's eye and target are, which its rotation follows
    /// from.
    Places,
}

/// `built`'s animations beside `edited`'s of the same names, over each channel's frames in
/// `built`.
pub(crate) fn between(edited: &Read, built: &Read, compared: Compared) -> Distance {
    let skipped = |path: PathKey| match path {
        PathKey::Scale => true,
        PathKey::Rotation => compared == Compared::Places,
        PathKey::Translation => false,
    };
    let name_of = |read: &Read, node: usize| -> Option<String> { read.names.get(node)?.clone() };
    let mut distance = Distance::default();
    for (animation, channels) in &built.animations {
        let Some(wanted) = edited.animations.get(animation) else {
            continue;
        };
        distance.animations += 1;
        let by_name: BTreeMap<(String, PathKey), &Keys> = wanted
            .iter()
            .filter_map(|((node, path), keys)| Some(((name_of(edited, *node)?, *path), keys)))
            .collect();
        for ((node, path), found) in channels {
            let wanted = name_of(built, *node).and_then(|name| by_name.get(&(name, *path)));
            let (Some(wanted), false) = (wanted, skipped(*path)) else {
                continue;
            };
            distance.channels += 1;
            let last = found.times.last().copied().unwrap_or(0.0);
            let rotation = *path == PathKey::Rotation;
            for time in (0..).map(gltf_io::seconds).take_while(|time| *time <= last) {
                let (Some(a), Some(b)) = (wanted.at(time, rotation), found.at(time, rotation))
                else {
                    continue;
                };
                if rotation {
                    let (a, b) = (Quat::from_array(a), Quat::from_array(b));
                    let angle = a.normalize().angle_between(b.normalize()).to_degrees();
                    distance.rotation = distance.rotation.max(angle);
                } else {
                    let apart = Vec3::from_slice(&a).distance(Vec3::from_slice(&b));
                    distance.translation = distance.translation.max(apart);
                }
            }
        }
    }
    distance
}

/// A document of the joints alone, as a model document holds them: each joint's node with its
/// rest, number and offset, and the skin that lists them.
fn rig_document(joints: &[JointMap]) -> Result<Vec<u8>, String> {
    let index = |at: usize| {
        u32::try_from(at)
            .map(Index::new)
            .map_err(|_| "too many joints")
    };
    let mut root = gltf_builder::empty_root();
    let mut roots = Vec::new();
    for (at, joint) in joints.iter().enumerate() {
        let children = joints
            .iter()
            .enumerate()
            .filter(|(_, child)| child.parent == Some(at))
            .map(|(child, _)| index(child))
            .collect::<Result<Vec<Index<Node>>, _>>()?;
        if joint.parent.is_none() {
            roots.push(index(at)?);
        }
        root.push(Node {
            name: Some(joint.name.clone()),
            translation: Some(joint.rest.translation),
            rotation: Some(UnitQuaternion(joint.rest.rotation)),
            scale: Some(joint.rest.scale),
            children: (!children.is_empty()).then_some(children),
            extras: gltf_builder::extras(&serde_json::json!({
                "no": joint.no,
                "offset": joint.offset,
            })),
            ..Node::default()
        });
    }
    root.push(Skin {
        extensions: None,
        extras: None,
        inverse_bind_matrices: None,
        joints: (0..joints.len()).map(index).collect::<Result<_, _>>()?,
        name: None,
        skeleton: None,
    });
    let scene = root.push(Scene {
        extensions: None,
        extras: None,
        name: None,
        nodes: roots,
    });
    root.scene = Some(scene);
    root.to_vec().map_err(|error| error.to_string())
}

/// The motion list `built`, the list `list` of `files`' sidecar, beside the document of
/// `files`, which it was imported from: the motions the document holds, exported again.
pub(crate) fn distance(
    files: &ImportFiles<Sidecar>,
    list: &str,
    built: &[u8],
) -> Result<Distance, String> {
    let sidecar = &files.sidecar;
    let map = sidecar
        .lists
        .iter()
        .find(|map| map.name == list)
        .ok_or_else(|| format!("the sidecar holds no list `{list}`"))?;
    let motions = map
        .motions
        .iter()
        .filter(|motion| motion.animation.is_some())
        .map(|motion| motion.index)
        .collect();
    let joints = match &sidecar.rig {
        RigMap::Model { joints, .. } => Some(rig_document(joints)?),
        RigMap::Stored { .. } => None,
    };
    let no_buffer = |uri: &str| Err(format!("no {uri}"));
    let rig = joints.as_ref().map_or(RigSource::None, |document| {
        RigSource::Model(ModelDocument {
            document,
            buffer: &no_buffer,
        })
    });
    let lists = [ListSource {
        path: map.path.clone(),
        name: map.name.clone(),
        bytes: built,
    }];
    let options = ExportOptions {
        motions: Some(motions),
        root: sidecar.root,
        layout: sidecar.layout,
        container: Container::Glb,
        name: "built".to_owned(),
        uri_prefix: String::new(),
    };
    let exported = super::export(&lists, &rig, &options).map_err(|error| error.0)?;
    let again = gltf_io::read(&exported.document, &no_buffer).map_err(|error| error.0)?;
    let edited =
        gltf_io::read(&files.document, &|uri| files.buffer(uri)).map_err(|error| error.0)?;
    Ok(between(&edited, &again, Compared::Poses))
}
