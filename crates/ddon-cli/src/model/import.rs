//! A model built again from its glTF document and sidecar.
//!
//! The sidecar's model gives every value but the vertex and index buffers. A sidecar
//! primitive's mesh is the one its node `primitive_<n>` holds, or else the mesh whose `extras`
//! name primitive `n`; a primitive with no mesh is left out with a note, but for one the normal
//! view does not draw, which is kept as the sidecar holds it ([`absent`]). Each mesh's
//! attributes give its vertex bytes ([`super::invert`]), each vertex taking its kept bytes from
//! the sidecar where its values are still the ones those give, and the stored `_JOINT` and
//! `_WEIGHT` values where they agree with `JOINTS_n` and `WEIGHTS_n`; its indices plus
//! `vertex_ofs` give the stored ones.
//! An attribute the layout needs and the document lacks is refused, with the option of
//! Blender's glTF export that writes it where its defaults do not; so is a document of one
//! joint set for a vertex that weights more than four joints as stored.
//!
//! Where every primitive has its vertex and index counts, the buffers are written as the
//! sidecar lays them out, with its gaps. Otherwise they are laid out again, the primitives one
//! after another (`vertex_ofs` 0, `vertex_base` the byte where its vertices start, `index_ofs`
//! the index where its indices start), and the counts the header holds computed again. A
//! position outside the model's box or sphere grows them to hold it, which for a skinned model
//! scales its positions again.
//!
//! The joints are the nodes `joint_<n>`: a node's matrix replaces the stored one where their
//! first three rows differ. The skin's inverse bind matrix, scaled to the model's box as it is
//! after the import ([`super::export::quantised`]), replaces the stored one where it is not the
//! one the export wrote or the box grew.

pub(super) mod absent;
mod buffers;

use super::export::{affine, centre, mode, quantised, unquantised};
use super::invert::{self, Skin, Table, Tables, Target};
use super::sidecar::{Extent, FORMAT, PrimitiveMap, Sidecar, digest};
use super::{ImportError, ImportSource, Imported};
use ddon_client::model::{Model, Primitive};
use gltf::accessor::{DataType, Dimensions};
use gltf::mesh::Semantic;
use std::collections::BTreeMap;

/// A primitive's vertex count past which its indices do not fit a `u16`.
const MAX_VERTICES: usize = 65_535;
/// How far a weight may lie from the stored one and still agree: an editor's renormalising.
const WEIGHT_TOLERANCE: f32 = 0.002;
/// The joints one `JOINTS_n` attribute holds for a vertex.
const SET_JOINTS: usize = 4;

/// A primitive as the document gives it.
struct Read {
    tables: Tables,
    indices: Vec<u32>,
    count: usize,
    material: Option<u16>,
}

/// The skin as the document gives it: the model's joint of each of the skin's joints, and each
/// model joint's inverse bind matrix, `None` where the skin gives none.
struct SkinRead {
    joints: Vec<usize>,
    inverse: Vec<Option<[f32; 16]>>,
}

fn refused(why: impl Into<String>) -> ImportError {
    ImportError(why.into())
}

