//! Engine constant-buffer register slots, per-frame uniform packing, sampler roles, and
//! HDR output-encode modes for native `.spkg` shaders.

use super::{MatrixRegisterSlots, NativeFrameMatrices, SPKG_FLOAT_UNIFORM_BYTES};
use crate::camera::Camera;
use crate::plan::LIGHT;
use crate::scene::SceneLight;
use glam::{Mat4, Vec3};

/// Register, starting component lane (`0..4`), and register count for one stage (`vs` or `ps`).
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
    /// Location in the vertex shader stage, if referenced.
    pub vs: Option<StageRegisterSlot>,
    /// Location in the pixel shader stage, if referenced.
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
pub struct NativeEngineUniformSlots {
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
pub enum NativeSamplerRole {
    /// Material texture mapped to an image index in `Scene::images`.
    SceneTexture(usize),
    /// Non-filtering `Rgba32Float` joint matrix palette texture (`tMatrixMap`).
    MatrixMap,
    /// Light accumulation buffer fallback (`tLightAccumulationTexture0`).
    LightAccumulation0,
    /// White mask fallback (`tLightMaskMap` / `tAmbientMaskMap`).
    LightMaskWhite,
}

/// Post-pixel-shader color target encoding used by a native `.spkg` fragment program.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NativeOutputEncode {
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

/// Per-frame and per-draw engine uniform values packed into DX9 `c0..c255`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativeFrameUniforms {
    /// Object and camera transform matrices.
    pub matrices: NativeFrameMatrices,
    /// Inverse world-to-view matrix (`fViewI`).
    pub view_inv: Mat4,
    /// Inverse view-to-clip matrix (`fProjI`).
    pub proj_inv: Mat4,
    /// Inverse world-to-clip matrix (`fViewProjI`).
    pub view_proj_inv: Mat4,
    /// World-space camera eye position (`fCameraPos`).
    pub camera_pos: [f32; 3],
    /// Normalized world-space view direction (`fCameraDir`).
    pub camera_dir: [f32; 3],
    /// `log2(far + 1.0)` (`fCameraFarClipLog2`).
    pub camera_far_clip_log2: f32,
    /// `1.0 / log2(far + 1.0)` (`fCameraFarClipLog2Inv`).
    pub camera_far_clip_log2_inv: f32,
    /// Target viewport width and height in pixels (`fScreenSize`).
    pub screen_size: [f32; 2],
    /// Reciprocal viewport size (`fScreenInverseSize`).
    pub screen_inv_size: [f32; 2],
    /// Neutral hemisphere spherical harmonics (`fSHCoef[7]`).
    pub sh_coef: [[f32; 4]; 7],
    /// Constant ambient color (`fAmbientColor`).
    pub ambient_color: [f32; 3],
    /// Deferred lighting diffuse luminance threshold (`fDeferredLightingDiffuseLuminanceThreshold`).
    pub diffuse_luminance_threshold: f32,
    /// Half-Lambert blend coefficient (`fHalfLambertBlendCoeff`).
    pub half_lambert_blend_coeff: f32,
    /// Lightmap mask weight (`fLightMapMask`).
    pub light_map_mask: f32,
    /// Environment map mask weight (`fEnvMapMask`).
    pub env_map_mask: f32,
    /// Distance fog density (`fFogDensity`, forced to `0.0`).
    pub fog_density: f32,
    /// Height fog density (`fFogHDensity`, forced to `0.0`).
    pub fog_h_density: f32,
    /// HDR compress encode factor (`fHDRCompressEncode`).
    pub hdr_compress_encode: f32,
    /// HDR compress decode factor (`fHDRCompressDecode`).
    pub hdr_compress_decode: f32,
    /// HDR relative encode factor (`fHDRRelativeEncode`).
    pub hdr_relative_encode: f32,
    /// HDR relative decode factor (`fHDRRelativeDecode`).
    pub hdr_relative_decode: f32,
    /// Optional exposure multiplier (`fExposure`).
    pub exposure: f32,
    /// Optional alpha-test cutoff override (`fAlphaRef`).
    pub alpha_ref: Option<f32>,
    /// Global transparency multiplier (`fGlobalTransparency`).
    pub global_transparency: f32,
    /// Dissolve UV scale (`fDissolveScale`).
    pub dissolve_scale: [f32; 2],
    /// Dissolve enable (`fDissolveEnable`, `0.0` for no discard).
    pub dissolve_enable: f32,
    /// Light mask fallback (`fLightMask`).
    pub light_mask: [f32; 2],
    /// Light mask channel selector (`fLightMaskSelector`).
    pub light_mask_selector: [f32; 3],
    /// Light mask blend rate (`fLightMaskRate`).
    pub light_mask_rate: f32,
    /// Joint matrix map horizontal stride per bone in normalized U (`fMatrixMapScale`).
    pub matrix_map_scale: f32,
    /// Joint matrix map UV origin for bone 0 texel center (`fMatrixMapOffset`).
    pub matrix_map_offset: [f32; 2],
    /// Reciprocal and pixel dimensions of `tMatrixMap` (`__tMatrixMap__invsize`).
    pub matrix_map_inv_size: [f32; 4],
    /// Key directional light vector pointing from surface toward light (`sLightParam0.fLightDir`).
    pub key_light_dir: [f32; 3],
    /// Key directional light linear RGB intensity (`sLightParam0.fLightColor`).
    pub key_light_color: [f32; 3],
    /// Key light diffuse/specular balance (`sLightParam0.fLightBalance`).
    pub key_light_balance: f32,
}

