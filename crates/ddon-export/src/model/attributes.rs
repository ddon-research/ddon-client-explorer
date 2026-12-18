//! A primitive's vertices as glTF attributes, each in its natural type.
//!
//! The elements are taken by semantic (`sname`, `sindex`) in the layout's order. A semantic
//! whose every element lies in bytes an earlier one already holds (`UV_Primary` over
//! `TexCoord`) gives no attribute of its own. The others go to:
//!
//! | Semantic | Attribute | Values |
//! |---|---|---|
//! | `Position` 0 | `POSITION` | three floats, a normalised integer scaled by the model's quantisation |
//! | `Normal` 0 | `NORMAL` | three floats of unit length |
//! | `Tangent` 0 | `TANGENT`, `_TANGENT_W` | three floats of unit length and the sign of the fourth; and the fourth as stored |
//! | `TexCoord` / `Texcoord` n | `TEXCOORD_k`, k its rank among the sets | two floats |
//! | `VertexColor`, `VertexAlpha`, `Color` 0 | `COLOR_0` | four normalised bytes, the stored units of the byte formats; four floats for another format |
//! | `Joint`, `Weight` 0 | `JOINTS_0`, `WEIGHTS_0` (and `_1` past four) | the weighted joints, a joint named twice once, their weights scaled to sum to 1; and `_JOINT`, `_WEIGHT`, the stored values |
//! | any other | `_SNAME` (`_SNAME_n` for index n) | its values as floats, four to an attribute (`_SNAME_k` for each further four) |
//!
//! A float glTF cannot hold (an infinity, a NaN), and a normal or tangent of no length, is
//! written as 0 (a normal as +Z, a tangent as +X) and its vertex's values kept in
//! [`Mapped::replaced`].

use super::error::ExportError;
use super::sidecar::{ElementMap, Replaced};
use ddon_client::model::Model;
use ddon_client::model::vertex::{ElementValues, Format, Influence, Vertices};
use gltf::json::mesh::Semantic;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// A vertex's most weighted joints: two sets of four.
const MAX_INFLUENCES: usize = 8;
/// `IEF_U8NL`'s curve's bias: a unit `c` reads as `c / (1.001 - c)`.
const U8NL_BIAS: f32 = 1.001;

/// One attribute's values for every vertex, in the component type the glTF document stores.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Values {
    /// Floats, `width` to a vertex.
    F32 { width: usize, values: Vec<f32> },
    /// Normalised unsigned bytes, `width` to a vertex.
    U8Normalised { width: usize, values: Vec<u8> },
    /// Unsigned bytes, `width` to a vertex (joint indices).
    U8 { width: usize, values: Vec<u8> },
    /// Unsigned shorts, `width` to a vertex (joint indices).
    U16 { width: usize, values: Vec<u16> },
}

impl Values {
    pub(super) fn width(&self) -> usize {
        match self {
            Self::F32 { width, .. }
            | Self::U8Normalised { width, .. }
            | Self::U8 { width, .. }
            | Self::U16 { width, .. } => *width,
        }
    }
}

/// An attribute of a primitive.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Attribute {
    pub(super) semantic: Semantic,
    pub(super) values: Values,
}

/// A primitive's attributes and the attribute each element went to.
pub(super) struct Mapped {
    pub(super) attributes: Vec<Attribute>,
    pub(super) elements: Vec<ElementMap>,
    /// The values replaced by what glTF holds, by attribute.
    pub(super) replaced: BTreeMap<String, Vec<Replaced>>,
}

/// What an element's semantic gives.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Position,
    Normal,
    Tangent,
    TexCoord(u8),
    Color,
    Skin,
    Custom(String),
}

impl Kind {
    fn of(sname: &str, sindex: u8) -> Self {
        match (sname, sindex) {
            ("Position", 0) => Self::Position,
            ("Normal", 0) => Self::Normal,
            ("Tangent", 0) => Self::Tangent,
            ("TexCoord" | "Texcoord", set) => Self::TexCoord(set),
            ("VertexColor" | "VertexAlpha" | "Color", 0) => Self::Color,
            ("Joint" | "Weight", 0) => Self::Skin,
            (name, 0) => Self::Custom(name.to_uppercase()),
            (name, index) => Self::Custom(format!("{}_{index}", name.to_uppercase())),
        }
    }

