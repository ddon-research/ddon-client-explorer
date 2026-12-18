//! Primitive triangulation and world-space vertex attribute construction.

use super::super::{SceneError, Vertex};
use glam::{Mat3, Mat4, Vec3};
use gltf::mesh::Mode;

/// The coordinate set the primitive's base colour texture is read at, the texture transform's
/// own set before the texture's.
pub(super) fn texture_coordinate(primitive: &gltf::Primitive<'_>) -> u32 {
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
pub(super) fn read_triangles(
    mode: Mode,
    indices: Option<gltf::mesh::util::ReadIndices<'_>>,
    count: usize,
) -> Result<Vec<u32>, SceneError> {
    let end = || u32::try_from(count).map_err(|_| SceneError::TooManyVertices);
    match mode {
        Mode::Points | Mode::Lines | Mode::LineLoop | Mode::LineStrip => {
            Err(SceneError::UnsupportedPrimitiveMode(mode))
        }
        Mode::Triangles => {
            let mut out: Vec<u32> = match indices {
                Some(indices) => indices.into_u32().collect(),
                None => (0..end()?).collect(),
            };
            out.truncate(out.len() - out.len() % 3);
            Ok(out)
        }
        Mode::TriangleStrip => match indices {
            Some(indices) => Ok(strip_triangles(indices.into_u32())),
            None => Ok(strip_triangles(0..end()?)),
        },
        Mode::TriangleFan => match indices {
            Some(indices) => Ok(fan_triangles(indices.into_u32())),
            None => Ok(fan_triangles(0..end()?)),
        },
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

pub(super) fn build_vertices<'a, 's, F>(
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
