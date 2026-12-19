//! Pre-packed static base bytes and compact dynamic register patch lists for per-stage DX9
//! `c0..c255` float constant buffers.

use super::super::{MatrixRegisterSlots, SPKG_FLOAT_UNIFORM_BYTES};
use super::uniforms::{
    ConstantStage, EngineRegisterSlot, NativeEngineUniformSlots, NativeFrameUniforms, stage_slots,
};
use glam::Mat4;

const REG_BYTES: usize = 16;

#[derive(Clone, Copy, Debug)]
enum DynamicSlotKind {
    MatrixWvp,
    MatrixViewProj,
    MatrixWorld { rows: u8 },
    MatrixView,
    MatrixProj,
    MatrixWorldInvTranspose { rows: u8 },
    EngineView { rows: u8 },
    EngineProj { rows: u8 },
    EngineViewProj { rows: u8 },
    EngineViewInv { rows: u8 },
    EngineProjInv { rows: u8 },
    EngineViewProjInv { rows: u8 },
    ScreenSize,
    ScreenInvSize,
    CameraPos,
    CameraDir,
    CameraFarClipLog2,
    CameraFarClipLog2Inv,
    AmbientColor,
    LightMapMask,
    EnvMapMask,
    LightMask,
    DiffuseLuminanceThreshold,
    ShCoef { count: u8 },
    HalfLambertBlendCoeff,
    LightParam { count: u8 },
    FogDensity,
    FogHDensity,
    HdrCompressEncode,
    HdrCompressDecode,
    HdrRelativeEncode,
    HdrRelativeDecode,
    Exposure,
    AlphaRef { fallback: Option<[u8; 4]> },
    GlobalTransparency,
    DissolveScale,
    DissolveEnable,
    LightMaskSelector,
    LightMaskRate,
    MatrixMapScale,
    MatrixMapOffset,
    MatrixMapInvSize,
}

#[derive(Clone, Copy, Debug)]
struct DynamicSlotPatch {
    reg: u16,
    component: u8,
    kind: DynamicSlotKind,
}

/// Pre-packed static `c0..c255` base buffer and compact list of active dynamic patches for one
/// shader stage, avoiding full 256-register repacking every frame.
#[derive(Clone, Debug)]
pub(crate) struct FloatConstantStageCache {
    base_bytes: Box<[u8; SPKG_FLOAT_UNIFORM_BYTES]>,
    patches: Vec<DynamicSlotPatch>,
}

impl FloatConstantStageCache {
    /// Builds a stage cache from static `float_constants`, `matrix_slots`, and `engine_slots`.
    pub(super) fn new(
        float_constants: &[(u16, [f32; 4])],
        matrix_slots: MatrixRegisterSlots,
        engine_slots: &NativeEngineUniformSlots,
        stage: ConstantStage,
    ) -> Self {
        let mut base_bytes = Box::new([0u8; SPKG_FLOAT_UNIFORM_BYTES]);
        for &(reg, val) in float_constants {
            let offset = usize::from(reg) * REG_BYTES;
            if let Some(dst) = base_bytes.get_mut(offset..offset + REG_BYTES) {
                for (lane, f) in val.into_iter().enumerate() {
                    let s = lane * 4;
                    dst[s..s + 4].copy_from_slice(&f.to_le_bytes());
                }
            }
        }
        let mut patches = Vec::new();
        if stage == ConstantStage::Vertex {
            push_vertex_matrix_patches(&mut patches, &mut base_bytes, matrix_slots);
        }
        push_camera_light_patches(&mut patches, engine_slots, Some(stage));
        push_post_skin_patches(&mut patches, &base_bytes, engine_slots, Some(stage));
        Self {
            base_bytes,
            patches,
        }
    }

    /// Returns the pre-packed static base bytes (with `half_pixel_offset` zeroed on VS).
    pub(crate) fn base_bytes(&self) -> &[u8; SPKG_FLOAT_UNIFORM_BYTES] {
        &self.base_bytes
    }

