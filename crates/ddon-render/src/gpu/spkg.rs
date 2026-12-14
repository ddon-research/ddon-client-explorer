//! Native `.spkg` shader pipeline cache, DX9 constant buffer packing, and `Group 0`/`Group 1` binding.

use super::pipelines::{layout, sampler_entry, uniform, wgpu_blend_state};
use super::{COLOR, DEPTH, Renderer, SAMPLES, now};
use crate::RenderError;
use crate::camera::Camera;
use crate::plan::{
    CullMode, DrawList, DrawPass, InstanceInput, InstancedDrawList, PipelineKey, VERTEX_BYTES,
    sampler_index,
};
use crate::scene::{
    BlendMode, Material, NativeFrameMatrices, NativeShaderBinding, NativeVertexAttrKind,
    SPKG_BOOL_UNIFORM_BYTES, SPKG_FLOAT_UNIFORM_BYTES, SPKG_INT_UNIFORM_BYTES, Sampler,
    ShadingTier, Wrap,
};
use glam::Mat4;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, OnceLock, PoisonError, RwLock};
use wgpu::{
    BindGroup, BindGroupLayout, BindGroupLayoutEntry, BindingType, Buffer, BufferUsages,
    ColorTargetState, ColorWrites, CompareFunction, DepthStencilState, Device, Face, FragmentState,
    FrontFace, MultisampleState, PrimitiveState, PrimitiveTopology, RenderPipeline, ShaderStages,
    TextureView, TextureViewDimension, VertexAttribute, VertexBufferLayout, VertexFormat,
    VertexState, VertexStepMode,
};

const DEFAULT_SAMPLER: Sampler = Sampler {
    wrap_u: Wrap::Repeat,
    wrap_v: Wrap::Repeat,
    linear: true,
};

/// Cache key for a compiled native `.spkg` [`RenderPipeline`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct SpkgPipelineKey {
    pub shader_id: u64,
    pub blend: BlendMode,
    pub depth_test: bool,
    pub depth_write: bool,
    pub cull_mode: CullMode,
    pub alpha_to_coverage: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SpkgSamplerDim {
    D1,
    D2,
    D3,
    Cube,
}

impl SpkgSamplerDim {
    const fn wgpu_dim(self) -> TextureViewDimension {
        match self {
            Self::D1 => TextureViewDimension::D1,
            Self::D2 => TextureViewDimension::D2,
            Self::D3 => TextureViewDimension::D3,
            Self::Cube => TextureViewDimension::Cube,
        }
    }
}

pub(super) struct SpkgCompiledPipeline {
    pub(super) pipeline: Arc<RenderPipeline>,
    pub(super) group1_layout: BindGroupLayout,
    pub(super) used_samplers: Vec<(u8, SpkgSamplerDim)>,
}

/// Thread-safe lazy cache of compiled native `.spkg` pipelines and fallback non-2D views.
pub(super) struct SpkgCache {
    pub(super) group0_layout: BindGroupLayout,
    pipelines: RwLock<HashMap<SpkgPipelineKey, Option<Arc<SpkgCompiledPipeline>>>>,
    white_cube: OnceLock<TextureView>,
    white_3d: OnceLock<TextureView>,
    white_1d: OnceLock<TextureView>,
}

impl SpkgCache {
    pub(super) fn new(device: &Device) -> Self {
        let group0_layout = layout(
            device,
            "ddon-render spkg group0",
            &[uniform(0), uniform(1), uniform(2)],
        );
        Self {
            group0_layout,
            pipelines: RwLock::new(HashMap::new()),
            white_cube: OnceLock::new(),
            white_3d: OnceLock::new(),
            white_1d: OnceLock::new(),
        }
    }

