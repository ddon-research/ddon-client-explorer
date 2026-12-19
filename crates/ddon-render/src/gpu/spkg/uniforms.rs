//! Native `.spkg` uniform buffers, `Group 0`/`Group 1` binding, `tMatrixMap` GPU skinning
//! textures, and neutral engine fallback textures.

use super::super::pipelines::layout;
use super::super::{COLOR, Renderer, Uploaded};
use super::{SpkgCompiledPipeline, SpkgPipelineKey, SpkgSamplerDim};
use crate::RenderError;
use crate::camera::Camera;
use crate::plan::{ScenePlan, sampler_index};
use crate::scene::{
    FloatConstantStageCache, Material, NativeFrameMatrices, NativeFrameUniforms, NativeSamplerRole,
    NativeShaderBinding, SPKG_BOOL_UNIFORM_BYTES, SPKG_FLOAT_UNIFORM_BYTES, SPKG_INT_UNIFORM_BYTES,
    Sampler, Scene, Wrap, encode_matrix_map_texels,
};
use glam::Mat4;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, RwLock};
use wgpu::{
    BindGroup, BindGroupLayout, BindGroupLayoutEntry, BindingType, Buffer, BufferUsages, Device,
    ShaderStages, Texture, TextureFormat, TextureView, TextureViewDimension,
};

pub(super) const DEFAULT_SAMPLER: Sampler = Sampler {
    wrap_u: Wrap::Repeat,
    wrap_v: Wrap::Repeat,
    linear: true,
};

struct SpkgConstantStaging {
    vs: [u8; SPKG_FLOAT_UNIFORM_BYTES],
    ps: [u8; SPKG_FLOAT_UNIFORM_BYTES],
}

/// Reusable GPU uniform buffers and `Group 0` bind group for per-instance `uses_world` draws.
pub(super) struct InstancedGroup0Slot {
    vs_c_buffer: Buffer,
    ps_c_buffer: Buffer,
    i_buffer: Buffer,
    b_buffer: Buffer,
    last_i_bytes: [u8; SPKG_INT_UNIFORM_BYTES],
    last_b_bytes: [u8; SPKG_BOOL_UNIFORM_BYTES],
    pub(super) group0: Arc<BindGroup>,
}

type SpkgGroup1Cache = RwLock<HashMap<(SpkgPipelineKey, Option<usize>), Arc<BindGroup>>>;

/// Uploaded per-material native `.spkg` uniform buffers, pre-packed constant caches, resolved
/// texture views, and cached `Group 1` bind groups.
pub(in crate::gpu) struct SpkgSurface {
    pub(super) binding: NativeShaderBinding,
    pub(super) vs_c_buffer: Buffer,
    pub(super) ps_c_buffer: Buffer,
    pub(super) group0: Arc<BindGroup>,
    pub(super) sampler_views: BTreeMap<u8, (TextureView, Sampler, usize)>,
    vs_constants: FloatConstantStageCache,
    ps_constants: FloatConstantStageCache,
    i_bytes: [u8; SPKG_INT_UNIFORM_BYTES],
    b_bytes: [u8; SPKG_BOOL_UNIFORM_BYTES],
    staging: Mutex<Box<SpkgConstantStaging>>,
    group1_cache: SpkgGroup1Cache,
}

impl SpkgSurface {
    pub(super) fn patch_constants_with<R>(
        &self,
        frame: &NativeFrameUniforms,
        f: impl FnOnce(
            &[u8; SPKG_FLOAT_UNIFORM_BYTES],
            &[u8; SPKG_FLOAT_UNIFORM_BYTES],
            &[u8; SPKG_INT_UNIFORM_BYTES],
            &[u8; SPKG_BOOL_UNIFORM_BYTES],
        ) -> R,
    ) -> R {
        let mut guard = self.staging.lock().unwrap_or_else(PoisonError::into_inner);
        self.vs_constants.patch_into(frame, &mut guard.vs);
        self.ps_constants.patch_into(frame, &mut guard.ps);
        f(&guard.vs, &guard.ps, &self.i_bytes, &self.b_bytes)
    }

