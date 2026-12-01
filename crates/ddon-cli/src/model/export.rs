//! A model as a glTF document: one node and mesh per primitive, the joints as nodes with one
//! skin, one material per material name, and the textures a material's states name as PNG
//! images beside it.
//!
//! The joints' `local` matrices are the nodes' and their `inverse` matrices the skin's inverse
//! bind matrices, both copied as stored: MT's row-major matrices of row vectors hold the same 16
//! floats in the same order as glTF's column-major matrices of column vectors. A primitive's
//! index less its `vertex_ofs` is the index of one of its own vertices.

use super::attributes;
use super::document::{Builder, Stored, Use, extras};
use super::invert::{self, Target};
use super::sidecar::{
    Extent, FORMAT, Gap, MaterialMap, PrimitiveMap, Quantisation, Sidecar, TextureMap, digest,
};
use super::textures::{self, Images};
use super::{Container, ExportError, Exported, Source};
use ddon_schema::model::{Joint, Model, Primitive};
use gltf::json::accessor::{ComponentType, Type};
use gltf::json::mesh::{Mode, Semantic};
use gltf::json::validation::Checked;
use gltf::json::{Index, Material, Mesh, Node, Scene, Skin};
use serde::Serialize;
use std::collections::BTreeMap;
use std::ops::Range;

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

/// A material's fields glTF has no place for, as its `extras`.
#[derive(Serialize)]
struct MaterialExtras<'a> {
    material: Option<usize>,
    dti: Option<u32>,
    textures: &'a [TextureMap],
}

pub(super) fn export(
    source: &Source<'_>,
    container: Container,
    name: &str,
) -> Result<Exported, ExportError> {
    let model = source.model;
    let mut builder = Builder::new();
    let joint_nodes = joints(&mut builder, &model.joints);
    let skin = (!model.joints.is_empty()).then(|| skin(&mut builder, &model.joints));
    let mut images = Images::new(name);
    let materials: Vec<MaterialMap> = model
        .materials
        .iter()
        .map(|material| textures::material(source, material.0.as_bytes(), &mut images))
        .collect();
    for material in &materials {
        let gltf_material = gltf_material(&mut builder, material, &mut images);
        builder.root.push(gltf_material);
    }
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
            replaced: BTreeMap::new(),
            kept: Vec::new(),
        };
        match mesh(&mut builder, source, index, &mut map, &mut positions) {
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
            Err(why) => map.refused = Some(why),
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
    let sidecar = sidecar(source, primitives, materials, &positions);
    builder.root.extras = extras(&serde_json::json!({
        "sidecar": format!("{name}.ddon.json"),
        "model": digest(&sidecar.model),
    }));
    let uri = match container {
        Container::Gltf => Some(format!("{name}.bin")),
        Container::Glb => None,
    };
    let (root, bin) = builder.finish(uri);
    let document = match container {
        Container::Gltf => root.to_vec_pretty().map_err(document_error)?,
        Container::Glb => glb(&root, &bin)?,
    };
    let buffer = (container == Container::Gltf && !bin.is_empty()).then_some(bin);
    Ok(Exported {
        document,
        buffer,
        images: images.into_files(),
        sidecar,
    })
}

/// The sidecar of `source`'s model, its primitives and materials mapped.
fn sidecar(
    source: &Source<'_>,
    primitives: Vec<PrimitiveMap>,
    materials: Vec<MaterialMap>,
    positions: &[[f32; 3]],
) -> Sidecar {
    let model = source.model;
    let quantisation = model.quantisation();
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
    }
}

fn document_error(error: impl std::fmt::Display) -> ExportError {
    ExportError(format!("the glTF document does not write: {error}"))
}

/// A `.glb` file of `root` and its buffer.
fn glb(root: &gltf::json::Root, bin: &[u8]) -> Result<Vec<u8>, ExportError> {
    let mut json = root.to_vec().map_err(document_error)?;
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let length = 12 + 8 + json.len() + if bin.is_empty() { 0 } else { 8 + bin.len() };
    let glb = gltf::binary::Glb {
        header: gltf::binary::Header {
            magic: *b"glTF",
            version: 2,
            length: u32::try_from(length).map_err(document_error)?,
        },
        json: json.into(),
        bin: (!bin.is_empty()).then(|| bin.into()),
    };
    glb.to_vec().map_err(document_error)
}

