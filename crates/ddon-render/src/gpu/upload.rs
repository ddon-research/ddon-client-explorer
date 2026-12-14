//! A scene's images, materials and triangles uploaded onto the device from planned data.

use super::Renderer;
use crate::RenderError;
use crate::plan::{
    CompressedImagePlan, FRAME_BYTES, ImageKind, ImagePlan, ReadbackLayout, SURFACE_BYTES,
    SurfacePlan, SurfaceTextureSlots, edges_bytes, pack_surface_uniform,
};
use crate::scene::{
    CompressedFormat, CompressedImage, Image, Material, MaterialPatch, Sampler, UvTransform, Wrap,
};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use wgpu::{BindGroup, Buffer, BufferUsages, CommandEncoder, Texture, TextureFormat, TextureView};

/// Live per-material GPU state enabling in-place uniform and texture hot-swaps.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent optional texture slot presence flags"
)]
pub(super) struct SurfaceState {
    pub(super) material: Material,
    pub(super) uniform_offset: u64,
    pub(super) base_transform: Option<UvTransform>,
    pub(super) has_normal: bool,
    pub(super) has_specular: bool,
    pub(super) has_emissive: bool,
    pub(super) has_albedo_ex: bool,
    pub(super) has_normal_ex: bool,
    pub(super) has_albedo_blend: bool,
    pub(super) has_lightmap: bool,
    pub(super) base_view: TextureView,
    pub(super) normal_view: TextureView,
    pub(super) specular_view: TextureView,
    pub(super) emissive_view: TextureView,
    pub(super) albedo_ex_view: TextureView,
    pub(super) normal_ex_view: TextureView,
    pub(super) albedo_blend_view: TextureView,
    pub(super) lightmap_view: TextureView,
    pub(super) base_sampler: Sampler,
    pub(super) base_sampler_slot: usize,
    pub(super) normal_sampler: Sampler,
    pub(super) normal_sampler_slot: usize,
    pub(super) specular_sampler: Sampler,
    pub(super) specular_sampler_slot: usize,
    pub(super) emissive_sampler: Sampler,
    pub(super) emissive_sampler_slot: usize,
    pub(super) albedo_ex_sampler: Sampler,
    pub(super) albedo_ex_sampler_slot: usize,
    pub(super) normal_ex_sampler: Sampler,
    pub(super) normal_ex_sampler_slot: usize,
    pub(super) albedo_blend_sampler: Sampler,
    pub(super) albedo_blend_sampler_slot: usize,
    pub(super) lightmap_sampler: Sampler,
    pub(super) lightmap_sampler_slot: usize,
}

impl SurfaceState {
    pub(super) fn slots(&self) -> SurfaceTextureSlots {
        SurfaceTextureSlots {
            base_transform: self.base_transform,
            has_normal: self.has_normal,
            has_specular: self.has_specular,
            has_emissive: self.has_emissive,
            has_albedo_ex: self.has_albedo_ex,
            has_normal_ex: self.has_normal_ex,
            has_albedo_blend: self.has_albedo_blend,
            has_lightmap: self.has_lightmap,
        }
    }
}

/// Uploaded surface uniform buffer, bind groups, and live material state.
pub(super) struct UploadedSurfaces {
    pub(super) uniform_buffer: Option<Buffer>,
    pub(super) bind_groups: Vec<BindGroup>,
    pub(super) states: Vec<SurfaceState>,
}

/// Reusable GPU texture cache keyed by `(content_hash, ImageKind)` so repeated stage models
/// share uploaded textures.
#[derive(Default)]
pub struct TextureCache {
    views: HashMap<(u64, u8), TextureView>,
    shared: usize,
}

impl TextureCache {
    /// Creates an empty texture cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of distinct texture views stored in the cache.
    #[must_use]
    pub fn len(&self) -> usize {
        self.views.len()
    }

    /// Whether the cache stores no texture views.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.views.is_empty()
    }

    /// How many texture uploads were satisfied by a cache hit.
    #[must_use]
    pub const fn hits(&self) -> usize {
        self.shared
    }

    /// Drops every cached texture view.
    pub fn clear(&mut self) {
        self.views.clear();
        self.shared = 0;
    }
}

