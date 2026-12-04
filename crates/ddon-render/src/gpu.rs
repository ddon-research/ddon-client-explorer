//! The device and its pipelines, and a scene drawn into an image.

mod frame;
mod upload;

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

/// The image drawn: its size in pixels and what shows where nothing is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub width: u32,
    pub height: u32,
    /// Linear RGBA.
    pub background: [f64; 4],
}

impl View {
    /// A square image of `size` pixels on a mid grey.
    pub fn square(size: u32) -> Self {
        Self {
            width: size,
            height: size,
            background: [0.18, 0.18, 0.2, 1.0],
        }
    }
}

/// No device to draw with: the reason.
#[derive(Debug, thiserror::Error)]
#[error("no graphics device: {0}")]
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
}

/// Which pipeline draws a primitive.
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

impl Renderer {
    /// A renderer on the first hardware adapter, or else the system's software one, on
    /// Direct3D 12 before Vulkan; [`Unavailable`] when there is none.
    pub fn new() -> Result<Self, Unavailable> {
        let adapter = [wgpu::Backends::DX12, wgpu::Backends::VULKAN]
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
            .ok_or_else(|| Unavailable("no adapter on Direct3D 12 or Vulkan".to_owned()))?;
        let info = adapter.get_info();
        let (device, queue) = now(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("ddon-render"),
            ..Default::default()
        }))
        .ok_or_else(|| Unavailable(format!("{}: the device did not open at once", info.name)))?
        .map_err(|error| Unavailable(format!("{}: {error}", info.name)))?;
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
        })
    }

    /// The pipeline that draws with `pipeline`'s choices, made on first use.
    fn pipeline(&self, pipeline: Pipeline) -> &RenderPipeline {
        self.pipelines[pipeline.index()].get_or_init(|| {
            create_pipeline(&self.device, &self.module, &self.pipeline_layout, pipeline)
        })
    }

    /// The adapter's name and backend.
    pub fn adapter(&self) -> &str {
        &self.adapter
    }

    /// `scene` drawn into an image of `view`'s size, through a camera fitted to its bounds.
    pub fn draw(&self, scene: &Scene, view: &View) -> Result<Image, RenderError> {
        frame::draw(self, scene, view)
    }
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
    pipeline: Pipeline,
) -> RenderPipeline {
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4
    ];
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
            topology: PrimitiveTopology::TriangleList,
            front_face: FrontFace::Ccw,
            cull_mode: if pipeline.double_sided {
                None
            } else {
                Some(Face::Back)
            },
            ..PrimitiveState::default()
        },
        depth_stencil: Some(DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(!pipeline.blend),
            depth_compare: Some(CompareFunction::Less),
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
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(ColorTargetState {
                format: COLOR,
                blend: Some(if pipeline.blend {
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
