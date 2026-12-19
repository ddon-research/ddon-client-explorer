//! Native `.spkg` shader pipeline cache and per-frame draw preparation.

mod fallbacks;
mod hdr;
mod lpp;
mod uniforms;
mod vertex;

use fallbacks::SpkgFallbacks;
use hdr::{HDR_FORMAT, SpkgHdrBlit};
pub(super) use hdr::{HdrPassTarget, SpkgHdrTarget};
use lpp::{GBUFFER_FORMAT, NativeGbufferStep, SpkgDeferredLight};
pub(super) use lpp::{SpkgLppTarget, has_spkg_lpp_steps};
use uniforms::{InstancedGroup0Slot, build_group1_layout};
pub(super) use uniforms::{SpkgSkinMaps, SpkgSurface};
pub(super) use vertex::SpkgVertexCache;
pub use vertex::pack_co_packed_vertices;

use super::pipelines::{
    DepthSpec, PipelineSpec, build_render_pipeline, layout, uniform, wgpu_blend_state,
};
use super::{COLOR, Renderer, SAMPLES, Target, now};
use crate::camera::Camera;
use crate::plan::{
    CullMode, DrawList, DrawPass, InstanceInput, InstancedDrawList, InstancedDrawStep, PipelineKey,
    VERTEX_BYTES,
};
use crate::scene::{
    BlendMode, DepthState, NativeFrameUniforms, NativeOutputEncode, NativePassKind,
    NativeSamplerRole, NativeShaderBinding, SPKG_BOOL_UNIFORM_BYTES, SPKG_INT_UNIFORM_BYTES,
    SceneLight, ShadingTier,
};
use glam::Mat4;
use rustc_hash::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, RwLock};
use vertex::{SpkgVertexAttributes, hash_vertex_binding};
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, Device, Face, FrontFace, PrimitiveTopology, RenderPipeline,
    TextureFormat, TextureView, TextureViewDimension,
};

/// Cache key for a compiled native `.spkg` [`RenderPipeline`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct SpkgPipelineKey {
    pub shader_id: u64,
    pub vertex_layout_hash: u64,
    pub sampler_roles_hash: u64,
    pub blend: BlendMode,
    pub depth: DepthState,
    pub cull_mode: CullMode,
    pub alpha_to_coverage: bool,
    pub sample_count: u32,
    pub target_format: TextureFormat,
    pub extra_color_format: Option<TextureFormat>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SpkgSamplerDim {
    D1,
    D2,
    D2Unfilterable,
    D3,
    Cube,
}

impl SpkgSamplerDim {
    const fn wgpu_dim(self) -> TextureViewDimension {
        match self {
            Self::D1 => TextureViewDimension::D1,
            Self::D2 | Self::D2Unfilterable => TextureViewDimension::D2,
            Self::D3 => TextureViewDimension::D3,
            Self::Cube => TextureViewDimension::Cube,
        }
    }
}

pub(super) struct SpkgCompiledPipeline {
    pub(super) key: SpkgPipelineKey,
    pub(super) pipeline: Arc<RenderPipeline>,
    pub(super) group1_layout: BindGroupLayout,
    pub(super) used_samplers: Vec<(u8, SpkgSamplerDim)>,
}

/// Thread-safe lazy cache of compiled native `.spkg` pipelines, HDR decode blit, fallback views,
/// and reusable `uses_world` instanced `Group 0` uniform slots.
pub(super) struct SpkgCache {
    pub(super) group0_layout: BindGroupLayout,
    pipelines: RwLock<FxHashMap<SpkgPipelineKey, Option<Arc<SpkgCompiledPipeline>>>>,
    hdr_blit: OnceLock<SpkgHdrBlit>,
    deferred_light: OnceLock<SpkgDeferredLight>,
    pub(in crate::gpu::spkg) fallbacks: SpkgFallbacks,
    pub(in crate::gpu::spkg) instanced_group0_pool: Mutex<Vec<InstancedGroup0Slot>>,
}

