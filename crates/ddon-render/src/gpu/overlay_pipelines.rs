//! Render pipeline descriptors for 3D wireframe overlays and camera-facing billboard quads.

use super::pipelines::{DepthSpec, PipelineSpec, build_render_pipeline, wgpu_blend_state};
use super::{COLOR, SAMPLES};
use crate::billboard::{BILLBOARD_VERTEX_BYTES, BillboardBlend};
use crate::scene::BlendMode;
use crate::wire::{WIRE_VERTEX_BYTES, WireDepth};
use wgpu::{
    BlendState, CompareFunction, FrontFace, PipelineLayout, PrimitiveTopology, RenderPipeline,
    ShaderModule, VertexBufferLayout, VertexStepMode,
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
    let vertex_buffers = [Some(VertexBufferLayout {
        array_stride: WIRE_VERTEX_BYTES,
        step_mode: VertexStepMode::Vertex,
        attributes: &attributes,
    })];
    build_render_pipeline(
        device,
        &PipelineSpec {
            label: "ddon-render wire",
            layout,
            vertex_module: module,
            vertex_entry: "vs_wire",
            vertex_buffers: &vertex_buffers,
            fragment_module: module,
            fragment_entry: "fs_wire",
            topology: PrimitiveTopology::LineList,
            front_face: FrontFace::Ccw,
            cull_mode: None,
            depth: Some(DepthSpec {
                write: false,
                compare,
            }),
            sample_count: SAMPLES,
            alpha_to_coverage: false,
            color_format: COLOR,
            extra_color_format: None,
            blend: Some(BlendState::ALPHA_BLENDING),
        },
    )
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
        BillboardBlend::Additive => wgpu_blend_state(BlendMode::Additive),
    };
    let vertex_buffers = [Some(VertexBufferLayout {
        array_stride: BILLBOARD_VERTEX_BYTES,
        step_mode: VertexStepMode::Vertex,
        attributes: &attributes,
    })];
    build_render_pipeline(
        device,
        &PipelineSpec {
            label: "ddon-render billboard",
            layout,
            vertex_module: module,
            vertex_entry: "vs_billboard",
            vertex_buffers: &vertex_buffers,
            fragment_module: module,
            fragment_entry: "fs_billboard",
            topology: PrimitiveTopology::TriangleList,
            front_face: FrontFace::Ccw,
            cull_mode: None,
            depth: Some(DepthSpec {
                write: false,
                compare: CompareFunction::GreaterEqual,
            }),
            sample_count: SAMPLES,
            alpha_to_coverage: false,
            color_format: COLOR,
            extra_color_format: None,
            blend: Some(blend_state),
        },
    )
}
