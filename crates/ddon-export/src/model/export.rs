//! A model as a glTF document: one mesh per primitive, each with a node where the normal view
//! draws it, the joints as nodes with one skin, one material per material name, and the
//! textures a material's states name as PNG images beside it.
//!
//! The joints' `local` matrices are the nodes', copied as stored: MT's row-major matrices of
//! row vectors hold the same 16 floats in the same order as glTF's column-major matrices of
//! column vectors. A skinned model's `inverse` matrices take its positions as stored, scaled to
//! its box: `inverse = inv(W) · T(offset) · S(scale)` ([`Quantisation`]), so the skin's inverse
//! bind matrix is the stored one with that scale divided out ([`unquantised`]), and an import
//! multiplies it back ([`quantised`]). A primitive's index less its `vertex_ofs` is the index of
//! one of its own vertices.
//!
//! A primitive the normal view does not draw (a `draw_mode` without `nDraw::MODE_DEFAULT`, a
//! `lod` mask without the first level) keeps its mesh with no node, so that no viewer draws it
//! and the import still finds it by its `extras`; the sidecar holds its bytes as stored, for a
//! document an editor wrote without it.
//!
//! Each material is built as [`super::materials`] builds it.

use super::attributes;
use super::edit_textures::{self, EditMap};
use super::invert::{self, Target};
use super::materials::Applied;
use super::sidecar::{
    Extent, FORMAT, Gap, Hidden, MaterialMap, PrimitiveMap, Quantisation, Sidecar, StoredBytes,
    digest,
};
use super::textures::{self, Images, TextureCache};
use super::{
    Container, ExportError, ExportOptions, Exported, MaterialStatus, Source, ViewerExported,
};
use super::{colors, edit_variants, materials};
use crate::gltf_builder::{Builder, Stored, Use, extras};
use ddon_client::model::vertex::{self};
use ddon_client::model::{Joint, Model, Primitive};
use gltf::json::accessor::{ComponentType, Type};
use gltf::json::material::EmissiveFactor;
use gltf::json::mesh::{Mode, Semantic};
use gltf::json::validation::Checked;
use gltf::json::{Index, Material, Mesh, Node, Scene, Skin};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// `nDraw::MODE_DEFAULT` (`nDraw.h`): the `draw_mode` bit of the normal view's pass.
const MODE_DEFAULT: u16 = 1;
/// The `lod` mask's bit of the first level of detail.
const FIRST_LOD: u8 = 1;

/// Why the normal view does not draw `primitive`, `None` where it does.
pub(super) fn hidden(primitive: &Primitive) -> Option<Hidden> {
    if primitive.draw_mode & MODE_DEFAULT == 0 {
        Some(Hidden::NotInDefaultPass)
    } else if primitive.lod & FIRST_LOD == 0 {
        Some(Hidden::LowerLod)
    } else if !primitive.disp {
        Some(Hidden::NotDisplayed)
    } else {
        None
    }
}

/// `PRIMITIVE_INFO::topology`'s `nDraw::PRIMITIVE_TOPOLOGY` as a glTF mode.
pub(super) fn mode(topology: u8) -> Option<Mode> {
    match topology {
        0 => Some(Mode::Points),
        1 => Some(Mode::Lines),
        2 => Some(Mode::LineStrip),
        3 => Some(Mode::Triangles),
        4 => Some(Mode::TriangleStrip),
        _ => None,
    }
}

/// A primitive's fields glTF has no place for, as its mesh's `extras`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the one-bit fields of PRIMITIVE_INFO"
)]
#[derive(Serialize)]
struct PrimitiveExtras<'a> {
    primitive: usize,
    inputlayout: u32,
    input_layout: Option<&'a str>,
    lod: u8,
    parts_no: u16,
    material_no: u16,
    draw_mode: u16,
    alphapri: u8,
    disp: bool,
    shape: bool,
    sort: bool,
    bridge: bool,
    binormal_flip: bool,
    weight_num: u8,
    envelope: u8,
    connect_id: u16,
}

/// A joint's fields glTF has no place for, as its node's `extras`.
#[derive(Serialize)]
struct JointExtras {
    no: u8,
    parent: u8,
    symmetry: u8,
    radius: f32,
    length: f32,
    offset: [f32; 3],
}