impl SpkgCache {
    pub(super) fn new(device: &Device) -> Self {
        let group0_layout = layout(
            device,
            "ddon-render spkg group0",
            &[
                uniform(0),
                uniform(1),
                uniform(2),
                uniform(3),
                uniform(4),
                uniform(5),
            ],
        );
        Self {
            group0_layout,
            pipelines: RwLock::new(FxHashMap::default()),
            hdr_blit: OnceLock::new(),
            deferred_light: OnceLock::new(),
            fallbacks: SpkgFallbacks::new(),
            instanced_group0_pool: Mutex::new(Vec::new()),
        }
    }

    pub(in crate::gpu::spkg) fn hdr_blit(&self, device: &Device) -> &SpkgHdrBlit {
        self.hdr_blit.get_or_init(|| SpkgHdrBlit::new(device))
    }

    pub(in crate::gpu::spkg) fn deferred_light(&self, device: &Device) -> &SpkgDeferredLight {
        self.deferred_light
            .get_or_init(|| SpkgDeferredLight::new(device))
    }

    pub(super) fn identity_matrix_map<'a>(&'a self, renderer: &'a Renderer) -> &'a TextureView {
        self.fallbacks.identity_matrix_map(renderer)
    }

    pub(super) fn get_or_init(
        &self,
        device: &Device,
        binding: &NativeShaderBinding,
        key: PipelineKey,
    ) -> Option<Arc<SpkgCompiledPipeline>> {
        let target_format = match binding.output_encode {
            NativeOutputEncode::Raw => COLOR,
            NativeOutputEncode::Srgb0x5
            | NativeOutputEncode::SrgbRcRgb0x6
            | NativeOutputEncode::SrgbRrRgbI0x7 => HDR_FORMAT,
        };
        self.get_or_init_with_target(device, binding, key, SAMPLES, target_format, None)
    }

    pub(super) fn get_or_init_gbuffer(
        &self,
        device: &Device,
        binding: &NativeShaderBinding,
        key: PipelineKey,
        mrt: bool,
    ) -> Option<Arc<SpkgCompiledPipeline>> {
        let extra = mrt.then_some(GBUFFER_FORMAT);
        let gb_key = PipelineKey {
            blend: BlendMode::Opaque,
            depth: DepthState {
                test: key.depth.test,
                write: true,
            },
            ..key
        };
        self.get_or_init_with_target(device, binding, gb_key, 1, GBUFFER_FORMAT, extra)
    }

    fn get_or_init_with_target(
        &self,
        device: &Device,
        binding: &NativeShaderBinding,
        key: PipelineKey,
        sample_count: u32,
        target_format: TextureFormat,
        extra_color_format: Option<TextureFormat>,
    ) -> Option<Arc<SpkgCompiledPipeline>> {
        if !binding.forward_compatible
            || binding.vs_wgsl.is_empty()
            || binding.ps_wgsl.is_empty()
            || key.is_edges()
        {
            return None;
        }
        let mut role_hasher = DefaultHasher::new();
        for (slot, role) in &binding.sampler_roles {
            match role {
                NativeSamplerRole::MatrixMap => {
                    0u8.hash(&mut role_hasher);
                    slot.hash(&mut role_hasher);
                }
                NativeSamplerRole::DepthMap => {
                    1u8.hash(&mut role_hasher);
                    slot.hash(&mut role_hasher);
                }
                _ => {}
            }
        }
        let spkg_key = SpkgPipelineKey {
            shader_id: binding.shader_id,
            vertex_layout_hash: hash_vertex_binding(binding),
            sampler_roles_hash: role_hasher.finish(),
            blend: key.blend,
            depth: key.depth,
            cull_mode: key.cull_mode,
            alpha_to_coverage: key.alpha_to_coverage,
            sample_count,
            target_format,
            extra_color_format,
        };
        if let Some(existing) = self
            .pipelines
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&spkg_key)
            .cloned()
        {
            return existing;
        }
        let compiled = compile_spkg_pipeline(device, &self.group0_layout, binding, spkg_key);
        let mut guard = self
            .pipelines
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        guard.entry(spkg_key).or_insert(compiled).clone()
    }
}

