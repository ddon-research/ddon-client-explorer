//! What is drawn, built on the CPU from a glTF document: each triangle primitive of its default
//! scene in world space, its material and the base colour images.

mod build;
mod material_state;
mod pose;
mod spkg_binding;

pub use material_state::{
    BlendEquation, BlendFactor, BlendMode, BlendOp, ExtendedMaterialParams, MaterialRole,
    TechniqueFamily, TechniqueKind, WaterParams,
};
pub use pose::{EvaluatedPose, SceneNode};
pub use spkg_binding::{
    EngineRegisterSlot, MatrixRegisterSlots, NativeChannelTransform, NativeEngineUniformSlots,
    NativeFrameMatrices, NativeFrameUniforms, NativeOutputEncode, NativeSamplerRole,
    NativeShaderBinding, NativeShaderStatus, NativeVertexAttr, NativeVertexAttrKind,
    NativeVertexChannel, NativeVertexLayout, NativeVertexSlot, SPKG_BOOL_UNIFORM_BYTES,
    SPKG_FLOAT_UNIFORM_BYTES, SPKG_INT_UNIFORM_BYTES, ShadingTier, StageRegisterSlot,
    encode_matrix_map_texels,
};

use crate::camera::Bounds;
use crate::skinning::{DrawSkin, Skin};
use glam::Vec3;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

/// A document and what it names by URI.
pub struct Input<'a> {
    /// The `.gltf` JSON text or the `.glb` container.
    pub document: &'a [u8],
    /// The bytes of a buffer or image the document names by URI, or why there are none.
    pub file: &'a dyn Fn(&str) -> Result<Vec<u8>, String>,
    /// An encoded image (PNG, JPEG) as RGBA, or why it does not decode.
    pub decode: &'a dyn Fn(&[u8]) -> Result<Image, String>,
}

/// Block-compressed texture format supported for direct GPU upload.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CompressedFormat {
    /// 4x4 BC1 blocks (8 bytes/block), linear.
    Bc1Unorm,
    /// 4x4 BC1 blocks (8 bytes/block), sRGB.
    Bc1UnormSrgb,
    /// 4x4 BC2 blocks (16 bytes/block), linear.
    Bc2Unorm,
    /// 4x4 BC2 blocks (16 bytes/block), sRGB.
    Bc2UnormSrgb,
    /// 4x4 BC3 blocks (16 bytes/block), linear.
    Bc3Unorm,
    /// 4x4 BC3 blocks (16 bytes/block), sRGB.
    Bc3UnormSrgb,
    /// 4x4 BC4 single-channel blocks (8 bytes/block), linear unsigned normalized.
    Bc4Unorm,
    /// 4x4 BC5 two-channel blocks (16 bytes/block), linear unsigned normalized.
    Bc5Unorm,
    /// 4x4 BC5 two-channel blocks (16 bytes/block), linear signed normalized.
    Bc5Snorm,
    /// 4x4 BC7 blocks (16 bytes/block), linear.
    Bc7Unorm,
    /// 4x4 BC7 blocks (16 bytes/block), sRGB.
    Bc7UnormSrgb,
}

impl CompressedFormat {
    /// Bytes per 4x4 texel block.
    #[must_use]
    pub const fn block_bytes(self) -> u32 {
        match self {
            Self::Bc1Unorm | Self::Bc1UnormSrgb | Self::Bc4Unorm => 8,
            Self::Bc2Unorm
            | Self::Bc2UnormSrgb
            | Self::Bc3Unorm
            | Self::Bc3UnormSrgb
            | Self::Bc5Unorm
            | Self::Bc5Snorm
            | Self::Bc7Unorm
            | Self::Bc7UnormSrgb => 16,
        }
    }

