//! The glTF side of a motion export: the model document opened with its buffer, the
//! animations' accessors appended to it, the document written as `.gltf` or `.glb`, and a
//! document's animation channels read back.

use super::{Container, ModelDocument, MotionError};
use gltf::json::accessor::{ComponentType, GenericComponentType, Type};
use gltf::json::animation::{Animation, Channel, Interpolation, Property, Sampler, Target};
use gltf::json::buffer::View;
use gltf::json::validation::{Checked, USize64};
use gltf::json::{Accessor, Index, Node, Root, Scene};
use serde::Serialize;
use serde_json::value::RawValue;
use std::collections::BTreeMap;

/// `value` as a document's `extras`.
pub(crate) fn extras(value: &impl Serialize) -> Option<Box<RawValue>> {
    serde_json::to_string(value)
        .ok()
        .and_then(|text| RawValue::from_string(text).ok())
}

/// A document of no nodes.
pub(crate) fn empty_root() -> Root {
    let mut root = Root::default();
    root.asset.generator =
        Some(concat!("ddon-client-explorer ", env!("CARGO_PKG_VERSION")).to_owned());
    root
}

fn refused(why: impl std::fmt::Display) -> MotionError {
    MotionError(format!("the model document: {why}"))
}

/// The model document and its one buffer's bytes.
pub(crate) fn open(model: &ModelDocument<'_>) -> Result<(Root, Vec<u8>), MotionError> {
    let (json, blob) = if model.document.starts_with(b"glTF") {
        let glb = gltf::binary::Glb::from_slice(model.document).map_err(refused)?;
        (
            glb.json.into_owned(),
            glb.bin.map(std::borrow::Cow::into_owned),
        )
    } else {
        (model.document.to_vec(), None)
    };
    let mut root = Root::from_slice(&json).map_err(refused)?;
    let bin = match root.buffers.as_slice() {
        [] => Vec::new(),
        [buffer] => match &buffer.uri {
            Some(uri) => (model.buffer)(uri).map_err(refused)?,
            None => blob.ok_or_else(|| refused("its buffer has no URI and no GLB chunk"))?,
        },
        _ => return Err(refused("it has more than one buffer")),
    };
    root.buffers.clear();
    Ok((root, bin))
}

/// Every image URI that is a relative path, with `prefix` before it.
pub(crate) fn prefix_images(root: &mut Root, prefix: &str) {
    if prefix.is_empty() {
        return;
    }
    for image in &mut root.images {
        if let Some(uri) = &mut image.uri
            && !uri.starts_with("data:")
            && !uri.contains("://")
        {
            *uri = format!("{prefix}{uri}");
        }
    }
}

/// A node `root_motion` whose children are `nodes`, which take its place in the scene.
pub(crate) fn root_motion(root: &mut Root, nodes: &[usize]) -> usize {
    let index = |node: usize| Index::<Node>::new(u32::try_from(node).unwrap_or(u32::MAX));
    let motion = root.push(Node {
        name: Some("root_motion".to_owned()),
        children: (!nodes.is_empty()).then(|| nodes.iter().map(|&node| index(node)).collect()),
        ..Node::default()
    });
    if root.scenes.is_empty() {
        let scene = root.push(Scene {
            extensions: None,
            extras: None,
            name: None,
            nodes: Vec::new(),
        });
        root.scene = Some(scene);
    }
    let scene = root.scene.map_or(0, |scene| scene.value());
    if let Some(scene) = root.scenes.get_mut(scene) {
        let at = scene
            .nodes
            .iter()
            .position(|node| nodes.contains(&node.value()))
            .unwrap_or(0);
        scene.nodes.retain(|node| !nodes.contains(&node.value()));
        scene.nodes.insert(at.min(scene.nodes.len()), motion);
    }
    motion.value()
}

/// The accessors appended to a document's buffer.
pub(crate) struct Accessors<'a> {
    root: &'a mut Root,
    bin: &'a mut Vec<u8>,
    /// The time accessors by their frames.
    times: BTreeMap<Vec<u32>, Index<Accessor>>,
}

impl<'a> Accessors<'a> {
    pub(crate) fn new(root: &'a mut Root, bin: &'a mut Vec<u8>) -> Self {
        Self {
            root,
            bin,
            times: BTreeMap::new(),
        }
    }

    pub(crate) fn root(&mut self) -> &mut Root {
        self.root
    }

