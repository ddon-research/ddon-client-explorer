//! What is drawn, built on the CPU from a glTF document: each triangle primitive of its default
//! scene in world space, its material and the base colour images.

mod build;

use crate::camera::Bounds;
use glam::Vec3;

/// A document and what it names by URI.
pub struct Input<'a> {
    /// The `.gltf` JSON text or the `.glb` container.
    pub document: &'a [u8],
    /// The bytes of a buffer or image the document names by URI, or why there are none.
    pub file: &'a dyn Fn(&str) -> Result<Vec<u8>, String>,
    /// An encoded image (PNG, JPEG) as RGBA, or why it does not decode.
    pub decode: &'a dyn Fn(&[u8]) -> Result<Image, String>,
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
    /// `COLOR_0` as linear RGBA; white without it.
    pub color: [f32; 4],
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
        }
    }
}

/// What is drawn: the triangles, their materials, the images those read, and what was left
/// out, each with its reason.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub draws: Vec<Draw>,
    pub materials: Vec<Material>,
    pub images: Vec<Image>,
    /// Each primitive, texture or image that is not drawn, and why.
    pub notes: Vec<String>,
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

    /// The box holding every vertex; `None` when nothing is drawn.
    pub fn bounds(&self) -> Option<Bounds> {
        Bounds::of(
            self.draws
                .iter()
                .flat_map(|draw| draw.vertices.iter())
                .map(|vertex| Vec3::from(vertex.position)),
        )
    }
}
