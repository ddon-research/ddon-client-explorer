//! A glTF document being built: its binary buffer, the accessors and views appended to it, and
//! the document written as a `.gltf` file with a `.bin` buffer beside it or as one `.glb` file.

use crate::model::Container;
use gltf::json::accessor::{ComponentType, GenericComponentType, Type};
use gltf::json::buffer::{Target, View};
use gltf::json::validation::{Checked, USize64};
use gltf::json::{Accessor, Index, Root};
use serde::Serialize;
use serde_json::value::RawValue;

/// Why reading an external glTF buffer URI failed.
#[derive(Debug, thiserror::Error)]
pub enum BufferError {
    /// Reading the buffer file failed.
    #[error("{0}")]
    Io(#[from] std::io::Error),
    /// No buffer matched the requested URI or the path was rejected.
    #[error("{0}")]
    Missing(String),
}

/// Why writing a glTF or GLB document failed.
#[derive(Debug, thiserror::Error)]
pub enum GltfWriteError {
    /// Serializing the glTF JSON failed.
    #[error("{0}")]
    Json(#[from] gltf::json::Error),
    /// Serializing the GLB binary failed.
    #[error("{0}")]
    Glb(#[from] gltf::Error),
    /// The GLB container exceeded its 4 GiB length limit.
    #[error("the GLB file is past 4 GiB")]
    GlbTooLarge,
}

/// A document being built and its binary buffer.
pub struct Builder {
    pub root: Root,
    pub bin: Vec<u8>,
}

/// What an accessor's values are for, which picks its view's target.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// Vertex attributes.
    Vertices,
    /// A primitive's indices.
    Indices,
    /// Other data (inverse bind matrices, animation keys).
    Data,
}

/// An accessor's values as the buffer stores them.
pub struct Stored<'a> {
    pub bytes: Vec<u8>,
    pub count: usize,
    pub component: ComponentType,
    pub kind: Type,
    pub normalised: bool,
    /// The values for `min` and `max`, and their width: `POSITION` and animation times need
    /// them.
    pub bounds: Option<(&'a [f32], usize)>,
}

impl Stored<'_> {
    /// `values`, `width` floats to an element.
    pub fn floats(values: &[f32], width: usize) -> Stored<'_> {
        Stored {
            bytes: values
                .iter()
                .flat_map(|value| value.to_le_bytes())
                .collect(),
            count: values.len() / width.max(1),
            component: ComponentType::F32,
            kind: vector(width),
            normalised: false,
            bounds: None,
        }
    }
}

/// The written document: its file's bytes and, for a `.gltf` file, its `.bin` buffer's.
pub struct Written {
    pub document: Vec<u8>,
    pub buffer: Option<Vec<u8>>,
}

/// A document of no nodes.
pub fn empty_root() -> Root {
    let mut root = Root::default();
    root.asset.generator =
        Some(concat!("ddon-client-explorer ", env!("CARGO_PKG_VERSION")).to_owned());
    root
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}

impl Builder {
    pub fn new() -> Self {
        Self {
            root: empty_root(),
            bin: Vec::new(),
        }
    }

    /// An accessor over `stored`, in a view of its own.
    pub fn accessor(&mut self, stored: &Stored<'_>, usage: Use) -> Index<Accessor> {
        append(&mut self.root, &mut self.bin, stored, usage)
    }

    /// The document as `.gltf`, its buffer named `<name>.bin`, or as `.glb`.
    pub fn write(self, container: Container, name: &str) -> Result<Written, GltfWriteError> {
        write(self.root, self.bin, container, name)
    }
}

/// An accessor over `stored`, appended to `root` and its buffer `bin` in a view of its own.
pub fn append(
    root: &mut Root,
    bin: &mut Vec<u8>,
    stored: &Stored<'_>,
    usage: Use,
) -> Index<Accessor> {
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let offset = bin.len();
    bin.extend_from_slice(&stored.bytes);
    let target = match usage {
        Use::Vertices => Some(Checked::Valid(Target::ArrayBuffer)),
        Use::Indices => Some(Checked::Valid(Target::ElementArrayBuffer)),
        Use::Data => None,
    };
    let view = root.push(View {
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
    root.push(Accessor {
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

/// `root` and its buffer `bin` as `.gltf`, the buffer named `<name>.bin`, or as `.glb`.
pub fn write(
    mut root: Root,
    mut bin: Vec<u8>,
    container: Container,
    name: &str,
) -> Result<Written, GltfWriteError> {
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
    match container {
        Container::Gltf => Ok(Written {
            document: root.to_vec_pretty()?,
            buffer: (!bin.is_empty()).then_some(bin),
        }),
        Container::Glb => {
            let mut json = root.to_vec()?;
            while !json.len().is_multiple_of(4) {
                json.push(b' ');
            }
            let length = 12 + 8 + json.len() + if bin.is_empty() { 0 } else { 8 + bin.len() };
            let glb = gltf::binary::Glb {
                header: gltf::binary::Header {
                    magic: *b"glTF",
                    version: 2,
                    length: u32::try_from(length).map_err(|_| GltfWriteError::GlbTooLarge)?,
                },
                json: json.into(),
                bin: (!bin.is_empty()).then(|| bin.into()),
            };
            Ok(Written {
                document: glb.to_vec()?,
                buffer: None,
            })
        }
    }
}

/// The accessor type of `width` values.
pub fn vector(width: usize) -> Type {
    match width {
        1 => Type::Scalar,
        2 => Type::Vec2,
        3 => Type::Vec3,
        16 => Type::Mat4,
        _ => Type::Vec4,
    }
}

/// Each component's least and greatest value; none for no values.
fn bounds(values: &[f32], width: usize) -> (Option<serde_json::Value>, Option<serde_json::Value>) {
    if values.is_empty() {
        return (None, None);
    }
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
pub fn extras(value: &impl Serialize) -> Option<Box<RawValue>> {
    serde_json::to_string(value)
        .ok()
        .and_then(|text| RawValue::from_string(text).ok())
}
