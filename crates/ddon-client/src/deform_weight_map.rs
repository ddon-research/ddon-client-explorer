//! rDeformWeightMap (`.dwm`): a soft body's simulation data: its wind, collision and solver
//! settings, and per level of detail the particle textures and the soft body's vertex buffer.
//!
//! `rDeformWeightMap::load` (`rDeformWeightMap.cpp`) reads, through an `MtDataReader`: the
//! magic `DWM\0` and the version (`u32` each; the version must be `DATA_VERSION` 53), the
//! settings from `mGrassWind` to `mLocalOnly` (a flag as a `u32`, `mGravity` by `readV3`),
//! `mNumLOD`, then one `rDeformWeightMap::LOD` per level, and one where `mNumLOD` is zero:
//! `mNumParticles`, `mVtxTexH` and `mWindBarycentricIdx`, twelve textures copied whole, each
//! `mVtxTexH` rows of `TEX_W` (32) texels (`mpTexInit`, the eight `mpTexBatchVtx`,
//! `mpTexFixPrimVtx`, `mpTexFixNormal` and `mpTexWindNormal` of 8 bytes a texel,
//! `mpTexFixJoint` and `mpTexFixWeight` of 16), a `u32` size and that many bytes into
//! `mpSoftBodyVB`, and `mVbByteIdx` and `mVbPrimIdx`, a `u32` per particle each. After the
//! levels: `mSoftBodyVBstride`, `mVertexBaseNum` and that many `u32`s into `mpVertexBase`,
//! `mPrimNum` and that many `s32`s into `mpIsSimPerPrim` and `u32`s into
//! `mpReductionVertexBase`. `rDeformWeightMap::save` writes the same values in the same
//! order.
//!
//! Every buffer is kept as bytes. The writer computes the soft body buffer's size from the
//! bytes it holds, and refuses a buffer whose length is not the one the counts before it give
//! and a file whose levels are not as many as `mNumLOD` says. No value is a pointer, so the PC
//! and PS4 layouts are the same bytes.

use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, Payload, PayloadSize, Ps4Route, Rest, SizedPayload, resource};
use crate::tbl2::types::{Array, Bool32, F32};
use binrw::binrw;

/// `rDeformWeightMap::TEX_W`: the texels in a row of a level's textures.
pub const TEX_W: u32 = 32;

/// The bytes in a row of a texture of 16-bit floats, four to a texel.
const HALF_ROW: u32 = TEX_W * 8;
/// The bytes in a row of a texture of 32-bit floats, four to a texel.
const FLOAT_ROW: u32 = TEX_W * 16;

/// The levels a file of `num_lod` holds: one where it says none.
fn levels(num_lod: u32) -> usize {
    usize::try_from(num_lod.max(1)).unwrap_or(usize::MAX)
}

/// The levels held are not as many as `mNumLOD` says.
pub const LEVEL_COUNT: Error = Error::Invalid {
    what: "mpLOD",
    why: "the levels are not as many as mNumLOD says, one where it says none",
};

/// A deform weight map file: the magic, then the version that selects its layout.
#[resource(
    class = "rDeformWeightMap",
    ext = "dwm",
    magic = 0x004d_5744_u32,
    ps4 = Ps4Route::Same,
    season2 = V53
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rDeformWeightMap")]
pub enum DeformWeightMap {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 53u32)]
    V53(Box<SoftBody>),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 53's members, in the load's order.
