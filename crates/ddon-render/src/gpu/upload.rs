//! A scene's images, materials and triangles as device resources.

use super::Renderer;
use crate::scene::{Alpha, Draw, Image, Material, Sampler, Wrap};
use wgpu::{BindGroup, Buffer, BufferUsages, Texture, TextureView};

/// An image's mip chain: the image, then each half the size of the one before, down to a
/// pixel, each pixel the mean of the four it covers.
fn mips(image: &Image) -> Vec<Image> {
    let mut chain = vec![image.clone()];
    while let Some(last) = chain.last()
        && (last.width > 1 || last.height > 1)
    {
        let next = half(last);
        chain.push(next);
    }
    chain
}

fn half(image: &Image) -> Image {
    let width = (image.width / 2).max(1);
    let height = (image.height / 2).max(1);
    let mut pixels = Vec::with_capacity(usize::try_from(width * height * 4).unwrap_or(0));
    for y in 0..height {
        for x in 0..width {
            let corners = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| {
                image
                    .pixel(
                        (x * 2 + dx).min(image.width - 1),
                        (y * 2 + dy).min(image.height - 1),
                    )
                    .unwrap_or_default()
            });
            for channel in 0..4 {
                let sum: u32 = corners.iter().map(|pixel| u32::from(pixel[channel])).sum();
                pixels.push(u8::try_from((sum + 2) / 4).unwrap_or(u8::MAX));
            }
        }
    }
    Image {
        width,
        height,
        pixels,
    }
}

impl Renderer {
    /// `image` as a sampled sRGB texture with its mips; `None` for one of no pixels, past the
    /// device's largest texture, or whose pixels do not fill it.
    pub(super) fn texture(&self, image: &Image) -> Option<TextureView> {
        let largest = self.device.limits().max_texture_dimension_2d;
        let filled = u64::try_from(image.pixels.len()).ok()?
            == u64::from(image.width) * u64::from(image.height) * 4;
        if image.width == 0 || image.height == 0 || !filled {
            return None;
        }
        if image.width > largest || image.height > largest {
            return None;
        }
        let chain = mips(image);
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ddon-render image"),
            size: extent(image.width, image.height),
            mip_level_count: u32::try_from(chain.len()).ok()?,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: super::COLOR,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (level, mip) in chain.iter().enumerate() {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: u32::try_from(level).ok()?,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &mip.pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(mip.width * 4),
                    rows_per_image: Some(mip.height),
                },
                extent(mip.width, mip.height),
            );
        }
        Some(texture.create_view(&wgpu::TextureViewDescriptor::default()))
    }

    /// A one-pixel white texture, read where a material has none.
    pub(super) fn white(&self) -> Option<TextureView> {
        self.texture(&Image {
            width: 1,
            height: 1,
            pixels: vec![u8::MAX; 4],
        })
    }

    /// The bind group `material` is drawn with: its constants, its texture (`white` without
    /// one) and its sampler.
    pub(super) fn surface(
        &self,
        material: &Material,
        textures: &[Option<TextureView>],
        white: &TextureView,
    ) -> BindGroup {
        let texture = material.texture.and_then(|texture| {
            textures
                .get(texture.image)?
                .as_ref()
                .map(|view| (texture, view))
        });
        let (rows, view, sampler) = match texture {
            Some((texture, view)) => (texture.transform.rows, view, texture.sampler),
            None => (
                crate::scene::UvTransform::IDENTITY.rows,
                white,
                Sampler {
                    wrap_u: Wrap::Repeat,
                    wrap_v: Wrap::Repeat,
                    linear: true,
                },
            ),
        };
        let cutoff = match material.alpha {
            Alpha::Mask(cutoff) => cutoff,
            Alpha::Opaque | Alpha::Blend => -1.0,
        };
        let textured = if texture.is_some() { 1.0 } else { 0.0 };
        let mut constants = material.base_color.to_vec();
        constants.extend([rows[0][0], rows[0][1], rows[0][2], 0.0]);
        constants.extend([rows[1][0], rows[1][1], rows[1][2], 0.0]);
        constants.extend([cutoff, textured, 0.0, 0.0]);
        let buffer = self.uniform(&constants);
        let sampler = self.sampler(sampler);
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ddon-render material"),
            layout: &self.surface_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        })
    }

    /// The bind group of the camera's transform, the key light's direction and the shading
    /// (`light.w`: 0 lit, 1 the normals as colours).
    pub(super) fn frame(&self, view_projection: glam::Mat4, light: glam::Vec4) -> BindGroup {
        let mut constants = view_projection.to_cols_array().to_vec();
        constants.extend(light.to_array());
        let buffer = self.uniform(&constants);
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ddon-render frame"),
            layout: &self.frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
    }

    /// The vertex and index buffers of `draw`.
    pub(super) fn mesh(&self, draw: &Draw) -> (Buffer, Buffer) {
        let mut vertices = Vec::with_capacity(draw.vertices.len() * 48);
        for vertex in &draw.vertices {
            let floats = vertex
                .position
                .iter()
                .chain(&vertex.normal)
                .chain(&vertex.uv)
                .chain(&vertex.color);
            for value in floats {
                vertices.extend(value.to_le_bytes());
            }
        }
        (
            self.buffer(&vertices, BufferUsages::VERTEX),
            self.indices(&draw.indices),
        )
    }

    /// An index buffer of `indices`.
    pub(super) fn indices(&self, indices: &[u32]) -> Buffer {
        let bytes: Vec<u8> = indices
            .iter()
            .flat_map(|index| index.to_le_bytes())
            .collect();
        self.buffer(&bytes, BufferUsages::INDEX)
    }

    fn uniform(&self, floats: &[f32]) -> Buffer {
        let bytes: Vec<u8> = floats
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        self.buffer(&bytes, BufferUsages::UNIFORM)
    }

    /// A buffer holding `contents`, padded to a whole number of the copy's words. It is
    /// written through the queue, which reports a buffer the device could not make to the
    /// error scope instead of failing at once.
    fn buffer(&self, contents: &[u8], usage: BufferUsages) -> Buffer {
        let align = usize::try_from(wgpu::COPY_BUFFER_ALIGNMENT).unwrap_or(4);
        let mut padded = contents.to_vec();
        padded.resize(contents.len().next_multiple_of(align).max(align), 0);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ddon-render"),
            size: u64::try_from(padded.len()).unwrap_or(u64::MAX),
            usage: usage | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&buffer, 0, &padded);
        buffer
    }

    fn sampler(&self, sampler: Sampler) -> wgpu::Sampler {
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