    /// Returns the sRGB or linear variant of `self` when the format has one (`BC4`/`BC5` remain linear).
    #[must_use]
    pub const fn with_srgb(self, srgb: bool) -> Self {
        match (self, srgb) {
            (Self::Bc1Unorm | Self::Bc1UnormSrgb, true) => Self::Bc1UnormSrgb,
            (Self::Bc1Unorm | Self::Bc1UnormSrgb, false) => Self::Bc1Unorm,
            (Self::Bc2Unorm | Self::Bc2UnormSrgb, true) => Self::Bc2UnormSrgb,
            (Self::Bc2Unorm | Self::Bc2UnormSrgb, false) => Self::Bc2Unorm,
            (Self::Bc3Unorm | Self::Bc3UnormSrgb, true) => Self::Bc3UnormSrgb,
            (Self::Bc3Unorm | Self::Bc3UnormSrgb, false) => Self::Bc3Unorm,
            (Self::Bc7Unorm | Self::Bc7UnormSrgb, true) => Self::Bc7UnormSrgb,
            (Self::Bc7Unorm | Self::Bc7UnormSrgb, false) => Self::Bc7Unorm,
            (other, _) => other,
        }
    }
}

/// Software RGBA8 decoder fallback invoked when a device lacks `TEXTURE_COMPRESSION_BC`.
pub type FallbackDecoder = Arc<dyn Fn() -> Result<Image, String> + Send + Sync>;

/// Block-compressed texture mip chain (`4x4` texel blocks per mip level).
#[derive(Clone)]
pub struct CompressedImage {
    pub width: u32,
    pub height: u32,
    pub format: CompressedFormat,
    /// Tightly packed mip levels `0..mip_count` (at least level 0).
    pub mips: Vec<Vec<u8>>,
    /// Lazy RGBA8 software fallback invoked only when the device lacks `TEXTURE_COMPRESSION_BC`.
    pub fallback: Option<FallbackDecoder>,
}

impl fmt::Debug for CompressedImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompressedImage")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("format", &self.format)
            .field("mip_count", &self.mips.len())
            .field("has_fallback", &self.fallback.is_some())
            .finish()
    }
}

impl PartialEq for CompressedImage {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width
            && self.height == other.height
            && self.format == other.format
            && self.mips == other.mips
    }
}

/// Callback decoding an image by optional URI or embedded buffer bytes.
pub type ImageDecoder<'a> =
    dyn Fn(Option<&str>, Option<&[u8]>) -> Result<DecodedImage, String> + 'a;

/// Decoded image payload returned to [`Scene::read_decoded`].
pub enum DecodedImage {
    /// Uncompressed RGBA8 pixels.
    Rgba8(Image),
    /// Native block-compressed mip chain.
    Compressed(CompressedImage),
}

/// An image of 8-bit sRGB red, green, blue and alpha, row by row from the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Image {
    /// The pixel at column `x` and row `y`, or `None` outside the image.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let at = usize::try_from((u64::from(y) * u64::from(self.width) + u64::from(x)) * 4).ok()?;
        let pixel = self.pixels.get(at..at + 4)?;
        <[u8; 4]>::try_from(pixel).ok()
    }

    /// The image halved along each side (at least one pixel), each pixel the mean of the
    /// four it covers; `None` for one of no pixels or whose pixels do not fill it.
    pub fn downsample(&self) -> Option<Self> {
        let expected = usize::try_from(
            u64::from(self.width)
                .checked_mul(u64::from(self.height))?
                .checked_mul(4)?,
        )
        .ok()?;
        if self.width == 0 || self.height == 0 || self.pixels.len() != expected {
            return None;
        }
        let mut pixels = Vec::new();
        let (width, height) = downsample_rgba(&self.pixels, self.width, self.height, &mut pixels);
        Some(Self {
            width,
            height,
            pixels,
        })
    }
}

