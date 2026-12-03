//! What the motion tests share: a GLB document's channel edited in place, and a document's
//! animations walked frame by frame into each node's world transform.

use glam::{Mat4, Quat, Vec3};
use std::collections::BTreeMap;

/// A GLB file's JSON and binary chunk.
fn glb_parts(glb: &[u8]) -> (gltf::json::Root, Vec<u8>) {
    let parts = gltf::binary::Glb::from_slice(glb).expect("a GLB file");
    let root = gltf::json::Root::from_slice(&parts.json).expect("its JSON reads");
    (root, parts.bin.map_or_default(std::borrow::Cow::into_owned))
}

/// The GLB file of `root` and `bin`.
fn glb_of(root: &gltf::json::Root, bin: Vec<u8>) -> Vec<u8> {
    let mut json = root.to_vec().expect("the JSON writes");
    while json.len() % 4 != 0 {
        json.push(b' ');
    }
    let length = 12 + 8 + json.len() + 8 + bin.len();
    gltf::binary::Glb {
        header: gltf::binary::Header {
            magic: *b"glTF",
            version: 2,
            length: u32::try_from(length).expect("a small file"),
        },
        json: json.into(),
        bin: Some(bin.into()),
    }
    .to_vec()
    .expect("the GLB writes")
}

/// The index of the node whose `extras` name joint number `no`, or named `name`.
pub(crate) fn node_numbered(glb: &[u8], no: u8) -> usize {
    let (root, _) = glb_parts(glb);
    root.nodes
        .iter()
        .position(|node| {
            node.extras.as_ref().is_some_and(|raw| {
                serde_json::from_str::<serde_json::Value>(raw.get())
                    .is_ok_and(|value| value["no"] == no)
            })
        })
        .expect("a node of that number")
}

/// `glb` with the values of animation `name`'s channel on `node`'s `path` passed through
/// `edit`, each key's index and its components.
pub(crate) fn edit_channel(
    glb: &[u8],
    name: &str,
    node: usize,
    path: gltf::json::animation::Property,
    edit: impl Fn(usize, &mut [f32]),
) -> Vec<u8> {
    let (root, mut bin) = glb_parts(glb);
    let animation = root
        .animations
        .iter()
        .find(|animation| animation.name.as_deref() == Some(name))
        .expect("the animation");
    let channel = animation
        .channels
        .iter()
        .find(|channel| {
            channel.target.node.value() == node
                && channel.target.path == gltf::json::validation::Checked::Valid(path)
        })
        .expect("the channel");
    let sampler = &animation.samplers[channel.sampler.value()];
    let accessor = &root.accessors[sampler.output.value()];
    let view = &root.buffer_views[accessor.buffer_view.expect("a view").value()];
    let offset = usize::try_from(view.byte_offset.map_or(0, |o| o.0)).expect("an offset");
    let width = if path == gltf::json::animation::Property::Rotation {
        4
    } else {
        3
    };
    let count = usize::try_from(accessor.count.0).expect("a count");
    for key in 0..count {
        let at = offset + key * width * 4;
        let mut values: Vec<f32> = bin[at..at + width * 4]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        edit(key, &mut values);
        for (slot, value) in bin[at..at + width * 4]
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(values)
        {
            slot.copy_from_slice(&value.to_le_bytes());
        }
    }
    glb_of(&root, bin)
}

/// `glb` with animation `name`'s channel on `node`'s `path` keyed again at `times` (seconds)
/// with `values` (each key's components), as an editor writes keys added, moved or removed.
pub(crate) fn replace_channel(
    glb: &[u8],
    name: &str,
    node: usize,
    path: gltf::json::animation::Property,
    times: &[f32],
    values: &[f32],
) -> Vec<u8> {
    use gltf::json::accessor::{Accessor, ComponentType, GenericComponentType, Type};
    use gltf::json::validation::{Checked, USize64};
    let (mut root, mut bin) = glb_parts(glb);
    let width = if path == gltf::json::animation::Property::Rotation {
        Type::Vec4
    } else {
        Type::Vec3
    };
    let mut push = |root: &mut gltf::json::Root, floats: &[f32], kind: Type| {
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let offset = bin.len();
        bin.extend(floats.iter().flat_map(|value| value.to_le_bytes()));
        let view = root.push(gltf::json::buffer::View {
            buffer: gltf::json::Index::new(0),
            byte_length: USize64::from(floats.len() * 4),
            byte_offset: Some(USize64::from(offset)),
            byte_stride: None,
            target: None,
            extensions: None,
            extras: None,
            name: None,
        });
        let (min, max) = if kind == Type::Scalar {
            let least = floats.iter().copied().fold(f32::INFINITY, f32::min);
            let most = floats.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            (
                Some(serde_json::json!([least])),
                Some(serde_json::json!([most])),
            )
        } else {
            (None, None)
        };
        root.push(Accessor {
            buffer_view: Some(view),
            byte_offset: None,
            count: USize64::from(floats.len() / kind.multiplicity()),
            component_type: Checked::Valid(GenericComponentType(ComponentType::F32)),
            extensions: None,
            extras: None,
            type_: Checked::Valid(kind),
            min,
            max,
            name: None,
            normalized: false,
            sparse: None,
        })
    };
    let input = push(&mut root, times, Type::Scalar);
    let output = push(&mut root, values, width);
    let animation = root
        .animations
        .iter_mut()
        .find(|animation| animation.name.as_deref() == Some(name))
        .expect("the animation");
    let sampler = animation
        .channels
        .iter()
        .find(|channel| {
            channel.target.node.value() == node && channel.target.path == Checked::Valid(path)
        })
        .expect("the channel")
        .sampler
        .value();
    animation.samplers[sampler].input = input;
    animation.samplers[sampler].output = output;
    root.buffers[0].byte_length = USize64::from(bin.len());
    glb_of(&root, bin)
}

