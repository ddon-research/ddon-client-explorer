//! A primitive's vertex bytes from its glTF attributes: each element's values found again from
//! the attribute it went to ([`ElementMap`]), then encoded in its input layout. An element whose
//! bytes another element holds (`UV_Primary` over `TexCoord`) is written by that one.
//!
//! | Attribute | An element's values |
//! |---|---|
//! | `POSITION` | for a normalised integer, the stored value whose scaled value is the position, else the nearest; the position as it is for another format |
//! | `NORMAL`, `TANGENT` | of the stored values nearest the unit vector and those a step from them, the ones whose unit vector is the attribute's and whose length is nearest one; else the longest whose unit vector is, else those nearest; a tangent's fourth value `_TANGENT_W`'s where its sign agrees, else the sign |
//! | `TEXCOORD_k` | the two values |
//! | `COLOR_0` | each channel's byte read through its element's format, or the float as it is |
//! | `_JOINT`, `_WEIGHT` | the stored values; without them, the weighted joints of `JOINTS_n` and `WEIGHTS_n` in the layout's slots, the last joint in the last slot, an `IEF_U16` joint with its top bit set |
//! | `_NAME`, `_NAME_k` | the values, four to an attribute |
//!
//! A value past what the attribute holds (a position's fourth) is 0.

use super::attributes::{self, Attribute, Values};
use super::sidecar::{ElementMap, Kept, Replaced};
use ddon_client::Layout;
use ddon_client::model::Model;
use ddon_client::model::vertex::{ElementValues, Format, Quantisation, Vertices};
use ddon_client::shader::{InputElement, InputLayout};
use gltf::json::mesh::Semantic;
use std::collections::BTreeMap;

/// The top bit an `IEF_U16` joint unit sets above its index.
const U16_JOINT_FLAG: f32 = 32768.0;
/// The most lengths a stored direction's search tries.
const MAX_LENGTHS: f64 = 1023.0;
/// `1 / 255`, a normalised byte's step.
const U8N: f32 = 1.0 / 255.0;

/// An attribute's values for every vertex as floats, `width` to a vertex: an integer as its
/// value, a normalised byte as its unit.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Table {
    pub(super) width: usize,
    pub(super) values: Vec<f32>,
}

impl Table {
    /// The values of vertex `vertex`.
    pub(super) fn vertex(&self, vertex: usize) -> Option<&[f32]> {
        self.values
            .get(vertex * self.width..(vertex + 1) * self.width)
    }
}

/// A primitive's attributes by their names in a glTF document.
pub(super) type Tables = BTreeMap<String, Table>;

/// Which values a skinned vertex's `Joint` and `Weight` elements take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Skin {
    /// `_JOINT` and `_WEIGHT`, the stored values, where the document has them.
    Stored,
    /// The weighted joints of `JOINTS_n` and `WEIGHTS_n`.
    Weighted,
}

/// A primitive's layout, the attribute each element went to, its model and its vertex count.
pub(super) struct Target<'a> {
    pub(super) layout: &'a InputLayout,
    /// The client the vertices are stored for.
    pub(super) client: Layout,
    pub(super) elements: &'a [ElementMap],
    pub(super) model: &'a Model,
    pub(super) count: usize,
}

/// The tables of `attributes`.
pub(super) fn tables(attributes: &[Attribute]) -> Tables {
    attributes
        .iter()
        .map(|attribute| (attribute.name(), table(&attribute.values)))
        .collect()
}

fn table(values: &Values) -> Table {
    let width = values.width();
    let values = match values {
        Values::F32 { values, .. } => values.clone(),
        Values::U8Normalised { values, .. } => {
            values.iter().map(|byte| f32::from(*byte) * U8N).collect()
        }
        Values::U8 { values, .. } => values.iter().map(|value| f32::from(*value)).collect(),
        Values::U16 { values, .. } => values.iter().map(|value| f32::from(*value)).collect(),
    };
    Table { width, values }
}

/// The attributes the vertices `bytes` of `target` export as.
pub(super) fn exported(target: &Target<'_>, bytes: &[u8]) -> Result<Tables, String> {
    let vertices = Vertices::decode(target.layout, target.client, bytes, target.count)
        .map_err(|error| error.to_string())?;
    attributes::attributes(&vertices, target.model).map(|mapped| tables(&mapped.attributes))
}