    /// Patches only the active dynamic register slots from `frame` in place into `buf`.
    /// `buf` must have been initialized from [`Self::base_bytes`].
    pub(crate) fn patch_into(
        &self,
        frame: &NativeFrameUniforms,
        buf: &mut [u8; SPKG_FLOAT_UNIFORM_BYTES],
    ) {
        for patch in &self.patches {
            apply_patch(buf, frame, *patch);
        }
    }
}

fn push_vertex_matrix_patches(
    patches: &mut Vec<DynamicSlotPatch>,
    base_bytes: &mut [u8; SPKG_FLOAT_UNIFORM_BYTES],
    matrix_slots: MatrixRegisterSlots,
) {
    let world_rows = u8::try_from(matrix_slots.world_rows.count()).unwrap_or(3);
    push_opt_matrix(
        patches,
        matrix_slots.world_view_proj,
        DynamicSlotKind::MatrixWvp,
    );
    push_opt_matrix(
        patches,
        matrix_slots.view_proj,
        DynamicSlotKind::MatrixViewProj,
    );
    push_opt_matrix(
        patches,
        matrix_slots.world,
        DynamicSlotKind::MatrixWorld { rows: world_rows },
    );
    push_opt_matrix(patches, matrix_slots.view, DynamicSlotKind::MatrixView);
    push_opt_matrix(patches, matrix_slots.proj, DynamicSlotKind::MatrixProj);
    push_opt_matrix(
        patches,
        matrix_slots.world_inverse_transpose,
        DynamicSlotKind::MatrixWorldInvTranspose { rows: world_rows },
    );
    if let Some(reg) = matrix_slots.half_pixel_offset {
        let offset = usize::from(reg) * REG_BYTES;
        if let Some(dst) = base_bytes.get_mut(offset..offset + REG_BYTES) {
            dst.fill(0);
        }
    }
}

fn push_camera_light_patches(
    patches: &mut Vec<DynamicSlotPatch>,
    e: &NativeEngineUniformSlots,
    s: Option<ConstantStage>,
) {
    push_engine_matrix(patches, e.view, s, |rows| DynamicSlotKind::EngineView {
        rows,
    });
    push_engine_matrix(patches, e.proj, s, |rows| DynamicSlotKind::EngineProj {
        rows,
    });
    push_engine_matrix(patches, e.view_proj, s, |rows| {
        DynamicSlotKind::EngineViewProj { rows }
    });
    push_engine_matrix(patches, e.view_inv, s, |rows| {
        DynamicSlotKind::EngineViewInv { rows }
    });
    push_engine_matrix(patches, e.proj_inv, s, |rows| {
        DynamicSlotKind::EngineProjInv { rows }
    });
    push_engine_matrix(patches, e.view_proj_inv, s, |rows| {
        DynamicSlotKind::EngineViewProjInv { rows }
    });
    push_engine_slot(patches, e.screen_size, s, DynamicSlotKind::ScreenSize);
    push_engine_slot(
        patches,
        e.screen_inv_size,
        s,
        DynamicSlotKind::ScreenInvSize,
    );
    push_engine_slot(patches, e.camera_pos, s, DynamicSlotKind::CameraPos);
    push_engine_slot(patches, e.camera_dir, s, DynamicSlotKind::CameraDir);
    push_engine_slot(
        patches,
        e.camera_far_clip_log2,
        s,
        DynamicSlotKind::CameraFarClipLog2,
    );
    push_engine_slot(
        patches,
        e.camera_far_clip_log2_inv,
        s,
        DynamicSlotKind::CameraFarClipLog2Inv,
    );
    push_engine_slot(patches, e.ambient_color, s, DynamicSlotKind::AmbientColor);
    push_engine_slot(patches, e.light_map_mask, s, DynamicSlotKind::LightMapMask);
    push_engine_slot(patches, e.env_map_mask, s, DynamicSlotKind::EnvMapMask);
    push_engine_slot(patches, e.light_mask, s, DynamicSlotKind::LightMask);
    push_engine_slot(
        patches,
        e.diffuse_luminance_threshold,
        s,
        DynamicSlotKind::DiffuseLuminanceThreshold,
    );
    for slot in stage_slots(e.sh_coef, s) {
        patches.push(DynamicSlotPatch {
            reg: slot.reg,
            component: slot.component,
            kind: DynamicSlotKind::ShCoef {
                count: u8::try_from(slot.count.min(7)).unwrap_or(7),
            },
        });
    }
    push_engine_slot(
        patches,
        e.half_lambert_blend_coeff,
        s,
        DynamicSlotKind::HalfLambertBlendCoeff,
    );
    for light_slot in [e.light_param0, e.light_param_dl0] {
        for slot in stage_slots(light_slot, s) {
            patches.push(DynamicSlotPatch {
                reg: slot.reg,
                component: slot.component,
                kind: DynamicSlotKind::LightParam {
                    count: u8::try_from(slot.count.min(3)).unwrap_or(3),
                },
            });
        }
    }
}

