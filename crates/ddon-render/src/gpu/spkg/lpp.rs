//! Light pre-pass (LPP) 1x-sample G-buffer + depth + light-accumulation targets and
//! `deferred_light.wgsl` fullscreen lighting pass.

use super::super::pipelines::{PipelineSpec, build_render_pipeline};
use super::super::{DEPTH, Renderer, Target, Uploaded};
use super::{NativeDrawStep, SpkgPipelineKey};
use crate::camera::Camera;
use crate::plan::{DrawList, DrawPass, InstancedDrawList, LIGHT};
use crate::scene::SceneLight;
use glam::{Mat4, Vec3};
use rustc_hash::FxHashMap;
use std::sync::{Arc, RwLock};
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, BufferUsages, CommandEncoder, Device, RenderPipeline,
    TextureFormat, TextureUsages, TextureView,
};

pub(super) const GBUFFER_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
const LIGHT_ACCUM_FORMAT: TextureFormat = TextureFormat::Rgba16Float;
const MAX_DEFERRED_LIGHTS: usize = 16;
const DEFERRED_UNIFORM_BYTES: usize = 16 * 4 + 16 * 4 + 16 + 16 + 16 + MAX_DEFERRED_LIGHTS * 48;

/// Per-target cache of `Group 1` bind groups referencing `light_accum0` and `depth`, keyed by
/// `(surface_id, surface_gen, pipeline_key, skin_idx)`.
pub(super) type LppGroup1Cache =
    RwLock<FxHashMap<(u64, u64, SpkgPipelineKey, Option<usize>), Arc<BindGroup>>>;

/// Borrowed light pre-pass target views and target-owned `Group 1` bind group cache.
#[derive(Clone, Copy)]
pub(super) struct LppViews<'a> {
    pub(super) light_accum0: &'a TextureView,
    pub(super) depth: &'a TextureView,
    pub(super) group1_cache: &'a LppGroup1Cache,
}

/// Lazy 1x-sample G-buffer, depth, and light accumulation targets attached to a [`Target`].
pub(in crate::gpu) struct SpkgLppTarget {
    pub(super) gbuffer0: TextureView,
    pub(super) gbuffer1: TextureView,
    pub(super) depth: TextureView,
    pub(super) light_accum0: TextureView,
    pub(super) group1_cache: LppGroup1Cache,
}

impl SpkgLppTarget {
    pub(super) fn new(renderer: &Renderer, width: u32, height: u32) -> Self {
        Self {
            gbuffer0: create_1x_target(
                renderer,
                width,
                height,
                GBUFFER_FORMAT,
                "ddon-render spkg gbuffer0",
            ),
            gbuffer1: create_1x_target(
                renderer,
                width,
                height,
                GBUFFER_FORMAT,
                "ddon-render spkg gbuffer1",
            ),
            depth: create_1x_target(renderer, width, height, DEPTH, "ddon-render spkg lpp depth"),
            light_accum0: create_1x_target(
                renderer,
                width,
                height,
                LIGHT_ACCUM_FORMAT,
                "ddon-render spkg light_accum0",
            ),
            group1_cache: RwLock::new(FxHashMap::default()),
        }
    }

    /// Returns borrowed light/depth views and target-owned `Group 1` cache.
    pub(super) const fn views(&self) -> LppViews<'_> {
        LppViews {
            light_accum0: &self.light_accum0,
            depth: &self.depth,
            group1_cache: &self.group1_cache,
        }
    }
}

fn create_1x_target(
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
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

/// Prepared Stage-1 G-buffer draw state paired with a Stage-3 `pass=0` [`NativeDrawStep`].
pub(in crate::gpu) struct NativeGbufferStep {
    pub(super) pipeline: Arc<RenderPipeline>,
    pub(super) group0: Arc<BindGroup>,
    pub(super) group1: Arc<BindGroup>,
    pub(super) vertex_buffer: Option<Arc<Buffer>>,
    pub(super) mrt: bool,
}

/// Lazy fullscreen `deferred_light.wgsl` pipeline writing `light_accum0`.
pub(super) struct SpkgDeferredLight {
    pipeline: RenderPipeline,
    layout: BindGroupLayout,
}

impl SpkgDeferredLight {
    pub(super) fn new(device: &Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ddon-render spkg deferred light"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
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
            label: Some("ddon-render spkg deferred light"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../deferred_light.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ddon-render spkg deferred light"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = build_render_pipeline(
            device,
            &PipelineSpec {
                label: "ddon-render spkg deferred light",
                layout: &pipeline_layout,
                vertex_module: &module,
                vertex_entry: "vs_main",
                vertex_buffers: &[],
                fragment_module: &module,
                fragment_entry: "fs_main",
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                depth: None,
                sample_count: 1,
                alpha_to_coverage: false,
                color_format: LIGHT_ACCUM_FORMAT,
                extra_color_format: None,
                blend: None,
            },
        );
        Self { pipeline, layout }
    }

    fn bind_group(
        &self,
        renderer: &Renderer,
        lpp: &SpkgLppTarget,
        uniform_bytes: &[u8],
    ) -> BindGroup {
        let params = renderer.buffer_aligned(uniform_bytes, BufferUsages::UNIFORM);
        renderer
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ddon-render spkg deferred light"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&lpp.gbuffer0),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&lpp.depth),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: params.as_entire_binding(),
                    },
                ],
            })
    }
}