/// The document's `extras`: its sidecar's name, the digest of the sidecar's model, and what a
/// character edit gave the model beside its colours.
#[derive(Serialize)]
struct RootExtras<'a> {
    model: String,
    sidecar: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    edit: Option<&'a EditMap>,
}

pub(super) fn export(
    source: &Source<'_>,
    applied: &Applied<'_, '_>,
    container: Container,
    name: &str,
) -> Result<Exported, ExportError> {
    let options = ExportOptions {
        colors: applied.colors,
        edit: applied.edit,
        set: applied.set,
        status: MaterialStatus::MaterialOwn,
    };
    export_with_options(source, &options, container, name)
}

pub(super) fn export_with_options(
    source: &Source<'_>,
    options: &ExportOptions<'_, '_>,
    container: Container,
    name: &str,
) -> Result<Exported, ExportError> {
    export_with_options_and_cache(source, options, container, name, None)
}

pub(super) fn export_with_options_and_cache(
    source: &Source<'_>,
    options: &ExportOptions<'_, '_>,
    container: Container,
    name: &str,
    cache: Option<TextureCache>,
) -> Result<Exported, ExportError> {
    let (written, images, named, sidecar) = build_export(
        source,
        options,
        container,
        name,
        Images::new_cached(name, cache),
    )?;
    Ok(Exported {
        document: written.document,
        buffer: written.buffer,
        images: images.into_files(&named),
        sidecar,
    })
}

pub(super) fn export_shared_with_options_and_cache(
    source: &Source<'_>,
    options: &ExportOptions<'_, '_>,
    container: Container,
    name: &str,
    cache: Option<TextureCache>,
) -> Result<super::SharedExported, ExportError> {
    let (written, images, named, sidecar) = build_export(
        source,
        options,
        container,
        name,
        Images::new_cached(name, cache),
    )?;
    Ok(super::SharedExported {
        document: written.document,
        buffer: written.buffer,
        images: images.into_shared_files(&named),
        sidecar,
    })
}

pub(super) fn export_viewer(
    source: &Source<'_>,
    applied: &Applied<'_, '_>,
    container: Container,
    name: &str,
    max_texture_side: Option<u32>,
) -> Result<ViewerExported, ExportError> {
    let options = ExportOptions {
        colors: applied.colors,
        edit: applied.edit,
        set: applied.set,
        status: MaterialStatus::MaterialOwn,
    };
    let (written, images, named, sidecar) = build_export(
        source,
        &options,
        container,
        name,
        Images::new_gpu(name, max_texture_side),
    )?;
    let viewer = images.into_viewer(&named);
    Ok(ViewerExported {
        document: written.document,
        buffer: written.buffer,
        textures: viewer.textures,
        images: viewer.files,
        sidecar,
    })
}

fn build_export(
    source: &Source<'_>,
    applied: &ExportOptions<'_, '_>,
    container: Container,
    name: &str,
    mut images: Images,
) -> Result<
    (
        crate::gltf_builder::Written,
        Images,
        BTreeSet<String>,
        Sidecar,
    ),
    ExportError,