/// The name of the input layout `primitive`'s handle names.
fn layout_name(source: &Source<'_>, primitive: &Primitive) -> Option<String> {
    let index = usize::try_from(primitive.inputlayout & ddon_schema::model::vertex::HANDLE_INDEX);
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
fn affine(mut matrix: [f32; 16]) -> [f32; 16] {
    for (at, value) in [(3, 0.0), (7, 0.0), (11, 0.0), (15, 1.0)] {
        matrix[at] = value;
    }
    matrix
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
fn skin(builder: &mut Builder, joints: &[Joint]) -> Index<Skin> {
    let bytes = joints
        .iter()
        .flat_map(|joint| affine(joint.inverse))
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

/// Primitive `index`'s mesh, and whether its vertices are skinned.
fn mesh(
    builder: &mut Builder,
    source: &Source<'_>,
    index: usize,
    map: &mut PrimitiveMap,
    positions: &mut Vec<[f32; 3]>,
) -> Result<(Index<Mesh>, bool), String> {
    let model = source.model;
    let primitive = &model.primitives[index];
    let mode = mode(primitive.topology)
        .ok_or_else(|| format!("topology {} has no glTF mode", primitive.topology))?;
    let vertices = model
        .vertices(index, source.effect)
        .map_err(|error| error.to_string())?;
    let mapped = attributes::attributes(&vertices, model)?;
    let layout = primitive
        .input_layout(source.effect)
        .map_err(|error| error.to_string())?;
    let target = Target {
        layout,
        elements: &mapped.elements,
        model,
        count: vertices.count,
    };
    let range = primitive
        .vertex_range()
        .map_err(|error| error.to_string())?;
    let stored = model
        .vertices
        .get(range)
        .ok_or("its vertices lie past the vertex buffer")?;
    for attribute in &mapped.attributes {
        if let (Semantic::Positions, attributes::Values::F32 { values, .. }) =
            (&attribute.semantic, &attribute.values)
        {
            positions.extend(values.as_chunks::<3>().0);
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
    let layout = map.input_layout.as_deref();
    let mesh = builder.root.push(Mesh {
        extensions: None,
        extras: extras(&PrimitiveExtras {
            primitive: index,
            inputlayout: primitive.inputlayout,
            input_layout: layout,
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
            envelope: primitive.envelope,
            connect_id: primitive.connect_id,
        }),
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
    builder.root.push(copy)
}

/// Where `primitive`'s indices lie in the index buffer, in bytes.
fn index_range(primitive: &Primitive) -> Range<usize> {
    let start = usize::try_from(primitive.index_ofs).unwrap_or(usize::MAX / 4) * 2;
    let count = usize::try_from(primitive.index_num).unwrap_or(0) * 2;
    start..start.saturating_add(count)
}

/// `primitive`'s indices as indices of its own vertices.
fn local_indices(model: &Model, primitive: &Primitive) -> Result<Vec<u32>, String> {
    let bytes = model
        .indices
        .get(index_range(primitive))
        .ok_or("its indices lie past the index buffer")?;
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
                u32::try_from(local).map_err(|_| "an index past u32".to_owned())
            } else {
                Err(format!(
                    "index {stored} names no vertex of the primitive's {count}"
                ))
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

/// The glTF material of a material map: its albedo and normal textures, the rest in `extras`.
fn gltf_material(builder: &mut Builder, map: &MaterialMap, images: &mut Images) -> Material {
    let mut material = Material {
        name: Some(map.name.clone()),
        extras: extras(&MaterialExtras {
            material: map.material,
            dti: map.dti,
            textures: &map.textures,
        }),
        ..Material::default()
    };
    for texture in &map.textures {
        let Some(file) = texture.file.as_deref() else {
            continue;
        };
        match texture.slot.as_str() {
            "tAlbedoMap" if material.pbr_metallic_roughness.base_color_texture.is_none() => {
                let index = images.texture(builder, file);
                material.pbr_metallic_roughness.base_color_texture =
                    Some(gltf::json::texture::Info {
                        index,
                        tex_coord: 0,
                        extensions: None,
                        extras: None,
                    });
            }
            "tNormalMap" if material.normal_texture.is_none() => {
                let index = images.texture(builder, file);
                material.normal_texture = Some(gltf::json::material::NormalTexture {
                    index,
                    scale: 1.0,
                    tex_coord: 0,
                    extensions: None,
                    extras: None,
                });
            }
            _ => {}
        }
    }
    material
}
