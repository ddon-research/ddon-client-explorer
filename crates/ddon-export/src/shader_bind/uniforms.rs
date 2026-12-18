//! Engine constant-buffer register extraction, special sampler-role classification, and
//! output-encode mode mapping for `.mfx` + `.spkg` shader resolution.

use ddon_client::shader_package::program::Stage;

/// Register, component lane (`0..4`), and register span for one shader stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SpkgStageSlot {
    /// Starting DX9 `c#` register index.
    pub reg: u16,
    /// First component lane inside `c[reg]` (`0 = x`, `1 = y`, `2 = z`, `3 = w`).
    pub component: u8,
    /// Number of consecutive `vec4<f32>` registers covered by this slot.
    pub count: u16,
}

/// Optional DX9 `c#` slot for an engine constant across vertex and pixel stages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SpkgEngineSlot {
    /// Location in the vertex shader stage, if bound.
    pub vs: Option<SpkgStageSlot>,
    /// Location in the pixel shader stage, if bound.
    pub ps: Option<SpkgStageSlot>,
}

impl SpkgEngineSlot {
    pub(super) fn set(&mut self, stage: Stage, reg: u16, component: u8, count: u16) {
        let slot = Some(SpkgStageSlot {
            reg,
            component,
            count,
        });
        match stage {
            Stage::Vertex => self.vs = slot,
            Stage::Pixel => self.ps = slot,
            Stage::Geometry => {}
        }
    }
}

/// Engine constant-buffer register slots extracted from `.spkg` `CTAB` and `.mfx` `CBUFFER`s.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SpkgEngineUniformSlots {
    /// `CBScreen::fScreenSize` (`float2`).
    pub screen_size: SpkgEngineSlot,
    /// `CBScreen::fScreenInverseSize` (`float2`).
    pub screen_inv_size: SpkgEngineSlot,
    /// `CBViewProjection::fView` (`float4x4`).
    pub view: SpkgEngineSlot,
    /// `CBViewProjection::fProj` (`float4x4`).
    pub proj: SpkgEngineSlot,
    /// `CBViewProjection::fViewProj` (`float4x4`).
    pub view_proj: SpkgEngineSlot,
    /// `CBViewProjection::fViewI` (`float4x4`).
    pub view_inv: SpkgEngineSlot,
    /// `CBViewProjection::fProjI` (`float4x4`).
    pub proj_inv: SpkgEngineSlot,
    /// `CBViewProjection::fViewProjI` (`float4x4`).
    pub view_proj_inv: SpkgEngineSlot,
    /// `CBViewProjection::fCameraPos` (`float3`).
    pub camera_pos: SpkgEngineSlot,
    /// `CBViewProjection::fCameraDir` (`float3`).
    pub camera_dir: SpkgEngineSlot,
    /// `CBViewProjection::fCameraFarClipLog2` (`float`).
    pub camera_far_clip_log2: SpkgEngineSlot,
    /// `CBViewProjection::fCameraFarClipLog2Inv` (`float`).
    pub camera_far_clip_log2_inv: SpkgEngineSlot,
    /// `CBAmbient::fAmbientColor` (`float3`).
    pub ambient_color: SpkgEngineSlot,
    /// `CBAmbient::fLightMapMask` (`float`).
    pub light_map_mask: SpkgEngineSlot,
    /// `CBAmbient::fEnvMapMask` (`float`).
    pub env_map_mask: SpkgEngineSlot,
    /// `CBAmbient::fLightMask` (`float2`).
    pub light_mask: SpkgEngineSlot,
    /// `CBAmbient::fDeferredLightingDiffuseLuminanceThreshold` (`float`).
    pub diffuse_luminance_threshold: SpkgEngineSlot,
    /// `CBAmbient::fSHCoef` (`float3[7]`).
    pub sh_coef: SpkgEngineSlot,
    /// `CBAmbient::fHalfLambertBlendCoeff` (`float`).
    pub half_lambert_blend_coeff: SpkgEngineSlot,
    /// `CBFog::fFogDensity` (`float`).
    pub fog_density: SpkgEngineSlot,
    /// `CBFog::fFogHDensity` (`float`).
    pub fog_h_density: SpkgEngineSlot,
    /// `CBHDRFactor::fHDRCompressEncode` (`float`).
    pub hdr_compress_encode: SpkgEngineSlot,
    /// `CBHDRFactor::fHDRCompressDecode` (`float`).
    pub hdr_compress_decode: SpkgEngineSlot,
    /// `CBHDRFactor::fHDRRelativeEncode` (`float`).
    pub hdr_relative_encode: SpkgEngineSlot,
    /// `CBHDRFactor::fHDRRelativeDecode` (`float`).
    pub hdr_relative_decode: SpkgEngineSlot,
    /// Optional `fExposure` (`float`).
    pub exposure: SpkgEngineSlot,
    /// `CBROPTest::fAlphaRef` (`float`).
    pub alpha_ref: SpkgEngineSlot,
    /// `CBROPTest::fGlobalTransparency` (`float`).
    pub global_transparency: SpkgEngineSlot,
    /// `CBDissolve::fDissolveScale` (`float2`).
    pub dissolve_scale: SpkgEngineSlot,
    /// `CBDissolve::fDissolveEnable` (`float`).
    pub dissolve_enable: SpkgEngineSlot,
    /// `CBLightMask::fLightMaskSelector` (`float3`).
    pub light_mask_selector: SpkgEngineSlot,
    /// `CBLightMask::fLightMaskRate` (`float`).
    pub light_mask_rate: SpkgEngineSlot,
    /// `CBSkinning::fMatrixMapScale` (`float`).
    pub matrix_map_scale: SpkgEngineSlot,
    /// `CBSkinning::fMatrixMapOffset` (`float2`).
    pub matrix_map_offset: SpkgEngineSlot,
    /// `__tMatrixMap__invsize` (`float4`).
    pub matrix_map_inv_size: SpkgEngineSlot,
    /// `CBDynamicLighting::sLightParam0` (`LIGHT_PARAM`).
    pub light_param0: SpkgEngineSlot,
    /// `CBDynamicLightingDL::sLightParamDL0` (`LIGHT_PARAM`).
    pub light_param_dl0: SpkgEngineSlot,
}