impl NativeFrameUniforms {
    /// Builds frame uniforms from `matrices` with neutral camera, lighting, viewport, and
    /// identity skin-map defaults.
    #[must_use]
    pub fn from_matrices(matrices: NativeFrameMatrices) -> Self {
        let view_inv = matrices.view.inverse();
        let proj_inv = matrices.proj.inverse();
        let view_proj_inv = matrices.view_proj.inverse();
        let camera_pos = view_inv.transform_point3(Vec3::ZERO).to_array();
        let camera_dir = (-view_inv.z_axis.truncate())
            .normalize_or(Vec3::NEG_Z)
            .to_array();
        let tex_width = 3.0_f32;
        Self {
            matrices,
            view_inv,
            proj_inv,
            view_proj_inv,
            camera_pos,
            camera_dir,
            camera_far_clip_log2: 10.0,
            camera_far_clip_log2_inv: 0.1,
            screen_size: [1280.0, 720.0],
            screen_inv_size: [1.0 / 1280.0, 1.0 / 720.0],
            sh_coef: [
                [0.0, 0.15, 0.0, 0.40],
                [0.0, 0.15, 0.0, 0.40],
                [0.0, 0.15, 0.0, 0.40],
                [0.0; 4],
                [0.0; 4],
                [0.0; 4],
                [0.0; 4],
            ],
            ambient_color: [0.15, 0.15, 0.15],
            diffuse_luminance_threshold: 0.125,
            half_lambert_blend_coeff: 1.0,
            light_map_mask: 1.0,
            env_map_mask: 1.0,
            fog_density: 0.0,
            fog_h_density: 0.0,
            hdr_compress_encode: 1.0,
            hdr_compress_decode: 1.0,
            hdr_relative_encode: 1.0,
            hdr_relative_decode: 1.0,
            exposure: 1.0,
            alpha_ref: None,
            global_transparency: 1.0,
            dissolve_scale: [1.0, 1.0],
            dissolve_enable: 0.0,
            light_mask: [1.0, 1.0],
            light_mask_selector: [0.0, 0.0, 0.0],
            light_mask_rate: 0.0,
            matrix_map_scale: 3.0 / tex_width,
            matrix_map_offset: [0.5 / tex_width, 0.5],
            matrix_map_inv_size: [1.0 / tex_width, 1.0, tex_width, 1.0],
            key_light_dir: LIGHT.normalize().to_array(),
            key_light_color: [0.85, 0.85, 0.85],
            key_light_balance: 1.0,
        }
    }