/// Returns `true` when any prepared native step requires the light pre-pass stages.
pub(in crate::gpu) fn has_spkg_lpp_steps(native_steps: &[Option<NativeDrawStep>]) -> bool {
    native_steps
        .iter()
        .flatten()
        .any(|step| step.gbuffer.is_some())
}

fn pack_deferred_light_uniforms(
    camera: &Camera,
    viewport_size: (u32, u32),
    lights: &[SceneLight],
) -> Vec<u8> {
    let view = camera.view_matrix();
    let proj = camera.projection_matrix();
    let view_inv = view.inverse();
    let view_proj_inv = (proj * view).inverse();
    #[expect(
        clippy::cast_precision_loss,
        reason = "viewport dimensions fit comfortably inside f32 exact integer range"
    )]
    let (w, h) = (viewport_size.0.max(1) as f32, viewport_size.1.max(1) as f32);

    let mut out = Vec::with_capacity(DEFERRED_UNIFORM_BYTES);
    push_mat4(&mut out, view_inv);
    push_mat4(&mut out, view_proj_inv);
    push_vec4(&mut out, [camera.eye.x, camera.eye.y, camera.eye.z, 1.0]);
    push_vec4(&mut out, [1.0 / w, 1.0 / h, 1.0, 0.0]);

    let mut entries = [[0.0_f32; 4]; MAX_DEFERRED_LIGHTS * 3];
    let mut count = 0usize;
    for light in lights {
        if count >= MAX_DEFERRED_LIGHTS {
            break;
        }
        let base = count * 3;
        match *light {
            SceneLight::Directional {
                direction,
                day_color,
                ..
            } => {
                let dir = Vec3::from(direction).normalize_or_zero();
                if dir == Vec3::ZERO {
                    continue;
                }
                entries[base] = [dir.x, dir.y, dir.z, 0.0];
                entries[base + 1] = [day_color[0], day_color[1], day_color[2], 0.0];
                entries[base + 2] = [0.0; 4];
                count += 1;
            }
            SceneLight::Point {
                position,
                day_color,
                start,
                end,
                ..
            } => {
                entries[base] = [position[0], position[1], position[2], 1.0];
                entries[base + 1] = [day_color[0], day_color[1], day_color[2], start];
                entries[base + 2] = [end, 0.0, 0.0, 0.0];
                count += 1;
            }
            SceneLight::Hemisphere { .. } | SceneLight::Ambient { .. } => {}
        }
    }
    if count == 0 {
        let fallback_dir = (camera.eye - camera.target).normalize_or(LIGHT.normalize());
        entries[0] = [fallback_dir.x, fallback_dir.y, fallback_dir.z, 0.0];
        entries[1] = [0.85, 0.85, 0.85, 0.0];
        count = 1;
    }

    let count_u32 = u32::try_from(count).unwrap_or(1);
    let counts: [u32; 4] = [count_u32, 0, 0, 0];
    out.extend_from_slice(bytemuck::bytes_of(&counts));
    out.extend_from_slice(bytemuck::cast_slice(&entries));
    out
}

fn push_mat4(out: &mut Vec<u8>, mat: Mat4) {
    let cols = mat.to_cols_array();
    out.extend_from_slice(bytemuck::cast_slice(&cols));
}

fn push_vec4(out: &mut Vec<u8>, v: [f32; 4]) {
    out.extend_from_slice(bytemuck::bytes_of(&v));
}

