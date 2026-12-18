//! Intermediate multisampled `Rgba16Float` HDR color + `Depth32Float` depth targets and
//! per-sample linear decode blit for native `.spkg` `FOutputEncodeSRGB*` (`0x5` / `0x6` / `0x7`)
//! shaders.

use super::super::{COLOR, DEPTH, Renderer, SAMPLES, Target, Uploaded};
use super::NativeDrawStep;
use crate::plan::{DrawList, DrawPass, InstancedDrawList};
use crate::scene::NativeOutputEncode;
use wgpu::{
    BindGroup, BindGroupLayout, BufferUsages, CommandEncoder, Device, RenderPipeline,
    TextureFormat, TextureUsages, TextureView,
};

pub(super) const HDR_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

/// Lazy multisampled `Rgba16Float` color + `Depth32Float` depth views attached to a [`Target`].
pub(in crate::gpu) struct SpkgHdrTarget {
    msaa_color: TextureView,
    msaa_depth: TextureView,
}

impl SpkgHdrTarget {
    fn new(renderer: &Renderer, width: u32, height: u32) -> Self {
        Self {
            msaa_color: create_msaa_sampleable_target(
                renderer,
                width,
                height,
                HDR_FORMAT,
                "ddon-render spkg hdr color",
            ),
            msaa_depth: create_msaa_sampleable_target(
                renderer,
                width,
                height,
                DEPTH,
                "ddon-render spkg hdr depth",
            ),
        }
    }
}

