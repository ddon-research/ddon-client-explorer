//! The device and its pipelines, and a scene drawn into an image or into a window's pass.

mod blit;
mod effects;
mod frame;
mod overlay_pipelines;
mod pipelines;
mod spkg;
mod upload;

pub use crate::plan::{Fill, Look, Shading, ShadowProxies, View};
pub use blit::Blit;
pub use effects::{Overlays, UploadedBillboards, UploadedOverlays, UploadedWire};
pub use frame::{InstanceBuffer, Shot, Target, Uploaded};
pub use spkg::pack_co_packed_vertices;
pub use upload::TextureCache;

use crate::RenderError;
use crate::plan::{PipelineKey, SAMPLER_SLOTS};
use crate::scene::{Image, Scene};
use glam::Mat4;
use pipelines::{PipelineCache, create_frame_layout, create_surface_layout};
use std::future::Future;
use std::pin::pin;
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll, Waker};
use wgpu::{
    BindGroupLayout, Buffer, BufferUsages, Device, PipelineLayout, Queue, RenderPipeline,
    ShaderModule, TextureFormat,
};

/// No usable graphics adapter to draw with: none, or one whose device did not open or
/// refused the pipelines' layouts; the reason.
#[derive(Debug, thiserror::Error)]
#[error("no usable graphics adapter: {0}")]
pub struct Unavailable(pub String);

/// The colour format drawn into, sRGB so lighting is computed in linear values.
const COLOR: TextureFormat = TextureFormat::Rgba8UnormSrgb;
const DEPTH: TextureFormat = TextureFormat::Depth32Float;
/// Samples per pixel, which smooth the edges.
const SAMPLES: u32 = 4;

/// A graphics device ready to draw scenes.
pub struct Renderer {
    device: Device,
    queue: Queue,
    adapter_info: wgpu::AdapterInfo,
    adapter: String,
    frame_layout: BindGroupLayout,
    surface_layout: BindGroupLayout,
    module: ShaderModule,
    pipeline_layout: PipelineLayout,
    /// Cached render pipelines keyed by [`PipelineKey`], each compiled on first draw.
    pipelines: PipelineCache,
    /// Native `.spkg` shader pipeline cache and layouts.
    spkg: spkg::SpkgCache,
    /// Cached samplers keyed by wrapping modes and filter, each made on first use.
    samplers: [OnceLock<wgpu::Sampler>; SAMPLER_SLOTS],
    /// A one-pixel white texture read by untextured materials, made on first use.
    white: OnceLock<wgpu::TextureView>,
    /// A one-pixel flat tangent-space normal texture `[128, 128, 255, 255]`, made on first use.
    flat_normal: OnceLock<wgpu::TextureView>,
    /// Shared one-element identity transform buffer for non-instanced `Scene` draws.
    identity_instance: OnceLock<Buffer>,
    wire_module: OnceLock<ShaderModule>,
    wire_pipeline_layout: OnceLock<PipelineLayout>,
    wire_pipelines: [OnceLock<RenderPipeline>; 2],
    billboard_tex_layout: OnceLock<BindGroupLayout>,
    billboard_module: OnceLock<ShaderModule>,
    billboard_pipeline_layout: OnceLock<PipelineLayout>,
    billboard_pipelines: [OnceLock<RenderPipeline>; 2],
    billboard_sampler: OnceLock<wgpu::Sampler>,
}

impl Renderer {
    /// A renderer on the first hardware adapter, or else the system's software one, on
    /// Direct3D 12 before Vulkan; [`Unavailable`] when there is none.
    pub fn new() -> Result<Self, Unavailable> {
        Self::with_adapter(system_adapter)
    }

