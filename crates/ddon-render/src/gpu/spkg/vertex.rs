//! CPU co-packing for `SHADER::playout`-driven `.spkg` vertex streams and per-draw GPU
//! vertex buffer caching.

use super::super::Renderer;
use crate::plan::ScenePlan;
use crate::scene::{
    NativeChannelTransform, NativeShaderBinding, NativeVertexAttrKind, NativeVertexChannel,
    NativeVertexLayout, Scene, Vertex,
};
use crate::skinning::{DrawSkin, SkinVertex};
use glam::Vec3;
use std::collections::{BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, PoisonError, RwLock};
use wgpu::{
    Buffer, BufferUsages, VertexAttribute, VertexBufferLayout, VertexFormat, VertexStepMode,
};

/// Packs `vertices` (and optional per-vertex `skin` influences) into tight `vec4<f32>`
/// co-packed slot bytes matching `layout`.
#[must_use]
pub fn pack_co_packed_vertices(
    vertices: &[Vertex],
    skin: Option<&DrawSkin>,
    layout: &NativeVertexLayout,
) -> Vec<u8> {
    if vertices.is_empty() || layout.slots.is_empty() {
        return Vec::new();
    }
    let stride = layout.slots.len().saturating_mul(16);
    let mut out = Vec::with_capacity(vertices.len().saturating_mul(stride));
    for (idx, vertex) in vertices.iter().enumerate() {
        let normal = Vec3::from(vertex.normal);
        let tangent = Vec3::new(vertex.tangent[0], vertex.tangent[1], vertex.tangent[2]);
        let binormal = (normal.cross(tangent) * vertex.tangent[3])
            .try_normalize()
            .unwrap_or(Vec3::ZERO);
        let inf = skin.and_then(|s| s.vertices.get(idx));
        for slot in &layout.slots {
            for &(channel, transform) in &slot.channels {
                let raw = sample_channel(vertex, binormal, inf, channel);
                let encoded = apply_transform(raw, transform);
                out.extend_from_slice(&encoded.to_le_bytes());
            }
        }
    }
    out
}

fn sample_channel(
    vertex: &Vertex,
    binormal: Vec3,
    inf: Option<&SkinVertex>,
    channel: NativeVertexChannel,
) -> f32 {
    match channel {
        NativeVertexChannel::PositionX => vertex.position[0],
        NativeVertexChannel::PositionY => vertex.position[1],
        NativeVertexChannel::PositionZ => vertex.position[2],
        NativeVertexChannel::NormalX => vertex.normal[0],
        NativeVertexChannel::NormalY => vertex.normal[1],
        NativeVertexChannel::NormalZ => vertex.normal[2],
        NativeVertexChannel::TangentX => vertex.tangent[0],
        NativeVertexChannel::TangentY => vertex.tangent[1],
        NativeVertexChannel::TangentZ => vertex.tangent[2],
        NativeVertexChannel::TangentW => vertex.tangent[3],
        NativeVertexChannel::BinormalX => binormal.x,
        NativeVertexChannel::BinormalY => binormal.y,
        NativeVertexChannel::BinormalZ => binormal.z,
        NativeVertexChannel::Uv0U => vertex.uv[0],
        NativeVertexChannel::Uv0V => vertex.uv[1],
        NativeVertexChannel::Uv1U => vertex.uv1[0],
        NativeVertexChannel::Uv1V => vertex.uv1[1],
        NativeVertexChannel::ColorR => vertex.color[0],
        NativeVertexChannel::ColorG => vertex.color[1],
        NativeVertexChannel::ColorB => vertex.color[2],
        NativeVertexChannel::ColorA => vertex.color[3],
        NativeVertexChannel::JointIndex(k) => inf
            .and_then(|s| s.joints.get(usize::from(k)).copied())
            .map_or(0.0, f32::from),
        NativeVertexChannel::JointWeight(k) => match inf {
            Some(s) => s.weights.get(usize::from(k)).copied().unwrap_or(0.0),
            None if k == 0 => 1.0,
            None => 0.0,
        },
        NativeVertexChannel::Occlusion | NativeVertexChannel::ConstOne => 1.0,
        NativeVertexChannel::ConstZero => 0.0,
    }
}

