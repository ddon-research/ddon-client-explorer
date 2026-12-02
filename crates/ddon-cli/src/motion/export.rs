//! Motion lists as glTF animations: on a model's skeleton, each motion's pose baked per frame,
//! or with no model, each track as its channel as stored.
//!
//! On a model, every joint node takes its rest as translation, rotation and scale, and a
//! `root_motion` node above the skeleton's roots carries the placement. An animation named
//! `<list>_<index>` keys every frame 0 to `frame_num − 1` at `frame / FRAMES_PER_SECOND`
//! seconds: each joint a track or a limb moves, its local translation and rotation (and its
//! scale where a scale track moves it), `LINEAR`.
//!
//! With no model, each joint number has a node at the identity rest under `root_motion`, and
//! each track is a channel of its keys at their frames, up to the first key that holds: a
//! joint's rotation, translation or scale track on its node, the root tracks on `root_motion`.
//! A limb end's tracks are targets in the model's space, which the animation's `extras` list.

use super::frames::{self, Rig};
use super::gltf_io::{self, Accessors};
use super::sidecar::{
    ChainMap, ExMap, JointMap, ListMap, MotionMap, NumberNode, RigMap, RootChoice, Sidecar, Span,
    TrackMap, TrsMap,
};
use super::{ExportOptions, Exported, ListSource, ListSummary, MotionError, RigSource};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::motion_list::codec::Key;
use ddon_client::motion_list::track::{Motion, Track, Usage};
use ddon_client::motion_list::{MotionList, Motions};
use ddon_client::pose::Trs;
use glam::Mat4;
use gltf::json::animation::{Animation, Channel, Interpolation, Property, Sampler, Target};
use gltf::json::scene::UnitQuaternion;
use gltf::json::validation::Checked;
use gltf::json::{Index, Node, Root};
use std::collections::{BTreeMap, BTreeSet};

/// A motion list read, its PC image and its motions.
pub(super) struct ReadList {
    pub(super) image: Vec<u8>,
    pub(super) motions: Motions,
}

/// The list in `bytes`, read in `layout`, and its PC image.
pub(super) fn read_list(bytes: &[u8], layout: Layout, path: &str) -> Result<ReadList, MotionError> {
    let refused = |why: String| MotionError(format!("{path}: {why}"));
    let image = match MotionList::read(bytes, layout) {
        Ok(list @ MotionList::V67(_)) => list
            .write(Layout::Pc)
            .map_err(|error| refused(error.to_string()))?,
        Ok(MotionList::Unknown { version, .. }) => {
            return Err(refused(format!("version {version} has no layout here")));
        }
        Err(error) => return Err(refused(error.to_string())),
    };
    motions_of(image, path)
}

/// The motions of a PC image.
pub(super) fn motions_of(image: Vec<u8>, path: &str) -> Result<ReadList, MotionError> {
    match MotionList::read(&image, Layout::Pc) {
        Ok(MotionList::V67(motions)) => Ok(ReadList { image, motions }),
        Ok(MotionList::Unknown { .. }) => Err(MotionError(format!(
            "{path}: the PC image has no version 67 layout"
        ))),
        Err(error) => Err(MotionError(format!("{path}: {error}"))),
    }
}