    pub(super) fn get_or_init(
        &self,
        device: &Device,
        binding: &NativeShaderBinding,
        key: PipelineKey,
    ) -> Option<Arc<SpkgCompiledPipeline>> {
        if !binding.forward_compatible
            || binding.vs_wgsl.is_empty()
            || binding.ps_wgsl.is_empty()
            || key.is_edges()
        {
            return None;
        }
        let spkg_key = SpkgPipelineKey {
            shader_id: binding.shader_id,
            blend: key.blend,
            depth_test: key.depth_test,
            depth_write: key.depth_write,
            cull_mode: key.cull_mode,
            alpha_to_coverage: key.alpha_to_coverage,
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

    fn fallback_view<'a>(
        &'a self,
        renderer: &'a Renderer,
        dim: SpkgSamplerDim,
    ) -> Result<&'a TextureView, RenderError> {
        match dim {
            SpkgSamplerDim::D2 => renderer.white_view(),
            SpkgSamplerDim::Cube => Ok(self
                .white_cube
                .get_or_init(|| create_fallback_cube(renderer))),
            SpkgSamplerDim::D3 => Ok(self.white_3d.get_or_init(|| create_fallback_3d(renderer))),
            SpkgSamplerDim::D1 => Ok(self.white_1d.get_or_init(|| create_fallback_1d(renderer))),
        }
    }
}

/// Uploaded per-material native `.spkg` uniform buffers and resolved texture views.
pub(super) struct SpkgSurface {
    pub(super) binding: NativeShaderBinding,
    pub(super) c_buffer: Buffer,
    pub(super) group0: Arc<BindGroup>,
    pub(super) sampler_views: BTreeMap<u8, (TextureView, Sampler, usize)>,
}

/// Resolved GPU pipeline and bind groups for one native `.spkg` draw step.
pub(super) struct NativeDrawStep {
    pub(super) pipeline: Arc<RenderPipeline>,
    pub(super) group0: Arc<BindGroup>,
    pub(super) group1: BindGroup,
}