impl Renderer {
    pub(in crate::gpu) fn encode_spkg_lpp_passes(
        &self,
        uploaded: &Uploaded,
        draw_list: &DrawList,
        native_steps: &[Option<NativeDrawStep>],
        camera: &Camera,
        target: &Target,
        encoder: &mut CommandEncoder,
    ) {
        if !has_spkg_lpp_steps(native_steps) {
            return;
        }
        let (has_non_mrt, has_mrt) = gbuffer_mrt_flags(native_steps);
        if !has_non_mrt && !has_mrt {
            return;
        }
        let (width, height) = target.size();
        let lpp = target
            .spkg_lpp
            .get_or_init(|| SpkgLppTarget::new(self, width, height));
        if has_non_mrt {
            let mut pass = begin_gbuffer_pass(encoder, lpp, false, false);
            pass.set_vertex_buffer(1, self.identity_instance_buffer().slice(..));
            for (idx, step) in draw_list.steps.iter().enumerate() {
                if step.pass == DrawPass::Edges {
                    continue;
                }
                let Some(Some(native)) = native_steps.get(idx) else {
                    continue;
                };
                let Some(gb) = native.gbuffer.as_ref().filter(|g| !g.mrt) else {
                    continue;
                };
                let Some(batch) = uploaded.batches.get(step.batch) else {
                    continue;
                };
                draw_gbuffer_step(
                    &mut pass,
                    gb,
                    batch,
                    step.first_index..step.first_index + step.index_count,
                    step.base_vertex,
                    0..1,
                );
            }
        }
        if has_mrt {
            let mut pass = begin_gbuffer_pass(encoder, lpp, true, has_non_mrt);
            pass.set_vertex_buffer(1, self.identity_instance_buffer().slice(..));
            for (idx, step) in draw_list.steps.iter().enumerate() {
                if step.pass == DrawPass::Edges {
                    continue;
                }
                let Some(Some(native)) = native_steps.get(idx) else {
                    continue;
                };
                let Some(gb) = native.gbuffer.as_ref().filter(|g| g.mrt) else {
                    continue;
                };
                let Some(batch) = uploaded.batches.get(step.batch) else {
                    continue;
                };
                draw_gbuffer_step(
                    &mut pass,
                    gb,
                    batch,
                    step.first_index..step.first_index + step.index_count,
                    step.base_vertex,
                    0..1,
                );
            }
        }
        self.encode_deferred_light_pass(lpp, camera, target.size(), &uploaded.lights, encoder);
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "instanced LPP pass requires prototypes, draw list, native steps, instance buffer, camera, lights, target, and encoder"
    )]
    pub(in crate::gpu) fn encode_spkg_instanced_lpp_passes(
        &self,
        prototypes: &[Option<&Uploaded>],
        draw_list: &InstancedDrawList,
        native_steps: &[Option<NativeDrawStep>],
        instance_buffer: &Buffer,
        camera: &Camera,
        lights: &[SceneLight],
        target: &Target,
        encoder: &mut CommandEncoder,
    ) {
        let (has_non_mrt, has_mrt) = gbuffer_mrt_flags(native_steps);
        if !has_non_mrt && !has_mrt {
            return;
        }
        let (width, height) = target.size();
        let lpp = target
            .spkg_lpp
            .get_or_init(|| SpkgLppTarget::new(self, width, height));
        if has_non_mrt {
            let mut pass = begin_gbuffer_pass(encoder, lpp, false, false);
            pass.set_vertex_buffer(1, instance_buffer.slice(..));
            for (idx, step) in draw_list.steps.iter().enumerate() {
                if step.pass == DrawPass::Edges {
                    continue;
                }
                let Some(Some(native)) = native_steps.get(idx) else {
                    continue;
                };
                let Some(gb) = native.gbuffer.as_ref().filter(|g| !g.mrt) else {
                    continue;
                };
                let Some(Some(uploaded)) = prototypes.get(step.prototype) else {
                    continue;
                };
                let Some(batch) = uploaded.batches.get(step.batch) else {
                    continue;
                };
                draw_gbuffer_step(
                    &mut pass,
                    gb,
                    batch,
                    step.first_index..step.first_index + step.index_count,
                    step.base_vertex,
                    step.first_instance..step.first_instance + step.instance_count,
                );
            }
        }
        if has_mrt {
            let mut pass = begin_gbuffer_pass(encoder, lpp, true, has_non_mrt);
            pass.set_vertex_buffer(1, instance_buffer.slice(..));
            for (idx, step) in draw_list.steps.iter().enumerate() {
                if step.pass == DrawPass::Edges {
                    continue;
                }
                let Some(Some(native)) = native_steps.get(idx) else {
                    continue;
                };
                let Some(gb) = native.gbuffer.as_ref().filter(|g| g.mrt) else {
                    continue;
                };
                let Some(Some(uploaded)) = prototypes.get(step.prototype) else {
                    continue;
                };
                let Some(batch) = uploaded.batches.get(step.batch) else {
                    continue;
                };
                draw_gbuffer_step(
                    &mut pass,
                    gb,
                    batch,
                    step.first_index..step.first_index + step.index_count,
                    step.base_vertex,
                    step.first_instance..step.first_instance + step.instance_count,
                );
            }
        }
        let effective_lights = if lights.is_empty() {
            draw_list
                .steps
                .iter()
                .enumerate()
                .find_map(|(idx, step)| {
                    if step.pass == DrawPass::Edges {
                        return None;
                    }
                    let native = native_steps.get(idx)?.as_ref()?;
                    native.gbuffer.as_ref()?;
                    let uploaded = prototypes.get(step.prototype)?.as_ref()?;
                    (!uploaded.lights.is_empty()).then_some(uploaded.lights.as_slice())
                })
                .unwrap_or(lights)
        } else {
            lights
        };
        self.encode_deferred_light_pass(lpp, camera, target.size(), effective_lights, encoder);
    }

    fn encode_deferred_light_pass(
        &self,
        lpp: &SpkgLppTarget,
        camera: &Camera,
        viewport_size: (u32, u32),
        lights: &[SceneLight],
        encoder: &mut CommandEncoder,
    ) {
        let dl = self.spkg.deferred_light(&self.device);
        let uniforms = pack_deferred_light_uniforms(camera, viewport_size, lights);
        let bg = dl.bind_group(self, lpp, &uniforms);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ddon-render spkg deferred light"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &lpp.light_accum0,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&dl.pipeline);
        pass.set_bind_group(0, &bg, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn gbuffer_mrt_flags(native_steps: &[Option<NativeDrawStep>]) -> (bool, bool) {
    let mut has_non_mrt = false;
    let mut has_mrt = false;
    for gb in native_steps
        .iter()
        .flatten()
        .filter_map(|s| s.gbuffer.as_ref())
    {
        if gb.mrt {
            has_mrt = true;
        } else {
            has_non_mrt = true;
        }
    }
    (has_non_mrt, has_mrt)
}

fn draw_gbuffer_step<'a>(
    pass: &mut wgpu::RenderPass<'a>,
    gb: &'a NativeGbufferStep,
    batch: &'a super::super::frame::Batch,
    indices: std::ops::Range<u32>,
    base_vertex: i32,
    instances: std::ops::Range<u32>,
) {
    pass.set_pipeline(&gb.pipeline);
    pass.set_bind_group(0, &*gb.group0, &[]);
    pass.set_bind_group(1, &*gb.group1, &[]);
    pass.set_index_buffer(batch.triangles.slice(..), wgpu::IndexFormat::Uint32);
    let draw_base_vertex = if let Some(vb) = &gb.vertex_buffer {
        pass.set_vertex_buffer(0, vb.slice(..));
        0
    } else {
        pass.set_vertex_buffer(0, batch.vertices.slice(..));
        base_vertex
    };
    pass.draw_indexed(indices, draw_base_vertex, instances);
}

fn begin_gbuffer_pass<'a>(
    encoder: &'a mut CommandEncoder,
    lpp: &'a SpkgLppTarget,
    mrt: bool,
    load_existing: bool,
) -> wgpu::RenderPass<'a> {
    let rt0_load = if load_existing {
        wgpu::LoadOp::Load
    } else {
        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
    };
    let depth_load = if load_existing {
        wgpu::LoadOp::Load
    } else {
        wgpu::LoadOp::Clear(0.0)
    };
    let rt0 = Some(wgpu::RenderPassColorAttachment {
        view: &lpp.gbuffer0,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: rt0_load,
            store: wgpu::StoreOp::Store,
        },
    });
    let rt1 = Some(wgpu::RenderPassColorAttachment {
        view: &lpp.gbuffer1,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            store: wgpu::StoreOp::Store,
        },
    });
    let attachments_arr = [rt0, rt1];
    let color_attachments = if mrt {
        &attachments_arr[..]
    } else {
        &attachments_arr[..1]
    };
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("ddon-render spkg gbuffer"),
        color_attachments,
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &lpp.depth,
            depth_ops: Some(wgpu::Operations {
                load: depth_load,
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}