#[derive(FieldTable)]
#[field_table(record = "rDeformWeightMap")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct SoftBody {
    #[field(name = "mGrassWind", member_offset = 0xb4)]
    pub grass_wind: Bool32,
    #[field(name = "mDetailedWind", member_offset = 0xb5)]
    pub detailed_wind: Bool32,
    #[field(name = "mPseudoWind", member_offset = 0xb6)]
    pub pseudo_wind: Bool32,
    #[field(name = "mWindScalePoint", member_offset = 0xb8)]
    pub wind_scale_point: F32,
    #[field(name = "mWindScaleDirection", member_offset = 0xbc)]
    pub wind_scale_direction: F32,
    #[field(name = "mNCollision", member_offset = 0xc0)]
    pub n_collision: Bool32,
    #[field(name = "mNCGlobalWeight", member_offset = 0xc4)]
    pub nc_global_weight: F32,
    #[field(name = "mImageSpaceCollision", member_offset = 0xc8)]
    pub image_space_collision: Bool32,
    #[field(name = "mApproxScrCollision", member_offset = 0xc9)]
    pub approx_scr_collision: Bool32,
    #[field(name = "mScrCollision", member_offset = 0xca)]
    pub scr_collision: Bool32,
    #[field(name = "mSbcType", member_offset = 0xcc)]
    pub sbc_type: u32,
    #[field(name = "mSbcFilter", member_offset = 0xd0)]
    pub sbc_filter: u32,
    #[field(name = "mColliderCollision", member_offset = 0xd4)]
    pub collider_collision: Bool32,
    #[field(name = "mColliderType", member_offset = 0xd8)]
    pub collider_type: u32,
    #[field(name = "mColliderFilter", member_offset = 0xdc)]
    pub collider_filter: u32,
    #[field(name = "mVtxColSize", member_offset = 0xe0)]
    pub vtx_col_size: F32,
    #[field(name = "mResetRestart", member_offset = 0xe8)]
    pub reset_restart: Bool32,
    #[field(name = "mSimCulling", member_offset = 0xe9)]
    pub sim_culling: Bool32,
    #[field(name = "mAlpha", member_offset = 0xec)]
    pub alpha: F32,
    #[field(name = "mMaxIterate", member_offset = 0xf0)]
    pub max_iterate: u32,
    #[field(name = "mGravity", kind = "vector3", member_offset = 0x100)]
    pub gravity: Array<F32, 3>,
    #[field(name = "mWeightOffset", member_offset = 0x110)]
    pub weight_offset: F32,
    #[field(name = "mAvoidZFight", member_offset = 0xe4)]
    pub avoid_z_fight: F32,
    #[field(name = "mWorldCoeffTrans", member_offset = 0x114)]
    pub world_coeff_trans: F32,
    #[field(name = "mWorldCoeffRot", member_offset = 0x118)]
    pub world_coeff_rot: F32,
    #[field(name = "mBaseJointNo", member_offset = 0x11c)]
    pub base_joint_no: i32,
    #[field(name = "mWindGroupMask", member_offset = 0x120)]
    pub wind_group_mask: u32,
    #[field(name = "mSoundThreashold", member_offset = 0x124)]
    pub sound_threashold: F32,
    #[field(name = "mLocalOnly", member_offset = 0x128)]
    pub local_only: Bool32,
    /// `mNumLOD`: the levels of detail; a file of none still holds one level.
    #[field(name = "mNumLOD", member_offset = 0x80)]
    pub num_lod: u32,
    /// `mpLOD`: a level per `mNumLOD`, one where that is zero.
    #[field(name = "mpLOD", kind = "LOD list", member_offset = 0x70, elements)]
    #[br(count = levels(num_lod))]
    #[bw(assert(lods.len() == levels(*num_lod), LEVEL_COUNT))]
    pub lods: Vec<Lod>,
    #[field(name = "mSoftBodyVBstride", member_offset = 0x94)]
    pub soft_body_vb_stride: u32,
    #[field(name = "mVertexBaseNum", member_offset = 0x90)]
    pub vertex_base_num: u32,
    /// `mpVertexBase`: `mVertexBaseNum` `u32`s.
    #[field(name = "mpVertexBase", member_offset = 0x88)]
    #[br(args_raw = PayloadSize::records("mpVertexBase", vertex_base_num, 4))]
    #[bw(args_raw = PayloadSize::records("mpVertexBase", *vertex_base_num, 4))]
    pub vertex_base: Payload,
    #[field(name = "mPrimNum", member_offset = 0xa8)]
    pub prim_num: u32,
    /// `mpIsSimPerPrim`: `mPrimNum` `s32`s.
    #[field(name = "mpIsSimPerPrim", member_offset = 0x98)]
    #[br(args_raw = PayloadSize::records("mpIsSimPerPrim", prim_num, 4))]
    #[bw(args_raw = PayloadSize::records("mpIsSimPerPrim", *prim_num, 4))]
    pub is_sim_per_prim: Payload,
    /// `mpReductionVertexBase`: `mPrimNum` `u32`s.
    #[field(name = "mpReductionVertexBase", member_offset = 0xa0)]
    #[br(args_raw = PayloadSize::records("mpReductionVertexBase", prim_num, 4))]
    #[bw(args_raw = PayloadSize::records("mpReductionVertexBase", *prim_num, 4))]
    pub reduction_vertex_base: Payload,
}

