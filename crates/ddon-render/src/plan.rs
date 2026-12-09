//! Device-free render planning: view configuration, image mipmaps, sampler slots, packed
//! surface uniforms, merged geometry batches, frame uniforms and ordered draw steps.

mod batches;

pub use batches::{BatchData, BatchLimits, MeshSlice, ScenePlan, edges_bytes};

use crate::RenderError;
use crate::camera::{Bounds, Camera};
use crate::scene::{
    Alpha, Image, Material, Sampler, Scene, Texture, UvTransform, Wrap, downsample_rgba,
};
use glam::{Mat4, Vec3, Vec4};
use std::collections::BTreeSet;
use std::fmt::Write as _;

/// The direction towards the key light: above, to the camera's left and in front.
pub const LIGHT: Vec3 = Vec3::new(0.2, 0.8, 0.6);

/// The bounds framed when a scene has no finite vertices: a unit box at the origin.
pub const EMPTY_BOUNDS: Bounds = Bounds {
    min: Vec3::splat(-0.5),
    max: Vec3::splat(0.5),
};

/// A vertex's size in bytes: position, normal, texture coordinate and colour, as `f32`s.
pub const VERTEX_BYTES: u64 = 4 * (3 + 3 + 2 + 4);

/// Distinct sampler configurations (`3 wrap_u * 3 wrap_v * 2 filters`).
pub const SAMPLER_SLOTS: usize = 18;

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
    /// Surface shading mode.
    pub shading: Shading,
    /// Primitive fill mode.
    pub fill: Fill,
}

/// The image drawn: its size in pixels, what shows where nothing is drawn, and how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Linear RGBA clear colour.
    pub background: [f64; 4],
    /// Shading and fill mode.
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

/// What one frame shows: the camera, how the scene is drawn and what shows behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    /// Camera transform and projection.
    pub camera: Camera,
    /// Shading and fill mode.
    pub look: Look,
    /// Linear RGBA clear colour.
    pub background: [f64; 4],
}

/// Which render pipeline draws a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PipelineKey {
    /// Opaque or alpha-masked faces, back faces culled.
    OpaqueSingleSided,
    /// Opaque or alpha-masked faces, both sides drawn.
    OpaqueDoubleSided,
    /// Alpha-blended faces, back faces culled.
    BlendedSingleSided,
    /// Alpha-blended faces, both sides drawn.
    BlendedDoubleSided,
    /// Wireframe triangle edges.
    Edges,
}

impl PipelineKey {
    /// Face pipeline key for `blend` and `double_sided`.
    #[must_use]
    pub const fn faces(blend: bool, double_sided: bool) -> Self {
        match (blend, double_sided) {
            (false, false) => Self::OpaqueSingleSided,
            (false, true) => Self::OpaqueDoubleSided,
            (true, false) => Self::BlendedSingleSided,
            (true, true) => Self::BlendedDoubleSided,
        }
    }

    /// Slot in `[0..4]` for face pipelines; `None` for wireframe edges.
    #[must_use]
    pub const fn face_index(self) -> Option<usize> {
        match self {
            Self::OpaqueSingleSided => Some(0),
            Self::OpaqueDoubleSided => Some(1),
            Self::BlendedSingleSided => Some(2),
            Self::BlendedDoubleSided => Some(3),
            Self::Edges => None,
        }
    }

    /// Whether this pipeline draws alpha-blended faces.
    #[must_use]
    pub const fn is_blended(self) -> bool {
        matches!(self, Self::BlendedSingleSided | Self::BlendedDoubleSided)
    }

    /// Whether this pipeline disables back-face culling.
    #[must_use]
    pub const fn is_double_sided(self) -> bool {
        matches!(
            self,
            Self::OpaqueDoubleSided | Self::BlendedDoubleSided | Self::Edges
        )
    }