impl Renderer {
    pub(super) fn create_spkg_surfaces(
        &self,
        materials: &[Material],
        textures: &[Option<TextureView>],
    ) -> Result<Vec<Option<SpkgSurface>>, RenderError> {
        let mut out = Vec::with_capacity(materials.len());
        let mut white_cache: Option<&TextureView> = None;
        for material in materials {
            let Some(binding) = material.native_shader.as_ref() else {
                out.push(None);
                continue;
            };
            let c_bytes = binding.pack_float_constants(&NativeFrameMatrices::from_camera(
                &Camera::fit(crate::plan::EMPTY_BOUNDS, 1.0),
                Mat4::IDENTITY,
            ));
            let i_bytes = binding.pack_int_constants();
            let b_bytes = binding.pack_bool_constants();
            let c_buffer = self.buffer_aligned(&c_bytes, BufferUsages::UNIFORM);
            let i_buffer = self.buffer_aligned(&i_bytes, BufferUsages::UNIFORM);
            let b_buffer = self.buffer_aligned(&b_bytes, BufferUsages::UNIFORM);
            let group0 = Arc::new(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ddon-render spkg group0"),
                layout: &self.spkg.group0_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: c_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: i_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: b_buffer.as_entire_binding(),
                    },
                ],
            }));
            let mut sampler_views = BTreeMap::new();
            for (&slot, &image_idx) in &binding.sampler_slots {
                let view = if let Some(view) = textures.get(image_idx).and_then(Option::as_ref) {
                    view.clone()
                } else {
                    let w = if let Some(v) = white_cache {
                        v
                    } else {
                        let v = self.white_view()?;
                        white_cache = Some(v);
                        v
                    };
                    w.clone()
                };
                let sampler = material_sampler_for_image(material, image_idx);
                sampler_views.insert(slot, (view, sampler, sampler_index(sampler)));
            }
            out.push(Some(SpkgSurface {
                binding: binding.clone(),
                c_buffer,
                group0,
                sampler_views,
            }));
        }
        Ok(out)
    }

    /// Prepares compiled native `.spkg` pipelines, updated `c#` constant buffers, and `Group 1`
    /// bind groups before beginning the render pass.
    pub(super) fn prepare_spkg_draws(
        &self,
        surfaces: &[Option<SpkgSurface>],
        draw_list: &DrawList,
        camera: &Camera,
    ) -> Vec<Option<NativeDrawStep>> {
        if draw_list.shading_tier != ShadingTier::NativeSpkg {
            return Vec::new();
        }
        let matrices = NativeFrameMatrices::from_camera(camera, Mat4::IDENTITY);
        let mut updated_materials = BTreeSet::new();
        let mut steps = Vec::with_capacity(draw_list.steps.len());
        for step in &draw_list.steps {
            if step.pass == DrawPass::Edges {
                steps.push(None);
                continue;
            }
            let Some(Some(surf)) = surfaces.get(step.material) else {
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
            if updated_materials.insert(step.material) {
                let c_bytes = surf.binding.pack_float_constants(&matrices);
                debug_assert_eq!(c_bytes.len(), SPKG_FLOAT_UNIFORM_BYTES);
                self.queue.write_buffer(&surf.c_buffer, 0, &c_bytes);
            }
            let Some(group1) = self.build_spkg_group1(surf, &compiled) else {
                steps.push(None);
                continue;
            };
            steps.push(Some(NativeDrawStep {
                pipeline: Arc::clone(&compiled.pipeline),
                group0: Arc::clone(&surf.group0),
                group1,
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
        camera: &Camera,
    ) -> Vec<Option<NativeDrawStep>> {
        if draw_list.shading_tier != ShadingTier::NativeSpkg {
            return Vec::new();
        }
        let mut steps = Vec::with_capacity(draw_list.steps.len());
        for step in &draw_list.steps {
            if step.pass == DrawPass::Edges {
                steps.push(None);
                continue;
            }
            let Some(Some(uploaded)) = prototypes.get(step.prototype) else {
                steps.push(None);
                continue;
            };
            let Some(Some(surf)) = uploaded.spkg_surfaces.get(step.material) else {
                steps.push(None);
                continue;
            };
            let uses_world = surf.binding.matrix_slots.uses_world();
            if uses_world && step.instance_count != 1 {
                steps.push(None);
                continue;
            }
            let Some(compiled) = self
                .spkg
                .get_or_init(&self.device, &surf.binding, step.pipeline)
            else {
                steps.push(None);
                continue;
            };
            let model = if uses_world {
                instance_models
                    .get(usize::try_from(step.first_instance).unwrap_or(usize::MAX))
                    .copied()
                    .unwrap_or(Mat4::IDENTITY)
            } else {
                Mat4::IDENTITY
            };
            let matrices = NativeFrameMatrices::from_camera(camera, model);
            let c_bytes = surf.binding.pack_float_constants(&matrices);
            let group0 = if uses_world {
                let c_buf = self.buffer_aligned(&c_bytes, BufferUsages::UNIFORM);
                let i_buf =
                    self.buffer_aligned(&surf.binding.pack_int_constants(), BufferUsages::UNIFORM);
                let b_buf =
                    self.buffer_aligned(&surf.binding.pack_bool_constants(), BufferUsages::UNIFORM);
                Arc::new(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("ddon-render spkg instanced group0"),
                    layout: &self.spkg.group0_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: c_buf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: i_buf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: b_buf.as_entire_binding(),
                        },
                    ],
                }))
            } else {
                self.queue.write_buffer(&surf.c_buffer, 0, &c_bytes);
                Arc::clone(&surf.group0)
            };
            let Some(group1) = self.build_spkg_group1(surf, &compiled) else {
                steps.push(None);
                continue;
            };
            steps.push(Some(NativeDrawStep {
                pipeline: Arc::clone(&compiled.pipeline),
                group0,
                group1,
            }));
        }
        steps
    }

    fn build_spkg_group1(
        &self,
        surf: &SpkgSurface,
        compiled: &SpkgCompiledPipeline,
    ) -> Option<BindGroup> {
        let mut resolved: Vec<(u32, &TextureView, &wgpu::Sampler)> =
            Vec::with_capacity(compiled.used_samplers.len());
        for &(slot, dim) in &compiled.used_samplers {
            let binding_base = u32::from(slot) * 2;
            let (view, sampler) = if let (SpkgSamplerDim::D2, Some((view, samp, idx))) =
                (dim, surf.sampler_views.get(&slot))
            {
                (view, self.sampler(*samp, *idx))
            } else {
                let fallback = self.spkg.fallback_view(self, dim).ok()?;
                (
                    fallback,
                    self.sampler(DEFAULT_SAMPLER, sampler_index(DEFAULT_SAMPLER)),
                )
            };
            resolved.push((binding_base, view, sampler));
        }
        let mut entries = Vec::with_capacity(resolved.len() * 2);
        for &(binding_base, view, sampler) in &resolved {
            entries.push(wgpu::BindGroupEntry {
                binding: binding_base,
                resource: wgpu::BindingResource::TextureView(view),
            });
            entries.push(wgpu::BindGroupEntry {
                binding: binding_base + 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            });
        }
        Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ddon-render spkg group1"),
            layout: &compiled.group1_layout,
            entries: &entries,
        }))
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

