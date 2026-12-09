//! A scene's images, materials and triangles uploaded onto the device from planned data.

use super::Renderer;
use crate::RenderError;
use crate::plan::{ImagePlan, SurfacePlan, edges_bytes};
use crate::scene::{Image, Material, Sampler, Wrap};
use wgpu::{BindGroup, Buffer, BufferUsages, Texture, TextureView};

impl Renderer {
    /// `image` as a sampled sRGB texture with its mips; `None` for one of no pixels, past the
    /// device's largest texture, or whose pixels do not fill it.
    pub(super) fn texture(&self, image: &Image) -> Option<TextureView> {
        let plan = ImagePlan::build(image, self.device.limits().max_texture_dimension_2d)?;
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ddon-render image"),
            size: extent(plan.width, plan.height),
            mip_level_count: plan.mip_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: super::COLOR,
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
            .texture(&Image {
                width: 1,
                height: 1,
                pixels: vec![u8::MAX; 4],
            })
            .ok_or_else(|| RenderError::Device("a one-pixel texture was refused".to_owned()))?;
        let _ = self.white.set(view);
        self.white
            .get()
            .ok_or_else(|| RenderError::Device("a one-pixel texture was refused".to_owned()))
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
        let uniform_buffer = self.buffer_aligned(&plan.uniform_bytes, BufferUsages::UNIFORM);
        let uniform_size = wgpu::BufferSize::new(64);
        plan.surfaces
            .iter()
            .map(|binding| {
                let tex_view = binding
                    .image
                    .and_then(|idx| textures.get(idx).and_then(Option::as_ref))
                    .or(white)
                    .ok_or_else(|| {
                        RenderError::Device("a one-pixel texture was refused".to_owned())
                    })?;
                let sampler = self.sampler(binding.sampler, binding.sampler_slot);
                Ok(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("ddon-render material"),
                    layout: &self.surface_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &uniform_buffer,
                                offset: binding.uniform_offset,
                                size: uniform_size,
                            }),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(tex_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(sampler),
                        },
                    ],
                }))
            })
            .collect()
    }

    /// The bind group for the pre-packed 80-byte frame uniform buffer.
    pub(super) fn frame(&self, bytes: &[u8; 80]) -> BindGroup {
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