    /// Builds frame uniforms from `camera`, `world`, `lights`, viewport `(width, height)`, and
    /// `skin_matrix_count`.
    #[must_use]
    pub fn from_camera_and_scene(
        camera: &Camera,
        world: Mat4,
        lights: &[SceneLight],
        width: u32,
        height: u32,
        skin_matrix_count: usize,
    ) -> Self {
        let matrices = NativeFrameMatrices::from_camera(camera, world);
        let mut out = Self::from_matrices(matrices);
        out.camera_pos = camera.eye.to_array();
        out.camera_dir = (camera.target - camera.eye)
            .normalize_or(Vec3::NEG_Z)
            .to_array();
        let far = camera.far.max(camera.near + 1.0);
        let log2_far = (far + 1.0).log2();
        out.camera_far_clip_log2 = log2_far;
        out.camera_far_clip_log2_inv = if log2_far > 0.0 { 1.0 / log2_far } else { 0.0 };
        #[expect(
            clippy::cast_precision_loss,
            reason = "viewport dimensions fit comfortably inside f32 exact integer range"
        )]
        let (w, h) = (width.max(1) as f32, height.max(1) as f32);
        out.screen_size = [w, h];
        out.screen_inv_size = [1.0 / w, 1.0 / h];
        #[expect(
            clippy::cast_precision_loss,
            reason = "skin joint matrix count is well within f32 exact integer range"
        )]
        let tex_width = skin_matrix_count.max(1).saturating_mul(3) as f32;
        out.matrix_map_scale = 3.0 / tex_width;
        out.matrix_map_offset = [0.5 / tex_width, 0.5];
        out.matrix_map_inv_size = [1.0 / tex_width, 1.0, tex_width, 1.0];
        let (dir, color) = resolve_key_light(lights, camera);
        out.key_light_dir = dir;
        out.key_light_color = color;
        out
    }
}

fn resolve_key_light(lights: &[SceneLight], camera: &Camera) -> ([f32; 3], [f32; 3]) {
    for light in lights {
        if let SceneLight::Directional {
            direction,
            day_color,
            ..
        } = *light
        {
            let dir = Vec3::from(direction).normalize_or_zero();
            if dir != Vec3::ZERO {
                return (dir.to_array(), day_color);
            }
        }
    }
    for light in lights {
        if let SceneLight::Point {
            position,
            day_color,
            ..
        } = *light
        {
            let dir = Vec3::from(position).normalize_or_zero();
            if dir != Vec3::ZERO {
                return (dir.to_array(), day_color);
            }
        }
    }
    let fallback_dir = (camera.eye - camera.target)
        .normalize_or(LIGHT.normalize())
        .to_array();
    (fallback_dir, [0.85, 0.85, 0.85])
}

/// Packs `skin_matrices` into `tMatrixMap` `Rgba32Float` texels (`3` horizontal texels per joint:
/// rows `0`, `1`, `2` of each `float3x4`), returning `(texture_width, texels)`.
#[must_use]
pub fn encode_matrix_map_texels(skin_matrices: &[Mat4]) -> (u32, Vec<[f32; 4]>) {
    let count = skin_matrices.len().max(1);
    let width = u32::try_from(count.saturating_mul(3)).unwrap_or(3);
    let mut texels = Vec::with_capacity(count.saturating_mul(3));
    if skin_matrices.is_empty() {
        let id = Mat4::IDENTITY;
        texels.push(id.row(0).to_array());
        texels.push(id.row(1).to_array());
        texels.push(id.row(2).to_array());
    } else {
        for mat in skin_matrices {
            texels.push(mat.row(0).to_array());
            texels.push(mat.row(1).to_array());
            texels.push(mat.row(2).to_array());
        }
    }
    (width, texels)
}