fn apply_transform(value: f32, transform: NativeChannelTransform) -> f32 {
    match transform {
        NativeChannelTransform::Identity => value,
        NativeChannelTransform::SignedNormToUnorm => value.clamp(-1.0, 1.0) * 0.5 + 0.5,
        NativeChannelTransform::U16Bias => value - 32768.0,
        NativeChannelTransform::S8Bias => value + 128.0,
        NativeChannelTransform::U8nlCurve => {
            let y = value.max(0.0);
            ((1.001 * y) / (1.0 + y)).clamp(0.0, 1.0)
        }
    }
}

struct SpkgDrawSource {
    vertices: Vec<Vertex>,
    skin: Option<DrawSkin>,
}

type DrawLayoutBuffers = HashMap<(usize, i32), Vec<(NativeVertexLayout, Arc<Buffer>)>>;

/// Per-scene source vertex slices and lazily packed GPU vertex buffers keyed by
/// `(batch, base_vertex, NativeVertexLayout)`.
#[derive(Default)]
pub(in crate::gpu) struct SpkgVertexCache {
    sources: HashMap<(usize, i32), SpkgDrawSource>,
    buffers: RwLock<DrawLayoutBuffers>,
}

impl SpkgVertexCache {
    pub(in crate::gpu) fn new(renderer: &Renderer, scene: &Scene, plan: &ScenePlan) -> Self {
        let copacked_layout = |mat_idx: usize| -> Option<&NativeVertexLayout> {
            scene
                .materials
                .get(mat_idx)
                .and_then(|m| m.native_shader.as_ref())
                .filter(|b| b.forward_compatible)
                .and_then(|b| b.vertex_layout.as_ref())
                .filter(|l| !l.slots.is_empty())
        };
        if !(0..scene.materials.len()).any(|i| copacked_layout(i).is_some()) {
            return Self::default();
        }
        let mut sources = HashMap::new();
        let mut buffers: DrawLayoutBuffers = HashMap::new();
        let valid_draws = scene
            .draws
            .iter()
            .filter(|d| d.material < scene.materials.len());
        for (draw, slice) in valid_draws.zip(&plan.meshes) {
            let mut distinct_layouts: Vec<&NativeVertexLayout> = Vec::new();
            if let Some(layout) = copacked_layout(draw.material)
                && !distinct_layouts.contains(&layout)
            {
                distinct_layouts.push(layout);
            }
            for &variant_mat in draw.variant_materials.values() {
                if let Some(layout) = copacked_layout(variant_mat)
                    && !distinct_layouts.contains(&layout)
                {
                    distinct_layouts.push(layout);
                }
            }
            let key = (slice.batch, slice.base_vertex);
            match distinct_layouts.as_slice() {
                [] => {}
                [single] => {
                    // Single-layout draw: eagerly pack into GPU buffer and skip retaining
                    // duplicate CPU vertices/skin in RAM.
                    let bytes = pack_co_packed_vertices(&draw.vertices, draw.skin.as_ref(), single);
                    let buffer = Arc::new(renderer.buffer_aligned(&bytes, BufferUsages::VERTEX));
                    buffers
                        .entry(key)
                        .or_default()
                        .push(((*single).clone(), buffer));
                }
                _ => {
                    sources.insert(
                        key,
                        SpkgDrawSource {
                            vertices: draw.vertices.clone(),
                            skin: draw.skin.clone(),
                        },
                    );
                }
            }
        }
        Self {
            sources,
            buffers: RwLock::new(buffers),
        }
    }