fn push_post_skin_patches(
    patches: &mut Vec<DynamicSlotPatch>,
    base_bytes: &[u8; SPKG_FLOAT_UNIFORM_BYTES],
    e: &NativeEngineUniformSlots,
    s: Option<ConstantStage>,
) {
    push_engine_slot(patches, e.fog_density, s, DynamicSlotKind::FogDensity);
    push_engine_slot(patches, e.fog_h_density, s, DynamicSlotKind::FogHDensity);
    push_engine_slot(
        patches,
        e.hdr_compress_encode,
        s,
        DynamicSlotKind::HdrCompressEncode,
    );
    push_engine_slot(
        patches,
        e.hdr_compress_decode,
        s,
        DynamicSlotKind::HdrCompressDecode,
    );
    push_engine_slot(
        patches,
        e.hdr_relative_encode,
        s,
        DynamicSlotKind::HdrRelativeEncode,
    );
    push_engine_slot(
        patches,
        e.hdr_relative_decode,
        s,
        DynamicSlotKind::HdrRelativeDecode,
    );
    push_engine_slot(patches, e.exposure, s, DynamicSlotKind::Exposure);
    push_alpha_ref_patches(patches, base_bytes, e.alpha_ref, s);
    push_engine_slot(
        patches,
        e.global_transparency,
        s,
        DynamicSlotKind::GlobalTransparency,
    );
    push_engine_slot(patches, e.dissolve_scale, s, DynamicSlotKind::DissolveScale);
    push_engine_slot(
        patches,
        e.dissolve_enable,
        s,
        DynamicSlotKind::DissolveEnable,
    );
    push_engine_slot(
        patches,
        e.light_mask_selector,
        s,
        DynamicSlotKind::LightMaskSelector,
    );
    push_engine_slot(
        patches,
        e.light_mask_rate,
        s,
        DynamicSlotKind::LightMaskRate,
    );
    push_engine_slot(
        patches,
        e.matrix_map_scale,
        s,
        DynamicSlotKind::MatrixMapScale,
    );
    push_engine_slot(
        patches,
        e.matrix_map_offset,
        s,
        DynamicSlotKind::MatrixMapOffset,
    );
    push_engine_slot(
        patches,
        e.matrix_map_inv_size,
        s,
        DynamicSlotKind::MatrixMapInvSize,
    );
}