pub(super) fn import(source: &ImportSource<'_>) -> Result<Imported, ImportError> {
    let sidecar = source.sidecar;
    if sidecar.format != FORMAT {
        return Err(refused(format!(
            "the sidecar's format is {:?}, not {FORMAT:?}",
            sidecar.format
        )));
    }
    let gltf = gltf::Gltf::from_slice(source.document)
        .map_err(|error| refused(format!("the glTF document does not read: {error}")))?;
    let document = &gltf.document;
    check_digest(document, sidecar)?;
    let buffers = buffers(&gltf, source.buffer)?;
    let data = |buffer: gltf::Buffer<'_>| buffers.get(buffer.index()).map(Vec::as_slice);
    let mut model = sidecar.model.clone();
    let mut notes = Vec::new();
    let SkinRead {
        joints: skin_joints,
        inverse,
    } = joints(document, &mut model, data)?;
    let meshes = primitive_meshes(document, sidecar)?;
    let mut read = Vec::with_capacity(meshes.len());
    for (index, mesh) in meshes.iter().enumerate() {
        let map = &sidecar.primitives[index];
        let primitive = &model.primitives[index];
        read.push(match mesh {
            None => absent::read(source, index, &mut notes)?,
            Some(mesh) => {
                if let Some(why) = &map.refused {
                    return Err(refused(format!(
                        "primitive {index} was not exported ({why}), so its vertices are in \
                         neither file"
                    )));
                }
                Some(read_mesh(
                    index,
                    mesh,
                    primitive,
                    &model,
                    &skin_joints,
                    data,
                )?)
            }
        });
    }
    let edited = read.iter().zip(&model.primitives).any(|(read, primitive)| {
        read.as_ref().is_none_or(|read| {
            read.count != usize::from(primitive.vertex_num)
                || read.indices.len() != usize::try_from(primitive.index_num).unwrap_or(0)
        })
    });
    for (read, primitive) in read.iter().zip(&mut model.primitives) {
        if let Some(material) = read.as_ref().and_then(|read| read.material) {
            primitive.material_no = material;
        }
    }
    grow_bounds(&mut model, &read, sidecar.positions.as_ref(), &mut notes);
    inverse_matrices(&mut model, &sidecar.model, &inverse);
    let mut built = Vec::with_capacity(read.len());
    for (index, read) in read.iter().enumerate() {
        built.push(match read {
            None => None,
            Some(read) => {
                let bytes = vertex_bytes(source, &model, index, read)
                    .map_err(|why| refused(format!("primitive {index}: {why}")))?;
                Some((bytes, read))
            }
        });
    }
    if edited {
        if model.rcn.is_some() {
            return Err(refused(
                "the model has recalculated-normal data, which names its triangles: an edit of \
                 its vertex, index or primitive counts is refused",
            ));
        }
        buffers::lay_out(&mut model, &built)?;
        notes.push("the buffers are laid out again".to_owned());
    } else {
        buffers::write_in_place(&mut model, sidecar, &built)?;
    }
    Ok(Imported { model, notes })
}

/// The refusal of a sidecar whose model is not the one the document was written from.
fn check_digest(document: &gltf::Document, sidecar: &Sidecar) -> Result<(), ImportError> {
    let Some(extras) = &document.as_json().extras else {
        return Ok(());
    };
    let value: serde_json::Value = serde_json::from_str(extras.get()).unwrap_or_default();
    match value.get("model").and_then(serde_json::Value::as_str) {
        Some(written) if written != digest(&sidecar.model) => Err(refused(
            "the sidecar is another model's: its model's digest is not the one the document \
             names",
        )),
        _ => Ok(()),
    }
}