    /// An accessor of `values`, `width` to an element, with their bounds where `bounded`.
    fn push(&mut self, values: &[f32], width: usize, bounded: bool) -> Index<Accessor> {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let offset = self.bin.len();
        self.bin
            .extend(values.iter().flat_map(|value| value.to_le_bytes()));
        let view = self.root.push(View {
            buffer: Index::new(0),
            byte_length: USize64::from(values.len() * 4),
            byte_offset: Some(USize64::from(offset)),
            byte_stride: None,
            name: None,
            target: None,
            extensions: None,
            extras: None,
        });
        let bound = |pick: fn(f32, f32) -> f32| {
            values
                .iter()
                .copied()
                .reduce(pick)
                .and_then(|value| serde_json::to_value([value]).ok())
        };
        let (min, max) = if bounded {
            (bound(f32::min), bound(f32::max))
        } else {
            (None, None)
        };
        self.root.push(Accessor {
            buffer_view: Some(view),
            byte_offset: None,
            count: USize64::from(values.len() / width.max(1)),
            component_type: Checked::Valid(GenericComponentType(ComponentType::F32)),
            extensions: None,
            extras: None,
            type_: Checked::Valid(match width {
                1 => Type::Scalar,
                3 => Type::Vec3,
                _ => Type::Vec4,
            }),
            min,
            max,
            name: None,
            normalized: false,
            sparse: None,
        })
    }

    /// An accessor of `values`, `width` floats to an element.
    pub(crate) fn floats(&mut self, values: &[f32], width: usize) -> Index<Accessor> {
        self.push(values, width, false)
    }

    /// The times of the frames `frames`, shared by every sampler keyed at them.
    pub(crate) fn times(&mut self, frames: &[u32]) -> Index<Accessor> {
        if let Some(index) = self.times.get(frames) {
            return *index;
        }
        let seconds: Vec<f32> = frames.iter().map(|&frame| seconds(frame)).collect();
        let index = self.push(&seconds, 1, true);
        self.times.insert(frames.to_vec(), index);
        index
    }

    /// The times of the frames 0 to `count − 1`.
    pub(crate) fn frame_times(&mut self, count: usize) -> Index<Accessor> {
        let frames: Vec<u32> = (0..u32::try_from(count).unwrap_or(u32::MAX)).collect();
        self.times(&frames)
    }

    /// `animation`, and its index.
    pub(crate) fn push_animation(&mut self, animation: Animation) -> usize {
        self.root.push(animation).value()
    }

    /// A channel of `keyed`'s node's `path` over `values`, keyed at its times, added to
    /// `animation`.
    pub(crate) fn channel(
        &mut self,
        animation: &mut Animation,
        keyed: Keyed,
        path: Property,
        values: &[f32],
    ) {
        let Keyed { times, node } = keyed;
        let width = if path == Property::Rotation { 4 } else { 3 };
        let output = self.floats(values, width);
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
}

/// The node a channel drives and the times of its keys.
#[derive(Clone, Copy)]
pub(crate) struct Keyed {
    pub(crate) times: Index<Accessor>,
    pub(crate) node: usize,
}

/// The time of `frame`, at [`ddon_client::pose::FRAMES_PER_SECOND`].
pub(crate) fn seconds(frame: u32) -> f32 {
    super::frames::frame_value(frame) / ddon_client::pose::FRAMES_PER_SECOND
}

/// The document as `.gltf` (and its `.bin` buffer, named after `name`) or `.glb`.
pub(crate) fn finish(
    mut root: Root,
    bin: Vec<u8>,
    container: Container,
    name: &str,
) -> Result<(Vec<u8>, Option<Vec<u8>>), MotionError> {
    let mut bin = bin;
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    if !bin.is_empty() {
        root.push(gltf::json::Buffer {
            byte_length: USize64::from(bin.len()),
            name: None,
            uri: (container == Container::Gltf).then(|| format!("{name}.bin")),
            extensions: None,
            extras: None,
        });
    }
    let failed = |error: gltf::json::Error| MotionError(format!("the document: {error}"));
    match container {
        Container::Gltf => {
            let document = root.to_vec_pretty().map_err(failed)?;
            Ok((document, (!bin.is_empty()).then_some(bin)))
        }
        Container::Glb => {
            let mut json = root.to_vec().map_err(failed)?;
            while !json.len().is_multiple_of(4) {
                json.push(b' ');
            }
            let length = 12 + 8 + json.len() + if bin.is_empty() { 0 } else { 8 + bin.len() };
            let glb = gltf::binary::Glb {
                header: gltf::binary::Header {
                    magic: *b"glTF",
                    version: 2,
                    length: u32::try_from(length)
                        .map_err(|_| MotionError("the GLB file is past 4 GiB".to_owned()))?,
                },
                json: json.into(),
                bin: (!bin.is_empty()).then(|| bin.into()),
            };
            let bytes = glb
                .to_vec()
                .map_err(|error| MotionError(format!("the document: {error}")))?;
            Ok((bytes, None))
        }
    }
}

/// One channel's keys: each key's time and value.
#[derive(Clone, Debug, Default)]
pub(crate) struct Keys {
    pub(crate) times: Vec<f32>,
    pub(crate) values: Vec<[f32; 4]>,
}

impl Keys {
    /// The value at `time`: the key at that time, or the two around it interpolated (a rotation
    /// normalised); before the first key the first, after the last the last.
    pub(crate) fn at(&self, time: f32, rotation: bool) -> Option<[f32; 4]> {
        let after = self.times.iter().position(|&t| t >= time);
        match after {
            None => self.values.last().copied(),
            Some(0) => self.values.first().copied(),
            Some(next) => {
                let (t0, t1) = (*self.times.get(next - 1)?, *self.times.get(next)?);
                let (v0, v1) = (*self.values.get(next - 1)?, *self.values.get(next)?);
                #[expect(
                    clippy::float_cmp,
                    reason = "a key at the very time gives its own value"
                )]
                let exact = t1 == time;
                if exact {
                    return Some(v1);
                }
                let t = if t1 > t0 {
                    (time - t0) / (t1 - t0)
                } else {
                    0.0
                };
                if rotation {
                    let (a, b) = (glam::Quat::from_array(v0), glam::Quat::from_array(v1));
                    let b = if a.dot(b) < 0.0 { -b } else { b };
                    Some(a.lerp(b, t).normalize().to_array())
                } else {
                    Some([0, 1, 2, 3].map(|at| v0[at] + (v1[at] - v0[at]) * t))
                }
            }
        }
    }
}