/// The lists of `lists` exported as `options` asks, on `rig`.
pub(super) fn export(
    lists: &[ListSource<'_>],
    rig: &RigSource<'_>,
    options: &ExportOptions,
) -> Result<Exported, MotionError> {
    let read: Vec<ReadList> = lists
        .iter()
        .map(|list| read_list(list.bytes, options.layout, &list.path))
        .collect::<Result<_, _>>()?;
    let (mut root, mut bin) = match rig {
        RigSource::Model(model) => gltf_io::open(model)?,
        RigSource::None => (gltf_io::empty_root(), Vec::new()),
    };
    gltf_io::prefix_images(&mut root, &options.uri_prefix);
    let mut out = Output {
        accessors: Accessors::new(&mut root, &mut bin),
    };
    let rig_map = match rig {
        RigSource::Model(_) => model_rig(out.accessors.root())?,
        RigSource::None => stored_rig(out.accessors.root(), &read)?,
    };
    let built = match &rig_map {
        RigMap::Model { joints, .. } => Some(Rig::new(joints).map_err(MotionError)?),
        RigMap::Stored { .. } => None,
    };
    let mut maps = Vec::new();
    let mut summaries = Vec::new();
    let names = unique_names(lists);
    for ((list, read), name) in lists.iter().zip(&read).zip(names) {
        let named = Named { list, name };
        let drive = match (&rig_map, built.as_ref()) {
            (
                RigMap::Model {
                    joints,
                    root_motion,
                },
                Some(rig),
            ) => Drive::Model(Baking {
                rig,
                joints,
                root_motion: *root_motion,
                root: options.root,
            }),
            (RigMap::Stored { nodes, root_motion }, _) => Drive::Stored {
                nodes,
                root_motion: *root_motion,
            },
            (RigMap::Model { .. }, None) => {
                return Err(MotionError("the rig did not build".to_owned()));
            }
        };
        let (map, summary) = export_list(&named, read, &drive, options, &mut out)?;
        maps.push(map);
        summaries.push(summary);
    }
    let sidecar = Sidecar {
        format: super::sidecar::FORMAT.to_owned(),
        layout: options.layout,
        rig: rig_map,
        root: options.root,
        lists: maps,
    };
    let (document, buffer) = gltf_io::finish(root, bin, options.container, &options.name)?;
    Ok(Exported {
        document,
        buffer,
        sidecar,
        lists: summaries,
    })
}

/// Each list's name: its file stem, and a stem an earlier list has gets `-<k>` after it, `k`
/// from 2.
fn unique_names(lists: &[ListSource<'_>]) -> Vec<String> {
    let mut seen = BTreeMap::<&str, usize>::new();
    lists
        .iter()
        .map(|list| {
            let count = seen.entry(list.name.as_str()).or_insert(0);
            *count += 1;
            if *count == 1 {
                list.name.clone()
            } else {
                format!("{}-{count}", list.name)
            }
        })
        .collect()
}

/// A list and the unique name its animations take.
struct Named<'l, 'a> {
    list: &'l ListSource<'a>,
    name: String,
}

/// The document being written.
struct Output<'a> {
    accessors: Accessors<'a>,
}

/// One list's motions as animations, its sidecar entry and its summary.
fn export_list(
    named: &Named<'_, '_>,
    read: &ReadList,
    drive: &Drive<'_>,
    options: &ExportOptions,
    out: &mut Output<'_>,
) -> Result<(ListMap, ListSummary), MotionError> {
    let list = named.list;
    let refused = |why: String| MotionError(format!("{}: {why}", list.path));
    let mut summary = ListSummary {
        name: named.name.clone(),
        ..ListSummary::default()
    };
    let mut motion_maps = Vec::new();
    let mut key_ranges = Vec::new();
    for index in 0..read.motions.motions.len() {
        let Some(motion) = read
            .motions
            .motion(index)
            .map_err(|e| refused(e.to_string()))?
        else {
            continue;
        };
        let tracks = motion.tracks().map_err(|e| refused(e.to_string()))?;
        summary.motions += 1;
        summary.tracks += tracks.len();
        if motion.duplicate & 1 != 0 {
            summary.d_motion += 1;
        }
        let mut track_maps = Vec::new();
        for track in &tracks {
            let keys = track.key_bytes().map_err(|e| refused(e.to_string()))?;
            let offset = track.key_offset();
            if !keys.is_empty() {
                let start = usize::try_from(offset).map_err(|e| refused(e.to_string()))?;
                key_ranges.push(start..start + keys.len());
            }
            track_maps.push(track_map(track, keys));
        }
        let mut map = MotionMap {
            index,
            animation: None,
            frame_num: motion.frame_num,
            loop_frame: motion.loop_frame,
            attr: motion.attr,
            duplicate: motion.duplicate,
            tracks: track_maps,
            chains: Vec::new(),
            unmatched: Vec::new(),
            refused: None,
        };
        let wanted = options
            .motions
            .as_ref()
            .is_none_or(|wanted| wanted.contains(&index));
        if wanted {
            let name = format!("{}_{index:03}", named.name);
            match animate(out, &name, &motion, &tracks, drive, &mut map) {
                Ok(animation) => map.animation = Some(animation),
                Err(why) => {
                    summary.refused.push((index, why.clone()));
                    map.refused = Some(why);
                }
            }
            summary.unmatched.extend(map.unmatched.iter().copied());
        }
        motion_maps.push(map);
    }
    let map = ListMap {
        path: list.path.clone(),
        name: named.name.clone(),
        sha256: super::sha256(list.bytes),
        length: read.image.len(),
        kept: kept(&read.image, key_ranges),
        motions: motion_maps,
    };
    Ok((map, summary))
}

/// What the animations drive: a model's rig, or one node per joint number.
enum Drive<'r> {
    Model(Baking<'r>),
    Stored {
        nodes: &'r [NumberNode],
        root_motion: usize,
    },
}

/// `motion` as the animation `name` on `drive`.
fn animate(
    out: &mut Output<'_>,
    name: &str,
    motion: &Motion<'_>,
    tracks: &[Track<'_>],
    drive: &Drive<'_>,
    map: &mut MotionMap,
) -> Result<usize, String> {
    match drive {
        Drive::Model(baking) => baked(out, name, motion, baking, map),
        Drive::Stored { nodes, root_motion } => {
            stored(out, name, tracks, nodes, *root_motion, motion, map)
        }
    }
}

/// A track's sidecar entry.
fn track_map(track: &Track<'_>, keys: &[u8]) -> TrackMap {
    TrackMap {
        codec: track.kind.name().to_owned(),
        kind: track.kind.code(),
        usage: track.usage.code(),
        jnt_type: track.jnt_type,
        jnt_no: track.jnt_no,
        weight: track.weight,
        ex: track.ex.zip(track.ex_offset()).map(|(ex, offset)| ExMap {
            offset,
            range: ex.range,
            bottom: ex.bottom,
        }),
        key_offset: track.key_offset(),
        keys: keys.to_vec(),
        sha256: super::sha256(keys),
    }
}

/// The image's bytes outside `ranges`, as spans.
fn kept(image: &[u8], mut ranges: Vec<std::ops::Range<usize>>) -> Vec<Span> {
    ranges.sort_by_key(|range| (range.start, range.end));
    let mut spans = Vec::new();
    let mut at = 0;
    for range in ranges
        .into_iter()
        .chain(std::iter::once(image.len()..image.len()))
    {
        if range.start > at
            && let Some(bytes) = image.get(at..range.start)
        {
            spans.push(Span {
                offset: at,
                bytes: bytes.to_vec(),
            });
        }
        at = at.max(range.end);
    }
    spans
}

/// The joints of the model document's skin, each node's matrix made its rest transform, and a
/// `root_motion` node above the skeleton's roots.
fn model_rig(root: &mut Root) -> Result<RigMap, MotionError> {
    let skin = root
        .skins
        .first()
        .ok_or_else(|| MotionError("the model document has no skin".to_owned()))?;
    let nodes: Vec<usize> = skin.joints.iter().map(Index::value).collect();
    let mut parent_of = BTreeMap::new();
    for (index, node) in root.nodes.iter().enumerate() {
        for child in node.children.iter().flatten() {
            parent_of.insert(child.value(), index);
        }
    }
    let joint_of: BTreeMap<usize, usize> = nodes
        .iter()
        .enumerate()
        .map(|(joint, node)| (*node, joint))
        .collect();
    let mut joints = Vec::new();
    for &node_index in &nodes {
        let node = root
            .nodes
            .get_mut(node_index)
            .ok_or_else(|| MotionError(format!("the skin names node {node_index}, none")))?;
        let name = node
            .name
            .clone()
            .unwrap_or_else(|| format!("node {node_index}"));
        let extras: JointExtras = node
            .extras
            .as_ref()
            .and_then(|raw| serde_json::from_str(raw.get()).ok())
            .ok_or_else(|| MotionError(format!("{name}: its extras name no joint number")))?;
        let rest = rest_of(node).map_err(|why| MotionError(format!("{name}: {why}")))?;
        node.matrix = None;
        node.translation = Some(rest.translation);
        node.rotation = Some(UnitQuaternion(rest.rotation));
        node.scale = Some(rest.scale);
        joints.push(JointMap {
            node: node_index,
            no: extras.no,
            parent: parent_of
                .get(&node_index)
                .and_then(|parent| joint_of.get(parent))
                .copied(),
            offset: extras.offset.unwrap_or(rest.translation),
            rest,
        });
    }
    let roots: Vec<usize> = joints
        .iter()
        .filter(|joint| joint.parent.is_none())
        .map(|joint| joint.node)
        .collect();
    let root_motion = gltf_io::root_motion(root, &roots);
    Ok(RigMap::Model {
        joints,
        root_motion,
    })
}

/// A joint node's `extras`, as `model export` writes them.
#[derive(serde::Deserialize)]
struct JointExtras {
    no: u8,
    #[serde(default)]
    offset: Option<[f32; 3]>,
}

/// A node's rest as translation, rotation and scale; a matrix that is not a rotation, a
/// translation and a positive scale is refused.
fn rest_of(node: &Node) -> Result<TrsMap, String> {
    let Some(matrix) = node.matrix else {
        return Ok(TrsMap {
            translation: node.translation.unwrap_or([0.0; 3]),
            rotation: node.rotation.map_or([0.0, 0.0, 0.0, 1.0], |q| q.0),
            scale: node.scale.unwrap_or([1.0; 3]),
        });
    };
    let not_trs = || "its matrix is not a rotation, translation and positive scale".to_owned();
    let m = Mat4::from_cols_array(&matrix);
    if m.row(3) != glam::Vec4::W || m.determinant() <= 0.0 {
        return Err(not_trs());
    }
    let (scale, rotation, translation) = m.to_scale_rotation_translation();
    if scale.min_element() <= 0.0 {
        return Err(not_trs());
    }
    let back = Mat4::from_scale_rotation_translation(scale, rotation, translation);
    let size = matrix.iter().fold(1.0_f32, |most, v| most.max(v.abs()));
    let off = (back - m)
        .to_cols_array()
        .iter()
        .fold(0.0_f32, |most, v| most.max(v.abs()));
    if off > TRS_TOLERANCE * size {
        return Err(not_trs());
    }
    Ok(TrsMap {
        translation: translation.to_array(),
        rotation: rotation.normalize().to_array(),
        scale: scale.to_array(),
    })
}

/// How far, relative to its largest element, a matrix may lie from the transform its
/// translation, rotation and scale give back.
const TRS_TOLERANCE: f32 = 1e-4;

/// One node per joint number the lists' joint tracks name, under a `root_motion` node.
fn stored_rig(root: &mut Root, read: &[ReadList]) -> Result<RigMap, MotionError> {
    let mut numbers = BTreeSet::new();
    for list in read {
        for index in 0..list.motions.motions.len() {
            let Some(motion) = list.motions.motion(index).map_err(|e| error(&e))? else {
                continue;
            };
            for track in motion.tracks().map_err(|e| error(&e))? {
                numbers.extend(frames::joint_track(&track));
            }
        }
    }
    let nodes: Vec<NumberNode> = numbers
        .into_iter()
        .map(|no| NumberNode {
            no,
            node: root
                .push(Node {
                    name: Some(format!("jnt_{no}")),
                    extras: gltf_io::extras(&serde_json::json!({ "no": no })),
                    ..Node::default()
                })
                .value(),
        })
        .collect();
    let children: Vec<usize> = nodes.iter().map(|node| node.node).collect();
    let root_motion = gltf_io::root_motion(root, &children);
    Ok(RigMap::Stored { nodes, root_motion })
}

fn error(error: &ddon_client::Error) -> MotionError {
    MotionError(error.to_string())
}

/// A model's rig as the animations drive it: the evaluator's skeleton, each joint's node, the
/// `root_motion` node and how the root tracks move it.
struct Baking<'r> {
    rig: &'r Rig,
    joints: &'r [JointMap],
    root_motion: usize,
    root: RootChoice,
}

/// `motion` baked on `baking`'s rig as the animation `name`; its limbs and unmatched numbers go
/// into `map`.
fn baked(
    out: &mut Output<'_>,
    name: &str,
    motion: &Motion<'_>,
    baking: &Baking<'_>,
    map: &mut MotionMap,
) -> Result<usize, String> {
    let baked = frames::bake(baking.rig, motion, baking.root)?;
    map.unmatched.clone_from(&baked.unmatched);
    map.chains = baked.limbs.iter().map(|limb| limb.map).collect();
    let times = out.accessors.frame_times(baked.frames.len());
    let mut animation = Animation {
        extensions: None,
        extras: None,
        channels: Vec::new(),
        name: Some(name.to_owned()),
        samplers: Vec::new(),
    };
    for &joint in &baked.animated {
        let Some(node) = baking.joints.get(joint).map(|joint| joint.node) else {
            continue;
        };
        let locals: Vec<Trs> = baked
            .frames
            .iter()
            .filter_map(|frame| frame.locals.get(joint).copied())
            .collect();
        let keyed = Keyed { times, node };
        let scaled = Scaled::of(baked.scaled.contains(&joint));
        transforms(out, &mut animation, keyed, &locals, scaled);
    }
    if baking.root == RootChoice::Travel {
        let placements: Vec<Trs> = baked.frames.iter().map(|frame| frame.placement).collect();
        let keyed = Keyed {
            times,
            node: baking.root_motion,
        };
        transforms(out, &mut animation, keyed, &placements, Scaled::No);
    }
    animation.extras = gltf_io::extras(&serde_json::json!({
        "frame_num": map.frame_num,
        "loop_frame": map.loop_frame,
        "frames_per_second": ddon_client::pose::FRAMES_PER_SECOND,
    }));
    Ok(out.accessors.push_animation(animation))
}

/// Whether a joint's channels include its scale.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scaled {
    Yes,
    No,
}