/// Each buffer's bytes: the `.glb` file's own, a `data:` URI's or the file a URI names.
pub(super) fn buffers(
    gltf: &gltf::Gltf,
    file: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Vec<Vec<u8>>, ImportError> {
    use base64::Engine;
    gltf.document
        .buffers()
        .map(|buffer| match buffer.source() {
            gltf::buffer::Source::Bin => gltf
                .blob
                .clone()
                .ok_or_else(|| refused("the document names a binary chunk it does not have")),
            gltf::buffer::Source::Uri(uri) => match uri.strip_prefix("data:") {
                Some(data) => {
                    let encoded = data.split_once(";base64,").map_or("", |(_, text)| text);
                    base64::engine::general_purpose::STANDARD
                        .decode(encoded)
                        .map_err(|error| refused(format!("a data URI does not decode: {error}")))
                }
                None => file(uri).map_err(refused),
            },
        })
        .collect()
}

/// The joints' local matrices from their nodes; the model's joint of each of the skin's
/// joints, and each joint's inverse bind matrix the skin gives.
fn joints<'s>(
    document: &gltf::Document,
    model: &mut Model,
    data: impl Clone + Fn(gltf::Buffer<'_>) -> Option<&'s [u8]>,
) -> Result<SkinRead, ImportError> {
    let joint_nodes = joint_nodes(document, model.joints.len())?;
    let skin = document.skins().next();
    let skin_joints = skin_joints(skin.as_ref(), &joint_nodes)?;
    let mut inverse = vec![None; model.joints.len()];
    if let Some(matrices) = skin
        .as_ref()
        .and_then(|skin| skin.reader(data).read_inverse_bind_matrices())
    {
        for (matrix, joint) in matrices.zip(&skin_joints) {
            if let Some(slot) = inverse.get_mut(*joint) {
                let mut flat = [0.0; 16];
                for (to, from) in flat.iter_mut().zip(matrix.into_iter().flatten()) {
                    *to = from;
                }
                *slot = Some(flat);
            }
        }
    }
    for (joint, node) in joint_nodes.iter().enumerate() {
        if let (Some(node), Some(stored)) =
            (document.nodes().nth(*node), model.joints.get_mut(joint))
        {
            let matrix: Vec<f32> = node.transform().matrix().into_iter().flatten().collect();
            replace_affine(&mut stored.local, &matrix);
        }
    }
    Ok(SkinRead {
        joints: skin_joints,
        inverse,
    })
}

/// The node of each joint: `joint_<n>` for joint `n`.
fn joint_nodes(document: &gltf::Document, joints: usize) -> Result<Vec<usize>, ImportError> {
    let mut nodes = vec![None; joints];
    for node in document.nodes() {
        let Some(joint) = node
            .name()
            .and_then(|name| name.strip_prefix("joint_"))
            .and_then(|number| number.parse::<usize>().ok())
        else {
            continue;
        };
        match nodes.get_mut(joint) {
            Some(slot @ None) => *slot = Some(node.index()),
            _ => {
                return Err(refused(format!(
                    "node joint_{joint} is none of the sidecar's {joints} joints: a joint added \
                     is refused"
                )));
            }
        }
    }
    nodes
        .into_iter()
        .enumerate()
        .map(|(joint, node)| {
            node.ok_or_else(|| {
                refused(format!(
                    "the document has no node joint_{joint}: a joint removed is refused"
                ))
            })
        })
        .collect()
}

/// The model's joint of each of the skin's joints.
fn skin_joints(
    skin: Option<&gltf::Skin<'_>>,
    joint_nodes: &[usize],
) -> Result<Vec<usize>, ImportError> {
    let Some(skin) = skin else {
        return Ok((0..joint_nodes.len()).collect());
    };
    skin.joints()
        .map(|node| {
            joint_nodes
                .iter()
                .position(|joint| *joint == node.index())
                .ok_or_else(|| {
                    refused(format!(
                        "the skin's joint {} is no node joint_<n>",
                        node.name().unwrap_or("without a name")
                    ))
                })
        })
        .collect()
}

/// The skin's inverse bind matrices as the joints' inverse matrices, scaled to the model's box
/// as it is now. A joint keeps its stored matrix where the skin gives the one the export wrote
/// and the box is the one it was written for.
fn inverse_matrices(model: &mut Model, written: &Model, given: &[Option<[f32; 16]>]) {
    let bits = |quantisation: ddon_client::model::vertex::Quantisation| {
        (
            quantisation.offset.map(f32::to_bits),
            quantisation.scale.to_bits(),
        )
    };
    let before = written.quantisation();
    let now = model.quantisation();
    let same_box = bits(before) == bits(now);
    for (stored, given) in model.joints.iter_mut().zip(given) {
        let Some(given) = given else {
            continue;
        };
        let exported = affine(unquantised(&stored.inverse, before));
        let unedited = exported.map(f32::to_bits) == given.map(f32::to_bits);
        if !(unedited && same_box) {
            replace_affine(&mut stored.inverse, &quantised(given, now));
        }
    }
}

/// `stored` with `matrix`'s values but its last row's, where any of them differs.
fn replace_affine(stored: &mut [f32; 16], matrix: &[f32]) {
    let affine = |at: usize| !matches!(at, 3 | 7 | 11 | 15);
    let differs = stored
        .iter()
        .zip(matrix)
        .enumerate()
        .any(|(at, (stored, given))| affine(at) && stored.to_bits() != given.to_bits());
    if differs {
        for (at, (stored, given)) in stored.iter_mut().zip(matrix).enumerate() {
            if affine(at) {
                *stored = *given;
            }
        }
    }
}

/// The number in a mesh's `extras` under `key`.
fn extra(extras: &gltf::json::Extras, key: &str) -> Option<u64> {
    let extras = extras.as_ref()?;
    let value: serde_json::Value = serde_json::from_str(extras.get()).ok()?;
    value.get(key)?.as_u64()
}

/// Each sidecar primitive's mesh, `None` for one the document left out.
pub(super) fn primitive_meshes<'d>(
    document: &'d gltf::Document,
    sidecar: &Sidecar,
) -> Result<Vec<Option<gltf::Mesh<'d>>>, ImportError> {
    let count = sidecar.primitives.len();
    let mut meshes: Vec<Option<gltf::Mesh<'d>>> = vec![None; count];
    for node in document.nodes() {
        let Some(mesh) = node.mesh() else {
            continue;
        };
        let named = node
            .name()
            .and_then(|name| name.strip_prefix("primitive_"))
            .and_then(|number| number.parse::<usize>().ok());
        let index = named
            .or_else(|| extra(mesh.extras(), "primitive").and_then(|n| usize::try_from(n).ok()))
            .ok_or_else(|| {
                refused(format!(
                    "node {} holds a mesh but names no primitive of the sidecar",
                    node.name().unwrap_or("without a name")
                ))
            })?;
        let Some(slot) = meshes.get_mut(index) else {
            return Err(refused(format!(
                "the sidecar is another model's: the document names primitive {index}, past \
                 its {count}"
            )));
        };
        if slot.is_some() {
            return Err(refused(format!("two meshes are primitive {index}")));
        }
        let stored = sidecar.model.primitives[index].inputlayout;
        if extra(mesh.extras(), "inputlayout").is_some_and(|given| given != u64::from(stored)) {
            return Err(refused(format!(
                "the sidecar is another model's: primitive {index}'s input layout is not the \
                 one its mesh names"
            )));
        }
        *slot = Some(mesh);
    }
    // A primitive the normal view does not draw has its mesh with no node.
    for (index, (slot, map)) in meshes.iter_mut().zip(&sidecar.primitives).enumerate() {
        if slot.is_none() && map.hidden.is_some() {
            let named = u64::try_from(index).ok();
            *slot = document
                .meshes()
                .find(|mesh| extra(mesh.extras(), "primitive") == named);
        }
    }
    Ok(meshes)
}