    pub(in crate::gpu) fn get_or_create(
        &self,
        renderer: &Renderer,
        batch: usize,
        base_vertex: i32,
        layout: &NativeVertexLayout,
    ) -> Option<Arc<Buffer>> {
        if layout.slots.is_empty() {
            return None;
        }
        let key = (batch, base_vertex);
        if let Some(existing) = self
            .buffers
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .and_then(|entries| entries.iter().find(|(l, _)| l == layout))
            .map(|(_, buf)| Arc::clone(buf))
        {
            return Some(existing);
        }
        let source = self.sources.get(&key)?;
        let bytes = pack_co_packed_vertices(&source.vertices, source.skin.as_ref(), layout);
        let buffer = Arc::new(renderer.buffer_aligned(&bytes, BufferUsages::VERTEX));
        let mut guard = self.buffers.write().unwrap_or_else(PoisonError::into_inner);
        let entries = guard.entry(key).or_default();
        if let Some((_, existing)) = entries.iter().find(|(l, _)| l == layout) {
            return Some(Arc::clone(existing));
        }
        entries.push((layout.clone(), Arc::clone(&buffer)));
        Some(buffer)
    }
}

pub(super) fn hash_vertex_binding(binding: &NativeShaderBinding) -> u64 {
    let mut hasher = DefaultHasher::new();
    binding.vertex_layout.hash(&mut hasher);
    binding.vertex_streams.hash(&mut hasher);
    hasher.finish()
}

pub(super) enum SpkgVertexAttributes {
    CoPacked {
        stride: u64,
        attrs: Vec<VertexAttribute>,
    },
    Legacy {
        stride: u64,
        attrs: Vec<VertexAttribute>,
    },
}

impl SpkgVertexAttributes {
    pub(super) fn from_binding(binding: &NativeShaderBinding, legacy_stride: u64) -> Self {
        if let Some(layout) = binding
            .vertex_layout
            .as_ref()
            .filter(|l| !l.slots.is_empty())
        {
            Self::CoPacked {
                stride: u64::try_from(layout.slots.len().saturating_mul(16)).unwrap_or(0),
                attrs: build_copacked_attributes(layout),
            }
        } else {
            Self::Legacy {
                stride: legacy_stride,
                attrs: build_vertex_attributes(binding),
            }
        }
    }

    pub(super) fn buffer_layout(&self) -> VertexBufferLayout<'_> {
        let (array_stride, attributes) = match self {
            Self::CoPacked { stride, attrs } | Self::Legacy { stride, attrs } => {
                (*stride, attrs.as_slice())
            }
        };
        VertexBufferLayout {
            array_stride,
            step_mode: VertexStepMode::Vertex,
            attributes,
        }
    }
}

fn build_copacked_attributes(layout: &NativeVertexLayout) -> Vec<VertexAttribute> {
    let mut seen = BTreeSet::new();
    let mut attrs = Vec::with_capacity(layout.slots.len());
    for (idx, slot) in layout.slots.iter().enumerate() {
        if !seen.insert(slot.location) {
            continue;
        }
        attrs.push(VertexAttribute {
            format: VertexFormat::Float32x4,
            offset: u64::try_from(idx.saturating_mul(16)).unwrap_or(0),
            shader_location: slot.location,
        });
    }
    attrs.sort_by_key(|a| a.shader_location);
    attrs
}

fn build_vertex_attributes(binding: &NativeShaderBinding) -> Vec<VertexAttribute> {
    let mut seen = BTreeSet::new();
    let mut attrs = Vec::with_capacity(binding.vertex_streams.len());
    for stream in &binding.vertex_streams {
        if !seen.insert(stream.location) {
            continue;
        }
        let (format, offset) = match stream.kind {
            NativeVertexAttrKind::Position => (VertexFormat::Float32x3, 0),
            NativeVertexAttrKind::Normal => (VertexFormat::Float32x3, 12),
            NativeVertexAttrKind::Tangent => (VertexFormat::Float32x4, 24),
            NativeVertexAttrKind::Uv0 => (VertexFormat::Float32x2, 40),
            NativeVertexAttrKind::Uv1 => (VertexFormat::Float32x2, 48),
            NativeVertexAttrKind::Color => (VertexFormat::Float32x4, 56),
        };
        attrs.push(VertexAttribute {
            format,
            offset,
            shader_location: stream.location,
        });
    }
    attrs.sort_by_key(|a| a.shader_location);
    attrs
}