> {
    let model = source.model;
    let mut builder = Builder::new();
    let joint_nodes = joints(&mut builder, &model.joints);
    let skin = (!model.joints.is_empty()).then(|| skin(&mut builder, model));
    let mut materials: Vec<MaterialMap> = model
        .materials
        .iter()
        .map(|material| textures::material(source, material.0.as_bytes(), &mut images))
        .collect();
    let built =
        materials::build_with_options(&mut builder, &mut images, source, applied, &mut materials);
    let mut scene_nodes: Vec<Index<Node>> = joint_nodes
        .iter()
        .zip(&model.joints)
        .filter(|(_, joint)| usize::from(joint.parent) >= model.joints.len())
        .map(|(node, _)| *node)
        .collect();
    let mut primitives = Vec::new();
    let mut positions = Vec::new();
    for (index, primitive) in model.primitives.iter().enumerate() {
        let mut map = PrimitiveMap {
            mesh: None,
            node: None,
            input_layout: layout_name(source, primitive),
            elements: Vec::new(),
            index_offset: primitive.vertex_ofs,
            refused: None,
            hidden: hidden(primitive),
            stored: None,
            replaced: BTreeMap::new(),
            kept: Vec::new(),
            extent: None,
        };
        match mesh(&mut builder, source, index, &mut map, &mut positions) {
            Ok((mesh, _)) if map.hidden.is_some() => map.mesh = Some(mesh.value()),
            Ok((mesh, skinned)) => {
                let node = builder.root.push(Node {
                    mesh: Some(mesh),
                    skin: if skinned { skin } else { None },
                    name: Some(format!("primitive_{index}")),
                    ..Node::default()
                });
                map.mesh = Some(mesh.value());
                map.node = Some(node.value());
                scene_nodes.push(node);
            }
            Err(why) => map.refused = Some(why.to_string()),
        }
        primitives.push(map);
    }
    // A scene lists one node at least.
    if !scene_nodes.is_empty() {
        let scene = builder.root.push(Scene {
            extensions: None,
            extras: None,
            name: None,
            nodes: scene_nodes,
        });
        builder.root.scene = Some(scene);
    }
    let color = applied
        .colors
        .map(|colors| colors::variants(&mut builder, colors, built.colors, model.materials.len()));
    let palette_variants = edit_variants::variants(&mut builder, built.rows);
    let mut sidecar = sidecar(source, primitives, materials, &positions);
    sidecar.color = color;
    sidecar.edit = applied.edit.map(|edit| EditMap {
        variants: palette_variants,
        ..edit_textures::map(edit)
    });
    builder.root.extras = extras(&RootExtras {
        sidecar: format!("{name}.ddon.json"),
        model: digest(&sidecar.model),
        edit: sidecar.edit.as_ref(),
    });
    let named = named_files(&builder.root, &sidecar.materials);
    let written = builder.write(container, name)?;
    Ok((written, images, named, sidecar))
}

/// The image files the document's images and the sidecar's materials name.
fn named_files(root: &gltf::json::Root, materials: &[MaterialMap]) -> BTreeSet<String> {
    let images = root.images.iter().filter_map(|image| image.uri.clone());
    let textures = materials
        .iter()
        .flat_map(|material| &material.textures)
        .filter_map(|texture| texture.file.clone());
    images.chain(textures).collect()
}

/// `primitive`'s vertices and indices as `model`'s buffers hold them, `None` where they lie
/// past a buffer.
fn stored_bytes(model: &Model, primitive: &Primitive) -> Option<StoredBytes> {
    Some(StoredBytes {
        vertices: model.vertices.get(primitive.vertex_range().ok()?)?.to_vec(),
        indices: model.indices.get(index_range(primitive))?.to_vec(),
    })
}

/// The sidecar of `source`'s model, its primitives and materials mapped, each exported
/// primitive the normal view does not draw with its bytes as stored.
fn sidecar(
    source: &Source<'_>,
    mut primitives: Vec<PrimitiveMap>,
    materials: Vec<MaterialMap>,
    positions: &[[f32; 3]],
) -> Sidecar {
    let model = source.model;
    let quantisation = model.quantisation();
    for (map, primitive) in primitives.iter_mut().zip(&model.primitives) {
        if map.hidden.is_some() && map.refused.is_none() {
            map.stored = stored_bytes(model, primitive);
        }
    }
    Sidecar {
        format: FORMAT.to_owned(),
        layout: source.layout,
        model: Model {
            vertices: Vec::new(),
            indices: Vec::new(),
            ..model.clone()
        },
        positions: Extent::of(positions.iter(), centre(model)),
        quantisation: Quantisation {
            offset: quantisation.offset,
            scale: quantisation.scale,
        },
        primitives,
        vertex_gaps: gaps(
            &model.vertices,
            model
                .primitives
                .iter()
                .filter_map(|p| p.vertex_range().ok()),
        ),
        index_gaps: gaps(&model.indices, model.primitives.iter().map(index_range)),
        materials,
        color: None,
        edit: None,
        dependencies: None,
    }
}

/// The name of the input layout `primitive`'s handle names.
fn layout_name(source: &Source<'_>, primitive: &Primitive) -> Option<String> {
    let index = usize::try_from(primitive.inputlayout & ddon_client::model::vertex::HANDLE_INDEX);
    let object = source.effect.objects.get(index.ok()?)?.as_ref()?;
    let name = object.name.as_ref()?;
    Some(String::from_utf8_lossy(name.as_bytes()).into_owned())
}