    pub(super) fn write_float_constants(&self, queue: &wgpu::Queue, frame: &NativeFrameUniforms) {
        self.patch_constants_with(frame, |vs, ps, _, _| {
            queue.write_buffer(&self.vs_c_buffer, 0, vs);
            queue.write_buffer(&self.ps_c_buffer, 0, ps);
        });
    }

    pub(in crate::gpu) fn invalidate_group1(&self) {
        self.group1_cache
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

/// Per-scene `Rgba32Float` `tMatrixMap` GPU skinning textures and draw-to-skin mapping.
#[derive(Default)]
pub(in crate::gpu) struct SpkgSkinMaps {
    pub(super) joint_capacity: usize,
    per_skin: Vec<Texture>,
    per_skin_views: Vec<TextureView>,
    identity_view: Option<TextureView>,
    draw_skins: HashMap<(usize, i32), usize>,
}

impl SpkgSkinMaps {
    pub(in crate::gpu) fn new(renderer: &Renderer, scene: &Scene, plan: &ScenePlan) -> Self {
        if scene.skins.is_empty() {
            return Self::default();
        }
        let joint_capacity = scene
            .skins
            .iter()
            .map(|s| s.joints.len())
            .max()
            .unwrap_or(0)
            .max(1);
        let evaluated = scene.pose_from_skin0_worlds(None);
        let mut per_skin = Vec::with_capacity(scene.skins.len());
        let mut per_skin_views = Vec::with_capacity(scene.skins.len());
        for (skin_idx, skin) in scene.skins.iter().enumerate() {
            let mats = evaluated
                .skin_matrices
                .get(skin_idx)
                .map_or_else(|| skin.skin_matrices(&[]), Clone::clone);
            let (tex, view) = create_matrix_map_texture(renderer, joint_capacity, &mats);
            per_skin.push(tex);
            per_skin_views.push(view);
        }
        let mut draw_skins = HashMap::new();
        let valid_draws = scene
            .draws
            .iter()
            .filter(|d| d.material < scene.materials.len());
        for (draw, slice) in valid_draws.zip(&plan.meshes) {
            if let Some(ds) = draw.skin.as_ref() {
                draw_skins.insert((slice.batch, slice.base_vertex), ds.skin);
            }
        }
        let (_, identity_view) = create_matrix_map_texture(renderer, joint_capacity, &[]);
        Self {
            joint_capacity,
            per_skin,
            per_skin_views,
            identity_view: Some(identity_view),
            draw_skins,
        }
    }

    pub(super) fn skin_index_for_draw(&self, batch: usize, base_vertex: i32) -> Option<usize> {
        self.draw_skins
            .get(&(batch, base_vertex))
            .copied()
            .filter(|&idx| idx < self.per_skin_views.len())
    }

    pub(super) fn view_for_skin<'a>(
        &'a self,
        renderer: &'a Renderer,
        skin_idx: Option<usize>,
    ) -> &'a TextureView {
        if let Some(idx) = skin_idx
            && let Some(view) = self.per_skin_views.get(idx)
        {
            return view;
        }
        if let Some(view) = &self.identity_view {
            return view;
        }
        renderer.spkg.identity_matrix_map(renderer)
    }

    pub(in crate::gpu) fn update_pose(
        &self,
        renderer: &Renderer,
        scene: &Scene,
        joint_worlds: &[Mat4],
    ) {
        if self.per_skin.is_empty() {
            return;
        }
        let eval = if joint_worlds.is_empty() {
            scene.pose_from_skin0_worlds(None)
        } else {
            scene.pose_from_skin0_worlds(Some(joint_worlds))
        };
        for (tex, mats) in self.per_skin.iter().zip(&eval.skin_matrices) {
            write_matrix_map_texels(renderer, tex, self.joint_capacity, mats);
        }
    }
}

/// Lazy fallback views and nearest non-filtering sampler shared across native `.spkg` draws.
pub(super) struct SpkgFallbacks {
    white_cube: OnceLock<TextureView>,
    white_3d: OnceLock<TextureView>,
    white_1d: OnceLock<TextureView>,
    light_accum_neutral: OnceLock<TextureView>,
    identity_matrix_map: OnceLock<TextureView>,
    non_filtering_sampler: OnceLock<wgpu::Sampler>,
}