    /// The attribute an element of this kind goes to (the first, for several).
    fn attribute(&self, sname: &str) -> String {
        match self {
            Self::Position => "POSITION".to_owned(),
            Self::Normal => "NORMAL".to_owned(),
            Self::Tangent => "TANGENT".to_owned(),
            Self::TexCoord(set) => format!("TEXCOORD_{set}"),
            Self::Color => "COLOR_0".to_owned(),
            Self::Skin if sname == "Joint" => "_JOINT".to_owned(),
            Self::Skin => "_WEIGHT".to_owned(),
            Self::Custom(name) => format!("_{name}"),
        }
    }
}

/// The element's name.
fn sname(element: &ElementValues) -> String {
    element
        .element
        .sname
        .as_ref()
        .map_or_else(String::new, |name| {
            String::from_utf8_lossy(name.as_bytes()).into_owned()
        })
}

/// The bytes of a vertex an element covers.
fn span(element: &ElementValues) -> Range<usize> {
    let start = usize::from(element.element.offset);
    start..start + usize::from(element.element.count) * element.format.size()
}

/// The attributes of `vertices`, a primitive of `model`.
pub(super) fn attributes(vertices: &Vertices, model: &Model) -> Result<Mapped, ExportError> {
    let mut covered = vec![false; 256];
    let mut kinds: Vec<Kind> = Vec::new();
    let mut aliases = BTreeSet::new();
    // Each semantic's kind, in the layout's order; one whose elements' bytes are all covered
    // already is an alias.
    let mut by_semantic: Vec<((String, u8), Kind)> = Vec::new();
    for element in &vertices.elements {
        let key = (sname(element), element.element.sindex);
        if by_semantic.iter().any(|(seen, _)| *seen == key) {
            continue;
        }
        let members: Vec<&ElementValues> = vertices
            .elements
            .iter()
            .filter(|other| (sname(other), other.element.sindex) == key)
            .collect();
        let alias = members
            .iter()
            .all(|member| span(member).all(|byte| covered.get(byte).copied().unwrap_or(false)));
        let kind = Kind::of(&key.0, key.1);
        if alias || (kind != Kind::Color && kind != Kind::Skin && kinds.contains(&kind)) {
            aliases.insert(key.clone());
        } else {
            for byte in members.iter().flat_map(|member| span(member)) {
                if let Some(slot) = covered.get_mut(byte) {
                    *slot = true;
                }
            }
            if !kinds.contains(&kind) {
                kinds.push(kind.clone());
            }
        }
        by_semantic.push((key, kind));
    }
    rank_texture_sets(&mut by_semantic, &aliases);
    let elements = vertices
        .elements
        .iter()
        .map(|element| {
            let key = (sname(element), element.element.sindex);
            let kind = by_semantic
                .iter()
                .find(|(seen, _)| *seen == key)
                .map_or_else(|| Kind::of(&key.0, key.1), |(_, kind)| kind.clone());
            ElementMap {
                attribute: (!aliases.contains(&key)).then(|| kind.attribute(&key.0)),
                sname: key.0,
                sindex: key.1,
                format: format!("{:?}", element.format),
                count: element.element.count,
                start: element.element.start,
                offset: element.element.offset,
            }
        })
        .collect();
    let mut attributes = Vec::new();
    let mut emitted = Vec::new();
    for (key, kind) in &by_semantic {
        // The colour and skin kinds gather all their semantics at once.
        if aliases.contains(key) || emitted.contains(kind) {
            continue;
        }
        emitted.push(kind.clone());
        attributes.extend(kind_attributes(vertices, model, key, kind)?);
    }
    let mut replaced = BTreeMap::new();
    for attribute in &mut attributes {
        let found = replace_unheld(attribute);
        if !found.is_empty() {
            replaced.insert(attribute.name(), found);
        }
    }
    Ok(Mapped {
        attributes,
        elements,
        replaced,
    })
}