    /// A renderer on the adapter `request` gives; [`Unavailable`] when it gives none, or when
    /// its device does not open.
    pub fn with_adapter(
        request: impl FnOnce() -> Option<wgpu::Adapter>,
    ) -> Result<Self, Unavailable> {
        let adapter =
            request().ok_or_else(|| Unavailable("none on Direct3D 12 or Vulkan".to_owned()))?;
        let info = adapter.get_info();
        let required_features = adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC;
        let (device, queue) = now(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("ddon-render"),
            required_features,
            ..Default::default()
        }))
        .ok_or_else(|| Unavailable(format!("{}: the device did not open at once", info.name)))?
        .map_err(|error| Unavailable(format!("{}: {error}", info.name)))?;
        Self::on_device(device, queue, &info)
    }

    /// A renderer on a device opened elsewhere, such as a window's, its adapter described by
    /// `info`; [`Unavailable`] when the device refuses the pipelines' layouts.
    pub fn on_device(
        device: Device,
        queue: Queue,
        info: &wgpu::AdapterInfo,
    ) -> Result<Self, Unavailable> {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let frame_layout = create_frame_layout(&device);
        let surface_layout = create_surface_layout(&device);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ddon-render"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ddon-render"),
            bind_group_layouts: &[Some(&frame_layout), Some(&surface_layout)],
            immediate_size: 0,
        });
        let spkg = spkg::SpkgCache::new(&device);
        if let Some(error) = now(scope.pop()).flatten() {
            return Err(Unavailable(format!("{}: {error}", info.name)));
        }
        Ok(Self {
            device,
            queue,
            adapter_info: info.clone(),
            adapter: format!("{} ({:?})", info.name, info.backend),
            frame_layout,
            surface_layout,
            module,
            pipeline_layout,
            pipelines: PipelineCache::default(),
            spkg,
            samplers: [const { OnceLock::new() }; SAMPLER_SLOTS],
            white: OnceLock::new(),
            flat_normal: OnceLock::new(),
            identity_instance: OnceLock::new(),
            wire_module: OnceLock::new(),
            wire_pipeline_layout: OnceLock::new(),
            wire_pipelines: [OnceLock::new(), OnceLock::new()],
            billboard_tex_layout: OnceLock::new(),
            billboard_module: OnceLock::new(),
            billboard_pipeline_layout: OnceLock::new(),
            billboard_pipelines: [OnceLock::new(), OnceLock::new()],
            billboard_sampler: OnceLock::new(),
        })
    }

    /// A fresh renderer sharing this renderer's open device and queue, with empty pipeline and
    /// sampler caches.
    pub fn reopen(&self) -> Result<Self, Unavailable> {
        Self::on_device(self.device.clone(), self.queue.clone(), &self.adapter_info)
    }

    /// The pipeline that draws `key`, made on first use.
    fn pipeline(&self, key: PipelineKey) -> Arc<RenderPipeline> {
        self.pipelines
            .get_or_init(&self.device, &self.module, &self.pipeline_layout, key)
    }

    /// The adapter's name and backend.
    pub fn adapter(&self) -> &str {
        &self.adapter
    }

    /// Whether the open device enables hardware block-compressed (`BC1`..`BC7`) textures.
    #[must_use]
    pub fn supports_bc(&self) -> bool {
        self.device
            .features()
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
    }

    /// Shared 1-element identity transform buffer for non-instanced [`Scene`] draws.
    pub(super) fn identity_instance_buffer(&self) -> &Buffer {
        self.identity_instance.get_or_init(|| {
            let mut bytes = [0u8; 64];
            for (dst, value) in bytes
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(Mat4::IDENTITY.to_cols_array())
            {
                *dst = value.to_le_bytes();
            }
            self.buffer_aligned(&bytes, BufferUsages::VERTEX)
        })
    }

    /// The number of distinct samplers allocated on the device so far.
    pub fn sampler_count(&self) -> usize {
        self.samplers
            .iter()
            .filter(|slot| slot.get().is_some())
            .count()
    }

    /// `scene` drawn into an image of `view`'s size, through a camera fitted to its bounds.
    pub fn draw(&self, scene: &Scene, view: &View) -> Result<Image, RenderError> {
        crate::plan::validate_size(
            view.width,
            view.height,
            self.device.limits().max_texture_dimension_2d,
        )?;
        let shot = crate::plan::fitted_shot(scene, view);
        frame::draw_shot_variant(self, scene, None, &shot, view.width, view.height)
    }

    /// `scene` drawn into an image of `width` by `height` pixels through the explicit `shot`.
    pub fn draw_shot(
        &self,
        scene: &Scene,
        shot: &Shot,
        width: u32,
        height: u32,
    ) -> Result<Image, RenderError> {
        frame::draw_shot_variant(self, scene, None, shot, width, height)
    }
}

/// The first hardware adapter, or else the system's software one, on Direct3D 12 before
/// Vulkan.
fn system_adapter() -> Option<wgpu::Adapter> {
    [wgpu::Backends::DX12, wgpu::Backends::VULKAN]
        .into_iter()
        .find_map(|backends| {
            let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
            descriptor.backends = backends;
            descriptor.flags = wgpu::InstanceFlags::empty();
            let instance = wgpu::Instance::new(descriptor);
            [false, true].into_iter().find_map(|fallback| {
                now(instance.request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    force_fallback_adapter: fallback,
                    compatible_surface: None,
                    apply_limit_buckets: false,
                }))
                .and_then(Result::ok)
            })
        })
}

/// A future that is ready when first polled, as wgpu's native ones are; `None` when it is not.
fn now<F: Future>(future: F) -> Option<F::Output> {
    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(output) => Some(output),
        Poll::Pending => None,
    }
}
