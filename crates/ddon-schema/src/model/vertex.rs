//! A primitive's vertices as values: its part of the vertex buffer read and written through the
//! input layout its `inputlayout` handle names in the effect file ([`crate::shader`]).
//!
//! `rModel::load` turns each primitive's handle into the effect file's object through
//! `sShader2::remapObjectHandle`; the handle's low 12 bits are that object's index in the
//! effect file's table, an input layout whose `stride` is the primitive's `vertex_stride`. The
//! primitive's vertices start `vertex_base` bytes and `vertex_ofs + index_base` vertices into the
//! vertex buffer and are `vertex_num` vertices of `vertex_stride` bytes.
//!
//! Each `nDraw::INPUT_ELEMENT` holds `count` units of its [`Format`] at `offset` bytes into a
//! vertex; `nDraw::InputLayout::read` puts its values at `start` among its semantic's
//! (`sname`, `sindex`) values, `start` counting units of three values for the packed normals
//! and of four for `IEF_COLOR4N`. Elements of other semantics may share bytes (`UV_Primary`
//! and `TexCoord` name the same texture coordinates).
//!
//! A skinned model (one with joints) stores its positions relative to its box:
//! `rModel::load` sets `mQuantPosOffset` to `bounding_box`'s minimum and `mQuantPosScale` to
//! the largest of its maximum's coordinates less the smallest of its minimum's, and a
//! position is `offset + value * scale` ([`Quantisation`]).
//!
//! A skinned vertex's `Joint` values are indices into the model's joints, as
//! `cBakeModel::buildBakeJointsVertex` uses them (`mJointTable` maps a joint's `no` to that
//! index), and its `Weight` values are their weights, in order; the joint after the stored
//! weights takes what they leave of 1, and none where they pass 1. A joint unit stored as
//! `IEF_U16` (`IASkinBridge2wt`) holds the index in its low 15 bits, with its top bit set
//! ([`Influence`]).

mod format;

pub use format::{Format, OUT_OF_RANGE, SHORT};

use super::{Model, Primitive};
use crate::shader::{Effect, InputElement, InputLayout, ObjectBody};
use crate::{Error, Layout};
use std::ops::Range;

/// The bits of `PRIMITIVE_INFO::inputlayout` that index the effect file's objects.
pub const HANDLE_INDEX: u32 = 0xfff;

/// The refusal of a handle whose object is not an input layout of the primitive's stride.
pub const NO_LAYOUT: Error = Error::Invalid {
    what: "PRIMITIVE_INFO::inputlayout",
    why: "its low 12 bits name no input layout of the primitive's vertex stride",
};

/// The refusal of a primitive whose vertices lie past the vertex buffer.
pub const PAST_THE_BUFFER: Error = Error::Invalid {
    what: "a primitive's vertices",
    why: "they lie past the vertex buffer",
};

/// The refusal of an element that does not lie inside its vertex, or of an unknown format.
pub const BAD_ELEMENT: Error = Error::Invalid {
    what: "an input element",
    why: "its format is not one of IEF_F32 to IEF_COLOR4N, or its units lie past the stride",
};

/// The refusal of values that do not fit their elements.
pub const VALUE_COUNT: Error = Error::Invalid {
    what: "a vertex element's values",
    why: "there are not count units of its format's values for every vertex",
};

/// The refusal of two elements that store different bytes at the same place.
pub const ALIASES_DISAGREE: Error = Error::Invalid {
    what: "vertex elements that share bytes",
    why: "their values store different bytes",
};

/// A primitive's vertices: the values of each element of its input layout.
#[derive(Clone, Debug, PartialEq)]
pub struct Vertices {
    /// The vertex count.
    pub count: usize,
    /// The client the vertices are stored for: the packed normals differ between them.
    pub layout: Layout,
    /// The input layout's elements, in its order, each with its values.
    pub elements: Vec<ElementValues>,
}