/// `tables` with each replaced vertex's values as they were before, where its values are still
/// the ones that replaced them.
pub(super) fn restore(tables: &mut Tables, replaced: &BTreeMap<String, Vec<Replaced>>) {
    for (name, vertices) in replaced {
        let Some(table) = tables.get_mut(name) else {
            continue;
        };
        for replaced in vertices {
            let original: Vec<f32> = replaced
                .bits
                .iter()
                .map(|bits| f32::from_bits(*bits))
                .collect();
            let mut attribute = Attribute {
                semantic: semantic(name),
                values: Values::F32 {
                    width: original.len(),
                    values: original.clone(),
                },
            };
            attributes::replace_unheld(&mut attribute);
            let Values::F32 { values: held, .. } = attribute.values else {
                continue;
            };
            let range = replaced.vertex * table.width..(replaced.vertex + 1) * table.width;
            if table.width != original.len() {
                continue;
            }
            if let Some(values) = table.values.get_mut(range)
                && same(values, &held)
            {
                values.copy_from_slice(&original);
            }
        }
    }
}

/// The semantic of an attribute's name, as far as replacing its values goes.
fn semantic(name: &str) -> Semantic {
    match name {
        "NORMAL" => Semantic::Normals,
        "TANGENT" => Semantic::Tangents,
        other => Semantic::Extras(other.trim_start_matches('_').to_owned()),
    }
}

/// Whether two runs of floats hold the same bits.
pub(super) fn same(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits())
}

/// The vertices of `stored` (the primitive's vertex bytes) whose bytes the exported attributes
/// and replaced values do not encode back to.
pub(super) fn kept(
    target: &Target<'_>,
    attributes: &[Attribute],
    replaced: &BTreeMap<String, Vec<Replaced>>,
    stored: &[u8],
) -> Vec<Kept> {
    let mut tables = tables(attributes);
    restore(&mut tables, replaced);
    let stride = usize::from(target.layout.stride).max(1);
    let encoded = encode(target, &tables, Skin::Stored).ok();
    stored
        .chunks(stride)
        .enumerate()
        .filter(|(vertex, bytes)| {
            let again = encoded
                .as_ref()
                .and_then(|encoded| encoded.get(vertex * stride..(vertex + 1) * stride));
            again != Some(*bytes)
        })
        .map(|(vertex, bytes)| Kept {
            vertex,
            bytes: bytes.to_vec(),
        })
        .collect()
}

/// Where an element's values come from.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Source {
    Position,
    Direction { tangent: bool },
    Plain(String),
    Colour { alpha: bool },
    Joint,
    Weight,
    Custom(String),
}

impl Source {
    fn of(attribute: &str, sname: &str) -> Self {
        match attribute {
            "POSITION" => Self::Position,
            "NORMAL" => Self::Direction { tangent: false },
            "TANGENT" => Self::Direction { tangent: true },
            "COLOR_0" => Self::Colour {
                alpha: sname == "VertexAlpha",
            },
            "_JOINT" => Self::Joint,
            "_WEIGHT" => Self::Weight,
            name if name.starts_with("TEXCOORD_") => Self::Plain(name.to_owned()),
            name => Self::Custom(name.to_owned()),
        }
    }
}

/// An element's format and the run of its semantic's values it holds.
struct Span {
    format: Format,
    client: Layout,
    first: usize,
    width: usize,
}

/// What every element of a primitive reads from.
struct Context<'a> {
    tables: &'a Tables,
    quantisation: Quantisation,
    colour_bytes: bool,
    /// Each vertex's `Joint` and `Weight` values from its weighted joints, where they are used.
    weighted: Option<Vec<Slots>>,
}

fn sname(element: &InputElement) -> String {
    element.sname.as_ref().map_or_else(String::new, |name| {
        String::from_utf8_lossy(name.as_bytes()).into_owned()
    })
}