    /// Short name used in draw-list snapshots.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::OpaqueSingleSided => "opaque-single",
            Self::OpaqueDoubleSided => "opaque-double",
            Self::BlendedSingleSided => "blended-single",
            Self::BlendedDoubleSided => "blended-double",
            Self::Edges => "edges",
        }
    }
}

/// Validates that a render target of `width` by `height` fits `max_texture_dimension_2d`.
pub fn validate_size(
    width: u32,
    height: u32,
    max_texture_dimension_2d: u32,
) -> Result<(), RenderError> {
    let refused = |reason: String| RenderError::Size {
        width,
        height,
        reason,
    };
    if width == 0 || height == 0 {
        return Err(refused("an image needs a pixel".to_owned()));
    }
    if width > max_texture_dimension_2d || height > max_texture_dimension_2d {
        return Err(refused(format!(
            "the device's largest image is {max_texture_dimension_2d} pixels a side"
        )));
    }
    Ok(())
}

/// Row alignment and byte layout for reading a rendered RGBA8 target back from a buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadbackLayout {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Aligned byte stride per row.
    pub bytes_per_row: u32,
    /// Total readback buffer byte size.
    pub byte_size: u64,
}

impl ReadbackLayout {
    /// Computes the row-aligned readback buffer layout for `width` by `height`.
    #[must_use]
    pub fn new(width: u32, height: u32, copy_bytes_per_row_alignment: u32) -> Self {
        let align = copy_bytes_per_row_alignment.max(4);
        let bytes_per_row = width.saturating_mul(4).next_multiple_of(align);
        let byte_size = u64::from(bytes_per_row).saturating_mul(u64::from(height));
        Self {
            width,
            height,
            bytes_per_row,
            byte_size,
        }
    }

    /// Strips row padding from `mapped` into a tightly packed RGBA [`Image`].
    #[must_use]
    pub fn unpack(self, mapped: &[u8]) -> Image {
        let row_bytes = usize::try_from(self.width.saturating_mul(4)).unwrap_or(0);
        let stride = usize::try_from(self.bytes_per_row).unwrap_or(row_bytes);
        let pixels = if stride == 0 {
            Vec::new()
        } else {
            mapped
                .chunks(stride)
                .take(usize::try_from(self.height).unwrap_or(usize::MAX))
                .flat_map(|line| line.get(..row_bytes).unwrap_or_default())
                .copied()
                .collect()
        };
        Image {
            width: self.width,
            height: self.height,
            pixels,
        }
    }
}

/// One downsampled mipmap level below level 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MipLevel {
    /// Mip level index (`>= 1`).
    pub level: u32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Tightly packed RGBA8 sRGB pixels.
    pub pixels: Vec<u8>,
}

/// Validated image dimensions and its generated mipmap chain below level 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImagePlan {
    /// Base level width in pixels.
    pub width: u32,
    /// Base level height in pixels.
    pub height: u32,
    /// Total number of mip levels including level 0.
    pub mip_count: u32,
    /// Levels `1..mip_count` generated by box downsampling.
    pub downsampled: Vec<MipLevel>,
}

impl ImagePlan {
    /// Validates `image` against `max_texture_dimension_2d` and builds its mip chain.
    ///
    /// Returns `None` if either side is zero, exceeds `max_texture_dimension_2d`, or the pixel
    /// buffer length does not match `width * height * 4`.
    #[must_use]
    pub fn build(image: &Image, max_texture_dimension_2d: u32) -> Option<Self> {
        let expected = u64::from(image.width)
            .checked_mul(u64::from(image.height))?
            .checked_mul(4)?;
        let filled = u64::try_from(image.pixels.len()).ok()? == expected;
        if image.width == 0 || image.height == 0 || !filled {
            return None;
        }
        if image.width > max_texture_dimension_2d || image.height > max_texture_dimension_2d {
            return None;
        }
        let mip_count = image.width.max(image.height).ilog2() + 1;
        let mut downsampled = Vec::with_capacity(usize::try_from(mip_count - 1).unwrap_or(0));
        if mip_count > 1 {
            let mut prev = Vec::new();
            let (mut w, mut h) =
                downsample_rgba(&image.pixels, image.width, image.height, &mut prev);
            downsampled.push(MipLevel {
                level: 1,
                width: w,
                height: h,
                pixels: prev.clone(),
            });
            for level in 2..mip_count {
                let mut next = Vec::new();
                (w, h) = downsample_rgba(&prev, w, h, &mut next);
                downsampled.push(MipLevel {
                    level,
                    width: w,
                    height: h,
                    pixels: next.clone(),
                });
                prev = next;
            }
        }
        Some(Self {
            width: image.width,
            height: image.height,
            mip_count,
            downsampled,
        })
    }
}

