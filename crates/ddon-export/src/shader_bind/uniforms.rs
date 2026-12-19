//! Engine constant-buffer register extraction, special sampler-role classification, and
//! output-encode mode mapping for `.mfx` + `.spkg` shader resolution.

use ddon_client::shader_package::program::Stage;
pub use ddon_render_api::{
    EngineRegisterSlot as SpkgEngineSlot, EngineUniformSlots as SpkgEngineUniformSlots,
    OutputEncode as SpkgOutputEncode, StageRegisterSlot as SpkgStageSlot,
};

/// Engine semantic role for a DX9 sampler `s#`.
pub type SpkgSamplerRole = ddon_render_api::SamplerRole<()>;

fn set_engine_slot(slot: &mut SpkgEngineSlot, stage: Stage, reg: u16, component: u8, count: u16) {
    let stage_slot = Some(SpkgStageSlot {
        reg,
        component,
        count,
    });
    match stage {
        Stage::Vertex => slot.vs = stage_slot,
        Stage::Pixel => slot.ps = stage_slot,
        Stage::Geometry => {}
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
        "tDepthMap" => SpkgSamplerRole::DepthMap,
        "tLightMaskMap" | "tAmbientMaskMap" => SpkgSamplerRole::LightMaskWhite,
        _ => SpkgSamplerRole::SceneTexture(()),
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
    set_engine_slot(target, stage, reg, component, count);
}