/// The vertex bytes of `target` from `tables`.
pub(super) fn encode(target: &Target<'_>, tables: &Tables, skin: Skin) -> Result<Vec<u8>, String> {
    let layout = target.layout;
    if layout.elements.len() != target.elements.len() {
        return Err("the sidecar's elements are not the input layout's".to_owned());
    }
    let has_joints = layout
        .elements
        .iter()
        .any(|element| sname(element) == "Joint");
    let stored = skin == Skin::Stored && tables.contains_key("_JOINT");
    let weighted = if has_joints && !stored {
        Some(weighted(target, tables)?)
    } else {
        None
    };
    let context = Context {
        tables,
        quantisation: target.model.quantisation(),
        colour_bytes: colour_bytes(layout),
        weighted,
    };
    let mut elements = Vec::new();
    for (element, map) in layout.elements.iter().zip(target.elements) {
        let format = Format::from_ief(element.format)
            .ok_or_else(|| format!("input element format {} has no codec", element.format))?;
        if map.sname != sname(element) || map.format != format!("{format:?}") {
            return Err("the sidecar's elements are not the input layout's".to_owned());
        }
        let Some(attribute) = map.attribute.as_deref() else {
            continue;
        };
        let source = Source::of(attribute, &map.sname);
        let span = Span {
            format,
            client: target.client,
            first: usize::from(element.start) * format.values(),
            width: usize::from(element.count) * format.values(),
        };
        let mut values = Vec::with_capacity(target.count * span.width);
        for vertex in 0..target.count {
            values.extend(element_values(&context, &source, &span, vertex)?);
        }
        elements.push(ElementValues {
            element: element.clone(),
            format,
            values,
        });
    }
    Vertices {
        count: target.count,
        layout: target.client,
        elements,
    }
    .encode(layout.stride)
    .map_err(|error| format!("the vertices do not encode: {error}"))
}

/// Whether every colour element stores bytes, so that `COLOR_0` holds them.
fn colour_bytes(layout: &InputLayout) -> bool {
    layout
        .elements
        .iter()
        .filter(|element| {
            element.sindex == 0
                && matches!(
                    sname(element).as_str(),
                    "VertexColor" | "Color" | "VertexAlpha"
                )
        })
        .all(|element| {
            matches!(
                Format::from_ief(element.format),
                Some(Format::U8N | Format::U8NL | Format::Color4N)
            )
        })
}

/// The option of Blender's glTF export, with its label there, that writes attribute `name`,
/// where its defaults leave the attribute out.
fn blender_option(name: &str) -> Option<&'static str> {
    match name {
        "TANGENT" => Some("export_tangents (Tangents)"),
        name if name.starts_with('_') => Some("export_attributes (Attributes)"),
        _ => None,
    }
}

/// Vertex `vertex`'s values of attribute `name`.
fn row<'t>(tables: &'t Tables, name: &str, vertex: usize) -> Result<&'t [f32], String> {
    tables
        .get(name)
        .ok_or_else(|| {
            let option = blender_option(name).map_or_else(String::new, |option| {
                format!(": Blender's glTF export writes it with {option}")
            });
            format!("no {name} attribute, which the input layout needs{option}")
        })?
        .vertex(vertex)
        .ok_or_else(|| format!("{name} has no vertex {vertex}"))
}

/// The values of one element of vertex `vertex`.
fn element_values(
    context: &Context<'_>,
    source: &Source,
    span: &Span,
    vertex: usize,
) -> Result<Vec<f32>, String> {
    let components = span.first..span.first + span.width;
    let at = |values: &[f32], component: usize| values.get(component).copied().unwrap_or(0.0);
    Ok(match source {
        Source::Position => {
            let position = row(context.tables, "POSITION", vertex)?;
            let normalised = attributes::is_normalised_integer(span.format);
            components
                .map(|component| {
                    let target = at(position, component);
                    match context.quantisation.offset.get(component) {
                        Some(offset) if normalised => {
                            scaled(span, target, *offset, context.quantisation.scale)
                        }
                        _ => target,
                    }
                })
                .collect()
        }
        Source::Direction { tangent } => {
            let name = if *tangent { "TANGENT" } else { "NORMAL" };
            let values = row(context.tables, name, vertex)?;
            let target = [at(values, 0), at(values, 1), at(values, 2)];
            let found = direction(span, target);
            let sign = at(values, 3);
            // The stored fourth value, where its sign is still the one `TANGENT` holds.
            let fourth = context
                .tables
                .get("_TANGENT_W")
                .and_then(|table| table.vertex(vertex))
                .and_then(|w| w.first().copied())
                .filter(|w| (*w < 0.0) == (sign < 0.0))
                .unwrap_or(sign);
            components
                .map(|component| match found.get(component) {
                    Some(value) => *value,
                    None if *tangent && component == 3 => fourth,
                    None => 0.0,
                })
                .collect()
        }
        Source::Plain(name) => {
            let values = row(context.tables, name, vertex)?;
            components.map(|component| at(values, component)).collect()
        }
        Source::Colour { alpha } => {
            let rgba = row(context.tables, "COLOR_0", vertex)?;
            (0..span.width)
                .map(|index| {
                    let channel = if *alpha {
                        3 + index
                    } else {
                        span.first + index
                    };
                    let value =
                        rgba.get(channel)
                            .copied()
                            .unwrap_or(if channel == 3 { 1.0 } else { 0.0 });
                    if context.colour_bytes {
                        byte_value(span, attributes::byte(value))
                    } else {
                        value
                    }
                })
                .collect()
        }
        Source::Joint | Source::Weight => {
            let weight = *source == Source::Weight;
            if let Some(weighted) = &context.weighted {
                let slots = weighted
                    .get(vertex)
                    .ok_or_else(|| format!("no weighted joints for vertex {vertex}"))?;
                let values = if weight {
                    &slots.weights
                } else {
                    &slots.joints
                };
                components.map(|component| at(values, component)).collect()
            } else {
                let base = if weight { "_WEIGHT" } else { "_JOINT" };
                custom(context.tables, base, components, vertex)?
            }
        }
        Source::Custom(base) => custom(context.tables, base, components, vertex)?,
    })
}