/// The texture coordinate sets of the semantics that are not aliases, numbered from 0 by
/// their rank.
fn rank_texture_sets(by_semantic: &mut [((String, u8), Kind)], aliases: &BTreeSet<(String, u8)>) {
    let sets: BTreeSet<u8> = by_semantic
        .iter()
        .filter(|(key, _)| !aliases.contains(key))
        .filter_map(|(_, kind)| match kind {
            Kind::TexCoord(set) => Some(*set),
            _ => None,
        })
        .collect();
    for (_, kind) in by_semantic.iter_mut() {
        if let Kind::TexCoord(set) = kind
            && let Some(rank) = sets.iter().position(|found| found == set)
        {
            *kind = Kind::TexCoord(u8::try_from(rank).unwrap_or(u8::MAX));
        }
    }
}

impl Attribute {
    /// Its name in a glTF document.
    pub(super) fn name(&self) -> String {
        match &self.semantic {
            Semantic::Extras(name) => format!("_{name}"),
            Semantic::Positions => "POSITION".to_owned(),
            Semantic::Normals => "NORMAL".to_owned(),
            Semantic::Tangents => "TANGENT".to_owned(),
            Semantic::Colors(set) => format!("COLOR_{set}"),
            Semantic::TexCoords(set) => format!("TEXCOORD_{set}"),
            Semantic::Joints(set) => format!("JOINTS_{set}"),
            Semantic::Weights(set) => format!("WEIGHTS_{set}"),
        }
    }
}

/// The vertices of a float attribute whose values glTF cannot hold, replaced: a value that is
/// not finite by 0, a normal or tangent of no length by +Z or +X.
pub(super) fn replace_unheld(attribute: &mut Attribute) -> Vec<Replaced> {
    let direction = match attribute.semantic {
        Semantic::Normals => Some([0.0, 0.0, 1.0]),
        Semantic::Tangents => Some([1.0, 0.0, 0.0]),
        _ => None,
    };
    let Values::F32 { width, values } = &mut attribute.values else {
        return Vec::new();
    };
    let mut replaced = Vec::new();
    for (vertex, values) in values.chunks_mut((*width).max(1)).enumerate() {
        let finite = values.iter().all(|value| value.is_finite());
        let no_length = direction.is_some() && values.iter().take(3).all(|value| *value == 0.0);
        if finite && !no_length {
            continue;
        }
        replaced.push(Replaced {
            vertex,
            bits: values.iter().map(|value| value.to_bits()).collect(),
        });
        for value in values.iter_mut().filter(|value| !value.is_finite()) {
            *value = 0.0;
        }
        if let Some(direction) = direction
            && (!finite || no_length)
        {
            for (value, axis) in values.iter_mut().zip(direction) {
                *value = axis;
            }
        }
    }
    replaced
}

/// The attributes one semantic gives.
fn kind_attributes(
    vertices: &Vertices,
    model: &Model,
    (sname, sindex): &(String, u8),
    kind: &Kind,
) -> Result<Vec<Attribute>, ExportError> {
    let gathered = |sname: &str, sindex: u8| -> Result<Vec<Vec<f32>>, ExportError> {
        (0..vertices.count)
            .map(|vertex| {
                vertices.semantic(sname, sindex, vertex).ok_or_else(|| {
                    ExportError::MissingVertexAttribute {
                        vertex,
                        semantic: sname.to_owned(),
                    }
                })
            })
            .collect()
    };
    let first_format = vertices
        .elements
        .iter()
        .find(|element| self::sname(element) == *sname && element.element.sindex == *sindex)
        .map(|element| element.format);
    let attribute = match kind {
        Kind::Position => {
            let normalised = first_format.is_some_and(is_normalised_integer);
            let quantisation = model.quantisation();
            let values = gathered(sname, *sindex)?
                .into_iter()
                .flat_map(|vertex| {
                    let mut position = take::<3>(&vertex);
                    if normalised {
                        for (axis, value) in position.iter_mut().enumerate() {
                            *value = quantisation.offset[axis] + *value * quantisation.scale;
                        }
                    }
                    position
                })
                .collect();
            float(Semantic::Positions, 3, values)
        }
        Kind::Normal => {
            let values = gathered(sname, *sindex)?
                .into_iter()
                .flat_map(|vertex| unit(take::<3>(&vertex)))
                .collect();
            float(Semantic::Normals, 3, values)
        }
        Kind::Tangent => {
            let all = gathered(sname, *sindex)?;
            let fourth: Vec<Vec<f32>> = all
                .iter()
                .filter_map(|vertex| vertex.get(3).map(|w| vec![*w]))
                .collect();
            let values = all
                .into_iter()
                .flat_map(|vertex| {
                    let [x, y, z] = unit(take::<3>(&vertex));
                    let sign = if vertex.get(3).is_some_and(|w| *w < 0.0) {
                        -1.0
                    } else {
                        1.0
                    };
                    [x, y, z, sign]
                })
                .collect();
            let mut attributes = vec![float(Semantic::Tangents, 4, values)];
            if fourth.len() == vertices.count && !fourth.is_empty() {
                attributes.extend(custom("TANGENT_W", &fourth));
            }
            return Ok(attributes);
        }
        Kind::TexCoord(set) => {
            let values = gathered(sname, *sindex)?
                .into_iter()
                .flat_map(|vertex| take::<2>(&vertex))
                .collect();
            float(Semantic::TexCoords(u32::from(*set)), 2, values)
        }
        Kind::Color => return colour(vertices).map(|colour| colour.into_iter().collect()),
        Kind::Skin => {
            let mut attributes = skin(vertices, model)?;
            attributes.extend(custom("JOINT", &gathered("Joint", 0)?));
            if vertices.semantic("Weight", 0, 0).is_some() {
                attributes.extend(custom("WEIGHT", &gathered("Weight", 0)?));
            }
            return Ok(attributes);
        }
        Kind::Custom(name) => return Ok(custom(name, &gathered(sname, *sindex)?)),
    };
    Ok(vec![attribute])
}