impl SpkgFallbacks {
    pub(super) const fn new() -> Self {
        Self {
            white_cube: OnceLock::new(),
            white_3d: OnceLock::new(),
            white_1d: OnceLock::new(),
            light_accum_neutral: OnceLock::new(),
            identity_matrix_map: OnceLock::new(),
            non_filtering_sampler: OnceLock::new(),
        }
    }

    pub(super) fn non_filtering_sampler(&self, device: &Device) -> &wgpu::Sampler {
        self.non_filtering_sampler.get_or_init(|| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("ddon-render spkg non-filtering"),
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                address_mode_w: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Nearest,
                min_filter: wgpu::FilterMode::Nearest,
                mipmap_filter: wgpu::MipmapFilterMode::Nearest,
                ..wgpu::SamplerDescriptor::default()
            })
        })
    }

    pub(super) fn identity_matrix_map(&self, renderer: &Renderer) -> &TextureView {
        self.identity_matrix_map
            .get_or_init(|| create_matrix_map_texture(renderer, 1, &[]).1)
    }

    pub(super) fn light_accum_neutral(&self, renderer: &Renderer) -> &TextureView {
        self.light_accum_neutral
            .get_or_init(|| create_1x1_rgba8_unorm(renderer, [204, 204, 204, 64]))
    }

    pub(super) fn fallback_view<'a>(
        &'a self,
        renderer: &'a Renderer,
        dim: SpkgSamplerDim,
    ) -> Result<&'a TextureView, RenderError> {
        match dim {
            SpkgSamplerDim::D2 => renderer.white_view(),
            SpkgSamplerDim::D2Unfilterable => Ok(self.identity_matrix_map(renderer)),
            SpkgSamplerDim::Cube => Ok(self
                .white_cube
                .get_or_init(|| create_fallback_cube(renderer))),
            SpkgSamplerDim::D3 => Ok(self.white_3d.get_or_init(|| create_fallback_3d(renderer))),
            SpkgSamplerDim::D1 => Ok(self.white_1d.get_or_init(|| create_fallback_1d(renderer))),
        }
    }
}