/// An element and its values for every vertex.
#[derive(Clone, Debug, PartialEq)]
pub struct ElementValues {
    pub element: InputElement,
    pub format: Format,
    /// `count` units of `format`'s values for each vertex, vertex after vertex.
    pub values: Vec<f32>,
}

/// The top bit an `IEF_U16` joint unit sets above its index.
const U16_JOINT_FLAG: f32 = 32768.0;

/// The refusal of a weighted joint value that is not the index of one of the model's joints.
pub const NOT_A_JOINT: Error = Error::Invalid {
    what: "a vertex's joint",
    why: "its value is not the index of one of the model's joints",
};

/// A vertex's joint, an index into the model's joints, and its weight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Influence {
    pub joint: usize,
    pub weight: f32,
}

/// A skinned model's position scale: `offset + value * scale` (`mQuantPosOffset`,
/// `mQuantPosScale`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quantisation {
    pub offset: [f32; 3],
    pub scale: f32,
}

impl ElementValues {
    /// The values a vertex holds: `count` units of the format's values.
    pub fn width(&self) -> usize {
        usize::from(self.element.count) * self.format.values()
    }

    /// The values of vertex `vertex`.
    pub fn vertex(&self, vertex: usize) -> Option<&[f32]> {
        let width = self.width();
        self.values.get(vertex * width..(vertex + 1) * width)
    }

    /// The bytes of a vertex the element covers.
    fn span(&self) -> Range<usize> {
        let start = usize::from(self.element.offset);
        start..start + usize::from(self.element.count) * self.format.size()
    }
}

impl Vertices {
    /// The values of `count` vertices of `input` at the start of `bytes`, as `layout`'s client
    /// stores them.
    pub fn decode(
        input: &InputLayout,
        layout: Layout,
        bytes: &[u8],
        count: usize,
    ) -> Result<Self, Error> {
        let stride = usize::from(input.stride);
        let size = count.checked_mul(stride).ok_or(PAST_THE_BUFFER)?;
        let bytes = bytes.get(..size).ok_or(PAST_THE_BUFFER)?;
        let mut elements = input
            .elements
            .iter()
            .map(|element| {
                let format = Format::from_ief(element.format).ok_or(BAD_ELEMENT)?;
                let values = ElementValues {
                    element: element.clone(),
                    format,
                    values: Vec::new(),
                };
                if values.span().end > stride {
                    return Err(BAD_ELEMENT);
                }
                Ok(values)
            })
            .collect::<Result<Vec<_>, Error>>()?;
        for element in &mut elements {
            let mut unit = [0.0; 4];
            let span = element.span();
            element.values.reserve(count * element.width());
            for vertex in bytes.chunks_exact(stride.max(1)) {
                let stored = vertex.get(span.clone()).ok_or(BAD_ELEMENT)?;
                for stored in stored.chunks_exact(element.format.size()) {
                    element.format.read(layout, stored, &mut unit)?;
                    let unit = unit.get(..element.format.values()).ok_or(BAD_ELEMENT)?;
                    element.values.extend_from_slice(unit);
                }
            }
        }
        Ok(Self {
            count,
            layout,
            elements,
        })
    }

