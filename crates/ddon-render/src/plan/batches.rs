//! Merged CPU-side geometry batches and wireframe edge-index generation.

use super::VERTEX_BYTES;
use super::pipelines::{CullMode, PipelineKey, TechniqueShaderKind};
use crate::scene::{BlendMode, Draw, Material, MaterialRole, Scene, ShadingTier, Vertex};
use crate::skinning::{deform_vertices, transform_rigid_vertices};
use glam::Mat4;

/// Limits governing how scene draws are merged into vertex and index buffers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatchLimits {
    /// Maximum buffer size in bytes.
    pub max_buffer_size: u64,
    /// Maximum vertex count per batch (`base_vertex` fits `i32`).
    pub max_vertices: usize,
    /// Maximum wireframe edge index count per batch (`u32`).
    pub max_edge_indices: usize,
}

impl BatchLimits {
    /// Standard limits for a device whose largest buffer is `max_buffer_size` bytes.
    #[must_use]
    pub fn from_max_buffer(max_buffer_size: u64) -> Self {
        Self {
            max_buffer_size,
            max_vertices: usize::try_from(i32::MAX).unwrap_or(usize::MAX),
            max_edge_indices: usize::try_from(u32::MAX).unwrap_or(usize::MAX),
        }
    }
}

/// Packed CPU-side buffers for one merged geometry batch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchData {
    /// Packed vertex attributes (64 bytes per vertex).
    pub vertices: Vec<u8>,
    /// Packed `u32` triangle list indices.
    pub triangle_indices: Vec<u8>,
    /// Flattened triangle vertex indices (`3 * triangles`) used to build wireframe edges lazily.
    pub edge_source: Vec<u32>,
}

/// One draw's ranges inside a [`BatchData`] and its material and face pipeline flags.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent material blend, depth-test, depth-write, culling, ATC, and helper flags"
)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshSlice {
    /// Index of the owning batch in [`ScenePlan::batches`].
    pub batch: usize,
    /// Vertex offset added to indices in this slice.
    pub base_vertex: i32,
    /// First `u32` triangle index in the batch's index buffer.
    pub first_index: u32,
    /// Number of `u32` triangle indices for this slice.
    pub triangle_indices: u32,
    /// First `u32` edge index when drawn as wireframe edges.
    pub edge_first: u32,
    /// Number of `u32` edge indices when drawn as wireframe edges.
    pub edge_indices: u32,
    /// Index of the material in [`Scene::materials`].
    pub material: usize,
    /// Whether the material draws in the deferred transparent/additive pass.
    pub blend: bool,
    /// Whether the material is double-sided.
    pub double_sided: bool,
    /// Whether the material is a helper or shadow-proxy material hidden by default.
    pub is_helper: bool,
    /// Resolved hardware blend mode.
    pub blend_mode: BlendMode,
    /// Depth buffer comparison enabled.
    pub depth_test: bool,
    /// Depth buffer write enabled.
    pub depth_write: bool,
    /// Multisample alpha-to-coverage enabled.
    pub alpha_to_coverage: bool,
    /// Technique-family shader entry point.
    pub technique_shader: TechniqueShaderKind,
    /// Functional scene role used for helper/shadow/deferred filtering.
    pub role: MaterialRole,
    /// World-space vertex centroid used for back-to-front transparent draw sorting.
    pub center: [f32; 3],
}

impl MeshSlice {
    /// Updates material-derived pipeline and filtering flags from `material` (used on variant
    /// selection and live material hot-swaps).
    pub fn sync_from_material(&mut self, material: &Material) {
        let key = PipelineKey::from_material(material, false);
        let role = PipelineKey::resolve_role(material);
        self.blend = PipelineKey::is_transparent_blend(key.blend);
        self.double_sided = material.double_sided;
        self.is_helper = material.is_helper || role.is_helper();
        self.blend_mode = key.blend;
        self.depth_test = key.depth_test;
        self.depth_write = key.depth_write;
        self.alpha_to_coverage = key.alpha_to_coverage;
        self.technique_shader = key.technique_shader;
        self.role = role;
    }

    /// Derives the [`PipelineKey`] for this slice with optional `double_sided_override`.
    #[must_use]
    pub const fn pipeline_key(&self, double_sided_override: bool) -> PipelineKey {
        self.pipeline_key_for_tier(double_sided_override, ShadingTier::TechniqueMapped)
    }

    /// Derives the [`PipelineKey`] for this slice under `tier` (`ShadingTier::Standard` routes
    /// non-edge passes to `fs_main` while preserving blend, depth, cull, and ATC state).
    #[must_use]
    pub const fn pipeline_key_for_tier(
        &self,
        double_sided_override: bool,
        tier: ShadingTier,
    ) -> PipelineKey {
        let two_sided = self.double_sided
            || double_sided_override
            || matches!(self.technique_shader, TechniqueShaderKind::Foliage);
        let technique_shader = match tier {
            ShadingTier::Standard
                if !matches!(self.technique_shader, TechniqueShaderKind::Edges) =>
            {
                TechniqueShaderKind::Standard
            }
            _ => self.technique_shader,
        };
        PipelineKey {
            blend: self.blend_mode,
            depth_test: self.depth_test,
            depth_write: self.depth_write,
            cull_mode: if two_sided {
                CullMode::None
            } else {
                CullMode::Back
            },
            alpha_to_coverage: self.alpha_to_coverage,
            technique_shader,
        }
    }
}

