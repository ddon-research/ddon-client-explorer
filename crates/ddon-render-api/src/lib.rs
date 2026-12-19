//! Pure rendering shader-binding descriptors shared between format exporters and GPU renderers.
//!
//! These plain-data descriptors capture Direct3D 9 shader-package (`rShaderPackage`) matrix and
//! engine constant-buffer register assignments, sampler semantic roles, color target output
//! encodings, vertex stream / `SHADER::playout` co-packed channel layouts, scene lights,
//! block-compressed texture formats, material sampler slots, and hardware blend equations.

mod blend;
mod light;
mod texture;

pub use blend::{BlendEquation, BlendFactor, BlendOp, ParseBlendFactorError, ParseBlendOpError};
pub use light::SceneLight;
pub use texture::{CompressedFormat, MaterialTextureSlot, ParseMaterialTextureSlotError};

/// Error returned when converting an unsupported row count into [`MatrixRows`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InvalidMatrixRows(pub u8);

impl std::fmt::Display for InvalidMatrixRows {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid matrix row count {} (expected 3 or 4)", self.0)
    }
}

impl std::error::Error for InvalidMatrixRows {}

/// Number of `vec4<f32>` rows written for per-object `world` matrices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MatrixRows {
    /// Three rows (`float4x3`, 3 registers).
    Three,
    /// Four rows (`float4x4`, 4 registers).
    #[default]
    Four,
}

impl MatrixRows {
    /// Returns the number of `vec4<f32>` registers occupied (`3` or `4`).
    #[must_use]
    pub const fn count(self) -> usize {
        match self {
            Self::Three => 3,
            Self::Four => 4,
        }
    }
}

impl TryFrom<u8> for MatrixRows {
    type Error = InvalidMatrixRows;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            3 => Ok(Self::Three),
            4 => Ok(Self::Four),
            other => Err(InvalidMatrixRows(other)),
        }
    }
}

/// Depth buffer comparison and write enables for a draw pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DepthState {
    /// Depth buffer comparison enabled (`GreaterEqual` when `true`, `Always` when `false`).
    pub test: bool,
    /// Depth buffer writes enabled.
    pub write: bool,
}

impl Default for DepthState {
    fn default() -> Self {
        Self {
            test: true,
            write: true,
        }
    }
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
    /// Number of `vec4<f32>` rows allocated for `world` (3 or 4).
    pub world_rows: MatrixRows,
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

/// Register, starting component lane (`0..4`), and register span for one shader stage (`vs` or `ps`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StageRegisterSlot {
    /// Starting DX9 `c#` register index.
    pub reg: u16,
    /// First component lane inside `c[reg]` (`0 = x`, `1 = y`, `2 = z`, `3 = w`).
    pub component: u8,
    /// Number of consecutive `vec4<f32>` registers covered by this slot.
    pub count: u16,
}

impl StageRegisterSlot {
    /// Creates a stage slot at `(reg, component)` spanning `count` registers.
    #[must_use]
    pub const fn new(reg: u16, component: u8, count: u16) -> Self {
        Self {
            reg,
            component,
            count,
        }
    }
}

/// Optional DX9 `c#` slot for an engine constant across vertex and pixel shader stages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct EngineRegisterSlot {
    /// Location in the vertex shader stage, if bound.
    pub vs: Option<StageRegisterSlot>,
    /// Location in the pixel shader stage, if bound.
    pub ps: Option<StageRegisterSlot>,
}

impl EngineRegisterSlot {
    /// Slot bound only in the vertex shader.
    #[must_use]
    pub const fn vs_only(reg: u16, component: u8, count: u16) -> Self {
        Self {
            vs: Some(StageRegisterSlot::new(reg, component, count)),
            ps: None,
        }
    }

    /// Slot bound only in the pixel shader.
    #[must_use]
    pub const fn ps_only(reg: u16, component: u8, count: u16) -> Self {
        Self {
            vs: None,
            ps: Some(StageRegisterSlot::new(reg, component, count)),
        }
    }

    /// Whether either stage binds this slot.
    #[must_use]
    pub const fn is_some(self) -> bool {
        self.vs.is_some() || self.ps.is_some()
    }
}