    /// The bytes of the vertices in a layout of `stride` bytes: each element's units at its
    /// offset, zeros where no element lies.
    pub fn encode(&self, stride: u16) -> Result<Vec<u8>, Error> {
        let stride = usize::from(stride);
        let size = self.count.checked_mul(stride).ok_or(PAST_THE_BUFFER)?;
        let mut bytes = vec![0; size];
        let mut written = vec![false; size];
        let mut unit = [0; 4];
        for element in &self.elements {
            let span = element.span();
            let width = element.width();
            if span.end > stride || stride == 0 {
                return Err(BAD_ELEMENT);
            }
            if element.values.len() != self.count * width {
                return Err(VALUE_COUNT);
            }
            let values = element.values.chunks_exact(width.max(1));
            for (vertex, values) in values.enumerate() {
                let at = vertex * stride + span.start;
                let units = values.chunks_exact(element.format.values());
                for (index, values) in units.enumerate() {
                    element.format.write(self.layout, values, &mut unit)?;
                    let at = at + index * element.format.size();
                    let stored = unit.get(..element.format.size()).ok_or(BAD_ELEMENT)?;
                    for (offset, byte) in stored.iter().enumerate() {
                        let place = at + offset;
                        let (Some(to), Some(seen)) = (bytes.get_mut(place), written.get_mut(place))
                        else {
                            return Err(BAD_ELEMENT);
                        };
                        if *seen && *to != *byte {
                            return Err(ALIASES_DISAGREE);
                        }
                        *to = *byte;
                        *seen = true;
                    }
                }
            }
        }
        Ok(bytes)
    }

    /// The values of semantic `sname` index `sindex` for vertex `vertex`, each element of it
    /// at its `start`, as `nDraw::InputLayout::read` gathers them; `None` where no element has
    /// the semantic.
    pub fn semantic(&self, sname: &str, sindex: u8, vertex: usize) -> Option<Vec<f32>> {
        self.gather(sname, sindex, vertex, |_, value| value)
    }

    /// Vertex `vertex`'s weighted joints, in their order, for a model of `joints` joints:
    /// none for a vertex with no `Joint` values.
    pub fn influences(&self, vertex: usize, joints: usize) -> Result<Vec<Influence>, Error> {
        let index = |format, value: f32| {
            if format == Format::U16 && value >= U16_JOINT_FLAG {
                value - U16_JOINT_FLAG
            } else {
                value
            }
        };
        let Some(values) = self.gather("Joint", 0, vertex, index) else {
            return Ok(Vec::new());
        };
        let mut weights = self.semantic("Weight", 0, vertex).unwrap_or_default();
        if weights.len() < values.len() {
            let stored: f32 = weights.iter().sum();
            weights.resize(values.len() - 1, 0.0);
            weights.push(if stored > 1.0 { 0.0 } else { 1.0 - stored });
        }
        let mut influences = Vec::new();
        for (value, weight) in values.into_iter().zip(weights) {
            if weight == 0.0 {
                continue;
            }
            let joint = value_index(value).filter(|joint| *joint < joints);
            let joint = joint.ok_or(NOT_A_JOINT)?;
            influences.push(Influence { joint, weight });
        }
        Ok(influences)
    }

    /// The values of semantic `sname` index `sindex` for vertex `vertex`, each element's
    /// through `map` with its format, at its `start`.
    fn gather(
        &self,
        sname: &str,
        sindex: u8,
        vertex: usize,
        map: impl Fn(Format, f32) -> f32,
    ) -> Option<Vec<f32>> {
        let mut values = Vec::new();
        let mut found = false;
        for element in &self.elements {
            let named = element.element.sname.as_ref();
            if named.is_none_or(|name| name.as_bytes() != sname.as_bytes())
                || element.element.sindex != sindex
            {
                continue;
            }
            found = true;
            let start = usize::from(element.element.start) * element.format.values();
            let stored = element.vertex(vertex)?;
            if values.len() < start + stored.len() {
                values.resize(start + stored.len(), 0.0);
            }
            let to = values.get_mut(start..start + stored.len())?;
            for (to, value) in to.iter_mut().zip(stored) {
                *to = map(element.format, *value);
            }
        }
        found.then_some(values)
    }
}

/// The index a whole value that is not negative names, `None` for any other.
fn value_index(value: f32) -> Option<usize> {
    if value.fract() != 0.0 || !(0.0..=65535.0).contains(&value) {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a whole value within 0..=65535"
    )]
    let index = value as usize;
    Some(index)
}

