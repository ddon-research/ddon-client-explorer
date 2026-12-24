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
//! Every buffer is read as its values ([`Records`]): a texture as its rows of texels of four
//! halves ([`F16`], kept as their bits) or four floats, a per-particle, per-vertex or
//! per-primitive buffer as its `u32`s or `s32`s. The soft body buffer's vertex layout is the
//! renderer's, so it is kept as 32-bit words ([`SizedWords`]), `mSoftBodyVBstride` ÷ 4 a
//! vertex; a size that is not whole words is refused. The writer computes that size from the
//! words it holds, and refuses a buffer whose length is not the one the counts before it give
//! and a file whose levels are not as many as `mNumLOD` says. No value is a pointer, so the PC
//! and PS4 layouts are the same bytes.

use crate::Error;
use crate::core::model;
use crate::core::{
    FieldTable, FieldType, Ps4Route, ReadContext, Rest, position, refused, resource, stream_end,
};
use crate::tbl2::types::{Array, Bool32, F16, F32};
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
use std::io::{Read, Seek, Write};

/// `rDeformWeightMap::TEX_W`: the texels in a row of a level's textures.
pub const TEX_W: u32 = 32;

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
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rDeformWeightMap")]
pub enum DeformWeightMap {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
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
    #[br(args_raw = RecordCount::of("mpVertexBase", vertex_base_num))]
    #[bw(args_raw = RecordCount::of("mpVertexBase", *vertex_base_num))]
    pub vertex_base: Records<u32>,
    #[field(name = "mPrimNum", member_offset = 0xa8)]
    pub prim_num: u32,
    /// `mpIsSimPerPrim`: `mPrimNum` `s32`s.
    #[field(name = "mpIsSimPerPrim", member_offset = 0x98)]
    #[br(args_raw = RecordCount::of("mpIsSimPerPrim", prim_num))]
    #[bw(args_raw = RecordCount::of("mpIsSimPerPrim", *prim_num))]
    pub is_sim_per_prim: Records<i32>,
    /// `mpReductionVertexBase`: `mPrimNum` `u32`s.
    #[field(name = "mpReductionVertexBase", member_offset = 0xa0)]
    #[br(args_raw = RecordCount::of("mpReductionVertexBase", prim_num))]
    #[bw(args_raw = RecordCount::of("mpReductionVertexBase", *prim_num))]
    pub reduction_vertex_base: Records<u32>,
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
    #[br(args_raw = RecordCount::of("mpTexInit", vtx_tex_h))]
    #[bw(args_raw = RecordCount::of("mpTexInit", *vtx_tex_h))]
    pub tex_init: Records<HalfRow>,
    #[field(
        name = "mpTexBatchVtx",
        kind = "half-row records[8]",
        member_offset = 0x18
    )]
    #[br(args_raw = RecordCount::of("mpTexBatchVtx", vtx_tex_h))]
    #[bw(args_raw = RecordCount::of("mpTexBatchVtx", *vtx_tex_h))]
    pub tex_batch_vtx: [Records<HalfRow>; 8],
    #[field(name = "mpTexFixPrimVtx", member_offset = 0x58)]
    #[br(args_raw = RecordCount::of("mpTexFixPrimVtx", vtx_tex_h))]
    #[bw(args_raw = RecordCount::of("mpTexFixPrimVtx", *vtx_tex_h))]
    pub tex_fix_prim_vtx: Records<HalfRow>,
    #[field(name = "mpTexFixJoint", member_offset = 0x60)]
    #[br(args_raw = RecordCount::of("mpTexFixJoint", vtx_tex_h))]
    #[bw(args_raw = RecordCount::of("mpTexFixJoint", *vtx_tex_h))]
    pub tex_fix_joint: Records<FloatRow>,
    #[field(name = "mpTexFixWeight", member_offset = 0x68)]
    #[br(args_raw = RecordCount::of("mpTexFixWeight", vtx_tex_h))]
    #[bw(args_raw = RecordCount::of("mpTexFixWeight", *vtx_tex_h))]
    pub tex_fix_weight: Records<FloatRow>,
    #[field(name = "mpTexFixNormal", member_offset = 0x70)]
    #[br(args_raw = RecordCount::of("mpTexFixNormal", vtx_tex_h))]
    #[bw(args_raw = RecordCount::of("mpTexFixNormal", *vtx_tex_h))]
    pub tex_fix_normal: Records<HalfRow>,
    #[field(name = "mpTexWindNormal", member_offset = 0x78)]
    #[br(args_raw = RecordCount::of("mpTexWindNormal", vtx_tex_h))]
    #[bw(args_raw = RecordCount::of("mpTexWindNormal", *vtx_tex_h))]
    pub tex_wind_normal: Records<HalfRow>,
    /// `mpSoftBodyVB`'s content, after its size in bytes.
    #[field(name = "mpSoftBodyVB", member_offset = 0x88)]
    pub soft_body_vb: SizedWords,
    /// `mVbByteIdx`: a `u32` per particle.
    #[field(name = "mVbByteIdx", member_offset = 0x90)]
    #[br(args_raw = RecordCount::of("mVbByteIdx", num_particles))]
    #[bw(args_raw = RecordCount::of("mVbByteIdx", *num_particles))]
    pub vb_byte_idx: Records<u32>,
    /// `mVbPrimIdx`: a `u32` per particle.
    #[field(name = "mVbPrimIdx", member_offset = 0x98)]
    #[br(args_raw = RecordCount::of("mVbPrimIdx", num_particles))]
    #[bw(args_raw = RecordCount::of("mVbPrimIdx", *num_particles))]
    pub vb_prim_idx: Records<u32>,
}

