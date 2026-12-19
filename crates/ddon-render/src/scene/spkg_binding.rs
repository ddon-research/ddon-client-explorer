//! Pure shading-tier selection and native `.spkg` shader binding descriptors.

mod deferred;
mod uniform_cache;
mod uniforms;

pub use ddon_render_api::{
    ChannelTransform as NativeChannelTransform, DepthState, MatrixRegisterSlots, MatrixRows,
    NativePassKind, VertexAttr as NativeVertexAttr, VertexAttrKind as NativeVertexAttrKind,
    VertexChannel as NativeVertexChannel, VertexLayout as NativeVertexLayout,
    VertexSlot as NativeVertexSlot,
};
pub use deferred::{
    decode_gbuffer_normal, decode_log2_depth, encode_gbuffer_normal, encode_log2_depth,
    eval_deferred_brdf,
};
pub(crate) use uniform_cache::FloatConstantStageCache;
use uniforms::{ConstantStage, pack_float_constants_inner};
pub use uniforms::{
    EngineRegisterSlot, NativeEngineUniformSlots, NativeFrameUniforms, NativeOutputEncode,
    NativeSamplerRole, StageRegisterSlot, encode_matrix_map_texels,
};

use glam::Mat4;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Size in bytes of the DX9 `c0..c255` float constant uniform (`256 * 16`).
pub const SPKG_FLOAT_UNIFORM_BYTES: usize = 256 * 16;

/// Size in bytes of the DX9 `i0..i15` integer constant uniform (`16 * 16`).
pub const SPKG_INT_UNIFORM_BYTES: usize = 16 * 16;

/// Size in bytes of the DX9 `b0..b15` boolean constant uniform (`16 * 16`).
pub const SPKG_BOOL_UNIFORM_BYTES: usize = 16 * 16;

/// Error returned when parsing an unrecognized [`ShadingTier`] name.
#[derive(Clone, Debug, PartialEq, Eq, Hash, thiserror::Error)]
#[error("unknown shading tier '{0}'")]
pub struct ParseShadingTierError(pub String);

/// Active viewport shading tier controlling how scene materials select GPU shaders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ShadingTier {
    /// Baseline Blinn-Phong (`fs_main`) path while still honoring blend, depth, cull, and role.
    Standard,
    /// Multi-pipeline MFX technique-mapped forward shaders (default).
    #[default]
    TechniqueMapped,
    /// Native `.spkg` translated Naga-WGSL VS+PS execution, falling back to [`Self::TechniqueMapped`].
    NativeSpkg,
}

impl ShadingTier {
    /// Returns the canonical `snake_case` name of this shading tier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::TechniqueMapped => "technique_mapped",
            Self::NativeSpkg => "native_spkg",
        }
    }
}

impl std::str::FromStr for ShadingTier {
    type Err = ParseShadingTierError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "standard" => Ok(Self::Standard),
            "technique_mapped" => Ok(Self::TechniqueMapped),
            "native_spkg" => Ok(Self::NativeSpkg),
            _ => Err(ParseShadingTierError(s.to_owned())),
        }
    }
}

/// Per-frame and per-draw transform matrices injected into [`MatrixRegisterSlots`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativeFrameMatrices {
    /// Object-to-world transform.
    pub world: Mat4,
    /// World-to-view transform.
    pub view: Mat4,
    /// View-to-clip projection transform.
    pub proj: Mat4,
    /// Combined view-projection transform (`proj * view`).
    pub view_proj: Mat4,
    /// Combined world-view-projection transform (`view_proj * world`).
    pub world_view_proj: Mat4,
    /// Inverse-transpose of `world` for normal transforms.
    pub world_inverse_transpose: Mat4,
}

impl NativeFrameMatrices {
    /// Builds transform matrices from `camera` and `world`.
    #[must_use]
    pub fn from_camera(camera: &crate::camera::Camera, world: Mat4) -> Self {
        let view = camera.view_matrix();
        let proj = camera.projection_matrix();
        let view_proj = proj * view;
        let world_view_proj = view_proj * world;
        let world_inverse_transpose = if world == Mat4::IDENTITY {
            Mat4::IDENTITY
        } else {
            world.inverse().transpose()
        };
        Self {
            world,
            view,
            proj,
            view_proj,
            world_view_proj,
            world_inverse_transpose,
        }
    }
}