/// The centre of the model's sphere.
pub(super) fn centre(model: &Model) -> [f32; 3] {
    let [x, y, z, _] = model.bounding_sphere;
    [x, y, z]
}

/// `matrix` with its last row exactly 0, 0, 0, 1, as glTF's joint and inverse bind matrices
/// hold it.
pub(super) fn affine(mut matrix: [f32; 16]) -> [f32; 16] {
    for (at, value) in [(3, 0.0), (7, 0.0), (11, 0.0), (15, 1.0)] {
        matrix[at] = value;
    }
    matrix
}

/// Whether `quantisation`'s scale is a divisor: a degenerate box's matrices are copied as
/// stored.
fn scales(quantisation: vertex::Quantisation) -> bool {
    quantisation.scale.is_normal()
}

/// A stored inverse matrix (glTF's column-major order) with the position scale divided out:
/// `inverse · S(1 / scale) · T(-offset)`, which takes a position in the model's space.
pub(super) fn unquantised(inverse: &[f32; 16], quantisation: vertex::Quantisation) -> [f32; 16] {
    if !scales(quantisation) {
        return *inverse;
    }
    let scale = f64::from(quantisation.scale);
    let mut matrix = inverse.map(f64::from);
    for column in 0..3 {
        for row in 0..4 {
            matrix[column * 4 + row] /= scale;
        }
    }
    for row in 0..4 {
        let shift: f64 = (0..3)
            .map(|column| matrix[column * 4 + row] * f64::from(quantisation.offset[column]))
            .sum();
        matrix[12 + row] -= shift;
    }
    narrow(&matrix)
}

/// [`unquantised`]'s inverse: a skin's inverse bind matrix as the model stores it for
/// `quantisation`, `matrix · T(offset) · S(scale)`.
pub(super) fn quantised(matrix: &[f32; 16], quantisation: vertex::Quantisation) -> [f32; 16] {
    if !scales(quantisation) {
        return *matrix;
    }
    let scale = f64::from(quantisation.scale);
    let mut stored = matrix.map(f64::from);
    for row in 0..4 {
        let shift: f64 = (0..3)
            .map(|column| stored[column * 4 + row] * f64::from(quantisation.offset[column]))
            .sum();
        stored[12 + row] += shift;
    }
    for column in 0..3 {
        for row in 0..4 {
            stored[column * 4 + row] *= scale;
        }
    }
    narrow(&stored)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a matrix computed in f64 and stored in f32, rounded to the nearest"
)]
fn narrow(matrix: &[f64; 16]) -> [f32; 16] {
    matrix.map(|value| value as f32)
}

/// The joints as nodes, each with its local matrix and its children.
fn joints(builder: &mut Builder, joints: &[Joint]) -> Vec<Index<Node>> {
    let first = builder.root.nodes.len();
    let nodes: Vec<Index<Node>> = joints
        .iter()
        .enumerate()
        .map(|(index, joint)| {
            builder.root.push(Node {
                matrix: Some(affine(joint.local)),
                name: Some(format!("joint_{index}")),
                extras: extras(&JointExtras {
                    no: joint.no,
                    parent: joint.parent,
                    symmetry: joint.symmetry,
                    radius: joint.radius,
                    length: joint.length,
                    offset: joint.offset,
                }),
                ..Node::default()
            })
        })
        .collect();
    for (index, joint) in joints.iter().enumerate() {
        let parent = usize::from(joint.parent);
        if parent < joints.len() && parent != index {
            let child = nodes[index];
            let children = builder.root.nodes[first + parent]
                .children
                .get_or_insert_with(Vec::new);
            children.push(child);
        }
    }
    nodes
}

