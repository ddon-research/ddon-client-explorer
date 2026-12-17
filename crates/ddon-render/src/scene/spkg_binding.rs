//! Pure shading-tier selection and native `.spkg` shader binding descriptors.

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
    /// DX9 sampler slot `s#` mapped to an image index in `Scene::images`.
    pub sampler_slots: BTreeMap<u8, usize>,
    /// Vertex input bindings matching `vs_wgsl` `@location(reg)` inputs.
    pub vertex_streams: Vec<NativeVertexAttr>,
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
        let mut regs = [[0.0_f32; 4]; 256];
        for &(reg, val) in &self.float_constants {
            if let Some(dst) = regs.get_mut(usize::from(reg)) {
                *dst = val;
            }
        }
        write_matrix(
            &mut regs,
            self.matrix_slots.world_view_proj,
            matrices.world_view_proj,
            4,
        );
        write_matrix(
            &mut regs,
            self.matrix_slots.view_proj,
            matrices.view_proj,
            4,
        );
        let world_rows = match self.matrix_slots.world_rows {
            1..=3 => usize::from(self.matrix_slots.world_rows),
            _ => 4,
        };
        write_matrix(
            &mut regs,
            self.matrix_slots.world,
            matrices.world,
            world_rows,
        );
        write_matrix(&mut regs, self.matrix_slots.view, matrices.view, 4);
        write_matrix(&mut regs, self.matrix_slots.proj, matrices.proj, 4);
        write_matrix(
            &mut regs,
            self.matrix_slots.world_inverse_transpose,
            matrices.world_inverse_transpose,
            world_rows,
        );
        if let Some(reg) = self.matrix_slots.half_pixel_offset.map(usize::from)
            && let Some(dst) = regs.get_mut(reg)
        {
            *dst = [0.0; 4];
        }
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

fn write_matrix(regs: &mut [[f32; 4]; 256], start: Option<u16>, mat: Mat4, row_count: usize) {
    let Some(base) = start.map(usize::from) else {
        return;
    };
    for row in 0..row_count.min(4) {
        if let Some(dst) = regs.get_mut(base + row) {
            *dst = mat.row(row).to_array();
        }
    }
}