/// Slot index in `[0..18)` for `sampler`'s wrapping and filtering settings.
#[must_use]
pub const fn sampler_index(sampler: Sampler) -> usize {
    wrap_index(sampler.wrap_u) * 6 + wrap_index(sampler.wrap_v) * 2 + sampler.linear as usize
}

const fn wrap_index(wrap: Wrap) -> usize {
    match wrap {
        Wrap::Repeat => 0,
        Wrap::MirroredRepeat => 1,
        Wrap::ClampToEdge => 2,
    }
}

/// Planned binding parameters for one material's surface bind group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceBinding {
    /// Byte offset into the packed surface uniform buffer.
    pub uniform_offset: u64,
    /// Scene image index bound at binding 1, or `None` to bind the white fallback texture.
    pub image: Option<usize>,
    /// Sampler settings bound at binding 2.
    pub sampler: Sampler,
    /// Deduplicated sampler slot in `[0..18)`.
    pub sampler_slot: usize,
}

/// Packed surface uniform buffer and bind-group plan for a scene's materials.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfacePlan {
    /// Contiguous uniform buffer bytes, each material padded to `uniform_stride`.
    pub uniform_bytes: Vec<u8>,
    /// Aligned byte stride per material uniform (`>= 64`).
    pub uniform_stride: usize,
    /// Whether any material needs the 1x1 white fallback texture.
    pub needs_white_fallback: bool,
    /// One binding entry per material.
    pub surfaces: Vec<SurfaceBinding>,
    /// Sorted unique sampler slots used by `surfaces`.
    pub distinct_sampler_slots: Vec<usize>,
}

impl SurfacePlan {
    /// Packs `materials` against `valid_images` (indexed by `Texture::image`) with
    /// `min_uniform_alignment`.
    #[must_use]
    pub fn build(
        materials: &[Material],
        valid_images: &[bool],
        min_uniform_alignment: u32,
    ) -> Self {
        if materials.is_empty() {
            return Self {
                uniform_bytes: Vec::new(),
                uniform_stride: 64,
                needs_white_fallback: false,
                surfaces: Vec::new(),
                distinct_sampler_slots: Vec::new(),
            };
        }
        let align = usize::try_from(min_uniform_alignment).unwrap_or(256).max(4);
        let uniform_stride = 64usize.next_multiple_of(align);
        let mut uniform_bytes = vec![0u8; materials.len() * uniform_stride];
        let mut surfaces = Vec::with_capacity(materials.len());
        let mut distinct_slots = BTreeSet::new();
        let mut needs_white_fallback = false;

        for (index, material) in materials.iter().enumerate() {
            let texture = material
                .texture
                .filter(|texture| valid_images.get(texture.image).copied().unwrap_or(false));
            if texture.is_none() {
                needs_white_fallback = true;
            }
            let sampler = write_surface_uniform(
                material,
                texture,
                &mut uniform_bytes[index * uniform_stride..index * uniform_stride + 64],
            );
            let sampler_slot = sampler_index(sampler);
            distinct_slots.insert(sampler_slot);
            surfaces.push(SurfaceBinding {
                uniform_offset: u64::try_from(index * uniform_stride).unwrap_or(0),
                image: texture.map(|tex| tex.image),
                sampler,
                sampler_slot,
            });
        }

        Self {
            uniform_bytes,
            uniform_stride,
            needs_white_fallback,
            surfaces,
            distinct_sampler_slots: distinct_slots.into_iter().collect(),
        }
    }