/// Each node's world matrix on each frame of an animation: every channel keyed at the same
/// frames, the nodes without one at their rest.
pub(crate) struct Walked {
    /// By frame, each node's world matrix.
    pub(crate) frames: Vec<Vec<Mat4>>,
    /// Each node's world matrix at its rest.
    pub(crate) rest: Vec<Mat4>,
}

/// The worlds of animation `name` in `glb`, the document's own buffer.
pub(crate) fn walk(glb: &[u8], name: &str) -> Walked {
    let gltf = gltf::Gltf::from_slice(glb).expect("the document validates");
    let blob = gltf.blob.as_deref();
    let animation = gltf
        .animations()
        .find(|animation| animation.name() == Some(name))
        .expect("the animation");
    let nodes: Vec<gltf::Node<'_>> = gltf.nodes().collect();
    let rests: Vec<(Vec3, Quat, Vec3)> = nodes
        .iter()
        .map(|node| {
            let (t, r, s) = node.transform().decomposed();
            (
                Vec3::from_array(t),
                Quat::from_array(r),
                Vec3::from_array(s),
            )
        })
        .collect();
    let mut channels: BTreeMap<(usize, u8), Vec<[f32; 4]>> = BTreeMap::new();
    let mut frames = 0;
    for channel in animation.channels() {
        let reader = channel.reader(|_| blob);
        let values: Vec<[f32; 4]> = match reader.read_outputs().expect("outputs") {
            gltf::animation::util::ReadOutputs::Translations(v) => {
                v.map(|[x, y, z]| [x, y, z, 0.0]).collect()
            }
            gltf::animation::util::ReadOutputs::Scales(v) => {
                v.map(|[x, y, z]| [x, y, z, 0.0]).collect()
            }
            gltf::animation::util::ReadOutputs::Rotations(v) => v.into_f32().collect(),
            gltf::animation::util::ReadOutputs::MorphTargetWeights(_) => continue,
        };
        frames = frames.max(values.len());
        let path = match channel.target().property() {
            gltf::animation::Property::Translation => 0,
            gltf::animation::Property::Rotation => 1,
            _ => 2,
        };
        channels.insert((channel.target().node().index(), path), values);
    }
    let mut parents = vec![None; nodes.len()];
    for node in &nodes {
        for child in node.children() {
            parents[child.index()] = Some(node.index());
        }
    }
    let worlds = |frame: Option<usize>| -> Vec<Mat4> {
        let local = |index: usize| {
            let (mut t, mut r, mut s) = rests[index];
            let Some(frame) = frame else {
                return Mat4::from_scale_rotation_translation(s, r, t);
            };
            if let Some(v) = channels.get(&(index, 0)).and_then(|v| v.get(frame)) {
                t = Vec3::new(v[0], v[1], v[2]);
            }
            if let Some(v) = channels.get(&(index, 1)).and_then(|v| v.get(frame)) {
                r = Quat::from_array(*v);
            }
            if let Some(v) = channels.get(&(index, 2)).and_then(|v| v.get(frame)) {
                s = Vec3::new(v[0], v[1], v[2]);
            }
            Mat4::from_scale_rotation_translation(s, r, t)
        };
        (0..nodes.len())
            .map(|index| {
                let mut world = local(index);
                let mut at = parents[index];
                while let Some(parent) = at {
                    world = local(parent) * world;
                    at = parents[parent];
                }
                world
            })
            .collect()
    };
    Walked {
        frames: (0..frames).map(|frame| worlds(Some(frame))).collect(),
        rest: worlds(None),
    }
}

/// `glb` with its JSON passed through `edit`.
pub(crate) fn edit_document(glb: &[u8], edit: impl FnOnce(&mut gltf::json::Root)) -> Vec<u8> {
    let (mut root, bin) = glb_parts(glb);
    edit(&mut root);
    glb_of(&root, bin)
}

/// `glb` with its nodes in another order, as an editor writes them back: the node at
/// `order[k]` becomes node `k`, and every child, scene, skin and channel follows it.
pub(crate) fn reordered(glb: &[u8], order: &[usize]) -> Vec<u8> {
    use gltf::json::{Index, Node};
    edit_document(glb, |root| {
        let new_of: BTreeMap<usize, u32> = order
            .iter()
            .enumerate()
            .map(|(new, old)| (*old, u32::try_from(new).expect("a small index")))
            .collect();
        let moved = |index: &mut Index<Node>| *index = Index::new(new_of[&index.value()]);
        let nodes = std::mem::take(&mut root.nodes);
        root.nodes = order.iter().map(|&old| nodes[old].clone()).collect();
        for node in &mut root.nodes {
            node.children.iter_mut().flatten().for_each(moved);
        }
        for scene in &mut root.scenes {
            scene.nodes.iter_mut().for_each(moved);
        }
        for skin in &mut root.skins {
            skin.joints.iter_mut().for_each(moved);
            skin.skeleton.iter_mut().for_each(moved);
        }
        for animation in &mut root.animations {
            for channel in &mut animation.channels {
                moved(&mut channel.target.node);
            }
        }
    })
}