fn create_msaa_sampleable_target(
    renderer: &Renderer,
    width: u32,
    height: u32,
    format: TextureFormat,
    label: &'static str,
) -> TextureView {
    let tex = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: SAMPLES,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

/// Cached fullscreen per-sample decode blit pipeline from multisampled `Rgba16Float` +
/// `Depth32Float` to multisampled `COLOR` + `DEPTH`.
pub(super) struct SpkgHdrBlit {
    pipeline: RenderPipeline,
    layout: BindGroupLayout,
}

impl SpkgHdrBlit {
    pub(super) fn new(device: &Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ddon-render spkg hdr blit"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: true,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: true,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ddon-render spkg hdr blit"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../spkg_hdr_blit.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ddon-render spkg hdr blit"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ddon-render spkg hdr blit"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_blit"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_decode"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self { pipeline, layout }
    }

    fn bind_group(
        &self,
        renderer: &Renderer,
        color_src: &TextureView,
        depth_src: &TextureView,
        mode: u32,
    ) -> BindGroup {
        let mut bytes = [0u8; 16];
        bytes[0..4].copy_from_slice(&mode.to_le_bytes());
        bytes[4..8].copy_from_slice(&1.0_f32.to_le_bytes());
        bytes[8..12].copy_from_slice(&1.0_f32.to_le_bytes());
        let params = renderer.buffer_aligned(&bytes, BufferUsages::UNIFORM);
        renderer
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ddon-render spkg hdr blit"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(color_src),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(depth_src),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: params.as_entire_binding(),
                    },
                ],
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HdrGroup {
    SrgbCompress,
    SrgbRrRgbI,
}

impl HdrGroup {
    const fn of(encode: NativeOutputEncode) -> Option<Self> {
        match encode {
            NativeOutputEncode::Raw => None,
            NativeOutputEncode::Srgb0x5 | NativeOutputEncode::SrgbRcRgb0x6 => {
                Some(Self::SrgbCompress)
            }
            NativeOutputEncode::SrgbRrRgbI0x7 => Some(Self::SrgbRrRgbI),
        }
    }

    const fn blit_mode(self) -> u32 {
        match self {
            Self::SrgbCompress => 1,
            Self::SrgbRrRgbI => 2,
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::gpu) struct HdrPassTarget<'a> {
    pub(in crate::gpu) target: &'a Target,
    pub(in crate::gpu) resolve_final: bool,
}

impl Renderer {
    pub(in crate::gpu) fn encode_spkg_hdr_passes(
        &self,
        uploaded: &Uploaded,
        draw_list: &DrawList,
        native_steps: &[Option<NativeDrawStep>],
        out: HdrPassTarget<'_>,
        encoder: &mut CommandEncoder,
    ) {
        let active_groups: Vec<HdrGroup> = [HdrGroup::SrgbCompress, HdrGroup::SrgbRrRgbI]
            .into_iter()
            .filter(|&group| {
                native_steps
                    .iter()
                    .flatten()
                    .any(|s| HdrGroup::of(s.output_encode) == Some(group))
            })
            .collect();
        if active_groups.is_empty() {
            return;
        }
        let (width, height) = out.target.size();
        let hdr = out
            .target
            .spkg_hdr
            .get_or_init(|| SpkgHdrTarget::new(self, width, height));
        for (group_idx, &group) in active_groups.iter().enumerate() {
            {
                let mut pass = begin_hdr_pass(encoder, hdr);
                pass.set_vertex_buffer(1, self.identity_instance_buffer().slice(..));
                for (idx, step) in draw_list.steps.iter().enumerate() {
                    let Some(Some(native)) = native_steps.get(idx) else {
                        continue;
                    };
                    if HdrGroup::of(native.output_encode) != Some(group) {
                        continue;
                    }
                    let Some(batch) = uploaded.batches.get(step.batch) else {
                        continue;
                    };
                    if step.pass == DrawPass::Edges {
                        continue;
                    }
                    pass.set_pipeline(&native.pipeline);
                    pass.set_bind_group(0, &*native.group0, &[]);
                    pass.set_bind_group(1, &native.group1, &[]);
                    pass.set_index_buffer(batch.triangles.slice(..), wgpu::IndexFormat::Uint32);
                    let draw_base_vertex = if let Some(vb) = &native.vertex_buffer {
                        pass.set_vertex_buffer(0, vb.slice(..));
                        0
                    } else {
                        pass.set_vertex_buffer(0, batch.vertices.slice(..));
                        step.base_vertex
                    };
                    pass.draw_indexed(
                        step.first_index..step.first_index + step.index_count,
                        draw_base_vertex,
                        0..1,
                    );
                }
            }
            let resolve = out.resolve_final && group_idx + 1 == active_groups.len();
            self.encode_hdr_decode_blit(hdr, out.target, group.blit_mode(), resolve, encoder);
        }
    }

    pub(in crate::gpu) fn encode_spkg_instanced_hdr_passes(
        &self,
        prototypes: &[Option<&Uploaded>],
        draw_list: &InstancedDrawList,
        native_steps: &[Option<NativeDrawStep>],
        instance_buffer: &wgpu::Buffer,
        out: HdrPassTarget<'_>,
        encoder: &mut CommandEncoder,
    ) {
        let active_groups: Vec<HdrGroup> = [HdrGroup::SrgbCompress, HdrGroup::SrgbRrRgbI]
            .into_iter()
            .filter(|&group| {
                native_steps
                    .iter()
                    .flatten()
                    .any(|s| HdrGroup::of(s.output_encode) == Some(group))
            })
            .collect();
        if active_groups.is_empty() {
            return;
        }
        let (width, height) = out.target.size();
        let hdr = out
            .target
            .spkg_hdr
            .get_or_init(|| SpkgHdrTarget::new(self, width, height));
        for (group_idx, &group) in active_groups.iter().enumerate() {
            {
                let mut pass = begin_hdr_pass(encoder, hdr);
                pass.set_vertex_buffer(1, instance_buffer.slice(..));
                for (idx, step) in draw_list.steps.iter().enumerate() {
                    let Some(Some(native)) = native_steps.get(idx) else {
                        continue;
                    };
                    if HdrGroup::of(native.output_encode) != Some(group) {
                        continue;
                    }
                    let Some(Some(uploaded)) = prototypes.get(step.prototype) else {
                        continue;
                    };
                    let Some(batch) = uploaded.batches.get(step.batch) else {
                        continue;
                    };
                    if step.pass == DrawPass::Edges {
                        continue;
                    }
                    pass.set_pipeline(&native.pipeline);
                    pass.set_bind_group(0, &*native.group0, &[]);
                    pass.set_bind_group(1, &native.group1, &[]);
                    pass.set_index_buffer(batch.triangles.slice(..), wgpu::IndexFormat::Uint32);
                    let draw_base_vertex = if let Some(vb) = &native.vertex_buffer {
                        pass.set_vertex_buffer(0, vb.slice(..));
                        0
                    } else {
                        pass.set_vertex_buffer(0, batch.vertices.slice(..));
                        step.base_vertex
                    };
                    pass.draw_indexed(
                        step.first_index..step.first_index + step.index_count,
                        draw_base_vertex,
                        step.first_instance..step.first_instance + step.instance_count,
                    );
                }
            }
            let resolve = out.resolve_final && group_idx + 1 == active_groups.len();
            self.encode_hdr_decode_blit(hdr, out.target, group.blit_mode(), resolve, encoder);
        }
    }

    fn encode_hdr_decode_blit(
        &self,
        hdr: &SpkgHdrTarget,
        target: &Target,
        mode: u32,
        resolve: bool,
        encoder: &mut CommandEncoder,
    ) {
        let blit = self.spkg.hdr_blit(&self.device);
        let bg = blit.bind_group(self, &hdr.msaa_color, &hdr.msaa_depth, mode);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ddon-render spkg hdr decode"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.color,
                depth_slice: None,
                resolve_target: resolve.then_some(&target.resolved_view),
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
        });
        pass.set_pipeline(&blit.pipeline);
        pass.set_bind_group(0, &bg, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn begin_hdr_pass<'a>(
    encoder: &'a mut CommandEncoder,
    hdr: &'a SpkgHdrTarget,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("ddon-render spkg hdr"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &hdr.msaa_color,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                }),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &hdr.msaa_depth,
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