/// Resolved GPU pipeline, bind groups, output-encode mode, optional co-packed vertex buffer,
/// and optional paired Stage-1 G-buffer draw.
pub(super) struct NativeDrawStep {
    pub(super) pipeline: Arc<RenderPipeline>,
    pub(super) group0: Arc<BindGroup>,
    pub(super) group1: Arc<BindGroup>,
    pub(super) vertex_buffer: Option<Arc<Buffer>>,
    pub(super) output_encode: NativeOutputEncode,
    pub(super) gbuffer: Option<NativeGbufferStep>,
}

enum StepVertexBuffer {
    Standard,
    CoPacked(Arc<Buffer>),
}

impl StepVertexBuffer {
    fn into_option(self) -> Option<Arc<Buffer>> {
        match self {
            Self::Standard => None,
            Self::CoPacked(buf) => Some(buf),
        }
    }
}

impl Renderer {
    /// Prepares compiled native `.spkg` pipelines, updated `c#` constant buffers, co-packed
    /// vertex buffers, and `Group 1` bind groups before beginning the render pass.
    pub(super) fn prepare_spkg_draws(
        &self,
        uploaded: &super::Uploaded,
        draw_list: &DrawList,
        camera: &Camera,
        target: &Target,
    ) -> Vec<Option<NativeDrawStep>> {
        if draw_list.shading_tier != ShadingTier::NativeSpkg {
            return Vec::new();
        }
        let viewport_size = target.size();
        let frame = NativeFrameUniforms::from_camera_and_scene(
            camera,
            Mat4::IDENTITY,
            &uploaded.lights,
            viewport_size.0,
            viewport_size.1,
            uploaded.spkg_skin_maps.joint_capacity,
        );
        let mut updated_materials = BTreeSet::new();
        let mut updated_gbuffer = BTreeSet::new();
        let mut steps = Vec::with_capacity(draw_list.steps.len());
        for step in &draw_list.steps {
            if step.pass == DrawPass::Edges {
                steps.push(None);
                continue;
            }
            let Some(Some(surf)) = uploaded.spkg_surfaces.get(step.material) else {
                steps.push(None);
                continue;
            };
            let Some(compiled) = self
                .spkg
                .get_or_init(&self.device, &surf.binding, step.pipeline)
            else {
                steps.push(None);
                continue;
            };
            let Some(vertex_buffer) =
                self.resolve_step_vertex_buffer(uploaded, surf, step.batch, step.base_vertex)
            else {
                steps.push(None);
                continue;
            };
            if updated_materials.insert(step.material) {
                surf.write_float_constants(&self.queue, &frame);
            }
            let gbuffer = self.prepare_gbuffer_step(
                uploaded,
                surf,
                step.pipeline,
                step.batch,
                step.base_vertex,
                &frame,
                updated_gbuffer.insert(step.material),
            );
            let step_lpp_views = gbuffer.as_ref().map(|_| {
                target
                    .spkg_lpp
                    .get_or_init(|| SpkgLppTarget::new(self, viewport_size.0, viewport_size.1))
                    .views()
            });
            let Some(group1) = self.get_or_build_spkg_group1(
                uploaded,
                surf,
                &compiled,
                step.batch,
                step.base_vertex,
                step_lpp_views,
            ) else {
                steps.push(None);
                continue;
            };
            steps.push(Some(NativeDrawStep {
                pipeline: Arc::clone(&compiled.pipeline),
                group0: Arc::clone(&surf.group0),
                group1,
                vertex_buffer: vertex_buffer.into_option(),
                output_encode: surf.binding.output_encode,
                gbuffer,
            }));
        }
        steps
    }