/// The skin of every joint, with their inverse bind matrices.
fn skin(builder: &mut Builder, model: &Model) -> Index<Skin> {
    let joints = &model.joints;
    let quantisation = model.quantisation();
    let bytes = joints
        .iter()
        .flat_map(|joint| affine(unquantised(&joint.inverse, quantisation)))
        .flat_map(f32::to_le_bytes)
        .collect();
    let matrices = builder.accessor(
        &Stored {
            bytes,
            count: joints.len(),
            component: ComponentType::F32,
            kind: Type::Mat4,
            normalised: false,
            bounds: None,
        },
        Use::Data,
    );
    let first = builder.root.nodes.len() - joints.len();
    builder.root.push(Skin {
        extensions: None,
        extras: None,
        inverse_bind_matrices: Some(matrices),
        joints: (first..first + joints.len())
            .map(|node| Index::new(u32::try_from(node).unwrap_or(u32::MAX)))
            .collect(),
        name: None,
        skeleton: None,
    })
}

/// `mine` added to the model's `positions`; where `mine` reach about `centre`.
fn gathered(positions: &mut Vec<[f32; 3]>, mine: &[[f32; 3]], centre: [f32; 3]) -> Option<Extent> {
    positions.extend(mine);
    Extent::of(mine.iter(), centre)
}

/// Primitive `index`'s mesh, and whether its vertices are skinned.
fn mesh(
    builder: &mut Builder,
    source: &Source<'_>,
    index: usize,
    map: &mut PrimitiveMap,
    positions: &mut Vec<[f32; 3]>,
) -> Result<(Index<Mesh>, bool), ExportError> {
    let model = source.model;
    let primitive = &model.primitives[index];
    let mode = mode(primitive.topology).ok_or(ExportError::UnsupportedTopology {
        topology: primitive.topology,
    })?;
    let vertices = model.vertices(index, source.effect, source.layout)?;
    let mapped = attributes::attributes(&vertices, model)?;
    let layout = primitive.input_layout(source.effect)?;
    let target = Target {
        layout,
        client: source.layout,
        elements: &mapped.elements,
        model,
        count: vertices.count,
    };
    let range = primitive.vertex_range()?;
    let stored = model
        .vertices
        .get(range)
        .ok_or(ExportError::VerticesOutOfBounds)?;
    for attribute in &mapped.attributes {
        if let (Semantic::Positions, attributes::Values::F32 { values, .. }) =
            (&attribute.semantic, &attribute.values)
        {
            map.extent = gathered(positions, values.as_chunks::<3>().0, centre(model));
        }
    }
    map.kept = invert::kept(&target, &mapped.attributes, &mapped.replaced, stored);
    map.elements = mapped.elements;
    map.replaced = mapped.replaced;
    let indices = local_indices(model, primitive)?;
    let mut attributes = BTreeMap::new();
    let mut skinned = false;
    for attribute in &mapped.attributes {
        skinned |= matches!(attribute.semantic, Semantic::Joints(_));
        let accessor = builder.attribute(attribute, vertices.count);
        attributes.insert(Checked::Valid(attribute.semantic.clone()), accessor);
    }
    let indices = index_accessor(builder, &indices);
    let material = usize::from(primitive.material_no);
    let mut material =
        (material < model.materials.len()).then(|| Index::new(u32::from(primitive.material_no)));
    if !attributes.contains_key(&Checked::Valid(Semantic::TexCoords(0))) {
        material = material.map(|material| untextured(builder, material, model.materials.len()));
    }
    let mesh = builder.root.push(Mesh {
        extensions: None,
        extras: primitive_extras(index, primitive, map),
        name: model
            .materials
            .get(material.map_or(usize::MAX, |material| material.value()))
            .map(|name| String::from_utf8_lossy(name.0.as_bytes()).into_owned()),
        primitives: vec![gltf::json::mesh::Primitive {
            attributes,
            extensions: None,
            extras: None,
            indices,
            material,
            mode: Checked::Valid(mode),
            targets: None,
        }],
        weights: None,
    });
    Ok((mesh, skinned))
}

fn primitive_extras(
    index: usize,
    primitive: &Primitive,
    map: &PrimitiveMap,
) -> Option<Box<gltf::json::extras::RawValue>> {
    extras(&PrimitiveExtras {
        primitive: index,
        inputlayout: primitive.inputlayout,
        input_layout: map.input_layout.as_deref(),
        lod: primitive.lod,
        parts_no: primitive.parts_no,
        material_no: primitive.material_no,
        draw_mode: primitive.draw_mode,
        alphapri: primitive.alphapri,
        disp: primitive.disp,
        shape: primitive.shape,
        sort: primitive.sort,
        bridge: primitive.bridge,
        binormal_flip: primitive.binormal_flip,
        weight_num: primitive.weight_num,
        envelope: primitive.envelope,
        connect_id: primitive.connect_id,
    })
}