fn apply_patch(
    buf: &mut [u8; SPKG_FLOAT_UNIFORM_BYTES],
    frame: &NativeFrameUniforms,
    patch: DynamicSlotPatch,
) {
    let reg = usize::from(patch.reg);
    let comp = usize::from(patch.component);
    let m = &frame.matrices;
    match patch.kind {
        DynamicSlotKind::MatrixWvp => write_matrix(buf, reg, m.world_view_proj, 4),
        DynamicSlotKind::MatrixViewProj => write_matrix(buf, reg, m.view_proj, 4),
        DynamicSlotKind::MatrixWorld { rows } => write_matrix(buf, reg, m.world, usize::from(rows)),
        DynamicSlotKind::MatrixView => write_matrix(buf, reg, m.view, 4),
        DynamicSlotKind::MatrixProj => write_matrix(buf, reg, m.proj, 4),
        DynamicSlotKind::MatrixWorldInvTranspose { rows } => {
            write_matrix(buf, reg, m.world_inverse_transpose, usize::from(rows));
        }
        DynamicSlotKind::EngineView { rows } => write_matrix(buf, reg, m.view, usize::from(rows)),
        DynamicSlotKind::EngineProj { rows } => write_matrix(buf, reg, m.proj, usize::from(rows)),
        DynamicSlotKind::EngineViewProj { rows } => {
            write_matrix(buf, reg, m.view_proj, usize::from(rows));
        }
        DynamicSlotKind::EngineViewInv { rows } => {
            write_matrix(buf, reg, frame.view_inv, usize::from(rows));
        }
        DynamicSlotKind::EngineProjInv { rows } => {
            write_matrix(buf, reg, frame.proj_inv, usize::from(rows));
        }
        DynamicSlotKind::EngineViewProjInv { rows } => {
            write_matrix(buf, reg, frame.view_proj_inv, usize::from(rows));
        }
        DynamicSlotKind::ShCoef { count } => {
            for (idx, &coef) in frame.sh_coef.iter().take(usize::from(count)).enumerate() {
                write_vec4(buf, reg.saturating_add(idx), coef);
            }
        }
        DynamicSlotKind::LightParam { count } => write_light_param(buf, reg, count, frame),
        DynamicSlotKind::AlphaRef { fallback } => {
            if let Some(alpha_ref) = frame.alpha_ref {
                write_slice(buf, reg, comp, &[alpha_ref]);
            } else if let Some(fallback) = fallback {
                let offset = reg * REG_BYTES + comp * 4;
                if let Some(dst) = buf.get_mut(offset..offset + 4) {
                    dst.copy_from_slice(&fallback);
                }
            }
        }
        other => apply_scalar_patch(buf, reg, comp, frame, other),
    }
}

fn apply_scalar_patch(
    buf: &mut [u8; SPKG_FLOAT_UNIFORM_BYTES],
    reg: usize,
    comp: usize,
    frame: &NativeFrameUniforms,
    kind: DynamicSlotKind,
) {
    let vals: &[f32] = match kind {
        DynamicSlotKind::ScreenSize => &frame.screen_size,
        DynamicSlotKind::ScreenInvSize => &frame.screen_inv_size,
        DynamicSlotKind::CameraPos => &frame.camera_pos,
        DynamicSlotKind::CameraDir => &frame.camera_dir,
        DynamicSlotKind::CameraFarClipLog2 => &[frame.camera_far_clip_log2],
        DynamicSlotKind::CameraFarClipLog2Inv => &[frame.camera_far_clip_log2_inv],
        DynamicSlotKind::AmbientColor => &frame.ambient_color,
        DynamicSlotKind::LightMapMask => &[frame.light_map_mask],
        DynamicSlotKind::EnvMapMask => &[frame.env_map_mask],
        DynamicSlotKind::LightMask => &frame.light_mask,
        DynamicSlotKind::DiffuseLuminanceThreshold => &[frame.diffuse_luminance_threshold],
        DynamicSlotKind::HalfLambertBlendCoeff => &[frame.half_lambert_blend_coeff],
        DynamicSlotKind::FogDensity => &[frame.fog_density],
        DynamicSlotKind::FogHDensity => &[frame.fog_h_density],
        DynamicSlotKind::HdrCompressEncode => &[frame.hdr_compress_encode],
        DynamicSlotKind::HdrCompressDecode => &[frame.hdr_compress_decode],
        DynamicSlotKind::HdrRelativeEncode => &[frame.hdr_relative_encode],
        DynamicSlotKind::HdrRelativeDecode => &[frame.hdr_relative_decode],
        DynamicSlotKind::Exposure => &[frame.exposure],
        DynamicSlotKind::GlobalTransparency => &[frame.global_transparency],
        DynamicSlotKind::DissolveScale => &frame.dissolve_scale,
        DynamicSlotKind::DissolveEnable => &[frame.dissolve_enable],
        DynamicSlotKind::LightMaskSelector => &frame.light_mask_selector,
        DynamicSlotKind::LightMaskRate => &[frame.light_mask_rate],
        DynamicSlotKind::MatrixMapScale => &[frame.matrix_map_scale],
        DynamicSlotKind::MatrixMapOffset => &frame.matrix_map_offset,
        DynamicSlotKind::MatrixMapInvSize => &frame.matrix_map_inv_size,
        _ => return,
    };
    write_slice(buf, reg, comp, vals);
}