/// A mesh's one primitive as tables, indices and material.
fn read_mesh<'s>(
    index: usize,
    mesh: &gltf::Mesh<'_>,
    primitive: &Primitive,
    model: &Model,
    skin_joints: &[usize],
    data: impl Clone + Fn(gltf::Buffer<'_>) -> Option<&'s [u8]>,
) -> Result<Read, ImportError> {
    let mut primitives = mesh.primitives();
    let (Some(gltf_primitive), None) = (primitives.next(), primitives.next()) else {
        return Err(refused(format!(
            "the mesh of primitive {index} has {} primitives: a primitive's has one",
            mesh.primitives().len()
        )));
    };
    if Some(gltf_primitive.mode()) != mode(primitive.topology) {
        return Err(refused(format!(
            "primitive {index}'s mode is {:?}, not its topology {}",
            gltf_primitive.mode(),
            primitive.topology
        )));
    }
    let tables = tables(&gltf_primitive, skin_joints, data.clone())
        .map_err(|why| refused(format!("primitive {index}: {why}")))?;
    let count = tables
        .get("POSITION")
        .map_or(0, |table| table.values.len() / table.width.max(1));
    if count > MAX_VERTICES {
        return Err(refused(format!(
            "primitive {index} has {count} vertices, past the {MAX_VERTICES} a u16 index names"
        )));
    }
    let reader = gltf_primitive.reader(data);
    let indices: Vec<u32> = match reader.read_indices() {
        Some(indices) => indices.into_u32().collect(),
        None => (0..u32::try_from(count).unwrap_or(0)).collect(),
    };
    if let Some(index_value) = indices
        .iter()
        .find(|value| usize::try_from(**value).unwrap_or(usize::MAX) >= count)
    {
        return Err(refused(format!(
            "primitive {index}'s index {index_value} names none of its {count} vertices"
        )));
    }
    let material = match gltf_primitive.material().name() {
        None => None,
        Some(name) => Some(
            model
                .materials
                .iter()
                .position(|material| material.0.as_bytes() == name.as_bytes())
                .and_then(|position| u16::try_from(position).ok())
                .ok_or_else(|| {
                    refused(format!(
                        "primitive {index}'s material {name} is none of the model's"
                    ))
                })?,
        ),
    };
    Ok(Read {
        tables,
        indices,
        count,
        material,
    })
}