pub(super) fn pack_float_constants_inner(
    float_constants: &[(u16, [f32; 4])],
    matrix_slots: MatrixRegisterSlots,
    engine_slots: &NativeEngineUniformSlots,
    frame: &NativeFrameUniforms,
) -> [u8; SPKG_FLOAT_UNIFORM_BYTES] {
    let mut regs = [[0.0_f32; 4]; 256];
    for &(reg, val) in float_constants {
        if let Some(dst) = regs.get_mut(usize::from(reg)) {
            *dst = val;
        }
    }

    let matrices = &frame.matrices;
    write_matrix(
        &mut regs,
        matrix_slots.world_view_proj,
        matrices.world_view_proj,
        4,
    );
    write_matrix(&mut regs, matrix_slots.view_proj, matrices.view_proj, 4);
    let world_rows = match matrix_slots.world_rows {
        1..=3 => usize::from(matrix_slots.world_rows),
        _ => 4,
    };
    write_matrix(&mut regs, matrix_slots.world, matrices.world, world_rows);
    write_matrix(&mut regs, matrix_slots.view, matrices.view, 4);
    write_matrix(&mut regs, matrix_slots.proj, matrices.proj, 4);
    write_matrix(
        &mut regs,
        matrix_slots.world_inverse_transpose,
        matrices.world_inverse_transpose,
        world_rows,
    );
    if let Some(reg) = matrix_slots.half_pixel_offset.map(usize::from)
        && let Some(dst) = regs.get_mut(reg)
    {
        *dst = [0.0; 4];
    }

    write_engine_camera_and_lighting(&mut regs, engine_slots, frame);
    write_engine_post_and_skin(&mut regs, engine_slots, frame);

    let mut bytes = [0u8; SPKG_FLOAT_UNIFORM_BYTES];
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

fn write_engine_camera_and_lighting(
    regs: &mut [[f32; 4]; 256],
    engine_slots: &NativeEngineUniformSlots,
    frame: &NativeFrameUniforms,
) {
    let matrices = &frame.matrices;
    write_engine_matrix(regs, engine_slots.view, matrices.view);
    write_engine_matrix(regs, engine_slots.proj, matrices.proj);
    write_engine_matrix(regs, engine_slots.view_proj, matrices.view_proj);
    write_engine_matrix(regs, engine_slots.view_inv, frame.view_inv);
    write_engine_matrix(regs, engine_slots.proj_inv, frame.proj_inv);
    write_engine_matrix(regs, engine_slots.view_proj_inv, frame.view_proj_inv);

    write_slice(regs, engine_slots.screen_size, &frame.screen_size);
    write_slice(regs, engine_slots.screen_inv_size, &frame.screen_inv_size);
    write_slice(regs, engine_slots.camera_pos, &frame.camera_pos);
    write_slice(regs, engine_slots.camera_dir, &frame.camera_dir);
    write_slice(
        regs,
        engine_slots.camera_far_clip_log2,
        &[frame.camera_far_clip_log2],
    );
    write_slice(
        regs,
        engine_slots.camera_far_clip_log2_inv,
        &[frame.camera_far_clip_log2_inv],
    );

    write_slice(regs, engine_slots.ambient_color, &frame.ambient_color);
    write_slice(regs, engine_slots.light_map_mask, &[frame.light_map_mask]);
    write_slice(regs, engine_slots.env_map_mask, &[frame.env_map_mask]);
    write_slice(regs, engine_slots.light_mask, &frame.light_mask);
    write_slice(
        regs,
        engine_slots.diffuse_luminance_threshold,
        &[frame.diffuse_luminance_threshold],
    );
    write_sh_coef(regs, engine_slots.sh_coef, &frame.sh_coef);
    write_slice(
        regs,
        engine_slots.half_lambert_blend_coeff,
        &[frame.half_lambert_blend_coeff],
    );
    write_light_param(regs, engine_slots.light_param0, frame);
    write_light_param(regs, engine_slots.light_param_dl0, frame);
}

fn write_engine_post_and_skin(
    regs: &mut [[f32; 4]; 256],
    engine_slots: &NativeEngineUniformSlots,
    frame: &NativeFrameUniforms,
) {
    write_slice(regs, engine_slots.fog_density, &[frame.fog_density]);
    write_slice(regs, engine_slots.fog_h_density, &[frame.fog_h_density]);

    write_slice(
        regs,
        engine_slots.hdr_compress_encode,
        &[frame.hdr_compress_encode],
    );
    write_slice(
        regs,
        engine_slots.hdr_compress_decode,
        &[frame.hdr_compress_decode],
    );
    write_slice(
        regs,
        engine_slots.hdr_relative_encode,
        &[frame.hdr_relative_encode],
    );
    write_slice(
        regs,
        engine_slots.hdr_relative_decode,
        &[frame.hdr_relative_decode],
    );
    write_slice(regs, engine_slots.exposure, &[frame.exposure]);

    if let Some(alpha_ref) = frame.alpha_ref {
        write_slice(regs, engine_slots.alpha_ref, &[alpha_ref]);
    }
    write_slice(
        regs,
        engine_slots.global_transparency,
        &[frame.global_transparency],
    );

    write_slice(regs, engine_slots.dissolve_scale, &frame.dissolve_scale);
    write_slice(regs, engine_slots.dissolve_enable, &[frame.dissolve_enable]);

    write_slice(
        regs,
        engine_slots.light_mask_selector,
        &frame.light_mask_selector,
    );
    write_slice(regs, engine_slots.light_mask_rate, &[frame.light_mask_rate]);

    write_slice(
        regs,
        engine_slots.matrix_map_scale,
        &[frame.matrix_map_scale],
    );
    write_slice(
        regs,
        engine_slots.matrix_map_offset,
        &frame.matrix_map_offset,
    );
    write_slice(
        regs,
        engine_slots.matrix_map_inv_size,
        &frame.matrix_map_inv_size,
    );
}

fn write_matrix(regs: &mut [[f32; 4]; 256], start: Option<u16>, mat: Mat4, row_count: usize) {
    let Some(base) = start.map(usize::from) else {
        return;
    };
    let rows = row_count.min(4);
    for row in 0..rows {
        if let Some(dst) = regs.get_mut(base + row) {
            *dst = if rows < 4 {
                mat.row(row).to_array()
            } else {
                mat.col(row).to_array()
            };
        }
    }
}

fn write_engine_matrix(regs: &mut [[f32; 4]; 256], slot: EngineRegisterSlot, mat: Mat4) {
    for stage in [slot.vs, slot.ps].into_iter().flatten() {
        let rows = usize::from(stage.count).min(4);
        write_matrix(regs, Some(stage.reg), mat, rows);
    }
}

fn write_slice(regs: &mut [[f32; 4]; 256], slot: EngineRegisterSlot, vals: &[f32]) {
    for stage in [slot.vs, slot.ps].into_iter().flatten() {
        if let Some(dst) = regs.get_mut(usize::from(stage.reg)) {
            let comp = usize::from(stage.component);
            for (i, &v) in vals.iter().enumerate() {
                if let Some(lane) = dst.get_mut(comp + i) {
                    *lane = v;
                }
            }
        }
    }
}

fn write_sh_coef(regs: &mut [[f32; 4]; 256], slot: EngineRegisterSlot, sh_coef: &[[f32; 4]; 7]) {
    for stage in [slot.vs, slot.ps].into_iter().flatten() {
        let count = usize::from(stage.count).min(7);
        for (idx, &coef) in sh_coef.iter().take(count).enumerate() {
            if let Some(dst) = regs.get_mut(usize::from(stage.reg).saturating_add(idx)) {
                *dst = coef;
            }
        }
    }
}

fn write_light_param(
    regs: &mut [[f32; 4]; 256],
    slot: EngineRegisterSlot,
    frame: &NativeFrameUniforms,
) {
    for stage in [slot.vs, slot.ps].into_iter().flatten() {
        let base = usize::from(stage.reg);
        if stage.count >= 1
            && let Some(dst) = regs.get_mut(base)
        {
            *dst = [0.0, 0.0, 0.0, 0.0];
        }
        if stage.count >= 2
            && let Some(dst) = regs.get_mut(base.saturating_add(1))
        {
            *dst = [
                frame.key_light_dir[0],
                frame.key_light_dir[1],
                frame.key_light_dir[2],
                0.0,
            ];
        }
        if stage.count >= 3
            && let Some(dst) = regs.get_mut(base.saturating_add(2))
        {
            *dst = [
                frame.key_light_color[0],
                frame.key_light_color[1],
                frame.key_light_color[2],
                frame.key_light_balance,
            ];
        }
    }
}
