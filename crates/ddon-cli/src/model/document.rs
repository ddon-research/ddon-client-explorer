//! The glTF document a model is written as: its binary buffer, the accessors and views into
//! it, and the nodes, meshes, skin, materials and images.

use super::attributes::{Attribute, Values};
use gltf::json::accessor::{ComponentType, GenericComponentType, Type};
use gltf::json::buffer::{Target, View};
use gltf::json::validation::{Checked, USize64};
use gltf::json::{Accessor, Index, Root};
use serde::Serialize;
use serde_json::value::RawValue;

/// A document being built and its binary buffer.
pub(super) struct Builder {
    pub(super) root: Root,
    pub(super) bin: Vec<u8>,
}

/// What an accessor's values are for, which picks its view's target.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Use {
    /// Vertex attributes.
    Vertices,
    /// A primitive's indices.
    Indices,
    /// Other data (inverse bind matrices).
    Data,
}

/// An accessor's values as the buffer stores them.
pub(super) struct Stored<'a> {
    pub(super) bytes: Vec<u8>,
    pub(super) count: usize,
    pub(super) component: ComponentType,
    pub(super) kind: Type,
    pub(super) normalised: bool,
    /// The values for `min` and `max`, which `POSITION` needs.
    pub(super) bounds: Option<(&'a [f32], usize)>,
}

impl Builder {
    pub(super) fn new() -> Self {
        let mut root = Root::default();
        root.asset.generator =
            Some(concat!("ddon-client-explorer ", env!("CARGO_PKG_VERSION")).to_owned());
        Self {
            root,
            bin: Vec::new(),
        }
    }

    /// An accessor over `stored`, in a view of its own.
    pub(super) fn accessor(&mut self, stored: &Stored<'_>, usage: Use) -> Index<Accessor> {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let offset = self.bin.len();
        self.bin.extend_from_slice(&stored.bytes);
        let target = match usage {
            Use::Vertices => Some(Checked::Valid(Target::ArrayBuffer)),
            Use::Indices => Some(Checked::Valid(Target::ElementArrayBuffer)),
            Use::Data => None,
        };
        let view = self.root.push(View {
            buffer: Index::new(0),
            byte_length: USize64::from(stored.bytes.len()),
            byte_offset: Some(USize64::from(offset)),
            byte_stride: None,
            name: None,
            target,
            extensions: None,
            extras: None,
        });
        let (min, max) = stored
            .bounds
            .map_or((None, None), |(values, width)| bounds(values, width));
        self.root.push(Accessor {
            buffer_view: Some(view),
            byte_offset: None,
            count: USize64::from(stored.count),
            component_type: Checked::Valid(GenericComponentType(stored.component)),
            extensions: None,
            extras: None,
            type_: Checked::Valid(stored.kind),
            min,
            max,
            name: None,
            normalized: stored.normalised,
            sparse: None,
        })
    }

    /// An accessor over an attribute's values.
    pub(super) fn attribute(&mut self, attribute: &Attribute, count: usize) -> Index<Accessor> {
        let width = attribute.values.width();
        let kind = vector(width);
        let positions = attribute.semantic == gltf::json::mesh::Semantic::Positions;
        let stored = match &attribute.values {
            Values::F32 { values, .. } => Stored {
                bytes: values
                    .iter()
                    .flat_map(|value| value.to_le_bytes())
                    .collect(),
                count,
                component: ComponentType::F32,
                kind,
                normalised: false,
                bounds: positions.then_some((values.as_slice(), width)),
            },
            Values::U8Normalised { values, .. } | Values::U8 { values, .. } => Stored {
                bytes: values.clone(),
                count,
                component: ComponentType::U8,
                kind,
                normalised: matches!(attribute.values, Values::U8Normalised { .. }),
                bounds: None,
            },
            Values::U16 { values, .. } => Stored {
                bytes: values
                    .iter()
                    .flat_map(|value| value.to_le_bytes())
                    .collect(),
                count,
                component: ComponentType::U16,
                kind,
                normalised: false,
                bounds: None,
            },
        };
        self.accessor(&stored, Use::Vertices)
    }

    /// The document's buffer, for a `.gltf` file at `uri` or a `.glb` file's own chunk.
    pub(super) fn finish(mut self, uri: Option<String>) -> (Root, Vec<u8>) {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        if !self.bin.is_empty() {
            self.root.push(gltf::json::Buffer {
                byte_length: USize64::from(self.bin.len()),
                name: None,
                uri,
                extensions: None,
                extras: None,
            });
        }
        (self.root, self.bin)
    }
}

/// The accessor type of `width` values.
pub(super) fn vector(width: usize) -> Type {
    match width {
        1 => Type::Scalar,
        2 => Type::Vec2,
        3 => Type::Vec3,
        16 => Type::Mat4,
        _ => Type::Vec4,
    }
}

/// Each component's least and greatest value.
fn bounds(values: &[f32], width: usize) -> (Option<serde_json::Value>, Option<serde_json::Value>) {
    let mut min = vec![f32::INFINITY; width];
    let mut max = vec![f32::NEG_INFINITY; width];
    for vertex in values.chunks_exact(width.max(1)) {
        for (axis, value) in vertex.iter().enumerate() {
            if let (Some(low), Some(high)) = (min.get_mut(axis), max.get_mut(axis)) {
                *low = low.min(*value);
                *high = high.max(*value);
            }
        }
    }
    let json = |values: Vec<f32>| serde_json::to_value(values).ok();
    (json(min), json(max))
}

/// `value` as a document's `extras`.
pub(super) fn extras(value: &impl Serialize) -> Option<Box<RawValue>> {
    serde_json::to_string(value)
        .ok()
        .and_then(|text| RawValue::from_string(text).ok())
}