/// A primitive's attributes as tables, its joints as the model's joints.
fn tables<'s>(
    primitive: &gltf::Primitive<'_>,
    skin_joints: &[usize],
    data: impl Clone + Fn(gltf::Buffer<'_>) -> Option<&'s [u8]>,
) -> Result<Tables, String> {
    let reader = primitive.reader(data.clone());
    let flat = |width: usize, values: Vec<f32>| Table { width, values };
    let mut tables = Tables::new();
    for (semantic, accessor) in primitive.attributes() {
        let (name, table) = match &semantic {
            Semantic::Positions => (
                "POSITION".to_owned(),
                flat(
                    3,
                    reader
                        .read_positions()
                        .into_iter()
                        .flatten()
                        .flatten()
                        .collect(),
                ),
            ),
            Semantic::Normals => (
                "NORMAL".to_owned(),
                flat(
                    3,
                    reader
                        .read_normals()
                        .into_iter()
                        .flatten()
                        .flatten()
                        .collect(),
                ),
            ),
            Semantic::Tangents => (
                "TANGENT".to_owned(),
                flat(
                    4,
                    reader
                        .read_tangents()
                        .into_iter()
                        .flatten()
                        .flatten()
                        .collect(),
                ),
            ),
            Semantic::TexCoords(set) => (
                format!("TEXCOORD_{set}"),
                flat(
                    2,
                    reader
                        .read_tex_coords(*set)
                        .map_or_default(|values| values.into_f32().flatten().collect()),
                ),
            ),
            Semantic::Colors(set) => (
                format!("COLOR_{set}"),
                flat(
                    4,
                    reader
                        .read_colors(*set)
                        .map_or_default(|values| values.into_rgba_f32().flatten().collect()),
                ),
            ),
            Semantic::Joints(set) => (
                format!("JOINTS_{set}"),
                joints_table(reader.read_joints(*set), *set, skin_joints)?,
            ),
            Semantic::Weights(set) => (
                format!("WEIGHTS_{set}"),
                flat(
                    4,
                    reader
                        .read_weights(*set)
                        .map_or_default(|values| values.into_f32().flatten().collect()),
                ),
            ),
            Semantic::Extras(name) => (format!("_{name}"), custom(&accessor, data.clone())?),
        };
        tables.insert(name, table);
    }
    Ok(tables)
}

