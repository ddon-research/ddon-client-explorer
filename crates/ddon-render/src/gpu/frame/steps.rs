//! Step-level GPU render-pass encoding with local pipeline, surface, and batch state tracking.

use super::super::Renderer;
use super::super::spkg::NativeDrawStep;
use super::{Batch, Target, Uploaded};
use crate::plan::{
    DrawList, DrawPass, DrawStep, InstancedDrawList, InstancedDrawStep, PipelineKey,
};
use crate::scene::NativeOutputEncode;
use wgpu::{BindGroup, Buffer, CommandEncoder, RenderPass};

pub(in crate::gpu) fn begin_clear_pass<'a>(
    encoder: &'a mut CommandEncoder,
    target: &'a Target,
    label: &'static str,
    background: [f64; 4],
    resolve: bool,
) -> RenderPass<'a> {
    let [r, g, b, a] = background;
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &target.color,
            depth_slice: None,
            resolve_target: resolve.then_some(&target.resolved_view),
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &target.depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(0.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

pub(in crate::gpu) fn begin_load_pass<'a>(
    encoder: &'a mut CommandEncoder,
    target: &'a Target,
    label: &'static str,
) -> RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &target.color,
            depth_slice: None,
            resolve_target: Some(&target.resolved_view),
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &target.depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::gpu) enum StepFilter {
    All,
    OpaqueAndEdges,
    BlendOnly,
}

impl StepFilter {
    const fn matches(self, pass: DrawPass) -> bool {
        match self {
            Self::All => true,
            Self::OpaqueAndEdges => matches!(pass, DrawPass::Opaque | DrawPass::Edges),
            Self::BlendOnly => matches!(pass, DrawPass::Blend),
        }
    }
}

pub(in crate::gpu) fn has_spkg_hdr_steps(native_steps: &[Option<NativeDrawStep>]) -> bool {
    native_steps
        .iter()
        .flatten()
        .any(|step| step.output_encode != NativeOutputEncode::Raw)
}

pub(in crate::gpu) fn has_raw_blend_steps(
    steps: &[DrawStep],
    native_steps: &[Option<NativeDrawStep>],
) -> bool {
    steps.iter().enumerate().any(|(idx, step)| {
        step.pass == DrawPass::Blend
            && !matches!(
                native_steps.get(idx),
                Some(Some(native)) if native.output_encode != NativeOutputEncode::Raw
            )
    })
}

pub(in crate::gpu) fn has_raw_instanced_blend_steps(
    steps: &[InstancedDrawStep],
    native_steps: &[Option<NativeDrawStep>],
) -> bool {
    steps.iter().enumerate().any(|(idx, step)| {
        step.pass == DrawPass::Blend
            && !matches!(
                native_steps.get(idx),
                Some(Some(native)) if native.output_encode != NativeOutputEncode::Raw
            )
    })
}

