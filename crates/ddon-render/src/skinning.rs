//! Linear-blend skinning data and vertex deformation for skinned glTF meshes.

use crate::scene::Vertex;
use glam::{Mat3, Mat4, Vec3};

/// Maximum joint influences read per vertex (`JOINTS_0` and `WEIGHTS_0`).
pub const MAX_INFLUENCES: usize = 4;

/// A glTF skin: ordered joint node indices, inverse bind matrices, and rest world transforms.
#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    /// glTF node indices of this skin's joints, in joint-palette order.
    pub joints: Vec<usize>,
    /// Optional joint names from the glTF nodes, parallel to `joints`.
    pub joint_names: Vec<Option<String>>,
    /// Inverse bind matrix per joint, parallel to `joints`.
    pub inverse_bind_matrices: Vec<Mat4>,
    /// Bind-pose world matrix per joint from the glTF node hierarchy, parallel to `joints`.
    pub bind_worlds: Vec<Mat4>,
}

impl Skin {
    /// Computes `joint_world * inverse_bind` skinning matrices for each joint in this skin.
    ///
    /// Missing entries in `joint_worlds` fall back to `bind_worlds` (or `Mat4::IDENTITY`).
    #[must_use]
    pub fn skin_matrices(&self, joint_worlds: &[Mat4]) -> Vec<Mat4> {
        (0..self.joints.len())
            .map(|idx| {
                let world = joint_worlds
                    .get(idx)
                    .copied()
                    .or_else(|| self.bind_worlds.get(idx).copied())
                    .unwrap_or(Mat4::IDENTITY);
                let inv_bind = self
                    .inverse_bind_matrices
                    .get(idx)
                    .copied()
                    .unwrap_or(Mat4::IDENTITY);
                world * inv_bind
            })
            .collect()
    }
}

/// Per-vertex skinning weights and joint palette indices (`JOINTS_0` / `WEIGHTS_0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkinVertex {
    /// Indices into [`Skin::joints`].
    pub joints: [u16; MAX_INFLUENCES],
    /// Blend weights corresponding to `joints`.
    pub weights: [f32; MAX_INFLUENCES],
}

/// Skin binding for one [`crate::Draw`].
#[derive(Clone, Debug, PartialEq)]
pub struct DrawSkin {
    /// Index into [`crate::Scene::skins`].
    pub skin: usize,
    /// Per-vertex influences, parallel to [`crate::Draw::vertices`].
    pub vertices: Vec<SkinVertex>,
}

/// Deforms bind-pose `vertices` using `influences` and pre-computed `skin_matrices`, writing
/// the posed vertices into `out`.
pub fn deform_vertices(
    vertices: &[Vertex],
    influences: &[SkinVertex],
    skin_matrices: &[Mat4],
    out: &mut Vec<Vertex>,
) {
    out.clear();
    out.reserve(vertices.len());
    for (idx, &vertex) in vertices.iter().enumerate() {
        let Some(inf) = influences.get(idx) else {
            out.push(vertex);
            continue;
        };
        let matrix = blend_matrix(inf, skin_matrices);
        out.push(transform_vertex(vertex, matrix));
    }
}

/// Transforms `vertices` by a rigid `matrix`, writing the result into `out`.
pub fn transform_rigid_vertices(vertices: &[Vertex], matrix: Mat4, out: &mut Vec<Vertex>) {
    out.clear();
    out.reserve(vertices.len());
    for &vertex in vertices {
        out.push(transform_vertex(vertex, matrix));
    }
}

fn blend_matrix(inf: &SkinVertex, skin_matrices: &[Mat4]) -> Mat4 {
    let mut sum_weight = 0.0f32;
    let mut accum = Mat4::ZERO;
    for (&joint, &weight) in inf.joints.iter().zip(&inf.weights) {
        if weight <= 0.0 || !weight.is_finite() {
            continue;
        }
        let Some(&joint_mat) = skin_matrices.get(usize::from(joint)) else {
            continue;
        };
        accum += joint_mat * weight;
        sum_weight += weight;
    }
    if sum_weight <= 1.0e-6 {
        return Mat4::IDENTITY;
    }
    if (sum_weight - 1.0).abs() > 1.0e-4 {
        accum *= 1.0 / sum_weight;
    }
    accum
}

fn transform_vertex(vertex: Vertex, matrix: Mat4) -> Vertex {
    if matrix == Mat4::IDENTITY {
        return vertex;
    }
    let position = matrix.transform_point3(Vec3::from(vertex.position));
    let linear = Mat3::from_mat4(matrix);
    let det = linear.determinant();
    let normal_matrix = if det.abs() > 1.0e-12 {
        linear.inverse().transpose()
    } else {
        linear
    };
    let bind_normal = Vec3::from(vertex.normal);
    let normal = (normal_matrix * bind_normal).normalize_or(bind_normal);
    let bind_tangent = Vec3::new(vertex.tangent[0], vertex.tangent[1], vertex.tangent[2]);
    let tangent_dir = (linear * bind_tangent).normalize_or(bind_tangent);
    let det_sign = if det >= 0.0 { 1.0 } else { -1.0 };
    Vertex {
        position: position.to_array(),
        normal: normal.to_array(),
        tangent: [
            tangent_dir.x,
            tangent_dir.y,
            tangent_dir.z,
            vertex.tangent[3] * det_sign,
        ],
        uv: vertex.uv,
        uv1: vertex.uv1,
        color: vertex.color,
    }
}