fn write_light_param(
    buf: &mut [u8; SPKG_FLOAT_UNIFORM_BYTES],
    reg: usize,
    count: u8,
    frame: &NativeFrameUniforms,
) {
    if count >= 1 {
        write_vec4(buf, reg, [0.0, 0.0, 0.0, 0.0]);
    }
    if count >= 2 {
        write_vec4(
            buf,
            reg.saturating_add(1),
            [
                frame.key_light_dir[0],
                frame.key_light_dir[1],
                frame.key_light_dir[2],
                0.0,
            ],
        );
    }
    if count >= 3 {
        write_vec4(
            buf,
            reg.saturating_add(2),
            [
                frame.key_light_color[0],
                frame.key_light_color[1],
                frame.key_light_color[2],
                frame.key_light_balance,
            ],
        );
    }
}

fn push_alpha_ref_patches(
    patches: &mut Vec<DynamicSlotPatch>,
    base_bytes: &[u8; SPKG_FLOAT_UNIFORM_BYTES],
    alpha_ref: EngineRegisterSlot,
    stage: Option<ConstantStage>,
) {
    for slot in stage_slots(alpha_ref, stage) {
        if slot.component >= 4 {
            continue;
        }
        let fallback = if patches
            .iter()
            .any(|p| patch_overwrites_lane(*p, slot.reg, slot.component))
        {
            None
        } else {
            let offset = usize::from(slot.reg) * REG_BYTES + usize::from(slot.component) * 4;
            base_bytes.get(offset..offset + 4).map(|src| {
                let mut bytes = [0u8; 4];
                bytes.copy_from_slice(src);
                bytes
            })
        };
        patches.push(DynamicSlotPatch {
            reg: slot.reg,
            component: slot.component,
            kind: DynamicSlotKind::AlphaRef { fallback },
        });
    }
}

fn patch_overwrites_lane(patch: DynamicSlotPatch, target_reg: u16, target_comp: u8) -> bool {
    let reg = patch.reg;
    let comp = patch.component;
    let (reg_count, lane_start, lane_len): (u16, u8, u8) = match patch.kind {
        DynamicSlotKind::MatrixWvp
        | DynamicSlotKind::MatrixViewProj
        | DynamicSlotKind::MatrixView
        | DynamicSlotKind::MatrixProj => (4, 0, 4),
        DynamicSlotKind::MatrixWorld { rows }
        | DynamicSlotKind::MatrixWorldInvTranspose { rows }
        | DynamicSlotKind::EngineView { rows }
        | DynamicSlotKind::EngineProj { rows }
        | DynamicSlotKind::EngineViewProj { rows }
        | DynamicSlotKind::EngineViewInv { rows }
        | DynamicSlotKind::EngineProjInv { rows }
        | DynamicSlotKind::EngineViewProjInv { rows } => (u16::from(rows.min(4)), 0, 4),
        DynamicSlotKind::ShCoef { count } | DynamicSlotKind::LightParam { count } => {
            (u16::from(count), 0, 4)
        }
        DynamicSlotKind::AlphaRef { .. } => return false,
        DynamicSlotKind::MatrixMapInvSize => (1, comp, 4),
        DynamicSlotKind::CameraPos
        | DynamicSlotKind::CameraDir
        | DynamicSlotKind::AmbientColor
        | DynamicSlotKind::LightMaskSelector => (1, comp, 3),
        DynamicSlotKind::ScreenSize
        | DynamicSlotKind::ScreenInvSize
        | DynamicSlotKind::LightMask
        | DynamicSlotKind::DissolveScale
        | DynamicSlotKind::MatrixMapOffset => (1, comp, 2),
        DynamicSlotKind::CameraFarClipLog2
        | DynamicSlotKind::CameraFarClipLog2Inv
        | DynamicSlotKind::LightMapMask
        | DynamicSlotKind::EnvMapMask
        | DynamicSlotKind::DiffuseLuminanceThreshold
        | DynamicSlotKind::HalfLambertBlendCoeff
        | DynamicSlotKind::FogDensity
        | DynamicSlotKind::FogHDensity
        | DynamicSlotKind::HdrCompressEncode
        | DynamicSlotKind::HdrCompressDecode
        | DynamicSlotKind::HdrRelativeEncode
        | DynamicSlotKind::HdrRelativeDecode
        | DynamicSlotKind::Exposure
        | DynamicSlotKind::GlobalTransparency
        | DynamicSlotKind::DissolveEnable
        | DynamicSlotKind::LightMaskRate
        | DynamicSlotKind::MatrixMapScale => (1, comp, 1),
    };
    if target_reg < reg || target_reg >= reg.saturating_add(reg_count) {
        return false;
    }
    target_comp >= lane_start && target_comp < lane_start.saturating_add(lane_len)
}