    /// The 64-byte uniform slice for material `index`, if present.
    #[must_use]
    pub fn uniform_slice(&self, index: usize) -> Option<&[u8]> {
        let start = index.checked_mul(self.uniform_stride)?;
        self.uniform_bytes.get(start..start + 64)
    }
}

fn write_surface_uniform(
    material: &Material,
    texture: Option<Texture>,
    slot: &mut [u8],
) -> Sampler {
    let (rows, sampler, textured) = match texture {
        Some(texture) => (texture.transform.rows, texture.sampler, 1.0),
        None => (
            UvTransform::IDENTITY.rows,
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

/// Fitted camera [`Shot`] framing `scene`'s bounds (or [`EMPTY_BOUNDS`]) for `view`.
#[must_use]
pub fn fitted_shot(scene: &Scene, view: &View) -> Shot {
    #[expect(
        clippy::cast_precision_loss,
        reason = "an image side is at most the device's largest texture, far below 2^24"
    )]
    let aspect = if view.height == 0 {
        1.0
    } else {
        view.width as f32 / view.height as f32
    };
    Shot {
        camera: Camera::fit(scene.bounds().unwrap_or(EMPTY_BOUNDS), aspect),
        look: view.look,
        background: view.background,
    }
}

/// Packs the frame uniform buffer (`view_projection` matrix and normalized key-light/shading
/// `vec4`) for `shot`.
#[must_use]
pub fn frame_uniform_bytes(shot: &Shot) -> [u8; 80] {
    frame_uniform_from_parts(shot.camera.view_projection(), shot.look.shading)
}

fn frame_uniform_from_parts(view_projection: Mat4, shading: Shading) -> [u8; 80] {
    let shading_flag = match shading {
        Shading::Lit => 0.0,
        Shading::Normals => 1.0,
    };
    let light: Vec4 = LIGHT.normalize().extend(shading_flag);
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
    bytes
}

/// Which render pass stage emits a [`DrawStep`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawPass {
    /// Opaque and alpha-masked triangles.
    Opaque,
    /// Alpha-blended triangles drawn after opaque geometry.
    Blend,
    /// Wireframe edge lines.
    Edges,
}

impl DrawPass {
    /// Short name used in draw-list snapshots.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Opaque => "opaque",
            Self::Blend => "blend",
            Self::Edges => "edges",
        }
    }
}

/// One ordered indexed draw command with deduplicated pipeline, material and batch state changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawStep {
    /// Pass stage for this draw.
    pub pass: DrawPass,
    /// Pipeline active for this draw.
    pub pipeline: PipelineKey,
    /// `Some(key)` when the active pipeline changes before this draw.
    pub set_pipeline: Option<PipelineKey>,
    /// `Some(material)` when the active surface bind group changes before this draw.
    pub set_material: Option<usize>,
    /// `Some(batch)` when the active vertex/index buffers change before this draw.
    pub set_batch: Option<usize>,
    /// Material index in the uploaded scene.
    pub material: usize,
    /// Batch index in the uploaded scene.
    pub batch: usize,
    /// Base vertex added to each index.
    pub base_vertex: i32,
    /// First index in the active index buffer.
    pub first_index: u32,
    /// Number of indices drawn.
    pub index_count: u32,
}

/// Complete device-free draw plan for a single frame.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawList {
    /// Packed 80-byte frame uniform buffer.
    pub frame_uniform: [u8; 80],
    /// Linear RGBA clear colour.
    pub background: [f64; 4],
    /// Surface shading mode.
    pub shading: Shading,
    /// Primitive fill mode.
    pub fill: Fill,
    /// Ordered draw steps with redundant state bindings eliminated.
    pub steps: Vec<DrawStep>,
}