impl Renderer {
    pub(in crate::gpu) fn create_spkg_surfaces(
        &self,
        materials: &[Material],
        textures: &[Option<TextureView>],
    ) -> Result<Vec<Option<SpkgSurface>>, RenderError> {
        let mut out = Vec::with_capacity(materials.len());
        let mut white_cache: Option<&TextureView> = None;
        let initial_frame = NativeFrameUniforms::from_matrices(NativeFrameMatrices::from_camera(
            &Camera::fit(crate::plan::EMPTY_BOUNDS, 1.0),
            Mat4::IDENTITY,
        ));
        for material in materials {
            let Some(binding) = material.native_shader.as_ref() else {
                out.push(None);
                continue;
            };
            let vs_constants = binding.vs_float_constant_cache();
            let ps_constants = binding.ps_float_constant_cache();
            let mut vs_c_bytes = *vs_constants.base_bytes();
            let mut ps_c_bytes = *ps_constants.base_bytes();
            vs_constants.patch_into(&initial_frame, &mut vs_c_bytes);
            ps_constants.patch_into(&initial_frame, &mut ps_c_bytes);
            let i_bytes = binding.pack_int_constants();
            let b_bytes = binding.pack_bool_constants();
            let vs_c_buffer = self.buffer_aligned(&vs_c_bytes, BufferUsages::UNIFORM);
            let ps_c_buffer = self.buffer_aligned(&ps_c_bytes, BufferUsages::UNIFORM);
            let i_buffer = self.buffer_aligned(&i_bytes, BufferUsages::UNIFORM);
            let b_buffer = self.buffer_aligned(&b_bytes, BufferUsages::UNIFORM);
            let group0 = self.create_spkg_group0(
                "ddon-render spkg group0",
                &vs_c_buffer,
                &ps_c_buffer,
                &i_buffer,
                &b_buffer,
            );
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
                vs_c_buffer,
                ps_c_buffer,
                group0,
                sampler_views,
                vs_constants,
                ps_constants,
                i_bytes,
                b_bytes,
                staging: Mutex::new(Box::new(SpkgConstantStaging {
                    vs: vs_c_bytes,
                    ps: ps_c_bytes,
                })),
                group1_cache: RwLock::new(HashMap::new()),
            }));
        }
        Ok(out)
    }

    pub(super) fn write_instanced_group0(
        &self,
        surf: &SpkgSurface,
        frame: &NativeFrameUniforms,
    ) -> Arc<BindGroup> {
        let mut pool = self
            .spkg
            .instanced_group0_pool
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let slot_idx = pool
            .iter()
            .position(|slot| Arc::strong_count(&slot.group0) == 1)
            .unwrap_or_else(|| {
                pool.push(self.alloc_instanced_group0_slot());
                pool.len() - 1
            });
        let slot = &mut pool[slot_idx];
        surf.patch_constants_with(frame, |vs, ps, i_bytes, b_bytes| {
            self.queue.write_buffer(&slot.vs_c_buffer, 0, vs);
            self.queue.write_buffer(&slot.ps_c_buffer, 0, ps);
            if slot.last_i_bytes != *i_bytes {
                self.queue.write_buffer(&slot.i_buffer, 0, i_bytes);
                slot.last_i_bytes = *i_bytes;
            }
            if slot.last_b_bytes != *b_bytes {
                self.queue.write_buffer(&slot.b_buffer, 0, b_bytes);
                slot.last_b_bytes = *b_bytes;
            }
        });
        Arc::clone(&slot.group0)
    }

    fn alloc_instanced_group0_slot(&self) -> InstancedGroup0Slot {
        let zero_f = [0u8; SPKG_FLOAT_UNIFORM_BYTES];
        let zero_i = [0u8; SPKG_INT_UNIFORM_BYTES];
        let zero_b = [0u8; SPKG_BOOL_UNIFORM_BYTES];
        let vs_c_buffer = self.buffer_aligned(&zero_f, BufferUsages::UNIFORM);
        let ps_c_buffer = self.buffer_aligned(&zero_f, BufferUsages::UNIFORM);
        let i_buffer = self.buffer_aligned(&zero_i, BufferUsages::UNIFORM);
        let b_buffer = self.buffer_aligned(&zero_b, BufferUsages::UNIFORM);
        let group0 = self.create_spkg_group0(
            "ddon-render spkg instanced group0",
            &vs_c_buffer,
            &ps_c_buffer,
            &i_buffer,
            &b_buffer,
        );
        InstancedGroup0Slot {
            vs_c_buffer,
            ps_c_buffer,
            i_buffer,
            b_buffer,
            last_i_bytes: zero_i,
            last_b_bytes: zero_b,
            group0,
        }
    }

    fn create_spkg_group0(
        &self,
        label: &'static str,
        vs_c_buffer: &Buffer,
        ps_c_buffer: &Buffer,
        i_buffer: &Buffer,
        b_buffer: &Buffer,
    ) -> Arc<BindGroup> {
        Arc::new(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.spkg.group0_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: vs_c_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: i_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: b_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: ps_c_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: i_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: b_buffer.as_entire_binding(),
                },
            ],
        }))
    }

    pub(super) fn get_or_build_spkg_group1(
        &self,
        uploaded: &Uploaded,
        surf: &SpkgSurface,
        compiled: &SpkgCompiledPipeline,
        batch: usize,
        base_vertex: i32,
    ) -> Option<Arc<BindGroup>> {
        let skin_idx = uploaded
            .spkg_skin_maps
            .skin_index_for_draw(batch, base_vertex);
        let cache_key = (compiled.key, skin_idx);
        if let Some(cached) = surf
            .group1_cache
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cache_key)
            .cloned()
        {
            return Some(cached);
        }
        let mut resolved: Vec<(u32, &TextureView, &wgpu::Sampler)> =
            Vec::with_capacity(compiled.used_samplers.len());
        let non_filtering = self.spkg.fallbacks.non_filtering_sampler(&self.device);
        let default_samp = self.sampler(DEFAULT_SAMPLER, sampler_index(DEFAULT_SAMPLER));
        for &(slot, dim) in &compiled.used_samplers {
            let binding_base = u32::from(slot) * 2;
            let role = surf.binding.sampler_roles.get(&slot).copied();
            let (view, sampler) = match (dim, role) {
                (SpkgSamplerDim::D2Unfilterable, _) | (_, Some(NativeSamplerRole::MatrixMap)) => (
                    uploaded.spkg_skin_maps.view_for_skin(self, skin_idx),
                    non_filtering,
                ),
                (SpkgSamplerDim::D2, Some(NativeSamplerRole::LightAccumulation0)) => {
                    (self.spkg.fallbacks.light_accum_neutral(self), default_samp)
                }
                (SpkgSamplerDim::D2, Some(NativeSamplerRole::LightMaskWhite)) => {
                    (self.white_view().ok()?, default_samp)
                }
                (SpkgSamplerDim::D2, _) => {
                    if let Some((view, samp, idx)) = surf.sampler_views.get(&slot) {
                        (view, self.sampler(*samp, *idx))
                    } else {
                        (
                            self.spkg.fallbacks.fallback_view(self, dim).ok()?,
                            default_samp,
                        )
                    }
                }
                _ => (
                    self.spkg.fallbacks.fallback_view(self, dim).ok()?,
                    default_samp,
                ),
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
        let bg = Arc::new(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ddon-render spkg group1"),
            layout: &compiled.group1_layout,
            entries: &entries,
        }));
        let mut guard = surf
            .group1_cache
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        Some(Arc::clone(guard.entry(cache_key).or_insert(bg)))
    }
}

