//! The device and its pipelines, and a scene drawn into an image or into a window's pass.

mod blit;
mod frame;
mod upload;

pub use blit::Blit;
pub use frame::{Shot, Target, Uploaded};

use crate::RenderError;
use crate::scene::{Image, Scene};
use std::future::Future;
use std::pin::pin;
use std::sync::OnceLock;
use std::task::{Context, Poll, Waker};
use wgpu::{
    BindGroupLayout, BindGroupLayoutEntry, BindingType, BlendState, ColorTargetState, ColorWrites,
    CompareFunction, DepthStencilState, Device, Face, FragmentState, FrontFace, MultisampleState,
    PipelineLayout, PrimitiveState, PrimitiveTopology, Queue, RenderPipeline, ShaderModule,
    ShaderStages, TextureFormat, VertexBufferLayout, VertexState, VertexStepMode,
};

/// How a surface is coloured.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shading {
    /// Its material and vertex colours under the key light.
    #[default]
    Lit,
    /// Its normal's direction as a colour: x red, y green, z blue, each from -1 at 0 to 1 at
    /// full.
    Normals,
}

/// What of each triangle is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fill {
    /// The faces.
    #[default]
    Faces,
    /// The edges alone, in one light colour.
    Edges,
}

/// How a scene is drawn: its shading and its fill.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub shading: Shading,
    pub fill: Fill,
}

/// The image drawn: its size in pixels, what shows where nothing is drawn, and how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub width: u32,
    pub height: u32,
    /// Linear RGBA.
    pub background: [f64; 4],
    pub look: Look,
}

impl View {
    /// The background a view has unless it names one: a mid grey.
    pub const BACKGROUND: [f64; 4] = [0.18, 0.18, 0.2, 1.0];

    /// A square image of `size` pixels on a mid grey, lit, its faces drawn.
    pub fn square(size: u32) -> Self {
        Self {
            width: size,
            height: size,
            background: Self::BACKGROUND,
            look: Look::default(),
        }
    }
}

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
/// A vertex's bytes: position, normal, texture coordinate and colour, as `f32`s.
const VERTEX_BYTES: u64 = 4 * (3 + 3 + 2 + 4);

/// A graphics device ready to draw scenes.
pub struct Renderer {
    device: Device,
    queue: Queue,
    adapter: String,
    frame_layout: BindGroupLayout,
    surface_layout: BindGroupLayout,
    module: ShaderModule,
    pipeline_layout: PipelineLayout,
    /// By [`Pipeline::index`]: opaque or blended, one-sided or double-sided, each made when
    /// first drawn with.
    pipelines: [OnceLock<RenderPipeline>; 4],
    /// The pipeline of triangles' edges, made when first drawn with.
    edges: OnceLock<RenderPipeline>,
    /// Cached samplers keyed by wrapping modes and filter, each made on first use.
    samplers: [OnceLock<wgpu::Sampler>; 18],
    /// A one-pixel white texture read by untextured materials, made on first use.
    white: OnceLock<wgpu::TextureView>,
}

/// Which pipeline draws a primitive's faces.
#[derive(Clone, Copy)]
struct Pipeline {
    blend: bool,
    double_sided: bool,
}

impl Pipeline {
    fn index(self) -> usize {
        usize::from(self.blend) * 2 + usize::from(self.double_sided)
    }
}

/// What a pipeline draws.
#[derive(Clone, Copy)]
enum Primitives {
    /// Triangles, with a face pipeline's choices.
    Faces(Pipeline),
    /// Lines: each triangle's three edges.
    Edges,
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
        let (device, queue) = now(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("ddon-render"),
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
        let frame_layout = layout(&device, &[uniform(0)]);
        let surface_layout = layout(
            &device,
            &[
                uniform(0),
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 2,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ddon-render"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ddon-render"),
            bind_group_layouts: &[Some(&frame_layout), Some(&surface_layout)],
            immediate_size: 0,
        });
        if let Some(error) = now(scope.pop()).flatten() {
            return Err(Unavailable(format!("{}: {error}", info.name)));
        }
        Ok(Self {
            device,
            queue,
            adapter: format!("{} ({:?})", info.name, info.backend),
            frame_layout,
            surface_layout,
            module,
            pipeline_layout,
            pipelines: Default::default(),
            edges: OnceLock::new(),
            samplers: [const { OnceLock::new() }; 18],
            white: OnceLock::new(),
        })
    }

    /// The pipeline that draws `primitives`, made on first use.
    fn pipeline(&self, primitives: Primitives) -> &RenderPipeline {
        let slot = match primitives {
            Primitives::Faces(pipeline) => &self.pipelines[pipeline.index()],
            Primitives::Edges => &self.edges,
        };
        slot.get_or_init(|| {
            create_pipeline(
                &self.device,
                &self.module,
                &self.pipeline_layout,
                primitives,
            )
        })
    }

    /// The adapter's name and backend.
    pub fn adapter(&self) -> &str {
        &self.adapter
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
        frame::draw(self, scene, view)
    }

    /// `scene` drawn into an image of `width` by `height` pixels through the explicit `shot`.
    pub fn draw_shot(
        &self,
        scene: &Scene,
        shot: &Shot,
        width: u32,
        height: u32,
    ) -> Result<Image, RenderError> {
        frame::draw_shot(self, scene, shot, width, height)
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

fn uniform(binding: u32) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::VERTEX_FRAGMENT,
        ty: BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn layout(device: &Device, entries: &[BindGroupLayoutEntry]) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("ddon-render"),
        entries,
    })
}

fn create_pipeline(
    device: &Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
    primitives: Primitives,
) -> RenderPipeline {
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4
    ];
    let (topology, cull_mode, blend, fragment) = match primitives {
        Primitives::Faces(pipeline) => (
            PrimitiveTopology::TriangleList,
            if pipeline.double_sided {
                None
            } else {
                Some(Face::Back)
            },
            pipeline.blend,
            "fs_main",
        ),
        Primitives::Edges => (PrimitiveTopology::LineList, None, false, "fs_edge"),
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ddon-render"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(VertexBufferLayout {
                array_stride: VERTEX_BYTES,
                step_mode: VertexStepMode::Vertex,
                attributes: &attributes,
            })],
        },
        primitive: PrimitiveState {
            topology,
            front_face: FrontFace::Ccw,
            cull_mode,
            ..PrimitiveState::default()
        },
        depth_stencil: Some(DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(!blend),
            depth_compare: Some(CompareFunction::GreaterEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: MultisampleState {
            count: SAMPLES,
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        fragment: Some(FragmentState {
            module,
            entry_point: Some(fragment),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(ColorTargetState {
                format: COLOR,
                blend: Some(if blend {
                    BlendState::ALPHA_BLENDING
                } else {
                    BlendState::REPLACE
                }),
                write_mask: ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
