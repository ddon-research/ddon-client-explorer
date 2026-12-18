//! A glTF document's default scene walked into draws, materials and images.

mod extras;
mod geometry;
mod materials;
mod skin;

use super::{DecodedImage, Draw, Input, Scene, SceneError, SceneNode};
use crate::skinning::{DrawSkin, transform_rigid_vertices};
use geometry::{build_vertices, read_triangles, texture_coordinate};
use glam::Mat4;
use gltf::Gltf;
use skin::{apply_rest_skinning, read_draw_skin, read_skins};
use std::collections::BTreeMap;

/// The document's buffers, by index.
struct Buffers(Vec<Vec<u8>>);

type ImageDecodeFn<'a> =
    &'a dyn Fn(Option<&str>, Option<&[u8]>) -> Result<DecodedImage, SceneError>;

/// The scene being built, and the document's materials and images already converted, by their
/// index in the document.
struct Builder<'a> {
    document: &'a gltf::Document,
    decode_image: ImageDecodeFn<'a>,
    buffers: &'a Buffers,
    scene: Scene,
    materials: BTreeMap<Option<usize>, usize>,
    images: BTreeMap<usize, Option<usize>>,
    node_worlds: BTreeMap<usize, Mat4>,
    visited: Vec<bool>,
    has_skins: bool,
}

struct BuiltPrimitive {
    draw: Draw,
    variant_materials: BTreeMap<usize, usize>,
    draw_skin: Option<DrawSkin>,
}

pub(super) fn read(input: &Input<'_>) -> Result<Scene, SceneError> {
    let decode = |uri: Option<&str>, embedded: Option<&[u8]>| -> Result<DecodedImage, SceneError> {
        let decoded = match (uri, embedded) {
            (Some(uri), _) => {
                let bytes = (input.file)(uri)?;
                (input.decode)(&bytes)?
            }
            (None, Some(bytes)) => (input.decode)(bytes)?,
            (None, None) => return Err(SceneError::MissingImageSource),
        };
        Ok(DecodedImage::Rgba8(decoded))
    };
    read_decoded(input.document, input.file, &decode)
}

pub(super) fn read_decoded(
    document: &[u8],
    file: &dyn Fn(&str) -> Result<Vec<u8>, SceneError>,
    decode_image: ImageDecodeFn<'_>,
) -> Result<Scene, SceneError> {
    let mut gltf = Gltf::from_slice(document)?;
    let buffers = buffers(&gltf.document, gltf.blob.take(), file)?;
    let node_count = gltf.document.nodes().len();
    let has_skins = gltf.document.skins().len() > 0;
    let mut nodes: Vec<SceneNode> = gltf
        .document
        .nodes()
        .map(|node| SceneNode {
            parent: None,
            local: Mat4::from_cols_array_2d(&node.transform().matrix()),
            rest_world: Mat4::IDENTITY,
        })
        .collect();
    for node in gltf.document.nodes() {
        let parent_idx = node.index();
        for child in node.children() {
            if let Some(slot) = nodes.get_mut(child.index()) {
                slot.parent = Some(parent_idx);
            }
        }
    }
    let mut builder = Builder {
        document: &gltf.document,
        decode_image,
        buffers: &buffers,
        scene: Scene {
            nodes,
            ..Scene::default()
        },
        materials: BTreeMap::new(),
        images: BTreeMap::new(),
        node_worlds: BTreeMap::new(),
        visited: vec![false; node_count],
        has_skins,
    };
    if let Some(variants) = gltf.document.variants() {
        builder.scene.variants = variants.map(|v| v.name().to_owned()).collect();
    }
    let scene = gltf
        .document
        .default_scene()
        .or_else(|| gltf.document.scenes().next());
    match scene {
        Some(scene) => {
            for node in scene.nodes() {
                builder.node(&node, None, Mat4::IDENTITY);
            }
        }
        None => builder
            .scene
            .notes
            .push("the document has no scene".to_owned()),
    }
    let all_nodes: Vec<gltf::Node<'_>> = gltf.document.nodes().collect();
    for node in &all_nodes {
        let idx = node.index();
        let is_unvisited_root = !builder.visited.get(idx).copied().unwrap_or(true)
            && builder
                .scene
                .nodes
                .get(idx)
                .is_none_or(|entry| entry.parent.is_none());
        if is_unvisited_root {
            builder.visit_unlisted(node, None, Mat4::IDENTITY);
        }
    }
    builder.scene.skins = read_skins(&gltf.document, &buffers, &builder.node_worlds);
    apply_rest_skinning(&mut builder.scene);
    Ok(builder.scene)
}

fn buffers(
    document: &gltf::Document,
    mut blob: Option<Vec<u8>>,
    file: &dyn Fn(&str) -> Result<Vec<u8>, SceneError>,
) -> Result<Buffers, SceneError> {
    document
        .buffers()
        .map(|buffer| {
            let index = buffer.index();
            let bytes = match buffer.source() {
                gltf::buffer::Source::Bin => blob.take().ok_or_else(|| SceneError::Buffer {
                    index,
                    source: Box::new(SceneError::MissingBinaryChunk),
                })?,
                gltf::buffer::Source::Uri(uri) => {
                    file(uri).map_err(|error| SceneError::Buffer {
                        index,
                        source: Box::new(error),
                    })?
                }
            };
            if bytes.len() < buffer.length() {
                return Err(SceneError::Buffer {
                    index,
                    source: Box::new(SceneError::ShortBuffer {
                        actual: bytes.len(),
                        expected: buffer.length(),
                    }),
                });
            }
            Ok(bytes)
        })
        .collect::<Result<_, _>>()
        .map(Buffers)
}

