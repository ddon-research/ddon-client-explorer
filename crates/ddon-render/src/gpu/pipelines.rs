//! Multi-pipeline descriptor translation, blend/depth/cull mapping, and GPU pipeline cache.

use super::{COLOR, DEPTH, SAMPLES};
use crate::plan::{CullMode, INSTANCE_BYTES, PipelineKey, VERTEX_BYTES};
use crate::scene::BlendMode;
use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};
use wgpu::{
    BindGroupLayout, BindGroupLayoutEntry, BindingType, BlendComponent, BlendFactor,
    BlendOperation, BlendState, ColorTargetState, ColorWrites, CompareFunction, DepthStencilState,
    Device, Face, FragmentState, FrontFace, MultisampleState, PipelineLayout, PrimitiveState,
    PrimitiveTopology, RenderPipeline, ShaderModule, ShaderStages, VertexBufferLayout, VertexState,
    VertexStepMode,
};

/// Thread-safe lazy cache of compiled [`RenderPipeline`] instances keyed by [`PipelineKey`].
#[derive(Default)]
pub(super) struct PipelineCache {
    map: RwLock<HashMap<PipelineKey, Arc<RenderPipeline>>>,
}

impl PipelineCache {
    /// Returns the cached pipeline for `key`, compiling it on first use.
    pub(super) fn get_or_init(
        &self,
        device: &Device,
        module: &ShaderModule,
        layout: &PipelineLayout,
        key: PipelineKey,
    ) -> Arc<RenderPipeline> {
        if let Some(existing) = self
            .map
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .cloned()
        {
            return existing;
        }
        let created = Arc::new(create_pipeline(device, module, layout, key));
        let mut guard = self.map.write().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(guard.entry(key).or_insert(created))
    }
}

pub(super) fn create_frame_layout(device: &Device) -> BindGroupLayout {
    layout(device, "ddon-render frame layout", &[uniform(0)])
}

pub(super) fn create_surface_layout(device: &Device) -> BindGroupLayout {
    layout(
        device,
        "ddon-render surface layout",
        &[
            uniform(0),
            texture_entry(1),
            sampler_entry(2),
            texture_entry(3),
            sampler_entry(4),
            texture_entry(5),
            sampler_entry(6),
            texture_entry(7),
            sampler_entry(8),
            texture_entry(9),
            sampler_entry(10),
            texture_entry(11),
            sampler_entry(12),
            texture_entry(13),
            sampler_entry(14),
            texture_entry(15),
            sampler_entry(16),
        ],
    )
}

pub(super) fn uniform(binding: u32) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::VERTEX_FRAGMENT,
        ty: BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

pub(super) fn texture_entry(binding: u32) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

pub(super) fn sampler_entry(binding: u32) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

pub(super) fn layout(
    device: &Device,
    label: &str,
    entries: &[BindGroupLayoutEntry],
) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries,
    })
}

pub(super) const fn wgpu_blend_state(mode: BlendMode) -> BlendState {
    match mode {
        BlendMode::Opaque | BlendMode::Mask => BlendState::REPLACE,
        BlendMode::AlphaBlend | BlendMode::Custom => BlendState::ALPHA_BLENDING,
        BlendMode::Additive => BlendState {
            color: BlendComponent {
                src_factor: BlendFactor::SrcAlpha,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
            alpha: BlendComponent {
                src_factor: BlendFactor::Zero,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
        },
        BlendMode::PremultipliedAlpha => BlendState::PREMULTIPLIED_ALPHA_BLENDING,
        BlendMode::Subtract => BlendState {
            color: BlendComponent {
                src_factor: BlendFactor::SrcAlpha,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::ReverseSubtract,
            },
            alpha: BlendComponent {
                src_factor: BlendFactor::Zero,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
        },
    }
}

fn create_pipeline(
    device: &Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
    key: PipelineKey,
) -> RenderPipeline {
    let vertex_attributes = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x4,
        3 => Float32x2,
        4 => Float32x2,
        5 => Float32x4
    ];
    let instance_attributes = wgpu::vertex_attr_array![
        6 => Float32x4,
        7 => Float32x4,
        8 => Float32x4,
        9 => Float32x4
    ];
    let is_edges = key.is_edges();
    let blend_state = if is_edges {
        BlendState::REPLACE
    } else {
        wgpu_blend_state(key.blend)
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(key.label()),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[
                Some(VertexBufferLayout {
                    array_stride: VERTEX_BYTES,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &vertex_attributes,
                }),
                Some(VertexBufferLayout {
                    array_stride: INSTANCE_BYTES,
                    step_mode: VertexStepMode::Instance,
                    attributes: &instance_attributes,
                }),
            ],
        },
        primitive: PrimitiveState {
            topology: if is_edges {
                PrimitiveTopology::LineList
            } else {
                PrimitiveTopology::TriangleList
            },
            front_face: FrontFace::Ccw,
            cull_mode: match key.cull_mode {
                CullMode::Back => Some(Face::Back),
                CullMode::None => None,
            },
            ..PrimitiveState::default()
        },
        depth_stencil: Some(DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(key.depth_write),
            depth_compare: Some(if key.depth_test {
                CompareFunction::GreaterEqual
            } else {
                CompareFunction::Always
            }),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: MultisampleState {
            count: SAMPLES,
            mask: !0,
            alpha_to_coverage_enabled: key.alpha_to_coverage,
        },
        fragment: Some(FragmentState {
            module,
            entry_point: Some(key.technique_shader.fragment_entry()),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(ColorTargetState {
                format: COLOR,
                blend: Some(blend_state),
                write_mask: ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
