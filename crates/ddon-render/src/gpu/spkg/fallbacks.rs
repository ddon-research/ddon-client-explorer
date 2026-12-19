//! Lazy fallback views, `tMatrixMap` texture allocation, and non-filtering sampler shared
//! across native `.spkg` draws.

use super::super::{COLOR, Renderer};
use super::SpkgSamplerDim;
use crate::RenderError;
use crate::scene::encode_matrix_map_texels;
use glam::Mat4;
use std::sync::OnceLock;
use wgpu::{Device, Texture, TextureFormat, TextureView, TextureViewDimension};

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

pub(super) fn create_matrix_map_texture(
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

pub(super) fn write_matrix_map_texels(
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
    renderer.queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytemuck::cast_slice(&texels),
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
