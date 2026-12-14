//! A glTF document's default scene walked into draws, materials and images.

mod extras;

use super::{
    Alpha, DecodedImage, Draw, Image, Input, Material, Sampler, Scene, SceneError, SceneNode,
    Texture, UvTransform, Vertex, Wrap,
};
use crate::skinning::{DrawSkin, Skin, SkinVertex, deform_vertices, transform_rigid_vertices};
use glam::{Mat3, Mat4, Vec3};
use gltf::Gltf;
use gltf::mesh::Mode;
use gltf::texture::{MagFilter, WrappingMode};
use std::collections::BTreeMap;

/// The document's buffers, by index.
struct Buffers(Vec<Vec<u8>>);

type ImageDecodeFn<'a> = &'a dyn Fn(Option<&str>, Option<&[u8]>) -> Result<DecodedImage, String>;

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
    let decode = |uri: Option<&str>, embedded: Option<&[u8]>| -> Result<DecodedImage, String> {
        let decoded = match (uri, embedded) {
            (Some(uri), _) => {
                let bytes = (input.file)(uri)?;
                (input.decode)(&bytes)?
            }
            (None, Some(bytes)) => (input.decode)(bytes)?,
            (None, None) => return Err("the image has neither URI nor buffer view".to_owned()),
        };
        Ok(DecodedImage::Rgba8(decoded))
    };
    read_decoded(input.document, input.file, &decode)
}