/// Writes `src` (`src_width` by `src_height` RGBA8) halved along each side into `dst`,
/// returning the downsampled `(width, height)`.
pub(crate) fn downsample_rgba(
    src: &[u8],
    src_width: u32,
    src_height: u32,
    dst: &mut Vec<u8>,
) -> (u32, u32) {
    let width = (src_width / 2).max(1);
    let height = (src_height / 2).max(1);
    let len = usize::try_from(width * height * 4).unwrap_or(0);
    dst.clear();
    dst.resize(len, 0);
    if src_width >= 2 && src_height >= 2 {
        let src_stride = usize::try_from(src_width).unwrap_or(0) * 4;
        let dst_stride = usize::try_from(width).unwrap_or(0) * 4;
        for (dst_row, two_rows) in dst
            .chunks_exact_mut(dst_stride)
            .zip(src.chunks_exact(src_stride * 2))
        {
            let (row0, row1) = two_rows.split_at(src_stride);
            for ((dst_px, c0), c1) in dst_row
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(row0.as_chunks::<8>().0)
                .zip(row1.as_chunks::<8>().0)
            {
                for ch in 0..4 {
                    let sum = u16::from(c0[ch])
                        + u16::from(c0[ch + 4])
                        + u16::from(c1[ch])
                        + u16::from(c1[ch + 4]);
                    #[expect(
                        clippy::cast_possible_truncation,
                        reason = "the rounded mean of four u8 channels is at most 255"
                    )]
                    let avg = ((sum + 2) >> 2) as u8;
                    dst_px[ch] = avg;
                }
            }
        }
    } else if src_width >= 2 || src_height >= 2 {
        for (dst_px, pair) in dst
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(src.as_chunks::<8>().0)
        {
            for ch in 0..4 {
                let sum = u16::from(pair[ch]) + u16::from(pair[ch + 4]);
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "the rounded mean of two u8 channels is at most 255"
                )]
                let avg = ((sum + 1) >> 1) as u8;
                dst_px[ch] = avg;
            }
        }
    } else if let (Some(dst_px), Some(src_px)) = (dst.get_mut(..4), src.get(..4)) {
        dst_px.copy_from_slice(src_px);
    }
    (width, height)
}

/// One vertex in world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    /// The unit normal; the face's when the primitive has none.
    pub normal: [f32; 3],
    /// Unit tangent (`xyz`) and bitangent handedness (`w`: `+1` or `-1`); `[1, 0, 0, 1]` when
    /// absent.
    pub tangent: [f32; 4],
    /// The coordinate the base colour texture is read at; zero without one.
    pub uv: [f32; 2],
    /// Secondary texture coordinate (`TEXCOORD_1`); zero without one.
    pub uv1: [f32; 2],
    /// `COLOR_0` as linear RGBA; white without it.
    pub color: [f32; 4],
}

impl Default for Vertex {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            normal: [0.0, 0.0, 1.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
            uv: [0.0; 2],
            uv1: [0.0; 2],
            color: [1.0; 4],
        }
    }
}

/// A triangle list in world space and the material it is drawn with.
#[derive(Clone, Debug, PartialEq)]
pub struct Draw {
    pub vertices: Vec<Vertex>,
    /// Three per triangle, each a vertex's index.
    pub indices: Vec<u32>,
    /// The index of its material in [`Scene::materials`].
    pub material: usize,
    /// The index in the document of the mesh it is a primitive of.
    pub mesh: usize,
}

/// How a material's alpha is used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Alpha {
    /// Alpha is ignored.
    Opaque,
    /// A fragment whose alpha is under the cutoff is not drawn; the rest are opaque.
    Mask(f32),
    /// Blended over what is behind, drawn after every opaque primitive.
    Blend,
}

/// How a texture coordinate past 0 to 1 reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
    Repeat,
    MirroredRepeat,
    ClampToEdge,
}

/// A texture's sampler: its wrapping per axis and whether it filters between texels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sampler {
    pub wrap_u: Wrap,
    pub wrap_v: Wrap,
    /// `false` for nearest-texel reads.
    pub linear: bool,
}

/// A texture coordinate's transform, `KHR_texture_transform`'s offset, rotation and scale as
/// the two rows of a 2 by 3 matrix: `u' = rows[0] · (u, v, 1)`, `v' = rows[1] · (u, v, 1)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UvTransform {
    pub rows: [[f32; 3]; 2],
}

impl UvTransform {
    /// The transform that leaves a coordinate as it is.
    pub const IDENTITY: Self = Self {
        rows: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
    };

    /// The transform of `offset`, `rotation` (radians) and `scale`, applied as glTF's
    /// extension defines: scale, then rotation, then offset.
    pub fn new(offset: [f32; 2], rotation: f32, scale: [f32; 2]) -> Self {
        let (sin, cos) = rotation.sin_cos();
        Self {
            rows: [
                [cos * scale[0], sin * scale[1], offset[0]],
                [-sin * scale[0], cos * scale[1], offset[1]],
            ],
        }
    }