fn kind_tag(kind: ImageKind) -> u8 {
    match kind {
        ImageKind::ColorSrgb => 0,
        ImageKind::DataLinear => 1,
    }
}

fn hash_rgba_image(image: &Image) -> u64 {
    let mut hasher = DefaultHasher::new();
    (image.width, image.height, &image.pixels).hash(&mut hasher);
    hasher.finish()
}

fn hash_compressed_image(image: &CompressedImage) -> u64 {
    let mut hasher = DefaultHasher::new();
    (image.width, image.height, image.format, &image.mips).hash(&mut hasher);
    hasher.finish()
}

const fn wgpu_bc_format(format: CompressedFormat) -> TextureFormat {
    match format {
        CompressedFormat::Bc1Unorm => TextureFormat::Bc1RgbaUnorm,
        CompressedFormat::Bc1UnormSrgb => TextureFormat::Bc1RgbaUnormSrgb,
        CompressedFormat::Bc2Unorm => TextureFormat::Bc2RgbaUnorm,
        CompressedFormat::Bc2UnormSrgb => TextureFormat::Bc2RgbaUnormSrgb,
        CompressedFormat::Bc3Unorm => TextureFormat::Bc3RgbaUnorm,
        CompressedFormat::Bc3UnormSrgb => TextureFormat::Bc3RgbaUnormSrgb,
        CompressedFormat::Bc4Unorm => TextureFormat::Bc4RUnorm,
        CompressedFormat::Bc5Unorm => TextureFormat::Bc5RgUnorm,
        CompressedFormat::Bc5Snorm => TextureFormat::Bc5RgSnorm,
        CompressedFormat::Bc7Unorm => TextureFormat::Bc7RgbaUnorm,
        CompressedFormat::Bc7UnormSrgb => TextureFormat::Bc7RgbaUnormSrgb,
    }
}

impl Renderer {
    /// Uploads either `compressed` (direct BCn when supported, else software RGBA8 fallback) or
    /// `image` into a GPU [`TextureView`], reusing `cache` when provided.
    pub(super) fn upload_image(
        &self,
        image: &Image,
        compressed: Option<&CompressedImage>,
        kind: ImageKind,
        mut cache: Option<&mut TextureCache>,
    ) -> Option<TextureView> {
        let hash = compressed.map_or_else(|| hash_rgba_image(image), hash_compressed_image);
        let key = (hash, kind_tag(kind));
        if let Some(cache) = cache.as_deref_mut()
            && let Some(view) = cache.views.get(&key)
        {
            cache.shared += 1;
            return Some(view.clone());
        }
        let view = match compressed {
            Some(comp) => self.compressed_texture(comp, kind),
            None => self.texture(image, kind),
        }?;
        if let Some(cache) = cache {
            cache.views.insert(key, view.clone());
        }
        Some(view)
    }