impl DrawList {
    /// Builds the ordered draw list for `meshes` (`surface_count` materials, `batch_count`
    /// batches) viewed through `shot`.
    #[must_use]
    pub fn build(
        meshes: &[MeshSlice],
        surface_count: usize,
        batch_count: usize,
        shot: &Shot,
    ) -> Self {
        let passes: &[DrawPass] = match shot.look.fill {
            Fill::Faces => &[DrawPass::Opaque, DrawPass::Blend],
            Fill::Edges => &[DrawPass::Edges],
        };
        let mut steps = Vec::new();
        let mut current_pipeline = None;
        let mut current_material = None;
        let mut current_batch = None;

        for &pass in passes {
            for mesh in meshes {
                if mesh.material >= surface_count || mesh.batch >= batch_count {
                    continue;
                }
                let (pipeline, first_index, index_count) = match pass {
                    DrawPass::Opaque if mesh.blend => continue,
                    DrawPass::Blend if !mesh.blend => continue,
                    DrawPass::Opaque | DrawPass::Blend => (
                        PipelineKey::faces(mesh.blend, mesh.double_sided),
                        mesh.first_index,
                        mesh.triangle_indices,
                    ),
                    DrawPass::Edges => (PipelineKey::Edges, mesh.edge_first, mesh.edge_indices),
                };
                if index_count == 0 {
                    continue;
                }
                let set_pipeline = if current_pipeline == Some(pipeline) {
                    None
                } else {
                    current_pipeline = Some(pipeline);
                    Some(pipeline)
                };
                let set_material = if current_material == Some(mesh.material) {
                    None
                } else {
                    current_material = Some(mesh.material);
                    Some(mesh.material)
                };
                let set_batch = if current_batch == Some(mesh.batch) {
                    None
                } else {
                    current_batch = Some(mesh.batch);
                    Some(mesh.batch)
                };
                steps.push(DrawStep {
                    pass,
                    pipeline,
                    set_pipeline,
                    set_material,
                    set_batch,
                    material: mesh.material,
                    batch: mesh.batch,
                    base_vertex: mesh.base_vertex,
                    first_index,
                    index_count,
                });
            }
        }

        Self {
            frame_uniform: frame_uniform_bytes(shot),
            background: shot.background,
            shading: shot.look.shading,
            fill: shot.look.fill,
            steps,
        }
    }

    /// Builds a deterministic human-readable snapshot of the frame configuration and draw steps.
    #[must_use]
    pub fn snapshot(&self) -> String {
        let shading = match self.shading {
            Shading::Lit => "lit",
            Shading::Normals => "normals",
        };
        let fill = match self.fill {
            Fill::Faces => "faces",
            Fill::Edges => "edges",
        };
        let [r, g, b, a] = self.background;
        let mut out = format!(
            "frame shading={shading} fill={fill} bg=[{r:.3},{g:.3},{b:.3},{a:.3}] steps={}\n",
            self.steps.len()
        );
        for (idx, step) in self.steps.iter().enumerate() {
            let _ = write!(
                out,
                "  #{idx} pass={} pipe={}",
                step.pass.label(),
                step.pipeline.label()
            );
            if let Some(p) = step.set_pipeline {
                let _ = write!(out, " +pipe({})", p.label());
            }
            if let Some(m) = step.set_material {
                let _ = write!(out, " +mat({m})");
            }
            if let Some(b) = step.set_batch {
                let _ = write!(out, " +batch({b})");
            }
            let end = step.first_index.saturating_add(step.index_count);
            let _ = writeln!(
                out,
                " draw({}..{}, base={})",
                step.first_index, end, step.base_vertex
            );
        }
        out
    }
}
