//! Pure shading-tier selection and native `.spkg` shader binding descriptors.

mod uniforms;

use uniforms::pack_float_constants_inner;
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

/// Optional DX9 `c#` starting register indices for per-frame and per-object transform matrices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MatrixRegisterSlots {
    /// Combined world-view-projection matrix (`fWorldViewProj`, 4 registers).
    pub world_view_proj: Option<u16>,
    /// Combined view-projection matrix (`fViewProj`, 4 registers).
    pub view_proj: Option<u16>,
    /// Object-to-world matrix (`fWorld`, 3 or 4 registers per [`Self::world_rows`]).
    pub world: Option<u16>,
    /// World-to-view matrix (`fView`, 4 registers).
    pub view: Option<u16>,
    /// View-to-clip projection matrix (`fProj`, 4 registers).
    pub proj: Option<u16>,
    /// Inverse-transpose world matrix (`fWorldInverseTranspose`, 3 or 4 registers).
    pub world_inverse_transpose: Option<u16>,
    /// Number of `vec4<f32>` rows allocated for `world` (`0` or `4` writes 4 rows; `3` writes 3).
    pub world_rows: u8,
    /// Optional `fScreenHalfPixelOffset` register (`c#`) forced to zero during constant packing.
    pub half_pixel_offset: Option<u16>,
}

impl MatrixRegisterSlots {
    /// Whether any slot depends on the per-object `world` matrix.
    #[must_use]
    pub const fn uses_world(self) -> bool {
        self.world.is_some()
            || self.world_view_proj.is_some()
            || self.world_inverse_transpose.is_some()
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

/// Standard vertex attribute sourced from `ddon-render`'s interleaved vertex buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NativeVertexAttrKind {
    /// World-space position (`float3` at offset 0).
    Position,
    /// World-space normal (`float3` at offset 12).
    Normal,
    /// Tangent vector and handedness (`float4` at offset 24).
    Tangent,
    /// Primary texture coordinates (`float2` at offset 40).
    Uv0,
    /// Secondary texture coordinates (`float2` at offset 48).
    Uv1,
    /// Vertex color (`float4` at offset 56).
    Color,
}

/// Mapping from a translated DX9 vertex shader input `@location(reg)` to a [`NativeVertexAttrKind`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NativeVertexAttr {
    /// WGSL `@location(N)` index in `vs_main` (DX9 input register number `vN`).
    pub location: u32,
    /// Vertex stream component bound at `location`.
    pub kind: NativeVertexAttrKind,
}

/// Single scalar channel extracted from a scene vertex or skin influence for co-packed
/// native `.spkg` vertex streams.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NativeVertexChannel {
    /// World/model-space X position.
    PositionX,
    /// World/model-space Y position.
    PositionY,
    /// World/model-space Z position.
    PositionZ,
    /// Surface normal X.
    NormalX,
    /// Surface normal Y.
    NormalY,
    /// Surface normal Z.
    NormalZ,
    /// Surface tangent X.
    TangentX,
    /// Surface tangent Y.
    TangentY,
    /// Surface tangent Z.
    TangentZ,
    /// Bitangent handedness (`+1.0` or `-1.0`).
    TangentW,
    /// Computed binormal X (`normalize(normal x tangent.xyz * tangent.w)`).
    BinormalX,
    /// Computed binormal Y.
    BinormalY,
    /// Computed binormal Z.
    BinormalZ,
    /// Primary texture coordinate U.
    Uv0U,
    /// Primary texture coordinate V.
    Uv0V,
    /// Secondary texture coordinate U.
    Uv1U,
    /// Secondary texture coordinate V.
    Uv1V,
    /// Vertex color red channel.
    ColorR,
    /// Vertex color green channel.
    ColorG,
    /// Vertex color blue channel.
    ColorB,
    /// Vertex color alpha channel.
    ColorA,
    /// Skin joint index `k` (`0..=3`).
    JointIndex(u8),
    /// Skin blend weight `k` (`0..=3`).
    JointWeight(u8),
    /// Baked ambient occlusion (`1.0` default).
    Occlusion,
    /// Constant `0.0`.
    ConstZero,
    /// Constant `1.0`.
    ConstOne,
}

/// Scalar encoding transform applied when packing a [`NativeVertexChannel`] into `f32`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NativeChannelTransform {
    /// Emit the channel value unchanged.
    Identity,
    /// Map signed `[-1.0, 1.0]` into `[0.0, 1.0]` (`v.clamp(-1.0, 1.0) * 0.5 + 0.5`) for
    /// packed inputs decoded by `* 2.0 - 1.0` in the vertex shader.
    SignedNormToUnorm,
    /// Pre-bias `Format::U16` (`v - 32768.0`) for inputs decoded by `+ 32768.0` in the vertex shader.
    U16Bias,
    /// Pre-bias `Format::S8` (`v + 128.0`) for inputs decoded by `- 128.0` in the vertex shader.
    S8Bias,
    /// Inverse of `Format::U8NL` (`(1.001 * v) / (1.0 + v)`) for inputs decoded by `v / (1.001 - v)`.
    U8nlCurve,
}

/// One `vec4<f32>` `@location(location)` input slot in a co-packed native `.spkg` vertex buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NativeVertexSlot {
    /// WGSL `@location(N)` index in `vs_main` (DX9 input register number `vN`).
    pub location: u32,
    /// Four channel sources and encoding transforms packed into `(x, y, z, w)`.
    pub channels: [(NativeVertexChannel, NativeChannelTransform); 4],
}

/// Complete co-packed vertex buffer layout required by a native `.spkg` vertex shader.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct NativeVertexLayout {
    /// Ordered `@location(N)` `vec4<f32>` slots; vertex stride is `slots.len() * 16` bytes.
    pub slots: Vec<NativeVertexSlot>,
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
    /// Initial DX9 float constants `(c_reg, [x, y, z, w])`.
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
        for (dst, value) in bytes
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(regs.into_iter().flatten())
        {
            *dst = value.to_le_bytes();
        }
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
        for (dst, value) in bytes
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(regs.into_iter().flatten())
        {
            *dst = value.to_le_bytes();
        }
        bytes
    }
}
