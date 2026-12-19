//! What is drawn, built on the CPU from a glTF document: each triangle primitive of its default
//! scene in world space, its material and the base colour images.

mod build;
mod error;
mod image;
mod material_state;
mod pose;
mod spkg_binding;

pub use ddon_render_api::SceneLight;
pub use error::SceneError;
pub(crate) use image::downsample_rgba;
pub use image::{
    CompressedFormat, CompressedImage, DecodedImage, FallbackDecoder, Image, ImageDecoder,
    SceneImage,
};

pub use material_state::{
    BlendEquation, BlendFactor, BlendMode, BlendOp, ExtendedMaterialParams, ExtendedSurfaceKind,
    MaterialRole, TechniqueFamily, TechniqueKind, WaterParams,
};
pub use pose::{EvaluatedPose, SceneNode};
pub(crate) use spkg_binding::FloatConstantStageCache;
pub use spkg_binding::{
    DepthState, EngineRegisterSlot, MatrixRegisterSlots, MatrixRows, NativeChannelTransform,
    NativeEngineUniformSlots, NativeFrameMatrices, NativeFrameUniforms, NativeOutputEncode,
    NativePassKind, NativeSamplerRole, NativeShaderBinding, NativeShaderStatus, NativeVertexAttr,
    NativeVertexAttrKind, NativeVertexChannel, NativeVertexLayout, NativeVertexSlot,
    ParseShadingTierError, SPKG_BOOL_UNIFORM_BYTES, SPKG_FLOAT_UNIFORM_BYTES,
    SPKG_INT_UNIFORM_BYTES, ShadingTier, StageRegisterSlot, decode_gbuffer_normal,
    decode_log2_depth, encode_gbuffer_normal, encode_log2_depth, encode_matrix_map_texels,
    eval_deferred_brdf,
};

use crate::camera::Bounds;
use crate::skinning::{DrawSkin, Skin};
use glam::Vec3;
use std::collections::BTreeMap;

/// A document and what it names by URI.
pub struct Input<'a> {
    /// The `.gltf` JSON text or the `.glb` container.
    pub document: &'a [u8],
    /// The bytes of a buffer or image the document names by URI, or why there are none.
    pub file: &'a dyn Fn(&str) -> Result<Vec<u8>, SceneError>,
    /// An encoded image (PNG, JPEG) as RGBA, or why it does not decode.
    pub decode: &'a dyn Fn(&[u8]) -> Result<Image, SceneError>,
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
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draw {
    pub vertices: Vec<Vertex>,
    /// Three per triangle, each a vertex's index.
    pub indices: Vec<u32>,
    /// The index of its material in [`Scene::materials`].
    pub material: usize,
    /// The index in the document of the mesh it is a primitive of.
    pub mesh: usize,
    /// Optional per-vertex skinning binding into [`Scene::skins`].
    pub skin: Option<DrawSkin>,
    /// Optional source node index in [`Scene::nodes`], when read from a glTF document.
    pub node: Option<usize>,
    /// Per-draw material variant overrides (`variant_index -> material_index`).
    pub variant_materials: BTreeMap<usize, usize>,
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
    /// Depth buffer comparison and write enables (`draw.depth.test` / `draw.depth.write`).
    pub depth: DepthState,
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
            depth: DepthState::default(),
            draw_pass: None,
            role: MaterialRole::Standard,
            extended: ExtendedMaterialParams::default(),
            native_shader: None,
        }
    }
}

/// Summary counts for a [`Scene`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneStats {
    /// Number of draw primitives (`Scene::draws.len()`).
    pub draws: usize,
    /// Total triangle count summed across all draws.
    pub triangles: usize,
    /// Number of materials (`Scene::materials.len()`).
    pub materials: usize,
    /// Number of images (`Scene::images.len()`).
    pub images: usize,
}

