//! glTF skin extraction and rest-pose vertex deformation.

use super::super::Scene;
use super::Buffers;
use crate::skinning::{DrawSkin, Skin, SkinVertex, deform_vertices};
use glam::Mat4;
use std::collections::BTreeMap;

pub(super) fn read_draw_skin<'a, 's, F>(
    reader: &gltf::mesh::Reader<'a, 's, F>,
    skin_index: Option<usize>,
    vertex_count: usize,
) -> Option<DrawSkin>
where
    F: Clone + Fn(gltf::Buffer<'a>) -> Option<&'s [u8]>,
{
    skin_index.and_then(|skin| {
        let joints = reader.read_joints(0)?;
        let weights = reader.read_weights(0)?;
        let influences: Vec<SkinVertex> = joints
            .into_u16()
            .zip(weights.into_f32())
            .map(|(joints, weights)| SkinVertex { joints, weights })
            .collect();
        (influences.len() == vertex_count).then_some(DrawSkin {
            skin,
            vertices: influences,
        })
    })
}

pub(super) fn read_skins(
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

pub(super) fn apply_rest_skinning(scene: &mut Scene) {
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