/// The texels in a row of a level's textures, [`TEX_W`].
const TEXELS: usize = 32;

/// A texel of a texture of 16-bit floats: four halves.
pub type HalfTexel = Array<F16, 4>;
/// A texel of a texture of 32-bit floats: four floats.
pub type FloatTexel = Array<F32, 4>;
/// A row of a texture of 16-bit floats, [`TEX_W`] texels.
pub type HalfRow = Array<HalfTexel, TEXELS>;
/// A row of a texture of 32-bit floats, [`TEX_W`] texels.
pub type FloatRow = Array<FloatTexel, TEXELS>;

/// A value a buffer holds: its width in bytes.
pub trait Record {
    /// The bytes the file holds for one.
    const WIDTH: u64;
}

impl Record for u32 {
    const WIDTH: u64 = 4;
}

impl Record for i32 {
    const WIDTH: u64 = 4;
}

impl Record for F16 {
    const WIDTH: u64 = 2;
}

impl Record for F32 {
    const WIDTH: u64 = 4;
}

impl<T: Record, const N: usize> Record for Array<T, N> {
    const WIDTH: u64 = T::WIDTH * N as u64;
}

/// How many values a [`Records`] holds, as the fields before it give, and its name in a
/// refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordCount {
    /// The buffer's name in a refusal.
    pub what: &'static str,
    /// The values it holds.
    pub count: u32,
}

impl RecordCount {
    const fn of(what: &'static str, count: u32) -> Self {
        Self { what, count }
    }
}

/// A buffer a load copies whole: as many values as the fields before it give, a count past
/// the end of the file refused, and a list of another length not written.
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
#[serde(transparent)]
pub struct Records<T>(pub Vec<T>);

impl<T> BinRead for Records<T>
where
    T: Record + for<'a> BinRead<Args<'a> = ()>,
{
    type Args<'a> = RecordCount;

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: Endian,
        size: RecordCount,
    ) -> BinResult<Self> {
        let pos = position(reader)?;
        let room = stream_end(reader)?.saturating_sub(pos);
        if u64::from(size.count).saturating_mul(T::WIDTH) > room {
            let what = size.what;
            return Err(refused(pos, Error::Truncated { what, at: at(pos) }));
        }
        (0..size.count)
            .map(|_| T::read_options(reader, endian, ()))
            .collect::<BinResult<Vec<T>>>()
            .map(Self)
    }
}

impl<T> BinWrite for Records<T>
where
    T: for<'a> BinWrite<Args<'a> = ()>,
{
    type Args<'a> = RecordCount;

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        size: RecordCount,
    ) -> BinResult<()> {
        if u32::try_from(self.0.len()).ok() != Some(size.count) {
            let pos = position(writer)?;
            return Err(refused(
                pos,
                Error::Invalid {
                    what: size.what,
                    why: "its length is not the one the fields before it give",
                },
            ));
        }
        self.0
            .iter()
            .try_for_each(|value| value.write_options(writer, endian, ()))
    }
}

impl<T> FieldType for Records<T> {
    fn kind(_: ReadContext) -> &'static str {
        "records"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}

/// A buffer a load copies whole after its size in bytes, kept as 32-bit words: the size, then
/// a quarter as many words. The writer computes the size from the words it holds.
#[model]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[serde(transparent)]
pub struct SizedWords(pub Vec<u32>);

/// The soft body buffer's size, in a refusal.
const SOFT_BODY_SIZE: &str = "mpSoftBodyVB's size";

impl BinRead for SizedWords {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, (): ()) -> BinResult<Self> {
        let pos = position(reader)?;
        let size = u32::read_options(reader, endian, ())?;
        if size % 4 != 0 {
            return Err(refused(
                pos,
                Error::Invalid {
                    what: SOFT_BODY_SIZE,
                    why: "it is not a whole count of 32-bit words",
                },
            ));
        }
        let words =
            Records::<u32>::read_options(reader, endian, RecordCount::of(SOFT_BODY_SIZE, size / 4))
                .map_err(|_| {
                    refused(
                        pos,
                        Error::Truncated {
                            what: SOFT_BODY_SIZE,
                            at: at(pos),
                        },
                    )
                })?;
        Ok(Self(words.0))
    }
}

impl BinWrite for SizedWords {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        let pos = position(writer)?;
        let size = self
            .0
            .len()
            .checked_mul(4)
            .and_then(|size| u32::try_from(size).ok())
            .ok_or_else(|| {
                refused(
                    pos,
                    Error::Overflow {
                        what: SOFT_BODY_SIZE,
                    },
                )
            })?;
        size.write_options(writer, endian, ())?;
        self.0
            .iter()
            .try_for_each(|word| word.write_options(writer, endian, ()))
    }
}

impl FieldType for SizedWords {
    fn kind(_: ReadContext) -> &'static str {
        "u32 size, then size / 4 u32s"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}

/// `pos` as a byte offset in an [`Error`].
fn at(pos: u64) -> usize {
    usize::try_from(pos).unwrap_or(usize::MAX)
}