/// What is drawn: the triangles, their materials, the images those read, and what was left
/// out, each with its reason.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub draws: Vec<Draw>,
    pub materials: Vec<Material>,
    pub images: Vec<SceneImage>,
    /// Each primitive, texture or image that is not drawn, and why.
    pub notes: Vec<String>,
    /// Material variant names (`KHR_materials_variants`) in document order.
    pub variants: Vec<String>,
    /// Document skins (`joints`, `inverseBindMatrices`, bind world transforms).
    pub skins: Vec<Skin>,
    /// Stage or scene lights evaluated in `Lit` and `Shaded` modes when non-empty.
    pub lights: Vec<SceneLight>,
    /// Document node hierarchy (`parent`, `local`, `rest_world`) in glTF node index order.
    pub nodes: Vec<SceneNode>,
    /// Node indices in [`Self::nodes`] ordered so every parent precedes its children.
    pub topo_order: Vec<usize>,
    /// Unposed source vertices (bind space for skinned draws, local space for rigid draws in
    /// skinned scenes), parallel to [`Self::draws`] when populated.
    pub source_vertices: Vec<Option<Vec<Vertex>>>,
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
        file: &dyn Fn(&str) -> Result<Vec<u8>, SceneError>,
        decode_image: &ImageDecoder<'_>,
    ) -> Result<Self, SceneError> {
        build::read_decoded(document, file, decode_image)
    }

    /// Returns primitive, triangle, material, and image counts for this scene.
    #[must_use]
    pub fn stats(&self) -> SceneStats {
        SceneStats {
            draws: self.draws.len(),
            triangles: self.draws.iter().map(|draw| draw.indices.len() / 3).sum(),
            materials: self.materials.len(),
            images: self.images.len(),
        }
    }

    /// Maximum number of non-zero skin weight influences across all skinned draws for each
    /// material in [`Self::materials`], indexed by material index.
    #[must_use]
    pub fn max_skin_weights_by_material(&self) -> Vec<u8> {
        let mut by_mat = vec![0u8; self.materials.len()];
        for draw in &self.draws {
            if let Some(skin) = &draw.skin
                && let Some(slot) = by_mat.get_mut(draw.material)
            {
                let max_w = skin
                    .vertices
                    .iter()
                    .map(|v| {
                        u8::try_from(v.weights.iter().filter(|&&w| w > 0.0).count()).unwrap_or(4)
                    })
                    .max()
                    .unwrap_or(0);
                *slot = (*slot).max(max_w);
            }
        }
        by_mat
    }

    /// Replaces [`Self::materials`] with one material per distinct [`Draw::mesh`] index built by
    /// `make_material`, remaps each draw's [`Draw::material`] to it, and clears declared variants
    /// and per-draw variant overrides that referenced the replaced materials table.
    pub fn recolor_by_mesh(&mut self, mut make_material: impl FnMut(usize) -> Material) {
        let mut parts: Vec<usize> = self.draws.iter().map(|draw| draw.mesh).collect();
        parts.sort_unstable();
        parts.dedup();
        self.materials = parts.iter().map(|&part| make_material(part)).collect();
        self.variants.clear();
        for draw in &mut self.draws {
            draw.material = parts.binary_search(&draw.mesh).unwrap_or(0);
            draw.variant_materials.clear();
        }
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
        let mut overrides = variant_materials.into_iter();
        for draw in &mut self.draws {
            draw.variant_materials = overrides.next().unwrap_or_default();
        }
    }

    /// Returns the material index used by `draw` under `variant` (`None` for the default
    /// material), or `None` if `draw` is out of range.
    #[must_use]
    pub fn draw_variant_material(&self, draw: usize, variant: Option<usize>) -> Option<usize> {
        let draw = self.draws.get(draw)?;
        let Some(variant) = variant else {
            return Some(draw.material);
        };
        let mapped = draw
            .variant_materials
            .get(&variant)
            .copied()
            .unwrap_or(draw.material);
        Some(mapped)
    }

    /// Returns a clone of this scene with each draw's active material switched to `variant`
    /// (`None` keeps the default material).
    #[must_use]
    pub fn with_variant(&self, variant: Option<usize>) -> Self {
        let mut cloned = self.clone();
        if let Some(variant) = variant {
            for draw in &mut cloned.draws {
                if let Some(&mapped) = draw.variant_materials.get(&variant) {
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
        self.draws.get(draw).and_then(|d| d.skin.as_ref())
    }

    /// Whether any draw in this scene carries skinning weights.
    #[must_use]
    pub fn has_skin(&self) -> bool {
        self.draws.iter().any(|d| d.skin.is_some())
    }

    /// Replaces this scene's skins and per-draw skinning bindings.
    pub fn set_skins(&mut self, skins: Vec<Skin>, draw_skins: Vec<Option<DrawSkin>>) {
        self.skins = skins;
        let mut skins_iter = draw_skins.into_iter();
        for draw in &mut self.draws {
            draw.skin = skins_iter.next().flatten();
        }
    }

    /// Returns a clone keeping only draws for which `keep` returns `true`, preserving
    /// aligned variant mappings, skin bindings, and node metadata.
    #[must_use]
    pub fn retain_draws(&self, mut keep: impl FnMut(&Draw) -> bool) -> Self {
        let mut draws = Vec::new();
        let mut source_vertices = Vec::new();
        for (idx, draw) in self.draws.iter().enumerate() {
            if keep(draw) {
                draws.push(draw.clone());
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
            notes: self.notes.clone(),
            variants: self.variants.clone(),
            skins: self.skins.clone(),
            lights: self.lights.clone(),
            nodes: self.nodes.clone(),
            topo_order: self.topo_order.clone(),
            source_vertices,
        }
    }
}