/// Merged geometry batches and per-draw ranges planned from a [`Scene`].
#[derive(Clone, Debug, PartialEq)]
pub struct ScenePlan {
    /// Merged vertex/index batches.
    pub batches: Vec<BatchData>,
    /// Per-draw slices referencing `batches`.
    pub meshes: Vec<MeshSlice>,
}

impl ScenePlan {
    /// Packs `scene`'s draws into batches respecting `limits`; draws whose material index is out
    /// of range are omitted.
    #[must_use]
    pub fn build(scene: &Scene, limits: BatchLimits) -> Self {
        let mut batches = Vec::new();
        let mut meshes = Vec::with_capacity(scene.draws.len());
        let mut pending: Vec<(&Draw, &Material)> = Vec::new();
        let (mut v_bytes, mut i_bytes, mut v_count, mut i_count) = (0u64, 0u64, 0usize, 0usize);

        for draw in &scene.draws {
            let Some(material) = scene.materials.get(draw.material) else {
                continue;
            };
            let draw_v_bytes = u64::try_from(draw.vertices.len())
                .unwrap_or(u64::MAX)
                .saturating_mul(VERTEX_BYTES);
            let draw_i_bytes = u64::try_from(draw.indices.len())
                .unwrap_or(u64::MAX)
                .saturating_mul(4);
            let fits = v_bytes.saturating_add(draw_v_bytes) <= limits.max_buffer_size
                && i_bytes.saturating_add(draw_i_bytes).saturating_mul(2) <= limits.max_buffer_size
                && v_count.saturating_add(draw.vertices.len()) <= limits.max_vertices
                && i_count.saturating_add(draw.indices.len()).saturating_mul(2)
                    <= limits.max_edge_indices;
            if !pending.is_empty() && !fits {
                let batch_idx = batches.len();
                batches.push(flush_batch(&pending, batch_idx, &mut meshes));
                pending.clear();
                (v_bytes, i_bytes, v_count, i_count) = (0, 0, 0, 0);
            }
            v_bytes = v_bytes.saturating_add(draw_v_bytes);
            i_bytes = i_bytes.saturating_add(draw_i_bytes);
            v_count = v_count.saturating_add(draw.vertices.len());
            i_count = i_count.saturating_add(draw.indices.len());
            pending.push((draw, material));
        }
        if !pending.is_empty() {
            let batch_idx = batches.len();
            batches.push(flush_batch(&pending, batch_idx, &mut meshes));
        }
        Self { batches, meshes }
    }

    /// Returns a per-draw slice list with material flags overridden for `variant`.
    #[must_use]
    pub fn meshes_for_variant(&self, scene: &Scene, variant: usize) -> Vec<MeshSlice> {
        let mut out = self.meshes.clone();
        let draw_indices = scene
            .draws
            .iter()
            .enumerate()
            .filter(|(_, d)| d.material < scene.materials.len())
            .map(|(idx, _)| idx);
        for (slice, draw_idx) in out.iter_mut().zip(draw_indices) {
            if let Some(mat_idx) = scene.draw_variant_material(draw_idx, Some(variant))
                && let Some(material) = scene.materials.get(mat_idx)
            {
                slice.material = mat_idx;
                slice.sync_from_material(material);
            }
        }
        out
    }

    /// Packs deformed vertex buffers for each batch in `self` using `joint_worlds` on skin `0`
    /// (propagating to all skins and attached rigid nodes, or rest-pose vertices when
    /// `joint_worlds` is empty or the scene has no skin).
    #[must_use]
    pub fn pack_posed_batches(&self, scene: &Scene, joint_worlds: &[Mat4]) -> Vec<Vec<u8>> {
        let mut out: Vec<Vec<u8>> = self
            .batches
            .iter()
            .map(|b| Vec::with_capacity(b.vertices.len()))
            .collect();
        let evaluated = (!joint_worlds.is_empty() && !scene.skins.is_empty())
            .then(|| scene.pose_from_skin0_worlds(Some(joint_worlds)));
        let mut scratch = Vec::new();
        let draw_indices = scene
            .draws
            .iter()
            .enumerate()
            .filter(|(_, d)| d.material < scene.materials.len());
        for ((draw_idx, draw), slice) in draw_indices.zip(&self.meshes) {
            let Some(dst) = out.get_mut(slice.batch) else {
                continue;
            };
            let vertices = match &evaluated {
                Some(eval) => {
                    if let Some(binding) = scene.draw_skin(draw_idx)
                        && let Some(mats) = eval.skin_matrices.get(binding.skin)
                    {
                        let source = scene
                            .source_vertices
                            .get(draw_idx)
                            .and_then(Option::as_deref)
                            .unwrap_or(&draw.vertices);
                        deform_vertices(source, &binding.vertices, mats, &mut scratch);
                        scratch.as_slice()
                    } else if let Some(Some(node_idx)) = scene.draw_nodes.get(draw_idx)
                        && let Some(&world) = eval.node_worlds.get(*node_idx)
                        && scene
                            .nodes
                            .get(*node_idx)
                            .is_some_and(|node| node.rest_world != world)
                        && let Some(Some(local_verts)) = scene.source_vertices.get(draw_idx)
                    {
                        transform_rigid_vertices(local_verts, world, &mut scratch);
                        scratch.as_slice()
                    } else {
                        draw.vertices.as_slice()
                    }
                }
                None => draw.vertices.as_slice(),
            };
            for vertex in vertices {
                push_vertex(dst, vertex);
            }
        }
        out
    }
}