/// Engine constant-buffer register locations extracted from `.spkg` `CTAB` and `.mfx` `CBUFFER`s.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct EngineUniformSlots {
    /// `CBScreen::fScreenSize` (`float2`).
    pub screen_size: EngineRegisterSlot,
    /// `CBScreen::fScreenInverseSize` (`float2`).
    pub screen_inv_size: EngineRegisterSlot,
    /// `CBViewProjection::fView` (`float4x4`).
    pub view: EngineRegisterSlot,
    /// `CBViewProjection::fProj` (`float4x4`).
    pub proj: EngineRegisterSlot,
    /// `CBViewProjection::fViewProj` (`float4x4`).
    pub view_proj: EngineRegisterSlot,
    /// `CBViewProjection::fViewI` (`float4x4`).
    pub view_inv: EngineRegisterSlot,
    /// `CBViewProjection::fProjI` (`float4x4`).
    pub proj_inv: EngineRegisterSlot,
    /// `CBViewProjection::fViewProjI` (`float4x4`).
    pub view_proj_inv: EngineRegisterSlot,
    /// `CBViewProjection::fCameraPos` (`float3`).
    pub camera_pos: EngineRegisterSlot,
    /// `CBViewProjection::fCameraDir` (`float3`).
    pub camera_dir: EngineRegisterSlot,
    /// `CBViewProjection::fCameraFarClipLog2` (`float`).
    pub camera_far_clip_log2: EngineRegisterSlot,
    /// `CBViewProjection::fCameraFarClipLog2Inv` (`float`).
    pub camera_far_clip_log2_inv: EngineRegisterSlot,
    /// `CBAmbient::fAmbientColor` (`float3`).
    pub ambient_color: EngineRegisterSlot,
    /// `CBAmbient::fLightMapMask` (`float`).
    pub light_map_mask: EngineRegisterSlot,
    /// `CBAmbient::fEnvMapMask` (`float`).
    pub env_map_mask: EngineRegisterSlot,
    /// `CBAmbient::fLightMask` (`float2`).
    pub light_mask: EngineRegisterSlot,
    /// `CBAmbient::fDeferredLightingDiffuseLuminanceThreshold` (`float`).
    pub diffuse_luminance_threshold: EngineRegisterSlot,
    /// `CBAmbient::fSHCoef` (`float3[7]` across 7 `vec4` registers).
    pub sh_coef: EngineRegisterSlot,
    /// `CBAmbient::fHalfLambertBlendCoeff` (`float`).
    pub half_lambert_blend_coeff: EngineRegisterSlot,
    /// `CBFog::fFogDensity` (`float`).
    pub fog_density: EngineRegisterSlot,
    /// `CBFog::fFogHDensity` (`float`).
    pub fog_h_density: EngineRegisterSlot,
    /// `CBHDRFactor::fHDRCompressEncode` (`float`).
    pub hdr_compress_encode: EngineRegisterSlot,
    /// `CBHDRFactor::fHDRCompressDecode` (`float`).
    pub hdr_compress_decode: EngineRegisterSlot,
    /// `CBHDRFactor::fHDRRelativeEncode` (`float`).
    pub hdr_relative_encode: EngineRegisterSlot,
    /// `CBHDRFactor::fHDRRelativeDecode` (`float`).
    pub hdr_relative_decode: EngineRegisterSlot,
    /// Optional `fExposure` (`float`).
    pub exposure: EngineRegisterSlot,
    /// `CBROPTest::fAlphaRef` (`float`).
    pub alpha_ref: EngineRegisterSlot,
    /// `CBROPTest::fGlobalTransparency` (`float`).
    pub global_transparency: EngineRegisterSlot,
    /// `CBDissolve::fDissolveScale` (`float2`).
    pub dissolve_scale: EngineRegisterSlot,
    /// `CBDissolve::fDissolveEnable` (`float`).
    pub dissolve_enable: EngineRegisterSlot,
    /// `CBLightMask::fLightMaskSelector` (`float3`).
    pub light_mask_selector: EngineRegisterSlot,
    /// `CBLightMask::fLightMaskRate` (`float`).
    pub light_mask_rate: EngineRegisterSlot,
    /// `CBSkinning::fMatrixMapScale` (`float`).
    pub matrix_map_scale: EngineRegisterSlot,
    /// `CBSkinning::fMatrixMapOffset` (`float2`).
    pub matrix_map_offset: EngineRegisterSlot,
    /// `__tMatrixMap__invsize` (`float4`: `[1/w, 1/h, w, h]`).
    pub matrix_map_inv_size: EngineRegisterSlot,
    /// `CBDynamicLighting::sLightParam0` (`LIGHT_PARAM` struct).
    pub light_param0: EngineRegisterSlot,
    /// `CBDynamicLightingDL::sLightParamDL0` (`LIGHT_PARAM` struct).
    pub light_param_dl0: EngineRegisterSlot,
}