impl Builder<'_> {
    fn record_node(
        &mut self,
        node: &gltf::Node<'_>,
        parent_idx: Option<usize>,
        parent: Mat4,
    ) -> Mat4 {
        let idx = node.index();
        let local = self.scene.nodes.get(idx).map_or_else(
            || Mat4::from_cols_array_2d(&node.transform().matrix()),
            |n| n.local,
        );
        let world = parent * local;
        if let Some(slot) = self.visited.get_mut(idx)
            && !*slot
        {
            *slot = true;
            self.scene.topo_order.push(idx);
        }
        if let Some(slot) = self.scene.nodes.get_mut(idx) {
            slot.parent = parent_idx;
            slot.rest_world = world;
        }
        self.node_worlds.insert(idx, world);
        world
    }

    fn visit_unlisted(&mut self, node: &gltf::Node<'_>, parent_idx: Option<usize>, parent: Mat4) {
        let world = self.record_node(node, parent_idx, parent);
        let idx = node.index();
        for child in node.children() {
            self.visit_unlisted(&child, Some(idx), world);
        }
    }

    /// `node` and its children under `parent`'s transform. A skinned mesh is evaluated in its
    /// rest pose via [`apply_rest_skinning`].
    fn node(&mut self, node: &gltf::Node<'_>, parent_idx: Option<usize>, parent: Mat4) {
        let world = self.record_node(node, parent_idx, parent);
        let idx = node.index();
        let skin_index = node.skin().map(|skin| skin.index());
        if let Some(mesh) = node.mesh() {
            let is_skinned_node = skin_index.is_some();
            let transform = if is_skinned_node || self.has_skins {
                Mat4::IDENTITY
            } else {
                world
            };
            for primitive in mesh.primitives() {
                let place = format!("mesh {} primitive {}", mesh.index(), primitive.index());
                match self.primitive(&primitive, mesh.index(), transform, skin_index) {
                    Ok(Some(mut built)) => {
                        if self.has_skins {
                            if built.draw_skin.is_some() {
                                self.scene
                                    .source_vertices
                                    .push(Some(built.draw.vertices.clone()));
                            } else if !is_skinned_node {
                                let local = built.draw.vertices.clone();
                                if world != Mat4::IDENTITY {
                                    let mut transformed = Vec::new();
                                    transform_rigid_vertices(&local, world, &mut transformed);
                                    built.draw.vertices = transformed;
                                }
                                self.scene.source_vertices.push(Some(local));
                            } else {
                                self.scene.source_vertices.push(None);
                            }
                        }
                        self.scene.draws.push(built.draw);
                        self.scene.variant_materials.push(built.variant_materials);
                        self.scene.draw_skins.push(built.draw_skin);
                        self.scene.draw_nodes.push(Some(idx));
                    }
                    Ok(None) => {}
                    Err(why) => self.scene.notes.push(format!("{place}: {why}")),
                }
            }
        }
        for child in node.children() {
            self.node(&child, Some(idx), world);
        }
    }

    /// The primitive as a triangle list in world space; `None` for one with no triangle.
    fn primitive(
        &mut self,
        primitive: &gltf::Primitive<'_>,
        mesh: usize,
        transform: Mat4,
        skin_index: Option<usize>,
    ) -> Result<Option<BuiltPrimitive>, SceneError> {
        let buffers = self.buffers;
        let reader = primitive.reader(|buffer| buffers.0.get(buffer.index()).map(Vec::as_slice));
        let positions = reader
            .read_positions()
            .ok_or(SceneError::MissingPositionAttribute)?;
        let count = positions.len();
        let indices = read_triangles(primitive.mode(), reader.read_indices(), count)?;
        if let Some(&index) = indices
            .iter()
            .find(|index| usize::try_from(**index).map_or(true, |index| index >= count))
        {
            return Err(SceneError::IndexOutOfRange { index, count });
        }
        if indices.is_empty() {
            return Ok(None);
        }
        let material = self.material(&primitive.material());
        let mut variant_materials = BTreeMap::new();
        for mapping in primitive.mappings() {
            let mat_idx = self.material(&mapping.material());
            for &variant_idx in mapping.variants() {
                if let Ok(variant) = usize::try_from(variant_idx) {
                    variant_materials.insert(variant, mat_idx);
                }
            }
        }
        let has_any_texture = |mat: usize| {
            self.scene.materials.get(mat).is_some_and(|m| {
                m.texture.is_some()
                    || m.normal_texture.is_some()
                    || m.specular_texture.is_some()
                    || m.emissive_texture.is_some()
            })
        };
        let tex_coord = if has_any_texture(material)
            || variant_materials.values().any(|&m| has_any_texture(m))
        {
            texture_coordinate(primitive)
        } else {
            0
        };
        let vertices = build_vertices(positions, &reader, &indices, tex_coord, transform);
        let draw_skin = read_draw_skin(&reader, skin_index, vertices.len());
        Ok(Some(BuiltPrimitive {
            draw: Draw {
                vertices,
                indices,
                material,
                mesh,
            },
            variant_materials,
            draw_skin,
        }))
    }
}