fn flush_batch(
    pending: &[(&Draw, &Material)],
    batch_idx: usize,
    meshes: &mut Vec<MeshSlice>,
) -> BatchData {
    let total_v: usize = pending.iter().map(|(d, _)| d.vertices.len()).sum();
    let total_i: usize = pending.iter().map(|(d, _)| d.indices.len()).sum();
    let total_tris: usize = pending
        .iter()
        .map(|(d, _)| d.indices.as_chunks::<3>().0.len() * 3)
        .sum();
    let mut vertices = Vec::with_capacity(total_v * usize::try_from(VERTEX_BYTES).unwrap_or(72));
    let mut triangle_indices = Vec::with_capacity(total_i * 4);
    let mut edge_source = Vec::with_capacity(total_tris);
    let (mut v_cursor, mut i_cursor) = (0usize, 0usize);

    for &(draw, material) in pending {
        let tri_slice = draw.indices.as_chunks::<3>().0.as_flattened();
        let base_vertex = i32::try_from(v_cursor).unwrap_or(0);
        let first_index = u32::try_from(i_cursor).unwrap_or(0);
        let triangle_indices_len = u32::try_from(draw.indices.len()).unwrap_or(0);
        let edge_first = u32::try_from(edge_source.len() * 2).unwrap_or(0);
        let edge_indices = u32::try_from(tri_slice.len() * 2).unwrap_or(0);
        for vertex in &draw.vertices {
            push_vertex(&mut vertices, vertex);
        }
        push_indices(&mut triangle_indices, &draw.indices);
        edge_source.extend_from_slice(tri_slice);
        v_cursor += draw.vertices.len();
        i_cursor += draw.indices.len();
        let mut slice = MeshSlice {
            batch: batch_idx,
            base_vertex,
            first_index,
            triangle_indices: triangle_indices_len,
            edge_first,
            edge_indices,
            material: draw.material,
            blend: false,
            double_sided: false,
            is_helper: false,
            blend_mode: BlendMode::Opaque,
            depth_test: true,
            depth_write: true,
            alpha_to_coverage: false,
            technique_shader: TechniqueShaderKind::Standard,
            role: MaterialRole::Standard,
            center: draw_centroid(&draw.vertices),
        };
        slice.sync_from_material(material);
        meshes.push(slice);
    }
    BatchData {
        vertices,
        triangle_indices,
        edge_source,
    }
}

fn draw_centroid(vertices: &[Vertex]) -> [f32; 3] {
    if vertices.is_empty() {
        return [0.0; 3];
    }
    let mut sum = [0.0_f32; 3];
    for v in vertices {
        sum[0] += v.position[0];
        sum[1] += v.position[1];
        sum[2] += v.position[2];
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "centroid weighting across vertex counts in a single mesh slice"
    )]
    let inv = 1.0 / vertices.len() as f32;
    [sum[0] * inv, sum[1] * inv, sum[2] * inv]
}

fn push_vertex(dst: &mut Vec<u8>, vertex: &Vertex) {
    let floats = [
        vertex.position[0],
        vertex.position[1],
        vertex.position[2],
        vertex.normal[0],
        vertex.normal[1],
        vertex.normal[2],
        vertex.tangent[0],
        vertex.tangent[1],
        vertex.tangent[2],
        vertex.tangent[3],
        vertex.uv[0],
        vertex.uv[1],
        vertex.uv1[0],
        vertex.uv1[1],
        vertex.color[0],
        vertex.color[1],
        vertex.color[2],
        vertex.color[3],
    ];
    for value in floats {
        dst.extend_from_slice(&value.to_le_bytes());
    }
}

fn push_indices(dst: &mut Vec<u8>, indices: &[u32]) {
    for &index in indices {
        dst.extend_from_slice(&index.to_le_bytes());
    }
}

/// Wireframe line-list index bytes (`[a, b, b, c, c, a]` per triangle); `None` when empty.
#[must_use]
pub fn edges_bytes(edge_source: &[u32]) -> Option<Vec<u8>> {
    if edge_source.is_empty() {
        return None;
    }
    let mut bytes = Vec::with_capacity(edge_source.len() * 8);
    for &[a, b, c] in edge_source.as_chunks::<3>().0 {
        for index in [a, b, b, c, c, a] {
            bytes.extend_from_slice(&index.to_le_bytes());
        }
    }
    Some(bytes)
}