/// Engine semantic role for a DX9 sampler `s#` slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SamplerRole<T = ()> {
    /// Material texture resolved via material texture bindings.
    SceneTexture(T),
    /// Non-filtering `Rgba32Float` bone matrix palette texture (`tMatrixMap`).
    MatrixMap,
    /// Light accumulation buffer (`tLightAccumulationTexture0`).
    LightAccumulation0,
    /// Scene depth buffer (`tDepthMap`).
    DepthMap,
    /// White mask fallback (`tLightMaskMap` / `tAmbientMaskMap`).
    LightMaskWhite,
}

impl<T: Default> Default for SamplerRole<T> {
    fn default() -> Self {
        Self::SceneTexture(T::default())
    }
}

/// Rendering pass topology for a native `.spkg` shader binding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NativePassKind {
    /// Single-pass forward rendering directly into the color target.
    #[default]
    Forward,
    /// Light pre-pass deferred rendering: G-buffer pass, deferred lighting, then shading pass.
    LightPrePass {
        /// Technique pass index producing the G-buffer (`1` for 1-RT, `2` for 2-RT MRT).
        gbuffer_pass: u8,
        /// Whether the G-buffer pass writes two color render targets (`oC0` and `oC1`).
        mrt: bool,
    },
}

/// Post-pixel-shader color target encoding mode derived from `DrawState::encode_targets`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OutputEncode {
    /// Linear RGBA output written directly to `COLOR` (`encode_targets = 0`).
    #[default]
    Raw,
    /// `FOutputEncodeSRGB` (`0x5`): `rgb = sqrt(linear)`, `a = alpha`.
    Srgb0x5,
    /// `FOutputEncodeSRGBRCRGB` (`0x6`): `rgb = sqrt(linear * fHDRCompressEncode)`, `a = alpha`.
    SrgbRcRgb0x6,
    /// `FOutputEncodeSRGBRRRGBI` (`0x7`): `y = max(1 / max(max(rgb), 1), 0.01)`, `rgb = sqrt(linear * fHDRRelativeEncode * y)`, `a = y`.
    SrgbRrRgbI0x7,
}

impl OutputEncode {
    /// Decodes render-target-0's 4-bit nibble from `encode_targets`.
    #[must_use]
    pub const fn from_encode_targets(encode_targets: u32) -> Self {
        match encode_targets & 0xf {
            0x5 => Self::Srgb0x5,
            0x6 => Self::SrgbRcRgb0x6,
            0x7 => Self::SrgbRrRgbI0x7,
            _ => Self::Raw,
        }
    }
}

/// Standard vertex attribute sourced from the renderer's interleaved vertex buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VertexAttrKind {
    /// World-space position (`POSITION0`, `float3` at offset 0).
    Position,
    /// Surface normal (`NORMAL0`, `float3` at offset 12).
    Normal,
    /// Tangent vector and handedness (`TANGENT0`, `float4` at offset 24).
    Tangent,
    /// Primary texture coordinate (`TEXCOORD0`, `float2` at offset 40).
    Uv0,
    /// Secondary texture coordinate (`TEXCOORD1`, `float2` at offset 48).
    Uv1,
    /// Vertex color (`COLOR0`, `float4` at offset 56).
    Color,
}

/// Mapping from a translated DX9 vertex shader input `@location(reg)` to a [`VertexAttrKind`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VertexAttr {
    /// WGSL `@location(N)` index in `vs_main` (DX9 input register number `vN`).
    pub location: u32,
    /// Standard vertex stream component bound at `location`.
    pub kind: VertexAttrKind,
}

/// Single scalar channel extracted from a scene vertex or skin influence for co-packed
/// native `.spkg` vertex streams.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VertexChannel {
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

/// Scalar encoding transform applied when packing a [`VertexChannel`] into `f32`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChannelTransform {
    /// Emit the channel value unchanged.
    Identity,
    /// Map signed `[-1.0, 1.0]` into `[0.0, 1.0]` (`v.clamp(-1.0, 1.0) * 0.5 + 0.5`) for
    /// packed inputs decoded by `* 2.0 - 1.0` in the vertex shader (`Format::S8N`, `Format::Scmp3N`).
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
pub struct VertexSlot {
    /// WGSL `@location(N)` index in `vs_main` (DX9 input register number `vN`).
    pub location: u32,
    /// Four channel sources and encoding transforms packed into `(x, y, z, w)`.
    pub channels: [(VertexChannel, ChannelTransform); 4],
}

/// Complete co-packed vertex buffer layout required by a native `.spkg` vertex shader.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct VertexLayout {
    /// Ordered `@location(N)` `vec4<f32>` slots; vertex stride is `slots.len() * 16` bytes.
    pub slots: Vec<VertexSlot>,
}