pub(super) fn read_decoded(
    document: &[u8],
    file: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    decode_image: ImageDecodeFn<'_>,
) -> Result<Scene, SceneError> {
    let mut gltf =
        Gltf::from_slice(document).map_err(|error| SceneError::Document(error.to_string()))?;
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
    file: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Buffers, SceneError> {
    document
        .buffers()
        .map(|buffer| {
            let index = buffer.index();
            let bytes = match buffer.source() {
                gltf::buffer::Source::Bin => blob.take().ok_or_else(|| SceneError::Buffer {
                    index,
                    reason: "the document has no binary chunk".to_owned(),
                })?,
                gltf::buffer::Source::Uri(uri) => {
                    file(uri).map_err(|reason| SceneError::Buffer { index, reason })?
                }
            };
            if bytes.len() < buffer.length() {
                return Err(SceneError::Buffer {
                    index,
                    reason: format!(
                        "{} bytes where the document names {}",
                        bytes.len(),
                        buffer.length()
                    ),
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
    ) -> Result<Option<BuiltPrimitive>, String> {
        let buffers = self.buffers;
        let reader = primitive.reader(|buffer| buffers.0.get(buffer.index()).map(Vec::as_slice));
        let positions = reader.read_positions().ok_or("no POSITION attribute")?;
        let count = positions.len();
        let indices = read_triangles(primitive.mode(), reader.read_indices(), count)?;
        if let Some(index) = indices
            .iter()
            .find(|index| usize::try_from(**index).map_or(true, |index| index >= count))
        {
            return Err(format!("index {index} past its {count} vertices"));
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
        let draw_skin = skin_index.and_then(|skin| {
            let joints = reader.read_joints(0)?;
            let weights = reader.read_weights(0)?;
            let influences: Vec<SkinVertex> = joints
                .into_u16()
                .zip(weights.into_f32())
                .map(|(joints, weights)| SkinVertex { joints, weights })
                .collect();
            (influences.len() == vertices.len()).then_some(DrawSkin {
                skin,
                vertices: influences,
            })
        });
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

    /// The index in the scene of `material`, converting it on first use.
    fn material(&mut self, material: &gltf::Material<'_>) -> usize {
        if let Some(index) = self.materials.get(&material.index()) {
            return *index;
        }
        let pbr = material.pbr_metallic_roughness();
        let base_color = pbr.base_color_factor();
        let texture = pbr
            .base_color_texture()
            .and_then(|info| self.texture(material, &info, "base colour"));
        let normal = material.normal_texture();
        let normal_scale = normal
            .as_ref()
            .map_or(1.0, gltf::material::NormalTexture::scale);
        let normal_texture = normal.and_then(|nt| {
            self.texture_from(material, &nt.texture(), UvTransform::IDENTITY, "normal")
        });
        let specular = material.specular();
        let specular_color = specular
            .as_ref()
            .map_or([0.04; 3], gltf::material::Specular::specular_color_factor);
        let specular_texture = specular
            .and_then(|spec| spec.specular_texture())
            .and_then(|info| self.texture(material, &info, "specular"));
        let emissive_factor = material.emissive_factor();
        let emissive_texture = material
            .emissive_texture()
            .and_then(|info| self.texture(material, &info, "emissive"));
        let alpha = match material.alpha_mode() {
            gltf::material::AlphaMode::Opaque => Alpha::Opaque,
            gltf::material::AlphaMode::Mask => Alpha::Mask(material.alpha_cutoff().unwrap_or(0.5)),
            gltf::material::AlphaMode::Blend => Alpha::Blend,
        };
        let mut parsed = extras::parse_material_extras(material, base_color, alpha);
        let mut slot_tex = |slots: &[&str], label: &str| -> Option<Texture> {
            let (tex_idx, _) = slots
                .iter()
                .find_map(|name| parsed.slot_textures.get(*name).copied())?;
            let gltf_tex = self.document.textures().nth(tex_idx)?;
            self.texture_from(material, &gltf_tex, UvTransform::IDENTITY, label)
        };
        parsed.extended.albedo_ex_texture =
            slot_tex(&["tDDMaterialAlbedoMapEx", "tAlbedoMap2"], "albedo_ex");
        parsed.extended.normal_ex_texture =
            slot_tex(&["tDDMaterialNormalMapEx", "tNormalMap2"], "normal_ex");
        parsed.extended.albedo_blend_texture = slot_tex(&["tAlbedoBlendMap"], "albedo_blend");
        parsed.extended.lightmap_texture = slot_tex(&["tLightMap"], "lightmap");
        let converted = Material {
            name: material.name().map(str::to_owned),
            base_color,
            texture,
            normal_texture,
            normal_scale,
            specular_color,
            specular_texture,
            roughness: pbr.roughness_factor(),
            emissive_factor,
            emissive_texture,
            alpha,
            double_sided: material.double_sided(),
            is_helper: parsed.is_helper,
            technique: parsed.technique,
            technique_kind: parsed.technique_kind,
            technique_family: parsed.technique_family,
            blend_mode: parsed.blend_mode,
            blend_equation: parsed.blend_equation,
            alpha_blend_equation: parsed.alpha_blend_equation,
            depth_test: parsed.depth_test,
            depth_write: parsed.depth_write,
            draw_pass: parsed.draw_pass,
            role: parsed.role,
            extended: parsed.extended,
            native_shader: None,
        };
        let index = self.scene.materials.len();
        self.scene.materials.push(converted);
        self.materials.insert(material.index(), index);
        index
    }

    /// A material's texture; `None`, with a note, when its image is missing.
    fn texture(
        &mut self,
        material: &gltf::Material<'_>,
        info: &gltf::texture::Info<'_>,
        slot: &str,
    ) -> Option<Texture> {
        let transform = info
            .texture_transform()
            .map_or(UvTransform::IDENTITY, |transform| {
                UvTransform::new(transform.offset(), transform.rotation(), transform.scale())
            });
        self.texture_from(material, &info.texture(), transform, slot)
    }

    fn texture_from(
        &mut self,
        material: &gltf::Material<'_>,
        texture: &gltf::Texture<'_>,
        transform: UvTransform,
        slot: &str,
    ) -> Option<Texture> {
        let image = self.image(&texture.source());
        if image.is_none() {
            let name = material.name().unwrap_or("(unnamed)");
            self.scene.notes.push(format!(
                "material {name}: its {slot} texture is drawn without its image"
            ));
        }
        let sampler = texture.sampler();
        Some(Texture {
            image: image?,
            sampler: Sampler {
                wrap_u: wrap(sampler.wrap_s()),
                wrap_v: wrap(sampler.wrap_t()),
                linear: !matches!(sampler.mag_filter(), Some(MagFilter::Nearest)),
            },
            transform,
        })
    }

    /// The index in the scene of `image`, decoding it on first use; `None`, with a note, when
    /// it cannot be had or decoded.
    fn image(&mut self, image: &gltf::Image<'_>) -> Option<usize> {
        if let Some(index) = self.images.get(&image.index()) {
            return *index;
        }
        let decoded = match image.source() {
            gltf::image::Source::Uri { uri, .. } => (self.decode_image)(Some(uri), None),
            gltf::image::Source::View { view, .. } => {
                let bytes = self
                    .buffers
                    .0
                    .get(view.buffer().index())
                    .ok_or_else(|| "its buffer is missing".to_owned())
                    .and_then(|buffer| {
                        buffer
                            .get(view.offset()..view.offset() + view.length())
                            .ok_or_else(|| "its buffer view is past its buffer".to_owned())
                    });
                bytes.and_then(|slice| (self.decode_image)(None, Some(slice)))
            }
        };
        let index = match decoded {
            Ok(DecodedImage::Rgba8(rgba)) => {
                self.scene.images.push(rgba);
                self.scene.compressed_images.push(None);
                Some(self.scene.images.len() - 1)
            }
            Ok(DecodedImage::Compressed(comp)) => {
                self.scene.images.push(Image {
                    width: comp.width,
                    height: comp.height,
                    pixels: Vec::new(),
                });
                self.scene.compressed_images.push(Some(comp));
                Some(self.scene.images.len() - 1)
            }
            Err(why) => {
                self.scene
                    .notes
                    .push(format!("image {}: {why}", image.index()));
                None
            }
        };
        self.images.insert(image.index(), index);
        index
    }
}

/// The coordinate set the primitive's base colour texture is read at, the texture transform's
/// own set before the texture's.
fn texture_coordinate(primitive: &gltf::Primitive<'_>) -> u32 {
    primitive
        .material()
        .pbr_metallic_roughness()
        .base_color_texture()
        .map_or(0, |info| {
            info.texture_transform()
                .and_then(|transform| transform.tex_coord())
                .unwrap_or_else(|| info.tex_coord())
        })
}

/// The triangle list of a primitive drawn in `mode`; refused for points and lines.
fn read_triangles(
    mode: Mode,
    indices: Option<gltf::mesh::util::ReadIndices<'_>>,
    count: usize,
) -> Result<Vec<u32>, String> {
    match mode {
        Mode::Points | Mode::Lines | Mode::LineLoop | Mode::LineStrip => {
            Err(format!("drawn as {mode:?}, which has no triangle"))
        }
        Mode::Triangles => {
            let mut out: Vec<u32> = match indices {
                Some(indices) => indices.into_u32().collect(),
                None => (0..u32::try_from(count).map_err(|_| "too many vertices")?).collect(),
            };
            out.truncate(out.len() - out.len() % 3);
            Ok(out)
        }
        Mode::TriangleStrip => {
            if let Some(indices) = indices {
                Ok(strip_triangles(indices.into_u32()))
            } else {
                let end = u32::try_from(count).map_err(|_| "too many vertices")?;
                Ok(strip_triangles(0..end))
            }
        }
        Mode::TriangleFan => {
            if let Some(indices) = indices {
                Ok(fan_triangles(indices.into_u32()))
            } else {
                let end = u32::try_from(count).map_err(|_| "too many vertices")?;
                Ok(fan_triangles(0..end))
            }
        }
    }
}

fn strip_triangles(mut iter: impl ExactSizeIterator<Item = u32>) -> Vec<u32> {
    let len = iter.len();
    if len < 3 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity((len - 2) * 3);
    let (Some(mut a), Some(mut b)) = (iter.next(), iter.next()) else {
        return out;
    };
    for (at, c) in iter.enumerate() {
        if at % 2 == 0 {
            out.extend_from_slice(&[a, b, c]);
        } else {
            out.extend_from_slice(&[b, a, c]);
        }
        a = b;
        b = c;
    }
    out
}

fn fan_triangles(mut iter: impl ExactSizeIterator<Item = u32>) -> Vec<u32> {
    let len = iter.len();
    if len < 3 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity((len - 2) * 3);
    let (Some(first), Some(mut prev)) = (iter.next(), iter.next()) else {
        return out;
    };
    for next in iter {
        out.extend_from_slice(&[first, prev, next]);
        prev = next;
    }
    out
}

fn build_vertices<'a, 's, F>(
    positions: gltf::mesh::util::ReadPositions<'s>,
    reader: &gltf::mesh::Reader<'a, 's, F>,
    indices: &[u32],
    tex_coord: u32,
    transform: Mat4,
) -> Vec<Vertex>
where
    F: Clone + Fn(gltf::Buffer<'a>) -> Option<&'s [u8]>,
{
    let identity = transform == Mat4::IDENTITY;
    let mut vertices = build_positions_and_normals(
        positions,
        reader.read_normals(),
        indices,
        transform,
        identity,
    );
    if let Some(tangents) = reader.read_tangents() {
        apply_tangents(&mut vertices, tangents, transform, identity);
    }
    if let Some(uvs) = reader.read_tex_coords(tex_coord) {
        for (vertex, uv) in vertices.iter_mut().zip(uvs.into_f32()) {
            vertex.uv = uv;
        }
    }
    let secondary_coord = u32::from(tex_coord != 1);
    if let Some(uv1s) = reader.read_tex_coords(secondary_coord) {
        for (vertex, uv1) in vertices.iter_mut().zip(uv1s.into_f32()) {
            vertex.uv1 = uv1;
        }
    }
    if let Some(colors) = reader.read_colors(0) {
        for (vertex, color) in vertices.iter_mut().zip(colors.into_rgba_f32()) {
            vertex.color = color;
        }
    }
    vertices
}

fn build_positions_and_normals<'s>(
    positions: gltf::mesh::util::ReadPositions<'s>,
    normals: Option<gltf::mesh::util::ReadNormals<'s>>,
    indices: &[u32],
    transform: Mat4,
    identity: bool,
) -> Vec<Vertex> {
    let mut vertices = Vec::with_capacity(positions.len());
    let normal_matrix = if identity {
        Mat3::IDENTITY
    } else {
        Mat3::from_mat4(transform).inverse().transpose()
    };
    let default_tangent = [1.0, 0.0, 0.0, 1.0];
    if let Some(normals) = normals {
        let default_normal = (normal_matrix * Vec3::Y).normalize_or(Vec3::Y).to_array();
        for position in positions {
            vertices.push(Vertex {
                position: if identity {
                    position
                } else {
                    transform.transform_point3(Vec3::from(position)).to_array()
                },
                normal: default_normal,
                tangent: default_tangent,
                uv: [0.0; 2],
                uv1: [0.0; 2],
                color: [1.0; 4],
            });
        }
        for (vertex, normal) in vertices.iter_mut().zip(normals) {
            let n = if identity {
                Vec3::from(normal)
            } else {
                normal_matrix * Vec3::from(normal)
            };
            vertex.normal = n.normalize_or(Vec3::Y).to_array();
        }
    } else {
        for position in positions {
            vertices.push(Vertex {
                position,
                normal: [0.0; 3],
                tangent: default_tangent,
                uv: [0.0; 2],
                uv1: [0.0; 2],
                color: [1.0; 4],
            });
        }
        accumulate_face_normals(&mut vertices, indices);
        for vertex in &mut vertices {
            if !identity {
                vertex.position = transform
                    .transform_point3(Vec3::from(vertex.position))
                    .to_array();
            }
            let n = if identity {
                Vec3::from(vertex.normal)
            } else {
                normal_matrix * Vec3::from(vertex.normal)
            };
            vertex.normal = n.normalize_or(Vec3::Y).to_array();
        }
    }
    vertices
}

fn apply_tangents(
    vertices: &mut [Vertex],
    tangents: impl Iterator<Item = [f32; 4]>,
    transform: Mat4,
    identity: bool,
) {
    let tangent_matrix = Mat3::from_mat4(transform);
    let det_sign = if identity || tangent_matrix.determinant() >= 0.0 {
        1.0
    } else {
        -1.0
    };
    for (vertex, tangent) in vertices.iter_mut().zip(tangents) {
        let t = if identity {
            Vec3::new(tangent[0], tangent[1], tangent[2])
        } else {
            tangent_matrix * Vec3::new(tangent[0], tangent[1], tangent[2])
        }
        .normalize_or(Vec3::X);
        vertex.tangent = [t.x, t.y, t.z, tangent[3] * det_sign];
    }
}

/// Each vertex's normal as the sum of its triangles' faces, for a primitive with none.
fn accumulate_face_normals(vertices: &mut [Vertex], indices: &[u32]) {
    for triangle in indices.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|index| usize::try_from(index).unwrap_or(usize::MAX));
        let (Some(pa), Some(pb), Some(pc)) = (
            vertices.get(a).map(|v| v.position),
            vertices.get(b).map(|v| v.position),
            vertices.get(c).map(|v| v.position),
        ) else {
            continue;
        };
        let face = (Vec3::from(pb) - Vec3::from(pa)).cross(Vec3::from(pc) - Vec3::from(pa));
        for corner in [a, b, c] {
            if let Some(vertex) = vertices.get_mut(corner) {
                let sum = Vec3::from(vertex.normal) + face;
                vertex.normal = sum.to_array();
            }
        }
    }
}

fn read_skins(
    document: &gltf::Document,
    buffers: &Buffers,
    node_worlds: &BTreeMap<usize, Mat4>,
) -> Vec<Skin> {
    document
        .skins()
        .map(|skin| {
            let joints: Vec<usize> = skin.joints().map(|node| node.index()).collect();
            let joint_names: Vec<Option<String>> = skin
                .joints()
                .map(|node| node.name().map(str::to_owned))
                .collect();
            let reader = skin.reader(|buffer| buffers.0.get(buffer.index()).map(Vec::as_slice));
            let mut inverse_bind_matrices: Vec<Mat4> = reader
                .read_inverse_bind_matrices()
                .map_or_default(|iter| iter.map(|m| Mat4::from_cols_array_2d(&m)).collect());
            inverse_bind_matrices.resize(joints.len(), Mat4::IDENTITY);
            let bind_worlds = joints
                .iter()
                .map(|node| node_worlds.get(node).copied().unwrap_or(Mat4::IDENTITY))
                .collect();
            Skin {
                joints,
                joint_names,
                inverse_bind_matrices,
                bind_worlds,
            }
        })
        .collect()
}

fn apply_rest_skinning(scene: &mut Scene) {
    if scene.skins.is_empty() {
        return;
    }
    let evaluated = scene.pose_from_skin0_worlds(None);
    let mut scratch = Vec::new();
    for (draw_idx, draw) in scene.draws.iter_mut().enumerate() {
        let Some(Some(binding)) = scene.draw_skins.get(draw_idx) else {
            continue;
        };
        let Some(mats) = evaluated.skin_matrices.get(binding.skin) else {
            continue;
        };
        if mats.iter().all(|&m| m == Mat4::IDENTITY) {
            continue;
        }
        let Some(Some(bind_verts)) = scene.source_vertices.get(draw_idx) else {
            continue;
        };
        deform_vertices(bind_verts, &binding.vertices, mats, &mut scratch);
        std::mem::swap(&mut draw.vertices, &mut scratch);
    }
}

fn wrap(mode: WrappingMode) -> Wrap {
    match mode {
        WrappingMode::Repeat => Wrap::Repeat,
        WrappingMode::MirroredRepeat => Wrap::MirroredRepeat,
        WrappingMode::ClampToEdge => Wrap::ClampToEdge,
    }
}