/// An accessor over a primitive's indices, as shorts where every one lies below the
/// restart value; none for no indices.
fn index_accessor(builder: &mut Builder, indices: &[u32]) -> Option<Index<gltf::json::Accessor>> {
    let wide = indices.iter().any(|index| *index >= u32::from(u16::MAX));
    let bytes: Vec<u8> = if wide {
        indices
            .iter()
            .flat_map(|index| index.to_le_bytes())
            .collect()
    } else {
        indices
            .iter()
            .flat_map(|index| u16::try_from(*index).unwrap_or(u16::MAX).to_le_bytes())
            .collect()
    };
    (!indices.is_empty()).then(|| {
        builder.accessor(
            &Stored {
                bytes,
                count: indices.len(),
                component: if wide {
                    ComponentType::U32
                } else {
                    ComponentType::U16
                },
                kind: Type::Scalar,
                normalised: false,
                bounds: None,
            },
            Use::Indices,
        )
    })
}

/// For a primitive without texture coordinates, `material` without its textures, which need
/// them: the material itself where it has none, else its copy after the model's `materials`,
/// made once.
fn untextured(
    builder: &mut Builder,
    material: Index<Material>,
    materials: usize,
) -> Index<Material> {
    let textured = |material: &Material| {
        material.pbr_metallic_roughness.base_color_texture.is_some()
            || material.normal_texture.is_some()
            || material.emissive_texture.is_some()
    };
    let Some(original) = builder.root.materials.get(material.value()) else {
        return material;
    };
    if !textured(original) {
        return material;
    }
    let copy = builder
        .root
        .materials
        .iter()
        .enumerate()
        .skip(materials)
        .find(|(_, other)| other.name == original.name && !textured(other));
    if let Some((index, _)) = copy {
        return Index::new(u32::try_from(index).unwrap_or(u32::MAX));
    }
    let mut copy = original.clone();
    copy.pbr_metallic_roughness.base_color_texture = None;
    copy.normal_texture = None;
    copy.emissive_texture = None;
    copy.emissive_factor = EmissiveFactor([0.0; 3]);
    builder.root.push(copy)
}

/// Where `primitive`'s indices lie in the index buffer, in bytes.
fn index_range(primitive: &Primitive) -> Range<usize> {
    let start = usize::try_from(primitive.index_ofs).unwrap_or(usize::MAX / 4) * 2;
    let count = usize::try_from(primitive.index_num).unwrap_or(0) * 2;
    start..start.saturating_add(count)
}

/// `primitive`'s indices as indices of its own vertices.
fn local_indices(model: &Model, primitive: &Primitive) -> Result<Vec<u32>, ExportError> {
    let bytes = model
        .indices
        .get(index_range(primitive))
        .ok_or(ExportError::IndicesOutOfBounds)?;
    let offset = i64::from(primitive.vertex_ofs);
    let count = i64::from(primitive.vertex_num);
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let stored = i64::from(u16::from_le_bytes(*pair));
            let local = stored - offset;
            if (0..count).contains(&local) {
                u32::try_from(local).map_err(|_| ExportError::IndexOverflow)
            } else {
                Err(ExportError::IndexOutOfRange { stored, count })
            }
        })
        .collect()
}

/// The runs of `buffer`'s bytes no range of `covered` holds.
fn gaps(buffer: &[u8], covered: impl Iterator<Item = Range<usize>>) -> Vec<Gap> {
    let mut held = vec![false; buffer.len()];
    for range in covered {
        let end = range.end.min(buffer.len());
        if let Some(bytes) = held.get_mut(range.start.min(end)..end) {
            bytes.fill(true);
        }
    }
    let mut gaps = Vec::new();
    let mut at = 0;
    while at < buffer.len() {
        if held[at] {
            at += 1;
            continue;
        }
        let start = at;
        while at < buffer.len() && !held[at] {
            at += 1;
        }
        gaps.push(Gap {
            offset: start,
            bytes: buffer[start..at].to_vec(),
        });
    }
    gaps
}