/// Pure native `.spkg` shader program and constant/sampler binding attached to a [`crate::Material`].
#[derive(Clone, Debug, PartialEq)]
pub struct NativeShaderBinding {
    /// 64-bit `sShader2::calcShaderID` request hash.
    pub shader_id: u64,
    /// Index of the vertex shader program in the package's `vs_list`.
    pub vs_index: u32,
    /// Index of the pixel shader program in the package's `ps_list`.
    pub ps_index: u32,
    /// Resolved MFX technique name, when known.
    pub technique_name: Option<String>,
    /// Engine draw pass index associated with the shader request, when known.
    pub draw_pass: Option<u8>,
    /// Translated and validated WGSL vertex shader module (`vs_main` -> `main`).
    pub vs_wgsl: Arc<str>,
    /// Translated and validated WGSL fragment shader module (`ps_main` -> `main`).
    pub ps_wgsl: Arc<str>,
    /// Initial vertex-stage DX9 float constants `(c_reg, [x, y, z, w])`. When non-empty,
    /// overrides [`Self::float_constants`] when seeding vertex-stage constants.
    pub vs_float_constants: Vec<(u16, [f32; 4])>,
    /// Initial pixel-stage (or shared legacy) DX9 float constants `(c_reg, [x, y, z, w])`.
    pub float_constants: Vec<(u16, [f32; 4])>,
    /// Initial DX9 integer constants `(i_reg, [x, y, z, w])`.
    pub int_constants: Vec<(u8, [i32; 4])>,
    /// Initial DX9 boolean constants `(b_reg, non_zero)`.
    pub bool_constants: Vec<(u8, u32)>,
    /// Matrix register slots populated with per-frame/per-instance transforms.
    pub matrix_slots: MatrixRegisterSlots,
    /// Engine constant-buffer register slots populated per frame and per draw.
    pub engine_slots: NativeEngineUniformSlots,
    /// DX9 sampler slot `s#` mapped to an image index in `Scene::images`.
    pub sampler_slots: BTreeMap<u8, usize>,
    /// Semantic engine role for DX9 sampler slots (`tMatrixMap`, `tLightAccumulationTexture0`, etc.).
    pub sampler_roles: BTreeMap<u8, NativeSamplerRole>,
    /// Post-pixel-shader color target encoding mode (`Raw`, `0x5`, `0x6`, `0x7`).
    pub output_encode: NativeOutputEncode,
    /// Vertex input bindings matching `vs_wgsl` `@location(reg)` inputs.
    pub vertex_streams: Vec<NativeVertexAttr>,
    /// Optional `SHADER::playout`-derived co-packed vertex layout; when `Some` and non-empty,
    /// overrides [`Self::vertex_streams`] and packs a dedicated per-draw vertex buffer.
    pub vertex_layout: Option<NativeVertexLayout>,
    /// Pass topology (`Forward` or `LightPrePass`).
    pub pass_kind: NativePassKind,
    /// Paired G-buffer pass binding (`pass=1` or `pass=2`) when `pass_kind` is `LightPrePass`.
    pub gbuffer_pass: Option<Box<NativeShaderBinding>>,
    /// Whether this shader executes cleanly in the forward viewport pass (single target `oC0`).
    pub forward_compatible: bool,
    /// Diagnostic reason when `forward_compatible` is `false` or execution falls back.
    pub fallback_reason: Option<String>,
}

/// Diagnostic execution status of a material's native `.spkg` shader binding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NativeShaderStatus {
    /// Material carries no resolved native `.spkg` binding.
    Unbound,
    /// Binding is forward-compatible and eligible for [`ShadingTier::NativeSpkg`].
    Ready {
        shader_id: u64,
        vs_index: u32,
        ps_index: u32,
    },
    /// Binding falls back to Tier-1 [`ShadingTier::TechniqueMapped`] with `reason`.
    Fallback {
        shader_id: u64,
        vs_index: u32,
        ps_index: u32,
        reason: String,
    },
}

impl NativeShaderStatus {
    /// Short diagnostic status label (`"Ready"`, `"Fallback"`, or `"Unbound"`).
    #[must_use]
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Ready { .. } => "Ready",
            Self::Fallback { .. } => "Fallback",
            Self::Unbound => "Unbound",
        }
    }

    /// Short diagnostic status label under `tier`, returning `"Active"` when [`Self::Ready`]
    /// is executing on [`ShadingTier::NativeSpkg`].
    #[must_use]
    pub const fn tier_label(&self, tier: ShadingTier) -> &'static str {
        match (self, tier) {
            (Self::Ready { .. }, ShadingTier::NativeSpkg) => "Active",
            _ => self.label(),
        }
    }
}