/// Components `components` of the four-to-an-attribute values `base`, `base_1`… of a vertex.
fn custom(
    tables: &Tables,
    base: &str,
    components: std::ops::Range<usize>,
    vertex: usize,
) -> Result<Vec<f32>, String> {
    components
        .map(|component| {
            let name = match component / 4 {
                0 => base.to_owned(),
                part => format!("{base}_{part}"),
            };
            Ok(row(tables, &name, vertex)?
                .get(component % 4)
                .copied()
                .unwrap_or(0.0))
        })
        .collect()
}

/// The value a byte stores in a colour element's format.
fn byte_value(span: &Span, byte: u8) -> f32 {
    let mut values = [0.0; 4];
    let format = if span.format == Format::Color4N {
        Format::U8N
    } else {
        span.format
    };
    match format.read(span.client, &[byte, 0, 0, 0], &mut values) {
        Ok(()) => values[0],
        Err(_) => f32::from(byte) * U8N,
    }
}

/// The value `span`'s format stores for `value`, `None` where it stores none.
fn snap(span: &Span, value: f32) -> Option<f32> {
    let mut unit = [0; 4];
    span.format
        .write(span.client, &[value; 4], &mut unit)
        .ok()?;
    let mut values = [0.0; 4];
    span.format.read(span.client, &unit, &mut values).ok()?;
    Some(values[0])
}

/// The stored value of a normalised position axis: the one whose `offset + value * scale` is
/// `target` where one is near, else the nearest.
fn scaled(span: &Span, target: f32, offset: f32, scale: f32) -> f32 {
    let guess = if scale != 0.0 && scale.is_finite() {
        (target - offset) / scale
    } else {
        0.0
    };
    let (Some(step), Some(base)) = (span.format.step(span.client), snap(span, guess)) else {
        return guess;
    };
    [0.0, -1.0, 1.0, -2.0, 2.0]
        .into_iter()
        .filter_map(|offsets: f32| snap(span, base + offsets * step))
        .find(|value| (offset + *value * scale).to_bits() == target.to_bits())
        .unwrap_or(base)
}

/// The stored values of a direction: of the nearest values and their neighbours, a step away
/// on any axis, those whose unit vector is `target`, the one whose length is nearest one; where
/// none is, the longest whose unit vector is `target`; else the nearest.
fn direction(span: &Span, target: [f32; 3]) -> [f32; 3] {
    let snapped = |values: [f32; 3]| -> Option<[f32; 3]> {
        Some([
            snap(span, values[0])?,
            snap(span, values[1])?,
            snap(span, values[2])?,
        ])
    };
    let (Some(step), Some(base)) = (span.format.step(span.client), snapped(target)) else {
        return target;
    };
    if let Some(found) = nearest_unit(span, step, base, target) {
        return found;
    }
    // A stored direction need not be of unit length: try each length its largest component
    // can take, longest first.
    let largest = target
        .iter()
        .fold(0.0_f32, |largest, value| largest.max(value.abs()));
    if largest == 0.0 || !largest.is_finite() {
        return base;
    }
    let top = ((1.0 / f64::from(step)).round() + 1.0).min(MAX_LENGTHS);
    let mut units = top;
    while units >= 1.0 {
        let scale = units / f64::from(largest);
        let value = |axis: f32| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a whole number of steps within the format's range"
            )]
            let steps = (f64::from(axis) * scale).round() as f32;
            steps * step
        };
        if let Some(candidate) = snapped([value(target[0]), value(target[1]), value(target[2])])
            && same(&attributes::unit(candidate), &target)
        {
            return candidate;
        }
        units -= 1.0;
    }
    base
}