    /// `uv` transformed.
    pub fn apply(&self, uv: [f32; 2]) -> [f32; 2] {
        let [u_row, v_row] = self.rows;
        [
            u_row[0] * uv[0] + u_row[1] * uv[1] + u_row[2],
            v_row[0] * uv[0] + v_row[1] * uv[1] + v_row[2],
        ]
    }
}

/// A material's base colour texture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Texture {
    /// The index of its image in [`Scene::images`].
    pub image: usize,
    pub sampler: Sampler,
    pub transform: UvTransform,
}

/// What a primitive is drawn with.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent hardware rasterizer, depth, and helper visibility flags"
)]
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    /// The material's name; `None` for the default material of a primitive with none.
    pub name: Option<String>,
    /// The base colour factor, linear RGBA.
    pub base_color: [f32; 4],
    /// The base colour texture; `None` without one, or when its image is missing.
    pub texture: Option<Texture>,
    /// The tangent-space normal map; `None` without one, or when its image is missing.
    pub normal_texture: Option<Texture>,
    /// Tangent-space normal map scale factor (`1.0` default).
    pub normal_scale: f32,
    /// Specular colour factor (`KHR_materials_specular`), linear RGB.
    pub specular_color: [f32; 3],
    /// Specular mask texture (`KHR_materials_specular`, alpha channel); `None` without one.
    pub specular_texture: Option<Texture>,
    /// Microfacet roughness factor in `[0.0, 1.0]`.
    pub roughness: f32,
    /// Emissive colour factor, linear RGB.
    pub emissive_factor: [f32; 3],
    /// Emissive texture; `None` without one, or when its image is missing.
    pub emissive_texture: Option<Texture>,
    pub alpha: Alpha,
    /// Both faces drawn, where a single-sided material's back faces are not.
    pub double_sided: bool,
    /// Helper or shadow-proxy material (`TMaterialNull`, near-zero alpha, or non-RGB write mask)
    /// hidden in default scene views.
    pub is_helper: bool,
    /// Raw MFX technique name (`ddon.states.class.named.technique`), when known.
    pub technique: Option<String>,
    /// Specific MFX technique classification.
    pub technique_kind: TechniqueKind,
    /// High-level MFX technique family.
    pub technique_family: TechniqueFamily,
    /// Resolved hardware/shader blend mode.
    pub blend_mode: BlendMode,
    /// Raw color-channel blend equation when specified in `draw.blend.color`.
    pub blend_equation: Option<BlendEquation>,
    /// Raw alpha-channel blend equation when specified in `draw.blend.alpha`.
    pub alpha_blend_equation: Option<BlendEquation>,
    /// Depth buffer comparison enabled (`draw.depth.test` is `Some`).
    pub depth_test: bool,
    /// Depth buffer write enabled (`draw.depth.write`).
    pub depth_write: bool,
    /// Engine draw pass index (`draw.draw_pass`), when present.
    pub draw_pass: Option<u8>,
    /// Functional material role used for proxy/deferred/collision classification.
    pub role: MaterialRole,
    /// Extended shader parameters and secondary texture slots.
    pub extended: ExtendedMaterialParams,
    /// Optional native `.spkg` shader program and uniform/sampler binding for [`ShadingTier::NativeSpkg`].
    pub native_shader: Option<NativeShaderBinding>,
}

impl Material {
    /// Returns the diagnostic execution status of [`Self::native_shader`].
    #[must_use]
    pub fn native_shader_status(&self) -> NativeShaderStatus {
        match &self.native_shader {
            Some(binding) => binding.status(),
            None => NativeShaderStatus::Unbound,
        }
    }
}