    /// `compressed` as a sampled BCn texture when the device supports `TEXTURE_COMPRESSION_BC`,
    /// falling back to `compressed.fallback` RGBA8 upload otherwise.
    pub(super) fn compressed_texture(
        &self,
        image: &CompressedImage,
        kind: ImageKind,
    ) -> Option<TextureView> {
        if self.supports_bc()
            && let Some(plan) = CompressedImagePlan::build(
                image,
                kind,
                self.device.limits().max_texture_dimension_2d,
            )
        {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("ddon-render compressed image"),
                size: extent(plan.width, plan.height),
                mip_level_count: u32::try_from(plan.mips.len()).unwrap_or(1),
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu_bc_format(plan.format),
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            for (mip, bytes) in plan.mips.iter().zip(&image.mips) {
                self.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: mip.level,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytes,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(mip.bytes_per_row),
                        rows_per_image: Some(mip.blocks_y),
                    },
                    extent(mip.physical_width, mip.physical_height),
                );
            }
            return Some(texture.create_view(&wgpu::TextureViewDescriptor::default()));
        }
        let fallback = image.fallback.as_ref()?;
        let rgba = fallback().ok()?;
        self.texture(&rgba, kind)
    }

    /// `image` as a sampled texture with its mips in `kind`'s color space; `None` for one of
    /// no pixels, past the device's largest texture, or whose pixels do not fill it.
    pub(super) fn texture(&self, image: &Image, kind: ImageKind) -> Option<TextureView> {
        let plan = ImagePlan::build(image, self.device.limits().max_texture_dimension_2d)?;
        let format = match kind {
            ImageKind::ColorSrgb => super::COLOR,
            ImageKind::DataLinear => TextureFormat::Rgba8Unorm,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ddon-render image"),
            size: extent(plan.width, plan.height),
            mip_level_count: plan.mip_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.write_mip(&texture, 0, plan.width, plan.height, &image.pixels);
        for mip in &plan.downsampled {
            self.write_mip(&texture, mip.level, mip.width, mip.height, &mip.pixels);
        }
        Some(texture.create_view(&wgpu::TextureViewDescriptor::default()))
    }

    fn write_mip(&self, texture: &Texture, level: u32, width: u32, height: u32, pixels: &[u8]) {
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            extent(width, height),
        );
    }

    /// A one-pixel white texture, read where a material has none, cached on the renderer.
    pub(super) fn white_view(&self) -> Result<&TextureView, RenderError> {
        if let Some(view) = self.white.get() {
            return Ok(view);
        }
        let view = self
            .texture(
                &Image {
                    width: 1,
                    height: 1,
                    pixels: vec![u8::MAX; 4],
                },
                ImageKind::ColorSrgb,
            )
            .ok_or_else(|| RenderError::Device("a one-pixel texture was refused".to_owned()))?;
        let _ = self.white.set(view);
        self.white
            .get()
            .ok_or_else(|| RenderError::Device("a one-pixel texture was refused".to_owned()))
    }

    /// A one-pixel flat tangent-space normal `[128, 128, 255, 255]`, cached on the renderer.
    fn flat_normal_view(&self) -> Result<&TextureView, RenderError> {
        if let Some(view) = self.flat_normal.get() {
            return Ok(view);
        }
        let view = self
            .texture(
                &Image {
                    width: 1,
                    height: 1,
                    pixels: vec![128, 128, 255, 255],
                },
                ImageKind::DataLinear,
            )
            .ok_or_else(|| {
                RenderError::Device("a one-pixel normal texture was refused".to_owned())
            })?;
        let _ = self.flat_normal.set(view);
        self.flat_normal
            .get()
            .ok_or_else(|| RenderError::Device("a one-pixel normal texture was refused".to_owned()))
    }

    /// The bind group and live state for each material in `materials`, sharing one packed uniform
    /// buffer and deduplicated samplers.
    pub(super) fn surfaces(
        &self,
        materials: &[Material],
        textures: &[Option<TextureView>],
    ) -> Result<UploadedSurfaces, RenderError> {
        let valid_images: Vec<bool> = textures.iter().map(Option::is_some).collect();
        let plan = SurfacePlan::build(
            materials,
            &valid_images,
            self.device.limits().min_uniform_buffer_offset_alignment,
        );
        if plan.surfaces.is_empty() {
            return Ok(UploadedSurfaces {
                uniform_buffer: None,
                bind_groups: Vec::new(),
                states: Vec::new(),
            });
        }
        let white = if plan.needs_white_fallback {
            Some(self.white_view()?)
        } else {
            None
        };
        let flat_normal = if plan.needs_normal_fallback {
            Some(self.flat_normal_view()?)
        } else {
            None
        };
        let uniform_buffer = self.buffer_aligned(&plan.uniform_bytes, BufferUsages::UNIFORM);
        let uniform_size = wgpu::BufferSize::new(u64::try_from(SURFACE_BYTES).unwrap_or(240));
        let mut bind_groups = Vec::with_capacity(plan.surfaces.len());
        let mut states = Vec::with_capacity(plan.surfaces.len());
        for (material, binding) in materials.iter().zip(&plan.surfaces) {
            let state = build_surface_state(material, binding, textures, white, flat_normal)?;
            bind_groups.push(self.surface_bind_group(&state, &uniform_buffer, uniform_size));
            states.push(state);
        }
        Ok(UploadedSurfaces {
            uniform_buffer: Some(uniform_buffer),
            bind_groups,
            states,
        })
    }

    pub(super) fn surface_bind_group(
        &self,
        state: &SurfaceState,
        uniform_buffer: &Buffer,
        uniform_size: Option<wgpu::BufferSize>,
    ) -> BindGroup {
        let base_sampler = self.sampler(state.base_sampler, state.base_sampler_slot);
        let normal_sampler = self.sampler(state.normal_sampler, state.normal_sampler_slot);
        let spec_sampler = self.sampler(state.specular_sampler, state.specular_sampler_slot);
        let emissive_sampler = self.sampler(state.emissive_sampler, state.emissive_sampler_slot);
        let albedo_ex_sampler = self.sampler(state.albedo_ex_sampler, state.albedo_ex_sampler_slot);
        let normal_ex_sampler = self.sampler(state.normal_ex_sampler, state.normal_ex_sampler_slot);
        let albedo_blend_sampler =
            self.sampler(state.albedo_blend_sampler, state.albedo_blend_sampler_slot);
        let lightmap_sampler = self.sampler(state.lightmap_sampler, state.lightmap_sampler_slot);
        let [e1, e2] = tex_sampler_entries(1, &state.base_view, base_sampler);
        let [e3, e4] = tex_sampler_entries(3, &state.normal_view, normal_sampler);
        let [e5, e6] = tex_sampler_entries(5, &state.specular_view, spec_sampler);
        let [e7, e8] = tex_sampler_entries(7, &state.emissive_view, emissive_sampler);
        let [e9, e10] = tex_sampler_entries(9, &state.albedo_ex_view, albedo_ex_sampler);
        let [e11, e12] = tex_sampler_entries(11, &state.normal_ex_view, normal_ex_sampler);
        let [e13, e14] = tex_sampler_entries(13, &state.albedo_blend_view, albedo_blend_sampler);
        let [e15, e16] = tex_sampler_entries(15, &state.lightmap_view, lightmap_sampler);
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ddon-render material"),
            layout: &self.surface_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: uniform_buffer,
                        offset: state.uniform_offset,
                        size: uniform_size,
                    }),
                },
                e1,
                e2,
                e3,
                e4,
                e5,
                e6,
                e7,
                e8,
                e9,
                e10,
                e11,
                e12,
                e13,
                e14,
                e15,
                e16,
            ],
        })
    }

    /// Updates `state` and `bind_group` in-place from `patch` without rebuilding geometry buffers.
    pub(super) fn apply_surface_patch(
        &self,
        uniform_buffer: &Buffer,
        state: &mut SurfaceState,
        bind_group: &mut BindGroup,
        patch: &MaterialPatch,
    ) -> Result<(), RenderError> {
        patch.apply_to(&mut state.material);
        let mut swapped = false;
        if let Some(image) = &patch.base_texture {
            state.base_view = self.upload_patch_texture(image, ImageKind::ColorSrgb)?;
            if state.base_transform.is_none() {
                state.base_transform = Some(
                    state
                        .material
                        .texture
                        .map_or(UvTransform::IDENTITY, |t| t.transform),
                );
            }
            swapped = true;
        }
        if let Some(image) = &patch.normal_texture {
            state.normal_view = self.upload_patch_texture(image, ImageKind::DataLinear)?;
            state.has_normal = true;
            swapped = true;
        }
        if let Some(image) = &patch.specular_texture {
            state.specular_view = self.upload_patch_texture(image, ImageKind::DataLinear)?;
            state.has_specular = true;
            swapped = true;
        }
        if let Some(image) = &patch.emissive_texture {
            state.emissive_view = self.upload_patch_texture(image, ImageKind::ColorSrgb)?;
            state.has_emissive = true;
            swapped = true;
        }
        let packed = pack_surface_uniform(&state.material, state.slots());
        self.queue
            .write_buffer(uniform_buffer, state.uniform_offset, &packed);
        if swapped {
            let uniform_size = wgpu::BufferSize::new(u64::try_from(SURFACE_BYTES).unwrap_or(240));
            *bind_group = self.surface_bind_group(state, uniform_buffer, uniform_size);
        }
        Ok(())
    }

    fn upload_patch_texture(
        &self,
        image: &Image,
        kind: ImageKind,
    ) -> Result<TextureView, RenderError> {
        self.texture(image, kind).ok_or_else(|| RenderError::Size {
            width: image.width,
            height: image.height,
            reason: "patch texture dimensions or pixel length invalid".to_owned(),
        })
    }

    /// The bind group for the pre-packed 96-byte frame uniform buffer.
    pub(super) fn frame(&self, bytes: &[u8; FRAME_BYTES]) -> BindGroup {
        let buffer = self.buffer_aligned(bytes, BufferUsages::UNIFORM);
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ddon-render frame"),
            layout: &self.frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
    }

    /// An index buffer of wireframe edge pairs built from triangle indices; `None` when empty.
    pub(super) fn edges_buffer(&self, edge_source: &[u32]) -> Option<Buffer> {
        let bytes = edges_bytes(edge_source)?;
        Some(self.buffer_aligned(&bytes, BufferUsages::INDEX))
    }

    /// A buffer holding `contents` (already aligned to `COPY_BUFFER_ALIGNMENT`). Written through
    /// the queue so out-of-memory reports to the active error scope instead of failing at once.
    pub(super) fn buffer_aligned(&self, contents: &[u8], usage: BufferUsages) -> Buffer {
        let align = usize::try_from(wgpu::COPY_BUFFER_ALIGNMENT).unwrap_or(4);
        if contents.is_empty() {
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ddon-render"),
                size: u64::try_from(align).unwrap_or(4),
                usage: usage | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.queue.write_buffer(&buffer, 0, &[0u8; 4]);
            return buffer;
        }
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ddon-render"),
            size: u64::try_from(contents.len()).unwrap_or(u64::MAX),
            usage: usage | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&buffer, 0, contents);
        buffer
    }

    pub(super) fn sampler(&self, sampler: Sampler, slot_index: usize) -> &wgpu::Sampler {
        self.samplers[slot_index].get_or_init(|| {
            let filter = if sampler.linear {
                wgpu::FilterMode::Linear
            } else {
                wgpu::FilterMode::Nearest
            };
            self.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("ddon-render"),
                address_mode_u: address(sampler.wrap_u),
                address_mode_v: address(sampler.wrap_v),
                mag_filter: filter,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..wgpu::SamplerDescriptor::default()
            })
        })
    }

    /// A render target of `format` and `samples` per pixel; one of a sample is also copied
    /// from and sampled.
    pub(super) fn texture_target(
        &self,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
        samples: u32,
    ) -> Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ddon-render target"),
            size: extent(width, height),
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: if samples == 1 {
                wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::TEXTURE_BINDING
            } else {
                wgpu::TextureUsages::RENDER_ATTACHMENT
            },
            view_formats: &[],
        })
    }
}