/// `rDeformWeightMap::LOD`: one level of detail's particles, textures and vertex buffer.
#[derive(FieldTable)]
#[field_table(record = "rDeformWeightMap::LOD")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Lod {
    #[field(name = "mNumParticles", member_offset = 0x0)]
    pub num_particles: u32,
    /// `mVtxTexH`: the rows of each of the level's textures.
    #[field(name = "mVtxTexH", member_offset = 0x4)]
    pub vtx_tex_h: u32,
    #[field(name = "mWindBarycentricIdx", member_offset = 0x8)]
    pub wind_barycentric_idx: u32,
    #[field(name = "mpTexInit", member_offset = 0x10)]
    #[br(args_raw = PayloadSize::records("mpTexInit", vtx_tex_h, HALF_ROW))]
    #[bw(args_raw = PayloadSize::records("mpTexInit", *vtx_tex_h, HALF_ROW))]
    pub tex_init: Payload,
    #[field(name = "mpTexBatchVtx", kind = "bytes[8]", member_offset = 0x18)]
    #[br(args_raw = PayloadSize::records("mpTexBatchVtx", vtx_tex_h, HALF_ROW))]
    #[bw(args_raw = PayloadSize::records("mpTexBatchVtx", *vtx_tex_h, HALF_ROW))]
    pub tex_batch_vtx: [Payload; 8],
    #[field(name = "mpTexFixPrimVtx", member_offset = 0x58)]
    #[br(args_raw = PayloadSize::records("mpTexFixPrimVtx", vtx_tex_h, HALF_ROW))]
    #[bw(args_raw = PayloadSize::records("mpTexFixPrimVtx", *vtx_tex_h, HALF_ROW))]
    pub tex_fix_prim_vtx: Payload,
    #[field(name = "mpTexFixJoint", member_offset = 0x60)]
    #[br(args_raw = PayloadSize::records("mpTexFixJoint", vtx_tex_h, FLOAT_ROW))]
    #[bw(args_raw = PayloadSize::records("mpTexFixJoint", *vtx_tex_h, FLOAT_ROW))]
    pub tex_fix_joint: Payload,
    #[field(name = "mpTexFixWeight", member_offset = 0x68)]
    #[br(args_raw = PayloadSize::records("mpTexFixWeight", vtx_tex_h, FLOAT_ROW))]
    #[bw(args_raw = PayloadSize::records("mpTexFixWeight", *vtx_tex_h, FLOAT_ROW))]
    pub tex_fix_weight: Payload,
    #[field(name = "mpTexFixNormal", member_offset = 0x70)]
    #[br(args_raw = PayloadSize::records("mpTexFixNormal", vtx_tex_h, HALF_ROW))]
    #[bw(args_raw = PayloadSize::records("mpTexFixNormal", *vtx_tex_h, HALF_ROW))]
    pub tex_fix_normal: Payload,
    #[field(name = "mpTexWindNormal", member_offset = 0x78)]
    #[br(args_raw = PayloadSize::records("mpTexWindNormal", vtx_tex_h, HALF_ROW))]
    #[bw(args_raw = PayloadSize::records("mpTexWindNormal", *vtx_tex_h, HALF_ROW))]
    pub tex_wind_normal: Payload,
    /// `mpSoftBodyVB`'s content, after its size in bytes.
    #[field(name = "mpSoftBodyVB", member_offset = 0x88)]
    pub soft_body_vb: SizedPayload,
    /// `mVbByteIdx`: a `u32` per particle.
    #[field(name = "mVbByteIdx", member_offset = 0x90)]
    #[br(args_raw = PayloadSize::records("mVbByteIdx", num_particles, 4))]
    #[bw(args_raw = PayloadSize::records("mVbByteIdx", *num_particles, 4))]
    pub vb_byte_idx: Payload,
    /// `mVbPrimIdx`: a `u32` per particle.
    #[field(name = "mVbPrimIdx", member_offset = 0x98)]
    #[br(args_raw = PayloadSize::records("mVbPrimIdx", num_particles, 4))]
    #[bw(args_raw = PayloadSize::records("mVbPrimIdx", *num_particles, 4))]
    pub vb_prim_idx: Payload,
}