fn push_opt_matrix(patches: &mut Vec<DynamicSlotPatch>, slot: Option<u16>, kind: DynamicSlotKind) {
    if let Some(reg) = slot {
        patches.push(DynamicSlotPatch {
            reg,
            component: 0,
            kind,
        });
    }
}

fn push_engine_matrix(
    patches: &mut Vec<DynamicSlotPatch>,
    slot: EngineRegisterSlot,
    stage: Option<ConstantStage>,
    make_kind: impl Fn(u8) -> DynamicSlotKind,
) {
    for s in stage_slots(slot, stage) {
        patches.push(DynamicSlotPatch {
            reg: s.reg,
            component: 0,
            kind: make_kind(u8::try_from(s.count.min(4)).unwrap_or(4)),
        });
    }
}

fn push_engine_slot(
    patches: &mut Vec<DynamicSlotPatch>,
    slot: EngineRegisterSlot,
    stage: Option<ConstantStage>,
    kind: DynamicSlotKind,
) {
    for s in stage_slots(slot, stage) {
        patches.push(DynamicSlotPatch {
            reg: s.reg,
            component: s.component,
            kind,
        });
    }
}

fn write_vec4(buf: &mut [u8; SPKG_FLOAT_UNIFORM_BYTES], reg: usize, val: [f32; 4]) {
    let offset = reg * REG_BYTES;
    if let Some(dst) = buf.get_mut(offset..offset + REG_BYTES) {
        dst[0..4].copy_from_slice(&val[0].to_le_bytes());
        dst[4..8].copy_from_slice(&val[1].to_le_bytes());
        dst[8..12].copy_from_slice(&val[2].to_le_bytes());
        dst[12..16].copy_from_slice(&val[3].to_le_bytes());
    }
}

fn write_matrix(
    buf: &mut [u8; SPKG_FLOAT_UNIFORM_BYTES],
    base: usize,
    mat: Mat4,
    row_count: usize,
) {
    let rows = row_count.min(4);
    for row in 0..rows {
        let val = if rows < 4 {
            mat.row(row).to_array()
        } else {
            mat.col(row).to_array()
        };
        write_vec4(buf, base + row, val);
    }
}

fn write_slice(buf: &mut [u8; SPKG_FLOAT_UNIFORM_BYTES], reg: usize, comp: usize, vals: &[f32]) {
    let base = reg * REG_BYTES;
    for (i, &v) in vals.iter().enumerate() {
        let lane = comp + i;
        if lane >= 4 {
            break;
        }
        let offset = base + lane * 4;
        if let Some(dst) = buf.get_mut(offset..offset + 4) {
            dst.copy_from_slice(&v.to_le_bytes());
        }
    }
}