/// A semantic of no glTF attribute as `_NAME`, four values to an attribute (`_NAME_k` for
/// each further four).
fn custom(name: &str, all: &[Vec<f32>]) -> Vec<Attribute> {
    let width = all.first().map_or(1, Vec::len).max(1);
    (0..width.div_ceil(4))
        .map(|part| {
            let range = part * 4..((part + 1) * 4).min(width);
            let values = all
                .iter()
                .flat_map(|vertex| {
                    range
                        .clone()
                        .map(|index| vertex.get(index).copied().unwrap_or(0.0))
                })
                .collect();
            let name = if part == 0 {
                name.to_owned()
            } else {
                format!("{name}_{part}")
            };
            float(Semantic::Extras(name), range.len(), values)
        })
        .collect()
}

fn float(semantic: Semantic, width: usize, values: Vec<f32>) -> Attribute {
    Attribute {
        semantic,
        values: Values::F32 { width, values },
    }
}

/// The first `N` values, zeros past the end.
fn take<const N: usize>(values: &[f32]) -> [f32; N] {
    let mut taken = [0.0; N];
    for (to, from) in taken.iter_mut().zip(values) {
        *to = *from;
    }
    taken
}

/// `vector` scaled to unit length; a zero vector stays as it is.
pub(super) fn unit([x, y, z]: [f32; 3]) -> [f32; 3] {
    let length = (x * x + y * y + z * z).sqrt();
    if length > 0.0 && length.is_finite() {
        [x / length, y / length, z / length]
    } else {
        [x, y, z]
    }
}

pub(super) fn is_normalised_integer(format: Format) -> bool {
    matches!(
        format,
        Format::S16N | Format::U16N | Format::S8N | Format::U8N
    )
}

/// `COLOR_0` from the colour elements: the stored bytes where every one is a byte format.
fn colour(vertices: &Vertices) -> Result<Option<Attribute>, ExportError> {
    let colours: Vec<&ElementValues> = vertices
        .elements
        .iter()
        .filter(|element| {
            element.element.sindex == 0
                && matches!(sname(element).as_str(), "VertexColor" | "Color")
        })
        .collect();
    let alphas: Vec<&ElementValues> = vertices
        .elements
        .iter()
        .filter(|element| element.element.sindex == 0 && sname(element) == "VertexAlpha")
        .collect();
    if colours.is_empty() && alphas.is_empty() {
        return Ok(None);
    }
    let bytes = colours
        .iter()
        .chain(&alphas)
        .all(|element| matches!(element.format, Format::U8N | Format::U8NL | Format::Color4N));
    let mut floats = Vec::with_capacity(vertices.count * 4);
    for vertex in 0..vertices.count {
        let mut rgba = [0.0, 0.0, 0.0, 1.0];
        let mut stored = [0.0, 0.0, 0.0, 1.0];
        for (element, alpha) in colours
            .iter()
            .map(|element| (element, false))
            .chain(alphas.iter().map(|element| (element, true)))
        {
            let values = element
                .vertex(vertex)
                .ok_or(ExportError::MissingVertexColor { vertex })?;
            let start = if alpha {
                3
            } else {
                usize::from(element.element.start) * element.format.values()
            };
            for (index, value) in values.iter().enumerate() {
                if let (Some(to), Some(unit)) =
                    (rgba.get_mut(start + index), stored.get_mut(start + index))
                {
                    *to = *value;
                    *unit = stored_unit(element.format, *value);
                }
            }
        }
        floats.extend(if bytes { stored } else { rgba });
    }
    let values = if bytes {
        Values::U8Normalised {
            width: 4,
            values: floats.iter().map(|unit| byte(*unit)).collect(),
        }
    } else {
        Values::F32 {
            width: 4,
            values: floats,
        }
    };
    Ok(Some(Attribute {
        semantic: Semantic::Colors(0),
        values,
    }))
}