fn build_surface_state(
    material: &Material,
    binding: &crate::plan::SurfaceBinding,
    textures: &[Option<TextureView>],
    white: Option<&TextureView>,
    flat_normal: Option<&TextureView>,
) -> Result<SurfaceState, RenderError> {
    let base_view = resolve_view(textures, binding.image, white, "texture")?.clone();
    let normal_view = resolve_view(
        textures,
        binding.normal_image,
        flat_normal,
        "normal texture",
    )?
    .clone();
    let specular_view = resolve_view(textures, binding.specular_image, white, "texture")?.clone();
    let emissive_view = resolve_view(textures, binding.emissive_image, white, "texture")?.clone();
    let albedo_ex_view = resolve_view(textures, binding.albedo_ex_image, white, "texture")?.clone();
    let normal_ex_view = resolve_view(
        textures,
        binding.normal_ex_image,
        flat_normal,
        "normal texture",
    )?
    .clone();
    let albedo_blend_view =
        resolve_view(textures, binding.albedo_blend_image, white, "texture")?.clone();
    let lightmap_view = resolve_view(textures, binding.lightmap_image, white, "texture")?.clone();
    Ok(SurfaceState {
        material: material.clone(),
        uniform_offset: binding.uniform_offset,
        base_transform: binding
            .image
            .and_then(|_| material.texture.map(|tex| tex.transform)),
        has_normal: binding.normal_image.is_some(),
        has_specular: binding.specular_image.is_some(),
        has_emissive: binding.emissive_image.is_some(),
        has_albedo_ex: binding.albedo_ex_image.is_some(),
        has_normal_ex: binding.normal_ex_image.is_some(),
        has_albedo_blend: binding.albedo_blend_image.is_some(),
        has_lightmap: binding.lightmap_image.is_some(),
        base_view,
        normal_view,
        specular_view,
        emissive_view,
        albedo_ex_view,
        normal_ex_view,
        albedo_blend_view,
        lightmap_view,
        base_sampler: binding.sampler,
        base_sampler_slot: binding.sampler_slot,
        normal_sampler: binding.normal_sampler,
        normal_sampler_slot: binding.normal_sampler_slot,
        specular_sampler: binding.specular_sampler,
        specular_sampler_slot: binding.specular_sampler_slot,
        emissive_sampler: binding.emissive_sampler,
        emissive_sampler_slot: binding.emissive_sampler_slot,
        albedo_ex_sampler: binding.albedo_ex_sampler,
        albedo_ex_sampler_slot: binding.albedo_ex_sampler_slot,
        normal_ex_sampler: binding.normal_ex_sampler,
        normal_ex_sampler_slot: binding.normal_ex_sampler_slot,
        albedo_blend_sampler: binding.albedo_blend_sampler,
        albedo_blend_sampler_slot: binding.albedo_blend_sampler_slot,
        lightmap_sampler: binding.lightmap_sampler,
        lightmap_sampler_slot: binding.lightmap_sampler_slot,
    })
}