impl Renderer {
    fn step_index_buffer<'a>(
        &self,
        uploaded: &Uploaded,
        batch: &'a Batch,
        batch_idx: usize,
        pass: DrawPass,
    ) -> Option<&'a Buffer> {
        match pass {
            DrawPass::Opaque | DrawPass::Blend => Some(&batch.triangles),
            DrawPass::Edges => batch
                .edges
                .get_or_init(|| {
                    uploaded
                        .plan
                        .batches
                        .get(batch_idx)
                        .and_then(|planned| self.edges_buffer(&planned.edge_source))
                })
                .as_ref(),
        }
    }

    pub(in crate::gpu) fn encode_steps_filtered(
        &self,
        uploaded: &Uploaded,
        draw_list: &DrawList,
        frame: &BindGroup,
        native_steps: &[Option<NativeDrawStep>],
        filter: StepFilter,
        pass: &mut wgpu::RenderPass<'_>,
    ) {
        let mut prev_native = false;
        let mut bound_pipeline: Option<PipelineKey> = None;
        let mut bound_material: Option<usize> = None;
        let mut bound_ib_batch: Option<usize> = None;
        let mut bound_vb_batch: Option<usize> = None;

        for (idx, step) in draw_list.steps.iter().enumerate() {
            if !filter.matches(step.pass) {
                continue;
            }
            let Some(batch) = uploaded.batches.get(step.batch) else {
                continue;
            };
            let Some(index_buf) = self.step_index_buffer(uploaded, batch, step.batch, step.pass)
            else {
                continue;
            };
            let mut draw_base_vertex = step.base_vertex;
            if let Some(Some(native)) = native_steps.get(idx) {
                if native.output_encode != NativeOutputEncode::Raw {
                    continue;
                }
                pass.set_pipeline(&native.pipeline);
                pass.set_bind_group(0, &*native.group0, &[]);
                pass.set_bind_group(1, &*native.group1, &[]);
                bound_pipeline = None;
                bound_material = None;
                if bound_ib_batch != Some(step.batch) {
                    pass.set_index_buffer(index_buf.slice(..), wgpu::IndexFormat::Uint32);
                    bound_ib_batch = Some(step.batch);
                }
                if let Some(vb) = &native.vertex_buffer {
                    pass.set_vertex_buffer(0, vb.slice(..));
                    bound_vb_batch = None;
                    draw_base_vertex = 0;
                } else if bound_vb_batch != Some(step.batch) {
                    pass.set_vertex_buffer(0, batch.vertices.slice(..));
                    bound_vb_batch = Some(step.batch);
                }
                prev_native = true;
            } else {
                if prev_native {
                    pass.set_bind_group(0, frame, &[]);
                    bound_pipeline = None;
                    bound_material = None;
                    prev_native = false;
                }
                if bound_pipeline != Some(step.pipeline) {
                    let pipeline = self.pipeline(step.pipeline);
                    pass.set_pipeline(&pipeline);
                    bound_pipeline = Some(step.pipeline);
                }
                if bound_material != Some(step.material)
                    && let Some(surface) = uploaded.surfaces.get(step.material)
                {
                    pass.set_bind_group(1, surface, &[]);
                    bound_material = Some(step.material);
                }
                if bound_ib_batch != Some(step.batch) {
                    pass.set_index_buffer(index_buf.slice(..), wgpu::IndexFormat::Uint32);
                    bound_ib_batch = Some(step.batch);
                }
                if bound_vb_batch != Some(step.batch) {
                    pass.set_vertex_buffer(0, batch.vertices.slice(..));
                    bound_vb_batch = Some(step.batch);
                }
            }
            pass.draw_indexed(
                step.first_index..step.first_index + step.index_count,
                draw_base_vertex,
                0..1,
            );
        }
    }

    pub(in crate::gpu) fn encode_instanced_steps_filtered(
        &self,
        prototypes: &[Option<&Uploaded>],
        draw_list: &InstancedDrawList,
        frame: &BindGroup,
        native_steps: &[Option<NativeDrawStep>],
        filter: StepFilter,
        pass: &mut wgpu::RenderPass<'_>,
    ) {
        let mut prev_native = false;
        let mut bound_pipeline: Option<PipelineKey> = None;
        let mut bound_surface: Option<(usize, usize)> = None;
        let mut bound_ib_batch: Option<(usize, usize)> = None;
        let mut bound_vb_batch: Option<(usize, usize)> = None;

        for (idx, step) in draw_list.steps.iter().enumerate() {
            if !filter.matches(step.pass) {
                continue;
            }
            let Some(Some(uploaded)) = prototypes.get(step.prototype) else {
                continue;
            };
            let Some(batch) = uploaded.batches.get(step.batch) else {
                continue;
            };
            let Some(index_buf) = self.step_index_buffer(uploaded, batch, step.batch, step.pass)
            else {
                continue;
            };
            let batch_key = (step.prototype, step.batch);
            let surface_key = (step.prototype, step.material);
            let mut draw_base_vertex = step.base_vertex;
            if let Some(Some(native)) = native_steps.get(idx) {
                if native.output_encode != NativeOutputEncode::Raw {
                    continue;
                }
                pass.set_pipeline(&native.pipeline);
                pass.set_bind_group(0, &*native.group0, &[]);
                pass.set_bind_group(1, &*native.group1, &[]);
                bound_pipeline = None;
                bound_surface = None;
                if bound_ib_batch != Some(batch_key) {
                    pass.set_index_buffer(index_buf.slice(..), wgpu::IndexFormat::Uint32);
                    bound_ib_batch = Some(batch_key);
                }
                if let Some(vb) = &native.vertex_buffer {
                    pass.set_vertex_buffer(0, vb.slice(..));
                    bound_vb_batch = None;
                    draw_base_vertex = 0;
                } else if bound_vb_batch != Some(batch_key) {
                    pass.set_vertex_buffer(0, batch.vertices.slice(..));
                    bound_vb_batch = Some(batch_key);
                }
                prev_native = true;
            } else {
                if prev_native {
                    pass.set_bind_group(0, frame, &[]);
                    bound_pipeline = None;
                    bound_surface = None;
                    prev_native = false;
                }
                if bound_pipeline != Some(step.pipeline) {
                    let pipeline = self.pipeline(step.pipeline);
                    pass.set_pipeline(&pipeline);
                    bound_pipeline = Some(step.pipeline);
                }
                if bound_surface != Some(surface_key)
                    && let Some(surface) = uploaded.surfaces.get(step.material)
                {
                    pass.set_bind_group(1, surface, &[]);
                    bound_surface = Some(surface_key);
                }
                if bound_ib_batch != Some(batch_key) {
                    pass.set_index_buffer(index_buf.slice(..), wgpu::IndexFormat::Uint32);
                    bound_ib_batch = Some(batch_key);
                }
                if bound_vb_batch != Some(batch_key) {
                    pass.set_vertex_buffer(0, batch.vertices.slice(..));
                    bound_vb_batch = Some(batch_key);
                }
            }
            pass.draw_indexed(
                step.first_index..step.first_index + step.index_count,
                draw_base_vertex,
                step.first_instance..step.first_instance + step.instance_count,
            );
        }
    }
}