/// Of `base` and the values a step from it on any axis, those whose unit vector is `target`,
/// the one whose length is nearest one (the first in axis order where two are as near).
fn nearest_unit(span: &Span, step: f32, base: [f32; 3], target: [f32; 3]) -> Option<[f32; 3]> {
    const STEPS: [f32; 3] = [0.0, -1.0, 1.0];
    let mut best: Option<([f32; 3], f64)> = None;
    for dx in STEPS {
        for dy in STEPS {
            for dz in STEPS {
                let moved = [
                    base[0] + dx * step,
                    base[1] + dy * step,
                    base[2] + dz * step,
                ];
                let (Some(x), Some(y), Some(z)) = (
                    snap(span, moved[0]),
                    snap(span, moved[1]),
                    snap(span, moved[2]),
                ) else {
                    continue;
                };
                let candidate = [x, y, z];
                if !same(&attributes::unit(candidate), &target) {
                    continue;
                }
                let length = candidate
                    .iter()
                    .map(|value| f64::from(*value) * f64::from(*value))
                    .sum::<f64>()
                    .sqrt();
                let off = (length - 1.0).abs();
                if best.is_none_or(|(_, nearest)| off < nearest) {
                    best = Some((candidate, off));
                }
            }
        }
    }
    best.map(|(found, _)| found)
}

/// The width of semantic `name`'s values in `layout`.
fn semantic_width(layout: &InputLayout, name: &str) -> (usize, Option<Format>) {
    let mut width = 0;
    let mut first = None;
    for element in layout
        .elements
        .iter()
        .filter(|element| sname(element) == name)
    {
        let Some(format) = Format::from_ief(element.format) else {
            continue;
        };
        first.get_or_insert(format);
        let end = (usize::from(element.start) + usize::from(element.count)) * format.values();
        width = width.max(end);
    }
    (width, first)
}

/// A vertex's `Joint` and `Weight` values, slot by slot.
struct Slots {
    joints: Vec<f32>,
    weights: Vec<f32>,
}

/// Each vertex's `Joint` and `Weight` values from `JOINTS_n` and `WEIGHTS_n`.
fn weighted(target: &Target<'_>, tables: &Tables) -> Result<Vec<Slots>, String> {
    let (slots, joint_format) = semantic_width(target.layout, "Joint");
    let (weight_slots, _) = semantic_width(target.layout, "Weight");
    if !target.model.joints.is_empty() && !tables.contains_key("JOINTS_0") {
        return Err(
            "no JOINTS_0 or _JOINT attribute, which the input layout's Joint element needs"
                .to_owned(),
        );
    }
    let flag = if joint_format == Some(Format::U16) {
        U16_JOINT_FLAG
    } else {
        0.0
    };
    (0..target.count)
        .map(|vertex| {
            let mut influences = Vec::new();
            for set in 0.. {
                let (Some(joints), Some(weights)) = (
                    tables.get(&format!("JOINTS_{set}")),
                    tables.get(&format!("WEIGHTS_{set}")),
                ) else {
                    break;
                };
                let joints = joints.vertex(vertex).unwrap_or_default();
                let weights = weights.vertex(vertex).unwrap_or_default();
                for (joint, weight) in joints.iter().zip(weights) {
                    if *weight != 0.0 {
                        influences.push((*joint, *weight));
                    }
                }
            }
            if influences.len() > slots {
                return Err(format!(
                    "vertex {vertex} has {} weighted joints, past the input layout's {slots}",
                    influences.len()
                ));
            }
            // With the last weight left implied, the last joint goes in the last slot.
            if weight_slots < slots && !influences.is_empty() {
                while influences.len() < slots {
                    influences.insert(influences.len() - 1, (0.0, 0.0));
                }
            }
            influences.resize(slots, (0.0, 0.0));
            let joints = influences.iter().map(|(joint, _)| joint + flag).collect();
            let weights = influences
                .iter()
                .map(|(_, weight)| *weight)
                .take(weight_slots)
                .collect();
            Ok(Slots { joints, weights })
        })
        .collect()
}
