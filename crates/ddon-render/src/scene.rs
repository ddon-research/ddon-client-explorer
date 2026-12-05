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
}

/// One vertex in world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    /// The unit normal; the face's when the primitive has none.
    pub normal: [f32; 3],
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
    pub alpha: Alpha,
    /// Both faces drawn, where a single-sided material's back faces are not.
    pub double_sided: bool,
}

impl Default for Material {
    /// glTF's default material: white, opaque, single-sided, no texture.
    fn default() -> Self {
        Self {
            name: None,
            base_color: [1.0; 4],
            texture: None,
            alpha: Alpha::Opaque,
            double_sided: false,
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