/// Engine semantic role for a DX9 sampler `s#`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpkgSamplerRole {
    /// Material texture resolved via `NamedMaterial::textures`.
    #[default]
    SceneTexture,
    /// Non-filtering `Rgba32Float` bone matrix palette texture (`tMatrixMap`).
    MatrixMap,
    /// Light accumulation buffer (`tLightAccumulationTexture0`).
    LightAccumulation0,
    /// White mask fallback (`tLightMaskMap` / `tAmbientMaskMap`).
    LightMaskWhite,
}

/// Post-pixel-shader color target encoding mode derived from `DrawState::encode_targets`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpkgOutputEncode {
    /// Linear RGBA output (`encode_targets = 0`).
    #[default]
    Raw,
    /// `FOutputEncodeSRGB` (`0x5`).
    Srgb0x5,
    /// `FOutputEncodeSRGBRCRGB` (`0x6`).
    SrgbRcRgb0x6,
    /// `FOutputEncodeSRGBRRRGBI` (`0x7`).
    SrgbRrRgbI0x7,
}

impl SpkgOutputEncode {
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

pub(super) fn classify_sampler_role(
    texture_slot: Option<&str>,
    sampler_name: &str,
) -> SpkgSamplerRole {
    let name = texture_slot.unwrap_or_else(|| {
        sampler_name
            .split_once("__")
            .map_or(sampler_name, |(_, rhs)| rhs)
    });
    match name {
        "tMatrixMap" => SpkgSamplerRole::MatrixMap,
        "tLightAccumulationTexture0" => SpkgSamplerRole::LightAccumulation0,
        "tLightMaskMap" | "tAmbientMaskMap" => SpkgSamplerRole::LightMaskWhite,
        _ => SpkgSamplerRole::SceneTexture,
    }
}

pub(super) fn record_engine_var(
    slots: &mut SpkgEngineUniformSlots,
    stage: Stage,
    name: &str,
    reg: u16,
    component: u8,
    count: u16,
) {
    let leaf = name.rsplit('.').next().unwrap_or(name);
    let target = match leaf {
        "fScreenSize" => &mut slots.screen_size,
        "fScreenInverseSize" => &mut slots.screen_inv_size,
        "fView" | "g_mView" => &mut slots.view,
        "fProj" | "fProjection" | "g_mProj" => &mut slots.proj,
        "fViewProj" | "g_mViewProj" => &mut slots.view_proj,
        "fViewI" => &mut slots.view_inv,
        "fProjI" => &mut slots.proj_inv,
        "fViewProjI" => &mut slots.view_proj_inv,
        "fCameraPos" => &mut slots.camera_pos,
        "fCameraDir" => &mut slots.camera_dir,
        "fCameraFarClipLog2" => &mut slots.camera_far_clip_log2,
        "fCameraFarClipLog2Inv" => &mut slots.camera_far_clip_log2_inv,
        "fAmbientColor" => &mut slots.ambient_color,
        "fLightMapMask" => &mut slots.light_map_mask,
        "fEnvMapMask" => &mut slots.env_map_mask,
        "fLightMask" => &mut slots.light_mask,
        "fDeferredLightingDiffuseLuminanceThreshold" => &mut slots.diffuse_luminance_threshold,
        "fSHCoef" => &mut slots.sh_coef,
        "fHalfLambertBlendCoeff" => &mut slots.half_lambert_blend_coeff,
        "fFogDensity" => &mut slots.fog_density,
        "fFogHDensity" => &mut slots.fog_h_density,
        "fHDRCompressEncode" => &mut slots.hdr_compress_encode,
        "fHDRCompressDecode" => &mut slots.hdr_compress_decode,
        "fHDRRelativeEncode" => &mut slots.hdr_relative_encode,
        "fHDRRelativeDecode" => &mut slots.hdr_relative_decode,
        "fExposure" => &mut slots.exposure,
        "fAlphaRef" => &mut slots.alpha_ref,
        "fGlobalTransparency" => &mut slots.global_transparency,
        "fDissolveScale" => &mut slots.dissolve_scale,
        "fDissolveEnable" => &mut slots.dissolve_enable,
        "fLightMaskSelector" => &mut slots.light_mask_selector,
        "fLightMaskRate" => &mut slots.light_mask_rate,
        "fMatrixMapScale" => &mut slots.matrix_map_scale,
        "fMatrixMapOffset" => &mut slots.matrix_map_offset,
        "__tMatrixMap__invsize" => &mut slots.matrix_map_inv_size,
        "sLightParam0" => &mut slots.light_param0,
        "sLightParamDL0" => &mut slots.light_param_dl0,
        _ => return,
    };
    target.set(stage, reg, component, count);
}