    /// Prepares native `.spkg` draws for instanced rendering when `instance_count == 1` or when
    /// the shader does not depend on per-instance `world` matrices.
    pub(super) fn prepare_spkg_instanced_draws(
        &self,
        prototypes: &[Option<&super::Uploaded>],
        draw_list: &InstancedDrawList,
        instance_models: &[Mat4],
        lights: &[SceneLight],
        camera: &Camera,
        target: &Target,
    ) -> Vec<Option<NativeDrawStep>> {
        if draw_list.shading_tier != ShadingTier::NativeSpkg {
            return Vec::new();
        }
        let viewport_size = target.size();
        let base_frame = NativeFrameUniforms::from_camera_and_scene(
            camera,
            Mat4::IDENTITY,
            lights,
            viewport_size.0,
            viewport_size.1,
            1,
        );
        let mut proto_frames: Vec<Option<NativeFrameUniforms>> = if lights.is_empty() {
            vec![None; prototypes.len()]
        } else {
            Vec::new()
        };
        let mut updated_materials = BTreeSet::new();
        let mut updated_gbuffer = BTreeSet::new();
        draw_list
            .steps
            .iter()
            .map(|step| {
                self.prepare_instanced_step(
                    prototypes,
                    step,
                    instance_models,
                    lights,
                    camera,
                    &base_frame,
                    &mut proto_frames,
                    &mut updated_materials,
                    &mut updated_gbuffer,
                    target,
                )
            })
            .collect()
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "instanced step prep shares hoisted frame uniforms, material dedup sets, and target for lazy LPP allocation"
    )]
    fn prepare_instanced_step(
        &self,
        prototypes: &[Option<&super::Uploaded>],
        step: &InstancedDrawStep,
        instance_models: &[Mat4],
        lights: &[SceneLight],
        camera: &Camera,
        base_frame: &NativeFrameUniforms,
        proto_frames: &mut [Option<NativeFrameUniforms>],
        updated_materials: &mut BTreeSet<(usize, usize)>,
        updated_gbuffer: &mut BTreeSet<(usize, usize)>,
        target: &Target,
    ) -> Option<NativeDrawStep> {
        if step.pass == DrawPass::Edges {
            return None;
        }
        let uploaded = prototypes.get(step.prototype)?.as_ref()?;
        let surf = uploaded.spkg_surfaces.get(step.material)?.as_ref()?;
        let uses_world = surf.binding.matrix_slots.uses_world();
        if uses_world && step.instance_count != 1 {
            return None;
        }
        let compiled = self
            .spkg
            .get_or_init(&self.device, &surf.binding, step.pipeline)?;
        let vertex_buffer =
            self.resolve_step_vertex_buffer(uploaded, surf, step.batch, step.base_vertex)?;
        let model = if uses_world {
            instance_models
                .get(usize::try_from(step.first_instance).unwrap_or(usize::MAX))
                .copied()
                .unwrap_or(Mat4::IDENTITY)
        } else {
            Mat4::IDENTITY
        };
        let proto_base = if lights.is_empty() && !uploaded.lights.is_empty() {
            if let Some(slot) = proto_frames.get_mut(step.prototype) {
                slot.get_or_insert_with(|| base_frame.with_lights(&uploaded.lights, camera))
            } else {
                base_frame
            }
        } else {
            base_frame
        };
        let frame = proto_base.with_model_and_skin(model, uploaded.spkg_skin_maps.joint_capacity);
        let group0 = if uses_world {
            self.write_instanced_group0(surf, &frame)
        } else {
            if updated_materials.insert((step.prototype, step.material)) {
                surf.write_float_constants(&self.queue, &frame);
            }
            Arc::clone(&surf.group0)
        };
        let gbuffer = if uses_world {
            self.prepare_instanced_gbuffer_step(
                uploaded,
                surf,
                step.pipeline,
                step.batch,
                step.base_vertex,
                &frame,
            )
        } else {
            self.prepare_gbuffer_step(
                uploaded,
                surf,
                step.pipeline,
                step.batch,
                step.base_vertex,
                &frame,
                updated_gbuffer.insert((step.prototype, step.material)),
            )
        };
        let viewport_size = target.size();
        let step_lpp_views = gbuffer.as_ref().map(|_| {
            target
                .spkg_lpp
                .get_or_init(|| SpkgLppTarget::new(self, viewport_size.0, viewport_size.1))
                .views()
        });
        let group1 = self.get_or_build_spkg_group1(
            uploaded,
            surf,
            &compiled,
            step.batch,
            step.base_vertex,
            step_lpp_views,
        )?;
        Some(NativeDrawStep {
            pipeline: Arc::clone(&compiled.pipeline),
            group0,
            group1,
            vertex_buffer: vertex_buffer.into_option(),
            output_encode: surf.binding.output_encode,
            gbuffer,
        })
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "G-buffer prep shares draw batch, pipeline key, frame uniforms, and material dedup flag"
    )]
    fn prepare_gbuffer_step(
        &self,
        uploaded: &super::Uploaded,
        surf: &SpkgSurface,
        pipeline_key: PipelineKey,
        batch: usize,
        base_vertex: i32,
        frame: &NativeFrameUniforms,
        write_constants: bool,
    ) -> Option<NativeGbufferStep> {
        let NativePassKind::LightPrePass { mrt, .. } = surf.binding.pass_kind else {
            return None;
        };
        let gb_surf = surf.gbuffer.as_deref()?;
        let compiled =
            self.spkg
                .get_or_init_gbuffer(&self.device, &gb_surf.binding, pipeline_key, mrt)?;
        let vertex_buffer =
            self.resolve_step_vertex_buffer(uploaded, gb_surf, batch, base_vertex)?;
        if write_constants {
            gb_surf.write_float_constants(&self.queue, frame);
        }
        let group1 =
            self.get_or_build_spkg_group1(uploaded, gb_surf, &compiled, batch, base_vertex, None)?;
        Some(NativeGbufferStep {
            pipeline: Arc::clone(&compiled.pipeline),
            group0: Arc::clone(&gb_surf.group0),
            group1,
            vertex_buffer: vertex_buffer.into_option(),
            mrt,
        })
    }

    fn prepare_instanced_gbuffer_step(
        &self,
        uploaded: &super::Uploaded,
        surf: &SpkgSurface,
        pipeline_key: PipelineKey,
        batch: usize,
        base_vertex: i32,
        frame: &NativeFrameUniforms,
    ) -> Option<NativeGbufferStep> {
        let NativePassKind::LightPrePass { mrt, .. } = surf.binding.pass_kind else {
            return None;
        };
        let gb_surf = surf.gbuffer.as_deref()?;
        let compiled =
            self.spkg
                .get_or_init_gbuffer(&self.device, &gb_surf.binding, pipeline_key, mrt)?;
        let vertex_buffer =
            self.resolve_step_vertex_buffer(uploaded, gb_surf, batch, base_vertex)?;
        let group0 = self.write_instanced_group0(gb_surf, frame);
        let group1 =
            self.get_or_build_spkg_group1(uploaded, gb_surf, &compiled, batch, base_vertex, None)?;
        Some(NativeGbufferStep {
            pipeline: Arc::clone(&compiled.pipeline),
            group0,
            group1,
            vertex_buffer: vertex_buffer.into_option(),
            mrt,
        })
    }

    fn resolve_step_vertex_buffer(
        &self,
        uploaded: &super::Uploaded,
        surf: &SpkgSurface,
        batch: usize,
        base_vertex: i32,
    ) -> Option<StepVertexBuffer> {
        let Some(layout) = surf
            .binding
            .vertex_layout
            .as_ref()
            .filter(|l| !l.slots.is_empty())
        else {
            return Some(StepVertexBuffer::Standard);
        };
        uploaded
            .spkg_vertices
            .get_or_create(self, batch, base_vertex, layout)
            .map(StepVertexBuffer::CoPacked)
    }
}