fn material_sampler_for_image(material: &Material, image_idx: usize) -> Sampler {
    let candidates = [
        material.texture,
        material.normal_texture,
        material.specular_texture,
        material.emissive_texture,
        material.extended.albedo_ex_texture,
        material.extended.normal_ex_texture,
        material.extended.albedo_blend_texture,
        material.extended.lightmap_texture,
    ];
    for tex in candidates.into_iter().flatten() {
        if tex.image == image_idx {
            return tex.sampler;
        }
    }
    DEFAULT_SAMPLER
}

fn build_group1_layout(device: &Device, used_samplers: &[(u8, SpkgSamplerDim)]) -> BindGroupLayout {
    let mut entries = Vec::with_capacity(used_samplers.len() * 2);
    for &(slot, dim) in used_samplers {
        let b = u32::from(slot) * 2;
        entries.push(BindGroupLayoutEntry {
            binding: b,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: dim.wgpu_dim(),
                multisampled: false,
            },
            count: None,
        });
        entries.push(sampler_entry(b + 1));
    }
    layout(device, "ddon-render spkg group1", &entries)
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
    let used_samplers: Vec<(u8, SpkgSamplerDim)> =
        parse_wgsl_samplers(&binding.vs_wgsl, &binding.ps_wgsl)
            .into_iter()
            .collect();
    let group1_layout = build_group1_layout(device, &used_samplers);
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("ddon-render spkg pipeline"),
        bind_group_layouts: &[Some(group0_layout), Some(&group1_layout)],
        immediate_size: 0,
    });
    let attributes = build_vertex_attributes(binding);
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ddon-render spkg"),
        layout: Some(&pipeline_layout),
        vertex: VertexState {
            module: &vs_module,
            entry_point: Some("main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(VertexBufferLayout {
                array_stride: VERTEX_BYTES,
                step_mode: VertexStepMode::Vertex,
                attributes: &attributes,
            })],
        },
        primitive: PrimitiveState {
            topology: PrimitiveTopology::TriangleList,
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
            module: &ps_module,
            entry_point: Some("main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(ColorTargetState {
                format: COLOR,
                blend: Some(wgpu_blend_state(key.blend)),
                write_mask: ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    if now(scope.pop()).flatten().is_some() {
        return None;
    }
    let _ = (SPKG_INT_UNIFORM_BYTES, SPKG_BOOL_UNIFORM_BYTES);
    Some(Arc::new(SpkgCompiledPipeline {
        pipeline: Arc::new(pipeline),
        group1_layout,
        used_samplers,
    }))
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

fn create_fallback_cube(renderer: &Renderer) -> TextureView {
    let tex = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ddon-render spkg fallback cube"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 6,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: COLOR,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for layer in 0..6 {
        renderer.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: layer,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &[255, 255, 255, 255],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
    }
    tex.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..Default::default()
    })
}

fn create_fallback_3d(renderer: &Renderer) -> TextureView {
    let tex = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ddon-render spkg fallback 3d"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: COLOR,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    renderer.queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &[255, 255, 255, 255],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    tex.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D3),
        ..Default::default()
    })
}

fn create_fallback_1d(renderer: &Renderer) -> TextureView {
    let tex = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ddon-render spkg fallback 1d"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D1,
        format: COLOR,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    renderer.queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &[255, 255, 255, 255],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    tex.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D1),
        ..Default::default()
    })
}