impl NativeShaderBinding {
    /// Short diagnostic status label (`"Active"` or `"Fallback"`).
    #[must_use]
    pub const fn status_label(&self) -> &'static str {
        if self.forward_compatible {
            "Active"
        } else {
            "Fallback"
        }
    }

    /// Returns the structured diagnostic status for this binding.
    #[must_use]
    pub fn status(&self) -> NativeShaderStatus {
        if self.forward_compatible {
            NativeShaderStatus::Ready {
                shader_id: self.shader_id,
                vs_index: self.vs_index,
                ps_index: self.ps_index,
            }
        } else {
            NativeShaderStatus::Fallback {
                shader_id: self.shader_id,
                vs_index: self.vs_index,
                ps_index: self.ps_index,
                reason: self
                    .fallback_reason
                    .clone()
                    .unwrap_or_else(|| "incompatible with single-target forward pass".to_owned()),
            }
        }
    }

    fn vs_seed_floats(&self) -> &[(u16, [f32; 4])] {
        if self.vs_float_constants.is_empty() {
            &self.float_constants
        } else {
            &self.vs_float_constants
        }
    }

    /// Builds a pre-packed vertex-stage constant buffer cache and dynamic patch list.
    pub(crate) fn vs_float_constant_cache(&self) -> FloatConstantStageCache {
        FloatConstantStageCache::new(
            self.vs_seed_floats(),
            self.matrix_slots,
            &self.engine_slots,
            ConstantStage::Vertex,
        )
    }

    /// Builds a pre-packed pixel-stage constant buffer cache and dynamic patch list.
    pub(crate) fn ps_float_constant_cache(&self) -> FloatConstantStageCache {
        FloatConstantStageCache::new(
            &self.float_constants,
            self.matrix_slots,
            &self.engine_slots,
            ConstantStage::Pixel,
        )
    }

    /// Packs the 4096-byte `c0..c255` uniform buffer from [`Self::float_constants`] and `matrices`.
    #[must_use]
    pub fn pack_float_constants(
        &self,
        matrices: &NativeFrameMatrices,
    ) -> [u8; SPKG_FLOAT_UNIFORM_BYTES] {
        let frame = NativeFrameUniforms::from_matrices(*matrices);
        self.pack_float_constants_with_frame(&frame)
    }

    /// Packs the 4096-byte `c0..c255` uniform buffer from [`Self::float_constants`],
    /// [`Self::matrix_slots`], [`Self::engine_slots`], and `frame`.
    #[must_use]
    pub fn pack_float_constants_with_frame(
        &self,
        frame: &NativeFrameUniforms,
    ) -> [u8; SPKG_FLOAT_UNIFORM_BYTES] {
        pack_float_constants_inner(
            &self.float_constants,
            self.matrix_slots,
            &self.engine_slots,
            frame,
            None,
        )
    }

    /// Packs the 4096-byte vertex-stage `c0..c255` uniform buffer from [`Self::vs_float_constants`]
    /// (falling back to [`Self::float_constants`] when empty), [`Self::matrix_slots`],
    /// vertex-stage [`Self::engine_slots`], and `frame`.
    #[must_use]
    pub fn pack_vs_float_constants_with_frame(
        &self,
        frame: &NativeFrameUniforms,
    ) -> [u8; SPKG_FLOAT_UNIFORM_BYTES] {
        pack_float_constants_inner(
            self.vs_seed_floats(),
            self.matrix_slots,
            &self.engine_slots,
            frame,
            Some(ConstantStage::Vertex),
        )
    }

    /// Packs the 4096-byte pixel-stage `c0..c255` uniform buffer from [`Self::float_constants`],
    /// pixel-stage [`Self::engine_slots`], and `frame`.
    #[must_use]
    pub fn pack_ps_float_constants_with_frame(
        &self,
        frame: &NativeFrameUniforms,
    ) -> [u8; SPKG_FLOAT_UNIFORM_BYTES] {
        pack_float_constants_inner(
            &self.float_constants,
            self.matrix_slots,
            &self.engine_slots,
            frame,
            Some(ConstantStage::Pixel),
        )
    }

    /// Packs the 256-byte `i0..i15` uniform buffer from [`Self::int_constants`].
    #[must_use]
    pub fn pack_int_constants(&self) -> [u8; SPKG_INT_UNIFORM_BYTES] {
        let mut regs = [[0_i32; 4]; 16];
        for &(reg, val) in &self.int_constants {
            if let Some(dst) = regs.get_mut(usize::from(reg)) {
                *dst = val;
            }
        }
        let mut bytes = [0u8; SPKG_INT_UNIFORM_BYTES];
        bytes.copy_from_slice(bytemuck::cast_slice(&regs));
        bytes
    }

    /// Packs the 256-byte `b0..b15` uniform buffer from [`Self::bool_constants`].
    #[must_use]
    pub fn pack_bool_constants(&self) -> [u8; SPKG_BOOL_UNIFORM_BYTES] {
        let mut regs = [[0_u32; 4]; 16];
        for &(reg, val) in &self.bool_constants {
            if let Some(dst) = regs.get_mut(usize::from(reg)) {
                *dst = [u32::from(val != 0), 0, 0, 0];
            }
        }
        let mut bytes = [0u8; SPKG_BOOL_UNIFORM_BYTES];
        bytes.copy_from_slice(bytemuck::cast_slice(&regs));
        bytes
    }
}