/// Partial in-place material update applied to an [`Uploaded`](crate::Uploaded) scene without
/// rebuilding vertex or index buffers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MaterialPatch {
    /// Replacement linear RGBA base colour factor.
    pub base_color_factor: Option<[f32; 4]>,
    /// Replacement linear RGB emissive factor.
    pub emissive_factor: Option<[f32; 3]>,
    /// Replacement microfacet roughness in `[0.0, 1.0]`.
    pub roughness: Option<f32>,
    /// Optional metallic factor in `[0.0, 1.0]`: interpolates specular tint between dielectric
    /// `[0.04; 3]` and the material's base colour RGB.
    pub metallic: Option<f32>,
    /// Replacement linear RGB specular colour factor (`KHR_materials_specular`).
    pub specular_color: Option<[f32; 3]>,
    /// Replacement tangent-space normal scale.
    pub normal_scale: Option<f32>,
    /// Replacement alpha cutoff (`>= 0.0` selects [`Alpha::Mask`]; `< 0.0` selects
    /// [`Alpha::Opaque`] unless [`Self::alpha`] is explicitly set).
    pub alpha_cutoff: Option<f32>,
    /// Replacement alpha mode; overrides [`Self::alpha_cutoff`] when both are set.
    pub alpha: Option<Alpha>,
    /// Replacement double-sided flag.
    pub double_sided: Option<bool>,
    /// Replacement base-colour RGBA image (uploaded as sRGB).
    pub base_texture: Option<Image>,
    /// Replacement tangent-space normal map RGBA image (uploaded as linear data).
    pub normal_texture: Option<Image>,
    /// Replacement emissive RGBA image (uploaded as sRGB).
    pub emissive_texture: Option<Image>,
    /// Replacement specular mask RGBA image (uploaded as linear data).
    pub specular_texture: Option<Image>,
}

impl MaterialPatch {
    /// Applies the scalar and enum overrides in `self` onto `material`.
    pub fn apply_to(&self, material: &mut Material) {
        if let Some(base_color) = self.base_color_factor {
            material.base_color = base_color;
        }
        if let Some(emissive) = self.emissive_factor {
            material.emissive_factor = emissive;
        }
        if let Some(roughness) = self.roughness {
            material.roughness = roughness.clamp(0.0, 1.0);
        }
        if let Some(metallic) = self.metallic {
            let m = metallic.clamp(0.0, 1.0);
            let inv = 1.0 - m;
            material.specular_color = [
                0.04 * inv + material.base_color[0] * m,
                0.04 * inv + material.base_color[1] * m,
                0.04 * inv + material.base_color[2] * m,
            ];
        }
        if let Some(specular) = self.specular_color {
            material.specular_color = specular;
        }
        if let Some(normal_scale) = self.normal_scale {
            material.normal_scale = normal_scale;
        }
        if let Some(alpha) = self.alpha {
            material.alpha = alpha;
        } else if let Some(cutoff) = self.alpha_cutoff {
            material.alpha = if cutoff >= 0.0 {
                Alpha::Mask(cutoff)
            } else {
                Alpha::Opaque
            };
        }
        if let Some(double_sided) = self.double_sided {
            material.double_sided = double_sided;
        }
    }
}

impl Default for Material {
    /// glTF's default material: white, opaque, single-sided, no texture.
    fn default() -> Self {
        Self {
            name: None,
            base_color: [1.0; 4],
            texture: None,
            normal_texture: None,
            normal_scale: 1.0,
            specular_color: [0.04; 3],
            specular_texture: None,
            roughness: 1.0,
            emissive_factor: [0.0; 3],
            emissive_texture: None,
            alpha: Alpha::Opaque,
            double_sided: false,
            is_helper: false,
            technique: None,
            technique_kind: TechniqueKind::Unknown,
            technique_family: TechniqueFamily::Unknown,
            blend_mode: BlendMode::Opaque,
            blend_equation: None,
            alpha_blend_equation: None,
            depth_test: true,
            depth_write: true,
            draw_pass: None,
            role: MaterialRole::Standard,
            extended: ExtendedMaterialParams::default(),
            native_shader: None,
        }
    }
}