impl Scaled {
    const fn of(scaled: bool) -> Self {
        if scaled { Self::Yes } else { Self::No }
    }
}

/// The node a channel drives and the times of its keys.
#[derive(Clone, Copy)]
struct Keyed {
    times: Index<gltf::json::Accessor>,
    node: usize,
}

/// The translation and rotation channels of `transforms`, one per key, and the scale's where
/// `scaled`.
fn transforms(
    out: &mut Output<'_>,
    animation: &mut Animation,
    keyed: Keyed,
    transforms: &[Trs],
    scaled: Scaled,
) {
    let values =
        |part: fn(&Trs) -> Vec<f32>| -> Vec<f32> { transforms.iter().flat_map(part).collect() };
    let translations = values(|trs| trs.translation.to_array().to_vec());
    channel(out, animation, keyed, Property::Translation, &translations);
    let rotations = values(|trs| trs.rotation.to_array().to_vec());
    channel(out, animation, keyed, Property::Rotation, &rotations);
    if scaled == Scaled::Yes {
        let scales = values(|trs| trs.scale.to_array().to_vec());
        channel(out, animation, keyed, Property::Scale, &scales);
    }
}

/// A channel of `node`'s `path` over `values`, keyed at `times`.
fn channel(
    out: &mut Output<'_>,
    animation: &mut Animation,
    keyed: Keyed,
    path: Property,
    values: &[f32],
) {
    let Keyed { times, node } = keyed;
    let width = if path == Property::Rotation { 4 } else { 3 };
    let output = out.accessors.floats(values, width);
    let sampler = Index::new(u32::try_from(animation.samplers.len()).unwrap_or(u32::MAX));
    animation.samplers.push(Sampler {
        extensions: None,
        extras: None,
        input: times,
        interpolation: Checked::Valid(Interpolation::Linear),
        output,
    });
    animation.channels.push(Channel {
        sampler,
        target: Target {
            extensions: None,
            extras: None,
            node: Index::new(u32::try_from(node).unwrap_or(u32::MAX)),
            path: Checked::Valid(path),
        },
        extensions: None,
        extras: None,
    });
}