impl Primitive {
    /// The input layout `inputlayout` names in `effect`: the object at its low 12 bits, an
    /// input layout of the primitive's `vertex_stride`.
    pub fn input_layout<'e>(&self, effect: &'e Effect) -> Result<&'e InputLayout, Error> {
        let index = usize::try_from(self.inputlayout & HANDLE_INDEX).map_err(|_| NO_LAYOUT)?;
        let object = effect.objects.get(index).and_then(Option::as_ref);
        match object.map(|object| &object.body) {
            Some(ObjectBody::InputLayout(layout))
                if layout.stride == u16::from(self.vertex_stride) =>
            {
                Ok(layout)
            }
            _ => Err(NO_LAYOUT),
        }
    }

    /// Where its vertices lie in the vertex buffer: from `vertex_base` bytes and
    /// `vertex_ofs + index_base` vertices in, `vertex_num` vertices of `vertex_stride` bytes.
    pub fn vertex_range(&self) -> Result<Range<usize>, Error> {
        let stride = u64::from(self.vertex_stride);
        let offset_vertices = u64::from(self.vertex_ofs)
            .checked_add(u64::from(self.index_base))
            .and_then(|vertices| vertices.checked_mul(stride))
            .ok_or(PAST_THE_BUFFER)?;
        let start = u64::from(self.vertex_base)
            .checked_add(offset_vertices)
            .ok_or(PAST_THE_BUFFER)?;
        let span = u64::from(self.vertex_num)
            .checked_mul(stride)
            .ok_or(PAST_THE_BUFFER)?;
        let end = start.checked_add(span).ok_or(PAST_THE_BUFFER)?;
        let start = usize::try_from(start).map_err(|_| PAST_THE_BUFFER)?;
        let end = usize::try_from(end).map_err(|_| PAST_THE_BUFFER)?;
        Ok(start..end)
    }
}

impl Model {
    /// Primitive `primitive`'s vertices, through the input layout its handle names in
    /// `effect`, as `layout`'s client stores them.
    pub fn vertices(
        &self,
        primitive: usize,
        effect: &Effect,
        layout: Layout,
    ) -> Result<Vertices, Error> {
        let primitive = self.primitive(primitive)?;
        let input = primitive.input_layout(effect)?;
        let range = primitive.vertex_range()?;
        let bytes = self.vertices.get(range).ok_or(PAST_THE_BUFFER)?;
        Vertices::decode(input, layout, bytes, usize::from(primitive.vertex_num))
    }

    /// Primitive `primitive`'s vertices replaced by `vertices`, as many as it has, in the input
    /// layout its handle names in `effect`.
    pub fn set_vertices(
        &mut self,
        primitive: usize,
        effect: &Effect,
        vertices: &Vertices,
    ) -> Result<(), Error> {
        let primitive = self.primitive(primitive)?;
        if vertices.count != usize::from(primitive.vertex_num) {
            return Err(VALUE_COUNT);
        }
        let stride = primitive.input_layout(effect)?.stride;
        let range = primitive.vertex_range()?;
        let bytes = vertices.encode(stride)?;
        let to = self.vertices.get_mut(range).ok_or(PAST_THE_BUFFER)?;
        to.copy_from_slice(&bytes);
        Ok(())
    }

    /// How a position stored as a normalised integer scales to the model's space: by the
    /// model's box with joints, unscaled without.
    pub fn quantisation(&self) -> Quantisation {
        if self.joints.is_empty() {
            return Quantisation {
                offset: [0.0; 3],
                scale: 1.0,
            };
        }
        let [min_x, min_y, min_z, _, max_x, max_y, max_z, _] = self.bounding_box;
        let smallest = min_z.min(min_y.min(min_x));
        let largest = max_z.max(max_x.max(max_y));
        Quantisation {
            offset: [min_x, min_y, min_z],
            scale: largest - smallest,
        }
    }

    fn primitive(&self, index: usize) -> Result<&Primitive, Error> {
        self.primitives.get(index).ok_or(Error::Invalid {
            what: "a primitive's index",
            why: "the model has no primitive at it",
        })
    }
}
