//! A glTF document's default scene walked into draws, materials and images.

use super::{
    Alpha, DecodedImage, Draw, Image, Input, Material, Sampler, Scene, SceneError, Texture,
    UvTransform, Vertex, Wrap,
};
use crate::skinning::{DrawSkin, Skin, SkinVertex};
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
    decode_image: ImageDecodeFn<'a>,
    buffers: &'a Buffers,
    scene: Scene,
    materials: BTreeMap<Option<usize>, usize>,
    images: BTreeMap<usize, Option<usize>>,
    node_worlds: BTreeMap<usize, Mat4>,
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
    let mut builder = Builder {
        decode_image,
        buffers: &buffers,
        scene: Scene::default(),
        materials: BTreeMap::new(),
        images: BTreeMap::new(),
        node_worlds: BTreeMap::new(),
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
                builder.node(&node, Mat4::IDENTITY);
            }
        }
        None => builder
            .scene
            .notes
            .push("the document has no scene".to_owned()),
    }
    builder.scene.skins = read_skins(&gltf.document, &buffers, &builder.node_worlds);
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
    /// `node` and its children under `parent`'s transform. A skinned mesh is drawn in its bind
    /// pose, where its vertices already are: its node's transform does not apply.
    fn node(&mut self, node: &gltf::Node<'_>, parent: Mat4) {
        let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        self.node_worlds.insert(node.index(), world);
        let skin_index = node.skin().map(|skin| skin.index());
        if let Some(mesh) = node.mesh() {
            let transform = if skin_index.is_some() {
                Mat4::IDENTITY
            } else {
                world
            };
            for primitive in mesh.primitives() {
                let place = format!("mesh {} primitive {}", mesh.index(), primitive.index());
                match self.primitive(&primitive, mesh.index(), transform, skin_index) {
                    Ok(Some(built)) => {
                        self.scene.draws.push(built.draw);
                        self.scene.variant_materials.push(built.variant_materials);
                        self.scene.draw_skins.push(built.draw_skin);
                    }
                    Ok(None) => {}
                    Err(why) => self.scene.notes.push(format!("{place}: {why}")),
                }
            }
        }
        for child in node.children() {
            self.node(&child, world);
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
            alpha: match material.alpha_mode() {
                gltf::material::AlphaMode::Opaque => Alpha::Opaque,
                gltf::material::AlphaMode::Mask => {
                    Alpha::Mask(material.alpha_cutoff().unwrap_or(0.5))
                }
                gltf::material::AlphaMode::Blend => Alpha::Blend,
            },
            double_sided: material.double_sided(),
            is_helper: is_helper_material(material, base_color),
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

/// Whether `material` is a helper/proxy material (`nDraw::Material::setDrawState` skips alpha
/// below 0.001, `TMaterialNull` renders a diagnostic checker, and non-RGB `wmask` writes no color).
fn is_helper_material(material: &gltf::Material<'_>, base_color: [f32; 4]) -> bool {
    if base_color[3] < 0.001 {
        return true;
    }
    let Some(raw) = material.extras() else {
        return false;
    };
    let Ok(extras) = gltf::json::deserialize::from_str::<gltf::json::Value>(raw.get()) else {
        return false;
    };
    let technique = extras
        .get("ddon")
        .and_then(|v| v.get("states"))
        .and_then(|v| v.get("class"))
        .and_then(|v| v.get("named"))
        .and_then(|v| v.get("technique"))
        .and_then(gltf::json::Value::as_str);
    if technique == Some("TMaterialNull") {
        return true;
    }
    let color_write = extras
        .get("draw")
        .and_then(|v| v.get("blend"))
        .and_then(|v| v.get("color_write"))
        .and_then(gltf::json::Value::as_bool);
    color_write == Some(false)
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
    if matches!(
        mode,
        Mode::Points | Mode::Lines | Mode::LineLoop | Mode::LineStrip
    ) {
        return Err(format!("drawn as {mode:?}, which has no triangle"));
    }
    let mut raw: Vec<u32> = match indices {
        Some(indices) => indices.into_u32().collect(),
        None => (0..u32::try_from(count).map_err(|_| "too many vertices")?).collect(),
    };
    match mode {
        Mode::Triangles => {
            raw.truncate(raw.len() - raw.len() % 3);
            Ok(raw)
        }
        Mode::TriangleStrip => Ok(raw
            .windows(3)
            .enumerate()
            .flat_map(|(at, triangle)| {
                if at % 2 == 0 {
                    [triangle[0], triangle[1], triangle[2]]
                } else {
                    [triangle[1], triangle[0], triangle[2]]
                }
            })
            .collect()),
        Mode::TriangleFan => Ok(raw.split_first().map_or_else(Vec::new, |(first, rest)| {
            rest.windows(2)
                .flat_map(|pair| [*first, pair[0], pair[1]])
                .collect()
        })),
        Mode::Points | Mode::Lines | Mode::LineLoop | Mode::LineStrip => {
            Err(format!("drawn as {mode:?}, which has no triangle"))
        }
    }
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

fn wrap(mode: WrappingMode) -> Wrap {
    match mode {
        WrappingMode::Repeat => Wrap::Repeat,
        WrappingMode::MirroredRepeat => Wrap::MirroredRepeat,
        WrappingMode::ClampToEdge => Wrap::ClampToEdge,
    }
}