/// A document's animations by name, each its channels' keys by node and path.
pub(crate) type Channels = BTreeMap<String, BTreeMap<(usize, PathKey), Keys>>;

/// A channel's path, ordered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum PathKey {
    Translation,
    Rotation,
    Scale,
}

impl PathKey {
    pub(crate) const fn of(property: Property) -> Option<Self> {
        match property {
            Property::Translation => Some(Self::Translation),
            Property::Rotation => Some(Self::Rotation),
            Property::Scale => Some(Self::Scale),
            Property::MorphTargetWeights => None,
        }
    }
}

/// The animations of the document `bytes`, its buffers by URI from `buffer`.
pub(crate) fn channels(
    bytes: &[u8],
    buffer: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Channels, MotionError> {
    let failed = |why: String| MotionError(format!("the document: {why}"));
    let gltf = gltf::Gltf::from_slice(bytes).map_err(|error| failed(error.to_string()))?;
    let mut buffers = Vec::new();
    for source in gltf.buffers() {
        buffers.push(match source.source() {
            gltf::buffer::Source::Bin => gltf
                .blob
                .clone()
                .ok_or_else(|| failed("its GLB file has no binary chunk".to_owned()))?,
            gltf::buffer::Source::Uri(uri) => buffer(uri).map_err(failed)?,
        });
    }
    let mut animations = Channels::new();
    for animation in gltf.animations() {
        let Some(name) = animation.name() else {
            continue;
        };
        let mut by_target = BTreeMap::new();
        for channel in animation.channels() {
            let reader = channel.reader(|source| buffers.get(source.index()).map(Vec::as_slice));
            let (Some(times), Some(outputs)) = (reader.read_inputs(), reader.read_outputs()) else {
                continue;
            };
            let values: Vec<[f32; 4]> = match outputs {
                gltf::animation::util::ReadOutputs::Translations(values)
                | gltf::animation::util::ReadOutputs::Scales(values) => {
                    values.map(|[x, y, z]| [x, y, z, 0.0]).collect()
                }
                gltf::animation::util::ReadOutputs::Rotations(rotations) => {
                    rotations.into_f32().collect()
                }
                gltf::animation::util::ReadOutputs::MorphTargetWeights(_) => continue,
            };
            let target = channel.target();
            let Some(path) = PathKey::of(target.property()) else {
                continue;
            };
            by_target.insert(
                (target.node().index(), path),
                Keys {
                    times: times.collect(),
                    values,
                },
            );
        }
        animations.insert(name.to_owned(), by_target);
    }
    Ok(animations)
}