fn resolve_view<'a>(
    textures: &'a [Option<TextureView>],
    image: Option<usize>,
    fallback: Option<&'a TextureView>,
    what: &str,
) -> Result<&'a TextureView, RenderError> {
    image
        .and_then(|idx| textures.get(idx).and_then(Option::as_ref))
        .or(fallback)
        .ok_or_else(|| RenderError::Device(format!("a one-pixel {what} was refused")))
}

fn tex_sampler_entries<'a>(
    binding: u32,
    view: &'a TextureView,
    sampler: &'a wgpu::Sampler,
) -> [wgpu::BindGroupEntry<'a>; 2] {
    [
        wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        },
        wgpu::BindGroupEntry {
            binding: binding + 1,
            resource: wgpu::BindingResource::Sampler(sampler),
        },
    ]
}

fn address(wrap: Wrap) -> wgpu::AddressMode {
    match wrap {
        Wrap::Repeat => wgpu::AddressMode::Repeat,
        Wrap::MirroredRepeat => wgpu::AddressMode::MirrorRepeat,
        Wrap::ClampToEdge => wgpu::AddressMode::ClampToEdge,
    }
}

pub(super) fn extent(width: u32, height: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

/// A buffer the resolved image is copied into, with `layout`.
pub(super) fn copy(
    renderer: &Renderer,
    resolved: &Texture,
    layout: ReadbackLayout,
    encoder: &mut CommandEncoder,
) -> Buffer {
    let readback = renderer.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ddon-render readback"),
        size: layout.byte_size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: resolved,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(layout.bytes_per_row),
                rows_per_image: Some(layout.height),
            },
        },
        extent(layout.width, layout.height),
    );
    readback
}

/// The image in `readback`, laid out by `layout`.
pub(super) fn read_back(
    renderer: &Renderer,
    readback: &Buffer,
    layout: ReadbackLayout,
) -> Result<Image, RenderError> {
    let failed = |error: &dyn std::fmt::Display| RenderError::Readback(error.to_string());
    let (sender, receiver) = std::sync::mpsc::channel();
    readback.map_async(wgpu::MapMode::Read, .., move |result| {
        sender.send(result).ok();
    });
    renderer
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| failed(&error))?;
    receiver
        .recv()
        .map_err(|error| failed(&error))?
        .map_err(|error| failed(&error))?;
    let mapped = readback
        .get_mapped_range(..)
        .map_err(|error| failed(&error))?;
    let image = layout.unpack(&mapped);
    drop(mapped);
    readback.unmap();
    Ok(image)
}