/// Where a track's channel goes with no model: its node and path, `None` for a track with no
/// channel (one whose usage and values do not agree, a second track on one node's path, or a
/// type with no key codec).
pub(super) fn stored_targets(
    tracks: &[Track<'_>],
    nodes: &[NumberNode],
    root_motion: usize,
) -> Vec<Option<(usize, Property)>> {
    let mut taken = BTreeSet::new();
    tracks
        .iter()
        .map(|track| {
            let (node, path, rotation) = match track.usage {
                Usage::JointRotation => (node_of(nodes, track.jnt_no)?, Property::Rotation, true),
                Usage::JointTranslation => {
                    (node_of(nodes, track.jnt_no)?, Property::Translation, false)
                }
                Usage::Scale => (node_of(nodes, track.jnt_no)?, Property::Scale, false),
                Usage::RootRotation => (root_motion, Property::Rotation, true),
                Usage::RootTranslation => (root_motion, Property::Translation, false),
                Usage::Other(_) => return None,
            };
            let usable = track.kind.key_size().is_ok() && track.kind.is_rotation() == rotation;
            (usable && taken.insert((node, path as u8))).then_some((node, path))
        })
        .collect()
}

fn node_of(nodes: &[NumberNode], no: u8) -> Option<usize> {
    nodes
        .iter()
        .find(|node| node.no == no)
        .map(|node| node.node)
}

/// A stored track's keys as its channel shows them: each key's frame and value, up to the first
/// that holds; a constant track's value at frame 0.
pub(super) fn stored_keys(track: &Track<'_>) -> Result<Vec<(u32, [f32; 4])>, String> {
    let rotation = track.kind.is_rotation();
    let shown = |value: [f32; 4]| {
        if rotation {
            glam::Quat::from_array(value).normalize().to_array()
        } else {
            value
        }
    };
    if track.kind.key_size().map_err(|error| error.to_string())? == 0 {
        return Ok(vec![(0, shown(track.value))]);
    }
    let keys: Vec<Key> = track.keys().map_err(|error| error.to_string())?;
    let mut shown_keys = Vec::new();
    let mut frame = 0u32;
    for key in &keys {
        shown_keys.push((frame, shown(key.value)));
        if key.frames == 0 {
            break;
        }
        frame = frame.saturating_add(key.frames);
    }
    Ok(shown_keys)
}

/// `motion`'s tracks as stored, as the animation `name`.
fn stored(
    out: &mut Output<'_>,
    name: &str,
    tracks: &[Track<'_>],
    nodes: &[NumberNode],
    root_motion: usize,
    motion: &Motion<'_>,
    map: &mut MotionMap,
) -> Result<usize, String> {
    let mut animation = Animation {
        extensions: None,
        extras: None,
        channels: Vec::new(),
        name: Some(name.to_owned()),
        samplers: Vec::new(),
    };
    let targets = stored_targets(tracks, nodes, root_motion);
    let mut ends = BTreeSet::new();
    for (track, target) in tracks.iter().zip(&targets) {
        if (23..=28).contains(&track.jnt_type) {
            map.chains.push(ChainMap {
                root_no: track.jnt_no,
                mid_no: track.jnt_no.saturating_add(1),
                end_no: track.jnt_no.saturating_add(2),
                joint_type: track.jnt_type,
            });
            ends.insert(track.jnt_no.saturating_add(2));
        }
        let Some((node, path)) = *target else {
            continue;
        };
        let keys = stored_keys(track)?;
        let frames: Vec<u32> = keys.iter().map(|(frame, _)| *frame).collect();
        let width = if path == Property::Rotation { 4 } else { 3 };
        let values: Vec<f32> = keys
            .iter()
            .flat_map(|(_, value)| value.iter().take(width).copied().collect::<Vec<_>>())
            .collect();
        let times = out.accessors.times(&frames);
        channel(out, &mut animation, Keyed { times, node }, path, &values);
    }
    map.chains.sort_by_key(|chain| chain.root_no);
    map.chains.dedup();
    animation.extras = gltf_io::extras(&serde_json::json!({
        "frame_num": motion.frame_num,
        "loop_frame": motion.loop_frame,
        "frames_per_second": ddon_client::pose::FRAMES_PER_SECOND,
        "model_space_targets": ends,
    }));
    if animation.channels.is_empty() {
        return Err("no track has a channel".to_owned());
    }
    Ok(out.accessors.push_animation(animation))
}