pub(super) fn surviving_instance_models(
    instances: &[InstanceInput],
    frustum: &crate::camera::Frustum,
) -> Vec<Mat4> {
    if instances.is_empty() {
        return Vec::new();
    }
    let max_proto = instances.iter().map(|i| i.prototype).max().unwrap_or(0);
    let mut by_proto: Vec<Vec<Mat4>> = vec![Vec::new(); max_proto + 1];
    for inst in instances {
        let visible = match inst.world_bounds {
            Some(bounds) => frustum.intersects_bounds(bounds),
            None => true,
        };
        if visible {
            by_proto[inst.prototype].push(inst.model);
        }
    }
    by_proto.into_iter().flatten().collect()
}

fn compile_spkg_pipeline(
    device: &Device,
    group0_layout: &BindGroupLayout,
    binding: &NativeShaderBinding,
    key: SpkgPipelineKey,
) -> Option<Arc<SpkgCompiledPipeline>> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let vs_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("ddon-render spkg vs"),
        source: wgpu::ShaderSource::Wgsl(binding.vs_wgsl.as_ref().into()),
    });
    let ps_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("ddon-render spkg ps"),
        source: wgpu::ShaderSource::Wgsl(binding.ps_wgsl.as_ref().into()),
    });
    let mut parsed_samplers = parse_wgsl_samplers(&binding.vs_wgsl, &binding.ps_wgsl);
    for (slot, role) in &binding.sampler_roles {
        if matches!(
            role,
            NativeSamplerRole::MatrixMap | NativeSamplerRole::DepthMap
        ) && let Some(dim) = parsed_samplers.get_mut(slot)
        {
            *dim = SpkgSamplerDim::D2Unfilterable;
        }
    }
    let used_samplers: Vec<(u8, SpkgSamplerDim)> = parsed_samplers.into_iter().collect();
    let group1_layout = build_group1_layout(device, &used_samplers);
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("ddon-render spkg pipeline"),
        bind_group_layouts: &[Some(group0_layout), Some(&group1_layout)],
        immediate_size: 0,
    });
    let vertex_attrs = SpkgVertexAttributes::from_binding(binding, VERTEX_BYTES);
    let vertex_buffers = [Some(vertex_attrs.buffer_layout())];
    let pipeline = build_render_pipeline(
        device,
        &PipelineSpec {
            label: "ddon-render spkg",
            layout: &pipeline_layout,
            vertex_module: &vs_module,
            vertex_entry: "main",
            vertex_buffers: &vertex_buffers,
            fragment_module: &ps_module,
            fragment_entry: "main",
            topology: PrimitiveTopology::TriangleList,
            front_face: FrontFace::Ccw,
            cull_mode: match key.cull_mode {
                CullMode::Back => Some(Face::Back),
                CullMode::None => None,
            },
            depth: Some(DepthSpec::from_state(key.depth)),
            sample_count: key.sample_count,
            alpha_to_coverage: key.alpha_to_coverage,
            color_format: key.target_format,
            extra_color_format: key.extra_color_format,
            blend: Some(wgpu_blend_state(key.blend)),
        },
    );
    if now(scope.pop()).flatten().is_some() {
        return None;
    }
    let _ = (SPKG_INT_UNIFORM_BYTES, SPKG_BOOL_UNIFORM_BYTES);
    Some(Arc::new(SpkgCompiledPipeline {
        key,
        pipeline: Arc::new(pipeline),
        group1_layout,
        used_samplers,
    }))
}