/// The stored unit, 0 to 1, of a byte format's value: `IEF_U8NL`'s curve undone.
fn stored_unit(format: Format, value: f32) -> f32 {
    if format == Format::U8NL {
        value * U8NL_BIAS / (1.0 + value)
    } else {
        value
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a unit clamped to 0..=1 and scaled to 0..=255"
)]
pub(super) fn byte(unit: f32) -> u8 {
    (unit.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A vertex's weighted joints as glTF holds them: a joint named twice once, with the sum of
/// its weights, and the weights scaled to sum to 1.
fn merged(stored: &[Influence]) -> Vec<Influence> {
    let mut merged: Vec<Influence> = Vec::with_capacity(stored.len());
    for influence in stored {
        match merged.iter_mut().find(|seen| seen.joint == influence.joint) {
            Some(seen) => seen.weight += influence.weight,
            None => merged.push(*influence),
        }
    }
    let sum: f32 = merged.iter().map(|influence| influence.weight).sum();
    if sum > 0.0 && sum.is_finite() {
        for influence in &mut merged {
            influence.weight /= sum;
        }
    }
    merged
}

/// `JOINTS_n` and `WEIGHTS_n` from the vertices' weighted joints.
fn skin(vertices: &Vertices, model: &Model) -> Result<Vec<Attribute>, ExportError> {
    let joints = model.joints.len();
    let mut all = Vec::with_capacity(vertices.count);
    let mut most = 0;
    for vertex in 0..vertices.count {
        let stored = vertices
            .influences(vertex, joints)
            .map_err(|source| ExportError::VertexInfluences { vertex, source })?;
        let influences = merged(&stored);
        if influences.len() > MAX_INFLUENCES {
            return Err(ExportError::TooManyInfluences {
                vertex,
                count: influences.len(),
                max: MAX_INFLUENCES,
            });
        }
        most = most.max(influences.len());
        all.push(influences);
    }
    if most == 0 {
        return Ok(Vec::new());
    }
    let sets = most.div_ceil(4);
    let wide = joints > usize::from(u8::MAX) + 1;
    let mut attributes = Vec::new();
    for set in 0..sets {
        let mut indices = Vec::with_capacity(vertices.count * 4);
        let mut weights = Vec::with_capacity(vertices.count * 4);
        for influences in &all {
            for slot in set * 4..set * 4 + 4 {
                let influence = influences.get(slot);
                indices.push(influence.map_or(0, |influence| influence.joint));
                weights.push(influence.map_or(0.0, |influence| influence.weight));
            }
        }
        let set_number = u32::try_from(set).unwrap_or(u32::MAX);
        let values = if wide {
            Values::U16 {
                width: 4,
                values: indices
                    .iter()
                    .map(|index| u16::try_from(*index).unwrap_or(u16::MAX))
                    .collect(),
            }
        } else {
            Values::U8 {
                width: 4,
                values: indices
                    .iter()
                    .map(|index| u8::try_from(*index).unwrap_or(u8::MAX))
                    .collect(),
            }
        };
        attributes.push(Attribute {
            semantic: Semantic::Joints(set_number),
            values,
        });
        attributes.push(float(Semantic::Weights(set_number), 4, weights));
    }
    Ok(attributes)
}