/// A light source attached to a [`Scene`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SceneLight {
    /// Omnidirectional point light with smooth distance attenuation over `[start, end]`.
    Point {
        /// World-space light position.
        position: [f32; 3],
        /// Linear RGB intensity/colour during daytime.
        day_color: [f32; 3],
        /// Linear RGB intensity/colour at night.
        night_color: [f32; 3],
        /// Inner distance where intensity begins to attenuate.
        start: f32,
        /// Outer distance where intensity reaches zero.
        end: f32,
    },
    /// Infinite directional light (`direction` points from surface toward the light).
    Directional {
        /// Vector pointing from lit surfaces toward the light source.
        direction: [f32; 3],
        /// Linear RGB intensity/colour during daytime.
        day_color: [f32; 3],
        /// Linear RGB intensity/colour at night.
        night_color: [f32; 3],
    },
    /// Sky/ground hemisphere fill light.
    Hemisphere {
        /// Upper-hemisphere linear RGB colour during daytime.
        sky_day: [f32; 3],
        /// Lower-hemisphere linear RGB colour during daytime.
        ground_day: [f32; 3],
        /// Upper-hemisphere linear RGB colour at night.
        sky_night: [f32; 3],
        /// Lower-hemisphere linear RGB colour at night.
        ground_night: [f32; 3],
    },
    /// Constant ambient fill light.
    Ambient {
        /// Linear RGB ambient colour during daytime.
        day_color: [f32; 3],
        /// Linear RGB ambient colour at night.
        night_color: [f32; 3],
    },
}

/// What is drawn: the triangles, their materials, the images those read, and what was left
/// out, each with its reason.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub draws: Vec<Draw>,
    pub materials: Vec<Material>,
    pub images: Vec<Image>,
    /// Optional block-compressed payloads parallel to [`Self::images`].
    pub compressed_images: Vec<Option<CompressedImage>>,
    /// Each primitive, texture or image that is not drawn, and why.
    pub notes: Vec<String>,
    /// Material variant names (`KHR_materials_variants`) in document order.
    pub variants: Vec<String>,
    /// Per-draw variant material index overrides (`variant_index -> material_index`), parallel to [`Self::draws`].
    pub variant_materials: Vec<BTreeMap<usize, usize>>,
    /// Document skins (`joints`, `inverseBindMatrices`, bind world transforms).
    pub skins: Vec<Skin>,
    /// Per-draw skinning weights, parallel to [`Self::draws`].
    pub draw_skins: Vec<Option<DrawSkin>>,
    /// Stage or scene lights evaluated in `Lit` and `Shaded` modes when non-empty.
    pub lights: Vec<SceneLight>,
    /// Document node hierarchy (`parent`, `local`, `rest_world`) in glTF node index order.
    pub nodes: Vec<SceneNode>,
    /// Node indices in [`Self::nodes`] ordered so every parent precedes its children.
    pub topo_order: Vec<usize>,
    /// Source node index for each draw in [`Self::draws`], when read from a glTF document.
    pub draw_nodes: Vec<Option<usize>>,
    /// Unposed source vertices (bind space for skinned draws, local space for rigid draws in
    /// skinned scenes), parallel to [`Self::draws`] when populated.
    pub source_vertices: Vec<Option<Vec<Vertex>>>,
}

/// Why a document could not be read at all.
#[derive(Debug, thiserror::Error)]
pub enum SceneError {
    /// The bytes are not a glTF document.
    #[error("not a glTF document: {0}")]
    Document(String),
    /// A buffer the document names could not be had.
    #[error("buffer {index}: {reason}")]
    Buffer { index: usize, reason: String },
}

impl Scene {
    /// The scene of `input`'s document: its default scene, or else its first.
    pub fn read(input: &Input<'_>) -> Result<Self, SceneError> {
        build::read(input)
    }

    /// Reads a glTF document using `decode_image` per URI or embedded image, supporting direct
    /// block-compressed [`CompressedImage`] payloads alongside RGBA8 [`Image`]s.
    pub fn read_decoded(
        document: &[u8],
        file: &dyn Fn(&str) -> Result<Vec<u8>, String>,
        decode_image: &ImageDecoder<'_>,
    ) -> Result<Self, SceneError> {
        build::read_decoded(document, file, decode_image)
    }

    /// The box holding every vertex; `None` when nothing is drawn.
    pub fn bounds(&self) -> Option<Bounds> {
        Bounds::of(
            self.draws
                .iter()
                .flat_map(|draw| draw.vertices.iter())
                .map(|vertex| Vec3::from(vertex.position)),
        )
    }

    /// Material variant names (`KHR_materials_variants`) declared in the document.
    #[must_use]
    pub fn variants(&self) -> &[String] {
        &self.variants
    }

