//! A scene's images, materials and triangles uploaded onto the device from planned data.

use super::Renderer;
use crate::RenderError;
use crate::plan::{
    CompressedImagePlan, FRAME_BYTES, ImageKind, ImagePlan, SURFACE_BYTES, SurfacePlan, edges_bytes,
};
use crate::scene::{CompressedFormat, CompressedImage, Image, Material, Sampler, Wrap};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use wgpu::{BindGroup, Buffer, BufferUsages, Texture, TextureFormat, TextureView};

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
    fn white_view(&self) -> Result<&TextureView, RenderError> {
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

    /// The bind group for each material in `materials`, sharing one packed uniform buffer and
    /// deduplicated samplers.
    pub(super) fn surfaces(
        &self,
        materials: &[Material],
        textures: &[Option<TextureView>],
    ) -> Result<Vec<BindGroup>, RenderError> {
        let valid_images: Vec<bool> = textures.iter().map(Option::is_some).collect();
        let plan = SurfacePlan::build(
            materials,
            &valid_images,
            self.device.limits().min_uniform_buffer_offset_alignment,
        );
        if plan.surfaces.is_empty() {
            return Ok(Vec::new());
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
        let uniform_size = wgpu::BufferSize::new(u64::try_from(SURFACE_BYTES).unwrap_or(96));
        plan.surfaces
            .iter()
            .map(|binding| {
                self.surface_bind_group(
                    binding,
                    &uniform_buffer,
                    uniform_size,
                    textures,
                    white,
                    flat_normal,
                )
            })
            .collect()
    }

    fn surface_bind_group(
        &self,
        binding: &crate::plan::SurfaceBinding,
        uniform_buffer: &Buffer,
        uniform_size: Option<wgpu::BufferSize>,
        textures: &[Option<TextureView>],
        white: Option<&TextureView>,
        flat_normal: Option<&TextureView>,
    ) -> Result<BindGroup, RenderError> {
        let base_view = resolve_view(textures, binding.image, white, "texture")?;
        let normal_view = resolve_view(
            textures,
            binding.normal_image,
            flat_normal,
            "normal texture",
        )?;
        let spec_view = resolve_view(textures, binding.specular_image, white, "texture")?;
        let emissive_view = resolve_view(textures, binding.emissive_image, white, "texture")?;
        let base_sampler = self.sampler(binding.sampler, binding.sampler_slot);
        let normal_sampler = self.sampler(binding.normal_sampler, binding.normal_sampler_slot);
        let spec_sampler = self.sampler(binding.specular_sampler, binding.specular_sampler_slot);
        let emissive_sampler =
            self.sampler(binding.emissive_sampler, binding.emissive_sampler_slot);
        Ok(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ddon-render material"),
            layout: &self.surface_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: uniform_buffer,
                        offset: binding.uniform_offset,
                        size: uniform_size,
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(base_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(base_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(normal_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(normal_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(spec_view),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::Sampler(spec_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(emissive_view),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::Sampler(emissive_sampler),
                },
            ],
        }))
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

    fn sampler(&self, sampler: Sampler, slot_index: usize) -> &wgpu::Sampler {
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