/// `JOINTS_n`, each joint the model's joint the skin's names.
fn joints_table(
    joints: Option<gltf::mesh::util::ReadJoints<'_>>,
    set: u32,
    skin_joints: &[usize],
) -> Result<Table, String> {
    let mut values = Vec::new();
    for joint in joints
        .into_iter()
        .flat_map(gltf::mesh::util::ReadJoints::into_u16)
        .flatten()
    {
        let joint = skin_joints
            .get(usize::from(joint))
            .ok_or_else(|| format!("JOINTS_{set} names joint {joint}, past the skin's"))?;
        values.push(f32::from(u16::try_from(*joint).unwrap_or(u16::MAX)));
    }
    Ok(Table { width: 4, values })
}

/// A float attribute of no glTF semantic.
fn custom<'s>(
    accessor: &gltf::Accessor<'_>,
    data: impl Clone + Fn(gltf::Buffer<'_>) -> Option<&'s [u8]>,
) -> Result<Table, String> {
    use gltf::accessor::Iter;
    if accessor.data_type() != DataType::F32 {
        return Err(format!(
            "attribute {} is not of floats",
            accessor.name().unwrap_or("of no name")
        ));
    }
    let missing = || "an attribute's buffer is missing".to_owned();
    let (width, values): (usize, Vec<f32>) = match accessor.dimensions() {
        Dimensions::Scalar => (
            1,
            Iter::<f32>::new(accessor.clone(), data)
                .ok_or_else(missing)?
                .collect(),
        ),
        Dimensions::Vec2 => (
            2,
            Iter::<[f32; 2]>::new(accessor.clone(), data)
                .ok_or_else(missing)?
                .flatten()
                .collect(),
        ),
        Dimensions::Vec3 => (
            3,
            Iter::<[f32; 3]>::new(accessor.clone(), data)
                .ok_or_else(missing)?
                .flatten()
                .collect(),
        ),
        Dimensions::Vec4 => (
            4,
            Iter::<[f32; 4]>::new(accessor.clone(), data)
                .ok_or_else(missing)?
                .flatten()
                .collect(),
        ),
        other => return Err(format!("an attribute of {other:?} values has no element")),
    };
    Ok(Table { width, values })
}

/// The box and sphere grown to hold every position, where the positions pass where the
/// exported ones reached.
fn grow_bounds(
    model: &mut Model,
    read: &[Option<Read>],
    before: Option<&Extent>,
    notes: &mut Vec<String>,
) {
    let positions = read
        .iter()
        .flatten()
        .filter_map(|read| read.tables.get("POSITION"))
        .flat_map(|table| table.values.as_chunks::<3>().0);
    let Some(now) = Extent::of(positions, centre(model)) else {
        return;
    };
    let passes = |axis: usize| {
        before.is_none_or(|before| {
            now.min[axis] < before.min[axis] || now.max[axis] > before.max[axis]
        })
    };
    let mut grown_box = false;
    for axis in (0..3).filter(|axis| passes(*axis)) {
        if now.min[axis] < model.bounding_box[axis] {
            model.bounding_box[axis] = now.min[axis];
            grown_box = true;
        }
        if now.max[axis] > model.bounding_box[axis + 4] {
            model.bounding_box[axis + 4] = now.max[axis];
            grown_box = true;
        }
    }
    let farther = before.is_none_or(|before| now.farthest > before.farthest);
    if farther && now.farthest > model.bounding_sphere[3] {
        model.bounding_sphere[3] = now.farthest;
        notes.push("the bounding sphere grows to hold every position".to_owned());
    }
    if grown_box {
        notes.push("the bounding box grows to hold every position".to_owned());
    }
}

