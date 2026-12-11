//! Node-hierarchy pose evaluation and multi-skin vertex deformation for [`Scene`].

use super::Scene;
use crate::skinning::{deform_vertices, transform_rigid_vertices};
use glam::Mat4;

/// One glTF node's parent link, local transform, and rest world transform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneNode {
    /// Parent node index in [`Scene::nodes`], or `None` for root nodes.
    pub parent: Option<usize>,
    /// Node local column-major transform from the glTF document.
    pub local: Mat4,
    /// Rest world-space transform accumulated from `parent` and `local`.
    pub rest_world: Mat4,
}

/// World transforms for all nodes and skin matrices for all skins in a [`Scene`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EvaluatedPose {
    /// World transform per node in [`Scene::nodes`].
    pub node_worlds: Vec<Mat4>,
    /// Skinning matrices (`world[joint] * inverse_bind_matrix`) per skin in [`Scene::skins`].
    pub skin_matrices: Vec<Vec<Mat4>>,
}

impl Scene {
    /// Evaluates world transforms for [`Self::nodes`] and skin matrices for every skin
    /// (`0..self.skins.len()`).
    ///
    /// When `joint_worlds` is `Some(jw)`, `skins[0].joints[i]` takes `jw[i]` and descendant
    /// nodes (attached parts, extra joints, rigid child draws) propagate relative to their
    /// parents along [`Self::topo_order`]. When `joint_worlds` is `None`, the rest pose from
    /// [`Self::nodes`] is evaluated.
    #[must_use]
    pub fn pose_from_skin0_worlds(&self, joint_worlds: Option<&[Mat4]>) -> EvaluatedPose {
        if self.nodes.is_empty() {
            let skin_matrices = self
                .skins
                .iter()
                .enumerate()
                .map(|(skin_idx, skin)| match (skin_idx, joint_worlds) {
                    (0, Some(jw)) => skin.skin_matrices(jw),
                    _ => skin.skin_matrices(&[]),
                })
                .collect();
            return EvaluatedPose {
                node_worlds: Vec::new(),
                skin_matrices,
            };
        }
        let mut overrides: Vec<Option<Mat4>> = vec![None; self.nodes.len()];
        if let (Some(jw), Some(skin0)) = (joint_worlds, self.skins.first()) {
            for (&node_idx, &world) in skin0.joints.iter().zip(jw) {
                if let Some(slot) = overrides.get_mut(node_idx) {
                    *slot = Some(world);
                }
            }
        }
        let mut node_worlds = vec![Mat4::IDENTITY; self.nodes.len()];
        for &node_idx in &self.topo_order {
            let Some(node) = self.nodes.get(node_idx) else {
                continue;
            };
            let world = if let Some(Some(overridden)) = overrides.get(node_idx) {
                *overridden
            } else {
                let parent_world = node
                    .parent
                    .and_then(|p| node_worlds.get(p).copied())
                    .unwrap_or(Mat4::IDENTITY);
                parent_world * node.local
            };
            if let Some(slot) = node_worlds.get_mut(node_idx) {
                *slot = world;
            }
        }
        let skin_matrices = self
            .skins
            .iter()
            .map(|skin| {
                skin.joints
                    .iter()
                    .enumerate()
                    .map(|(idx, &node_idx)| {
                        let world = node_worlds
                            .get(node_idx)
                            .copied()
                            .or_else(|| self.nodes.get(node_idx).map(|n| n.rest_world))
                            .or_else(|| skin.bind_worlds.get(idx).copied())
                            .unwrap_or(Mat4::IDENTITY);
                        let inv_bind = skin
                            .inverse_bind_matrices
                            .get(idx)
                            .copied()
                            .unwrap_or(Mat4::IDENTITY);
                        world * inv_bind
                    })
                    .collect()
            })
            .collect();
        EvaluatedPose {
            node_worlds,
            skin_matrices,
        }
    }

    /// Returns a clone of this scene with all skins and attached rigid nodes posed from
    /// `joint_worlds` on skin `0`.
    #[must_use]
    pub fn posed(&self, joint_worlds: &[Mat4]) -> Self {
        if self.nodes.is_empty() {
            return self.posed_skin(0, joint_worlds);
        }
        let mut cloned = self.clone();
        let evaluated = self.pose_from_skin0_worlds(Some(joint_worlds));
        let mut scratch = Vec::new();
        for (idx, draw) in cloned.draws.iter_mut().enumerate() {
            let source = self
                .source_vertices
                .get(idx)
                .and_then(Option::as_deref)
                .unwrap_or(&draw.vertices);
            if let Some(binding) = self.draw_skin(idx)
                && let Some(mats) = evaluated.skin_matrices.get(binding.skin)
            {
                deform_vertices(source, &binding.vertices, mats, &mut scratch);
                std::mem::swap(&mut draw.vertices, &mut scratch);
            } else if let Some(Some(node_idx)) = self.draw_nodes.get(idx)
                && let Some(&world) = evaluated.node_worlds.get(*node_idx)
                && self
                    .nodes
                    .get(*node_idx)
                    .is_some_and(|node| node.rest_world != world)
                && let Some(Some(local_verts)) = self.source_vertices.get(idx)
            {
                transform_rigid_vertices(local_verts, world, &mut scratch);
                std::mem::swap(&mut draw.vertices, &mut scratch);
            }
        }
        cloned
    }

    /// Returns a clone of this scene with `skin_index` deformed into `joint_worlds`.
    #[must_use]
    pub fn posed_skin(&self, skin_index: usize, joint_worlds: &[Mat4]) -> Self {
        let mut cloned = self.clone();
        let Some(skin) = self.skins.get(skin_index) else {
            return cloned;
        };
        let skin_matrices = skin.skin_matrices(joint_worlds);
        let mut scratch = Vec::new();
        for (idx, draw) in cloned.draws.iter_mut().enumerate() {
            let Some(Some(binding)) = self.draw_skins.get(idx) else {
                continue;
            };
            if binding.skin != skin_index {
                continue;
            }
            let source = self
                .source_vertices
                .get(idx)
                .and_then(Option::as_deref)
                .unwrap_or(&draw.vertices);
            deform_vertices(source, &binding.vertices, &skin_matrices, &mut scratch);
            std::mem::swap(&mut draw.vertices, &mut scratch);
        }
        cloned
    }
}
