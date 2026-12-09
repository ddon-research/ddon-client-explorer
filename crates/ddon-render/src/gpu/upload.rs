//! A scene's images, materials and triangles as device resources.

use super::Renderer;
use crate::RenderError;
use crate::scene::{Alpha, Image, Material, Sampler, Vertex, Wrap, downsample_rgba};
use wgpu::{BindGroup, Buffer, BufferUsages, Texture, TextureView};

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
        let mip_count = image.width.max(image.height).ilog2() + 1;
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ddon-render image"),
            size: extent(image.width, image.height),
            mip_level_count: mip_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: super::COLOR,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.write_mip(&texture, 0, image.width, image.height, &image.pixels);
        if mip_count > 1 {
            let mut buf_a = Vec::new();
            let (mut w, mut h) =
                downsample_rgba(&image.pixels, image.width, image.height, &mut buf_a);
            self.write_mip(&texture, 1, w, h, &buf_a);
            if mip_count > 2 {
                let cap = usize::try_from((w / 2).max(1) * (h / 2).max(1) * 4).unwrap_or(0);
                let mut buf_b = Vec::with_capacity(cap);
                for level in 2..mip_count {
                    (w, h) = downsample_rgba(&buf_a, w, h, &mut buf_b);
                    self.write_mip(&texture, level, w, h, &buf_b);
                    std::mem::swap(&mut buf_a, &mut buf_b);
                }
            }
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
        if materials.is_empty() {
            return Ok(Vec::new());
        }
        let uniform_align =
            usize::try_from(self.device.limits().min_uniform_buffer_offset_alignment)
                .unwrap_or(256)
                .max(4);
        let stride = 64usize.next_multiple_of(uniform_align);
        let mut uniform_bytes = vec![0u8; materials.len() * stride];
        let mut resolved = Vec::with_capacity(materials.len());
        let mut needs_white = false;
        for (index, material) in materials.iter().enumerate() {
            let texture = material.texture.and_then(|texture| {
                textures
                    .get(texture.image)?
                    .as_ref()
                    .map(|view| (texture, view))
            });
            if texture.is_none() {
                needs_white = true;
            }
            let sampler = write_surface_uniform(
                material,
                texture,
                &mut uniform_bytes[index * stride..index * stride + 64],
            );
            resolved.push((texture.map(|(_, view)| view), sampler));
        }
        let white = if needs_white {
            Some(self.white_view()?)
        } else {
            None
        };
        let uniform_buffer = self.buffer_aligned(&uniform_bytes, BufferUsages::UNIFORM);
        let uniform_size = wgpu::BufferSize::new(64);
        resolved
            .into_iter()
            .enumerate()
            .map(|(index, (view, sampler))| {
                let tex_view = view.or(white).ok_or_else(|| {
                    RenderError::Device("a one-pixel texture was refused".to_owned())
                })?;
                let offset = u64::try_from(index * stride).unwrap_or(0);
                let sampler = self.sampler(sampler);
                Ok(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("ddon-render material"),
                    layout: &self.surface_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &uniform_buffer,
                                offset,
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

    /// The bind group of the camera's transform, the key light's direction and the shading
    /// (`light.w`: 0 lit, 1 the normals as colours).
    pub(super) fn frame(&self, view_projection: glam::Mat4, light: glam::Vec4) -> BindGroup {
        let mut bytes = [0u8; 80];
        let cols = view_projection.to_cols_array();
        let light_arr = light.to_array();
        for (dst, value) in bytes
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(cols.into_iter().chain(light_arr))
        {
            *dst = value.to_le_bytes();
        }
        let buffer = self.buffer_aligned(&bytes, BufferUsages::UNIFORM);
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
        if edge_source.is_empty() {
            return None;
        }
        let mut bytes = Vec::with_capacity(edge_source.len() * 8);
        for &[a, b, c] in edge_source.as_chunks::<3>().0 {
            for index in [a, b, b, c, c, a] {
                bytes.extend_from_slice(&index.to_le_bytes());
            }
        }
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

    fn sampler(&self, sampler: Sampler) -> &wgpu::Sampler {
        let slot = &self.samplers[sampler_index(sampler)];
        slot.get_or_init(|| {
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

fn write_surface_uniform(
    material: &Material,
    texture: Option<(crate::scene::Texture, &TextureView)>,
    slot: &mut [u8],
) -> Sampler {
    let (rows, sampler, textured) = match texture {
        Some((texture, _)) => (texture.transform.rows, texture.sampler, 1.0),
        None => (
            crate::scene::UvTransform::IDENTITY.rows,
            Sampler {
                wrap_u: Wrap::Repeat,
                wrap_v: Wrap::Repeat,
                linear: true,
            },
            0.0,
        ),
    };
    let cutoff = match material.alpha {
        Alpha::Mask(cutoff) => cutoff,
        Alpha::Opaque | Alpha::Blend => -1.0,
    };
    let floats = [
        material.base_color[0],
        material.base_color[1],
        material.base_color[2],
        material.base_color[3],
        rows[0][0],
        rows[0][1],
        rows[0][2],
        0.0,
        rows[1][0],
        rows[1][1],
        rows[1][2],
        0.0,
        cutoff,
        textured,
        0.0,
        0.0,
    ];
    for (dst, value) in slot.as_chunks_mut::<4>().0.iter_mut().zip(floats) {
        *dst = value.to_le_bytes();
    }
    sampler
}

pub(super) fn push_vertex(dst: &mut Vec<u8>, vertex: &Vertex) {
    let floats = [
        vertex.position[0],
        vertex.position[1],
        vertex.position[2],
        vertex.normal[0],
        vertex.normal[1],
        vertex.normal[2],
        vertex.uv[0],
        vertex.uv[1],
        vertex.color[0],
        vertex.color[1],
        vertex.color[2],
        vertex.color[3],
    ];
    for value in floats {
        dst.extend_from_slice(&value.to_le_bytes());
    }
}

pub(super) fn push_indices(dst: &mut Vec<u8>, indices: &[u32]) {
    for &index in indices {
        dst.extend_from_slice(&index.to_le_bytes());
    }
}

fn sampler_index(sampler: Sampler) -> usize {
    wrap_index(sampler.wrap_u) * 6 + wrap_index(sampler.wrap_v) * 2 + usize::from(sampler.linear)
}

fn wrap_index(wrap: Wrap) -> usize {
    match wrap {
        Wrap::Repeat => 0,
        Wrap::MirroredRepeat => 1,
        Wrap::ClampToEdge => 2,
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