/// Scans `vs` and `ps` WGSL modules for `@group(1) @binding(N)` declarations so the `Group 1`
/// layout matches every declared DX9 sampler `s0..s15`.
fn parse_wgsl_samplers(vs: &str, ps: &str) -> BTreeMap<u8, SpkgSamplerDim> {
    let mut out = BTreeMap::new();
    for src in [vs, ps] {
        for line in src.lines() {
            let trimmed = line.trim();
            if !trimmed.contains("@group(") || !trimmed.contains("@binding(") {
                continue;
            }
            let Some(group) = parse_attr_u32(trimmed, "@group(") else {
                continue;
            };
            if group != 1 {
                continue;
            }
            let Some(binding) = parse_attr_u32(trimmed, "@binding(") else {
                continue;
            };
            let slot = binding / 2;
            let Ok(slot_u8) = u8::try_from(slot) else {
                continue;
            };
            if slot_u8 >= 16 {
                continue;
            }
            if binding.is_multiple_of(2) {
                let dim = if trimmed.contains("texture_cube") {
                    SpkgSamplerDim::Cube
                } else if trimmed.contains("texture_3d") {
                    SpkgSamplerDim::D3
                } else if trimmed.contains("texture_1d") {
                    SpkgSamplerDim::D1
                } else {
                    SpkgSamplerDim::D2
                };
                out.insert(slot_u8, dim);
            } else {
                out.entry(slot_u8).or_insert(SpkgSamplerDim::D2);
            }
        }
    }
    out
}

fn parse_attr_u32(line: &str, prefix: &str) -> Option<u32> {
    let pos = line.find(prefix)?;
    let rest = line.get(pos + prefix.len()..)?.trim_start();
    let end = rest.find(|c: char| !c.is_ascii_digit())?;
    rest.get(..end)?.parse::<u32>().ok()
}