pub(super) fn build_group1_layout(
    device: &Device,
    used_samplers: &[(u8, SpkgSamplerDim)],
) -> BindGroupLayout {
    let mut entries = Vec::with_capacity(used_samplers.len() * 2);
    for &(slot, dim) in used_samplers {
        let b = u32::from(slot) * 2;
        let filterable = dim != SpkgSamplerDim::D2Unfilterable;
        entries.push(BindGroupLayoutEntry {
            binding: b,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: dim.wgpu_dim(),
                multisampled: false,
            },
            count: None,
        });
        entries.push(BindGroupLayoutEntry {
            binding: b + 1,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: BindingType::Sampler(if filterable {
                wgpu::SamplerBindingType::Filtering
            } else {
                wgpu::SamplerBindingType::NonFiltering
            }),
            count: None,
        });
    }
    layout(device, "ddon-render spkg group1", &entries)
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

fn create_matrix_map_texture(
    renderer: &Renderer,
    joint_capacity: usize,
    mats: &[Mat4],
) -> (Texture, TextureView) {
    let cap = joint_capacity.max(1);
    let width = u32::try_from(cap.saturating_mul(3)).unwrap_or(3);
    let tex = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ddon-render spkg tMatrixMap"),
        size: wgpu::Extent3d {
            width,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    write_matrix_map_texels(renderer, &tex, cap, mats);
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    (tex, view)
}

fn write_matrix_map_texels(
    renderer: &Renderer,
    tex: &Texture,
    joint_capacity: usize,
    mats: &[Mat4],
) {
    let cap = joint_capacity.max(1);
    let mut padded = Vec::with_capacity(cap);
    for idx in 0..cap {
        padded.push(mats.get(idx).copied().unwrap_or(Mat4::IDENTITY));
    }
    let (width, texels) = encode_matrix_map_texels(&padded);
    let mut bytes = Vec::with_capacity(texels.len().saturating_mul(16));
    for texel in texels {
        for f in texel {
            bytes.extend_from_slice(&f.to_le_bytes());
        }
    }
    renderer.queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width.saturating_mul(16)),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
}

fn create_1x1_rgba8_unorm(renderer: &Renderer, rgba: [u8; 4]) -> TextureView {
    let tex = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ddon-render spkg fallback 2d unorm"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TextureFormat::Rgba8Unorm,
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
        &rgba,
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
    tex.create_view(&wgpu::TextureViewDescriptor::default())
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
