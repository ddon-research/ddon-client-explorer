//! Render pipeline descriptors for 3D wireframe overlays and camera-facing billboard quads.

use super::{COLOR, DEPTH, SAMPLES};
use crate::billboard::{BILLBOARD_VERTEX_BYTES, BillboardBlend};
use crate::wire::{WIRE_VERTEX_BYTES, WireDepth};
use wgpu::{
    BlendComponent, BlendFactor, BlendOperation, BlendState, ColorTargetState, ColorWrites,
    CompareFunction, DepthStencilState, FragmentState, MultisampleState, PipelineLayout,
    PrimitiveState, PrimitiveTopology, RenderPipeline, ShaderModule, VertexBufferLayout,
    VertexState, VertexStepMode,
};

pub(super) fn create_wire_pipeline(
    device: &wgpu::Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
    depth: WireDepth,
) -> RenderPipeline {
    let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4];
    let compare = match depth {
        WireDepth::Tested => CompareFunction::GreaterEqual,
        WireDepth::Always => CompareFunction::Always,
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ddon-render wire"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some("vs_wire"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(VertexBufferLayout {
                array_stride: WIRE_VERTEX_BYTES,
                step_mode: VertexStepMode::Vertex,
                attributes: &attributes,
            })],
        },
        primitive: PrimitiveState {
            topology: PrimitiveTopology::LineList,
            cull_mode: None,
            ..PrimitiveState::default()
        },
        depth_stencil: Some(DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(false),
            depth_compare: Some(compare),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: MultisampleState {
            count: SAMPLES,
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        fragment: Some(FragmentState {
            module,
            entry_point: Some("fs_wire"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(ColorTargetState {
                format: COLOR,
                blend: Some(BlendState::ALPHA_BLENDING),
                write_mask: ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

pub(super) fn create_billboard_pipeline(
    device: &wgpu::Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
    blend: BillboardBlend,
) -> RenderPipeline {
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x2,
        2 => Float32x2,
        3 => Float32x4
    ];
    let blend_state = match blend {
        BillboardBlend::Alpha => BlendState::ALPHA_BLENDING,
        BillboardBlend::Additive => BlendState {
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
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ddon-render billboard"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some("vs_billboard"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(VertexBufferLayout {
                array_stride: BILLBOARD_VERTEX_BYTES,
                step_mode: VertexStepMode::Vertex,
                attributes: &attributes,
            })],
        },
        primitive: PrimitiveState {
            topology: PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..PrimitiveState::default()
        },
        depth_stencil: Some(DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(false),
            depth_compare: Some(CompareFunction::GreaterEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: MultisampleState {
            count: SAMPLES,
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        fragment: Some(FragmentState {
            module,
            entry_point: Some("fs_billboard"),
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
