//! Multi-pipeline descriptor translation, blend/depth/cull mapping, and GPU pipeline cache.

use super::{COLOR, DEPTH, SAMPLES};
use crate::plan::{CullMode, INSTANCE_BYTES, PipelineKey, VERTEX_BYTES};
use crate::scene::{BlendMode, DepthState};
use rustc_hash::FxHashMap;
use std::sync::{Arc, PoisonError, RwLock};
use wgpu::{
    BindGroupLayout, BindGroupLayoutEntry, BindingType, BlendComponent, BlendFactor,
    BlendOperation, BlendState, ColorTargetState, ColorWrites, CompareFunction, DepthStencilState,
    Device, Face, FragmentState, FrontFace, MultisampleState, PipelineLayout, PrimitiveState,
    PrimitiveTopology, RenderPipeline, ShaderModule, ShaderStages, TextureFormat,
    VertexBufferLayout, VertexState, VertexStepMode,
};

/// Depth attachment configuration for [`PipelineSpec`].
#[derive(Clone, Copy, Debug)]
pub(super) struct DepthSpec {
    pub(super) write: bool,
    pub(super) compare: CompareFunction,
}

impl DepthSpec {
    pub(super) const fn from_state(state: DepthState) -> Self {
        Self {
            write: state.write,
            compare: if state.test {
                CompareFunction::GreaterEqual
            } else {
                CompareFunction::Always
            },
        }
    }
}

/// Shared descriptor inputs for [`build_render_pipeline`].
pub(super) struct PipelineSpec<'a> {
    pub(super) label: &'a str,
    pub(super) layout: &'a PipelineLayout,
    pub(super) vertex_module: &'a ShaderModule,
    pub(super) vertex_entry: &'a str,
    pub(super) vertex_buffers: &'a [Option<VertexBufferLayout<'a>>],
    pub(super) fragment_module: &'a ShaderModule,
    pub(super) fragment_entry: &'a str,
    pub(super) topology: PrimitiveTopology,
    pub(super) front_face: FrontFace,
    pub(super) cull_mode: Option<Face>,
    pub(super) depth: Option<DepthSpec>,
    pub(super) sample_count: u32,
    pub(super) alpha_to_coverage: bool,
    pub(super) color_format: TextureFormat,
    pub(super) extra_color_format: Option<TextureFormat>,
    pub(super) blend: Option<BlendState>,
}

/// Compiles a [`RenderPipeline`] from `spec`, centralizing the shared `DEPTH`, stencil,
/// multisample, write-mask, and compilation-option defaults.
pub(super) fn build_render_pipeline(device: &Device, spec: &PipelineSpec<'_>) -> RenderPipeline {
    let primary_target = Some(ColorTargetState {
        format: spec.color_format,
        blend: spec.blend,
        write_mask: ColorWrites::ALL,
    });
    let targets_arr: [Option<ColorTargetState>; 2];
    let targets: &[Option<ColorTargetState>] = if let Some(extra_fmt) = spec.extra_color_format {
        targets_arr = [
            primary_target,
            Some(ColorTargetState {
                format: extra_fmt,
                blend: None,
                write_mask: ColorWrites::ALL,
            }),
        ];
        &targets_arr
    } else {
        targets_arr = [primary_target, None];
        &targets_arr[..1]
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(spec.label),
        layout: Some(spec.layout),
        vertex: VertexState {
            module: spec.vertex_module,
            entry_point: Some(spec.vertex_entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: spec.vertex_buffers,
        },
        primitive: PrimitiveState {
            topology: spec.topology,
            front_face: spec.front_face,
            cull_mode: spec.cull_mode,
            ..PrimitiveState::default()
        },
        depth_stencil: spec.depth.map(|depth| DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(depth.write),
            depth_compare: Some(depth.compare),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: MultisampleState {
            count: spec.sample_count,
            mask: !0,
            alpha_to_coverage_enabled: spec.alpha_to_coverage,
        },
        fragment: Some(FragmentState {
            module: spec.fragment_module,
            entry_point: Some(spec.fragment_entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Thread-safe lazy cache of compiled [`RenderPipeline`] instances keyed by [`PipelineKey`].
#[derive(Default)]
pub(super) struct PipelineCache {
    map: RwLock<FxHashMap<PipelineKey, Arc<RenderPipeline>>>,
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
    let vertex_buffers = [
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
    ];
    build_render_pipeline(
        device,
        &PipelineSpec {
            label: key.label(),
            layout,
            vertex_module: module,
            vertex_entry: "vs_main",
            vertex_buffers: &vertex_buffers,
            fragment_module: module,
            fragment_entry: key.technique_shader.fragment_entry(),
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
            depth: Some(DepthSpec::from_state(key.depth)),
            sample_count: SAMPLES,
            alpha_to_coverage: key.alpha_to_coverage,
            color_format: COLOR,
            extra_color_format: None,
            blend: Some(blend_state),
        },
    )
}