/// A primitive's vertex bytes: its attributes', a vertex's kept bytes where they still give
/// its values, the weighted joints where the stored ones disagree with them.
fn vertex_bytes(
    source: &ImportSource<'_>,
    model: &Model,
    index: usize,
    read: &Read,
) -> Result<Vec<u8>, String> {
    let map: &PrimitiveMap = &source.sidecar.primitives[index];
    let primitive = &model.primitives[index];
    let layout = primitive
        .input_layout(source.effect)
        .map_err(|error| error.to_string())?;
    let target = Target {
        layout,
        client: source.sidecar.layout,
        elements: &map.elements,
        model,
        count: read.count,
    };
    let mut restored = read.tables.clone();
    invert::restore(&mut restored, &map.replaced);
    let mut bytes = invert::encode(&target, &restored, Skin::Stored)?;
    let stride = usize::from(layout.stride);
    let vertex = |vertex: usize| vertex * stride..(vertex + 1) * stride;
    let kept: Vec<_> = map
        .kept
        .iter()
        .filter(|kept| kept.vertex < read.count && kept.bytes.len() == stride)
        .collect();
    if !kept.is_empty() {
        let mut candidate = bytes.clone();
        for kept in &kept {
            candidate[vertex(kept.vertex)].copy_from_slice(&kept.bytes);
        }
        if let Ok(exported) = invert::exported(&target, &candidate) {
            for kept in &kept {
                if agrees(&exported, &read.tables, kept.vertex) {
                    bytes[vertex(kept.vertex)].copy_from_slice(&kept.bytes);
                }
            }
        }
    }
    if read.tables.contains_key("_JOINT") && read.tables.contains_key("JOINTS_0") {
        let exported = invert::exported(&target, &bytes)?;
        let disagree: Vec<usize> = (0..read.count)
            .filter(|vertex| !skin_agrees(&exported, &read.tables, *vertex))
            .collect();
        if !disagree.is_empty() {
            // A document of one joint set cannot hold a vertex's fifth joint: its writer left
            // the joints past four out, which is no edit of the weights.
            if !read.tables.contains_key("JOINTS_1")
                && let Some((at, stored)) = disagree
                    .iter()
                    .map(|at| (at, influences(&exported, *at).len()))
                    .find(|(_, stored)| *stored > SET_JOINTS)
            {
                return Err(format!(
                    "vertex {at} weights {stored} joints as stored and the document has no \
                     JOINTS_1 attribute: Blender's glTF export writes every joint with \
                     export_all_influences (Include All Bone Influences); to weight four \
                     joints a vertex on purpose, remove the mesh's _JOINT attributes"
                ));
            }
            let weighted = invert::encode(&target, &restored, Skin::Weighted)?;
            for at in disagree {
                bytes[vertex(at)].copy_from_slice(&weighted[vertex(at)]);
            }
        }
    }
    Ok(bytes)
}

/// Vertex `vertex`'s values of attribute `name`, zeros where the table has none.
fn values_of(tables: &Tables, name: &str, vertex: usize, width: usize) -> Vec<f32> {
    tables
        .get(name)
        .and_then(|table| table.vertex(vertex))
        .map_or_else(|| vec![0.0; width], <[f32]>::to_vec)
}

/// Whether every attribute of vertex `vertex` holds the same values in both.
fn agrees(exported: &Tables, read: &Tables, vertex: usize) -> bool {
    exported.keys().chain(read.keys()).all(|name| {
        let width = exported
            .get(name)
            .or_else(|| read.get(name))
            .map_or(0, |table| table.width);
        invert::same(
            &values_of(exported, name, vertex, width),
            &values_of(read, name, vertex, width),
        )
    })
}

/// A vertex's weighted joints, joint by joint.
fn influences(tables: &Tables, vertex: usize) -> BTreeMap<u32, f32> {
    let mut influences = BTreeMap::new();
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
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a joint index read from a u16"
                )]
                let joint = *joint as u32;
                *influences.entry(joint).or_insert(0.0) += *weight;
            }
        }
    }
    influences
}

/// Whether vertex `vertex` weights the same joints within [`WEIGHT_TOLERANCE`] in both.
fn skin_agrees(exported: &Tables, read: &Tables, vertex: usize) -> bool {
    let exported = influences(exported, vertex);
    let read = influences(read, vertex);
    exported.len() == read.len()
        && exported
            .iter()
            .zip(&read)
            .all(|((a, wa), (b, wb))| a == b && (wa - wb).abs() <= WEIGHT_TOLERANCE)
}