    /// Sets material variant names and per-draw `(variant_index -> material_index)` overrides.
    pub fn set_variants(
        &mut self,
        variants: Vec<String>,
        variant_materials: Vec<BTreeMap<usize, usize>>,
    ) {
        self.variants = variants;
        self.variant_materials = variant_materials;
    }

    /// Returns the material index used by `draw` under `variant` (`None` for the default
    /// material), or `None` if `draw` is out of range.
    #[must_use]
    pub fn draw_variant_material(&self, draw: usize, variant: Option<usize>) -> Option<usize> {
        let base = self.draws.get(draw)?.material;
        let Some(variant) = variant else {
            return Some(base);
        };
        let mapped = self
            .variant_materials
            .get(draw)
            .and_then(|map| map.get(&variant).copied())
            .unwrap_or(base);
        Some(mapped)
    }

    /// Returns a clone of this scene with each draw's active material switched to `variant`
    /// (`None` keeps the default material).
    #[must_use]
    pub fn with_variant(&self, variant: Option<usize>) -> Self {
        let mut cloned = self.clone();
        if let Some(variant) = variant {
            for (idx, draw) in cloned.draws.iter_mut().enumerate() {
                if let Some(mapped) = self
                    .variant_materials
                    .get(idx)
                    .and_then(|map| map.get(&variant).copied())
                {
                    draw.material = mapped;
                }
            }
        }
        cloned
    }

    /// Skins loaded from the document.
    #[must_use]
    pub fn skins(&self) -> &[Skin] {
        &self.skins
    }

    /// Per-vertex skinning binding for `draw`, if skinned.
    #[must_use]
    pub fn draw_skin(&self, draw: usize) -> Option<&DrawSkin> {
        self.draw_skins.get(draw).and_then(Option::as_ref)
    }

    /// Whether any draw in this scene carries skinning weights.
    #[must_use]
    pub fn has_skin(&self) -> bool {
        self.draw_skins.iter().any(Option::is_some)
    }

    /// Replaces this scene's skins and per-draw skinning bindings.
    pub fn set_skins(&mut self, skins: Vec<Skin>, draw_skins: Vec<Option<DrawSkin>>) {
        self.skins = skins;
        self.draw_skins = draw_skins;
    }

    /// Returns a clone keeping only draws for which `keep` returns `true`, preserving
    /// aligned variant mappings, skin bindings, and node metadata.
    #[must_use]
    pub fn retain_draws(&self, mut keep: impl FnMut(&Draw) -> bool) -> Self {
        let mut draws = Vec::new();
        let mut variant_materials = Vec::new();
        let mut draw_skins = Vec::new();
        let mut draw_nodes = Vec::new();
        let mut source_vertices = Vec::new();
        for (idx, draw) in self.draws.iter().enumerate() {
            if keep(draw) {
                draws.push(draw.clone());
                if let Some(map) = self.variant_materials.get(idx) {
                    variant_materials.push(map.clone());
                } else if !self.variant_materials.is_empty() {
                    variant_materials.push(BTreeMap::new());
                }
                if let Some(binding) = self.draw_skins.get(idx) {
                    draw_skins.push(binding.clone());
                } else if !self.draw_skins.is_empty() {
                    draw_skins.push(None);
                }
                if let Some(node) = self.draw_nodes.get(idx) {
                    draw_nodes.push(*node);
                } else if !self.draw_nodes.is_empty() {
                    draw_nodes.push(None);
                }
                if let Some(source) = self.source_vertices.get(idx) {
                    source_vertices.push(source.clone());
                } else if !self.source_vertices.is_empty() {
                    source_vertices.push(None);
                }
            }
        }
        Self {
            draws,
            materials: self.materials.clone(),
            images: self.images.clone(),
            compressed_images: self.compressed_images.clone(),
            notes: self.notes.clone(),
            variants: self.variants.clone(),
            variant_materials,
            skins: self.skins.clone(),
            draw_skins,
            lights: self.lights.clone(),
            nodes: self.nodes.clone(),
            topo_order: self.topo_order.clone(),
            draw_nodes,
            source_vertices,
        }
    }
}
