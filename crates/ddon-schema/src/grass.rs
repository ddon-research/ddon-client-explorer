//! rGrass (`.grs`): a stage's grass: one vertex buffer, the clusters that draw ranges of it,
//! and the settings (curve, chain, colours and textures) a blade is drawn with.
//!
//! `rGrass::load` (`rGrass.cpp`) reads raw, through an `MtDataReader`: `rGrass::HEADER` (the
//! magic `GRS\0`, `version`, which must be `DATA_VERSION` 4048, and `dummy`, which it keeps in
//! `mHeader`), `mUseComp` (one byte), `mGrassType`, `mVertexCount` and `mVertexStride` (`u32`
//! each), `mMaxLength` (`f32`), then `mVertexCount * mVertexStride` bytes copied whole into
//! the vertex buffer; a `u32` count of clusters, each by `rGrass::cCluster::load`
//! (`mVertexBase`, `mVertexCount`, `mIndexCount`, then `mDequantizationCoordScale` and
//! `mDequantizationCoordOffset`, 16 bytes each); a `u32` count of settings, each by
//! `rGrass::cSetting::load`: `mCurveBeginValue`, `mCurveEndValue` and `mRatio`, the chain's
//! `chain`, `normal` and `tangent` (`rGrass::cSetting::CBGrassChain`, 16 vectors of 16 bytes
//! each), `mScale`, `mAspect`, `mBegin` and `mWidth`, `mGlobalWindParam`, `mColorOffset` and
//! `mColorScale`, `mSpecularPower`, and the albedo, mask and normal textures, each a `u32`
//! path length and, where that is not zero, the texture's class id and that many bytes of
//! path. `rGrass::save` and `cSetting::save` write the same values in the same order, a path
//! with its NUL counted in its length.
//!
//! The vertex buffer holds vertices of the input layout `mUseComp` selects ([`Vertices`]). The
//! writer computes the vertex count and stride, the cluster and setting counts and each
//! path's length from what it holds. No value is a pointer, so the PC and PS4 layouts are the
//! same bytes.

use crate::core::model;
use crate::core::{
    FieldTable, FieldType, Ps4Route, ReadContext, Rest, position, refused, resource,
};
use crate::core::{at, count, stream_end};
use crate::tbl2::types::{Array, F32, List};
use crate::{Error, Text};
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
use std::io::{Read, Seek, Write};

mod vertices;

pub use vertices::{CompressedVertex, FullVertex, VERTEX_LAYOUT, VertexArgs, Vertices};

/// `MtVector4`, and `MtVector3` as memory holds it: four floats.
pub type Vector4 = Array<F32, 4>;

/// One array of `rGrass::cSetting::CBGrassChain`: a vector per chain point.
pub type ChainVectors = Array<Vector4, 16>;

/// A grass file: the magic, then the version that selects its layout.
#[resource(
    class = "rGrass",
    ext = "grs",
    magic = 0x0053_5247_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rGrass")]
pub enum Grass {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 4048u16)]
    V4048(Box<Field>),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u16, bytes: Rest },
}

/// Version 4048's members, in the load's order.
#[derive(FieldTable)]
#[field_table(record = "rGrass")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// `HEADER::dummy`: the half-word after the version, which the load keeps and the save
    /// writes back.
    #[field(name = "dummy", member_offset = 0x76)]
    pub dummy: u16,
    /// `mUseComp`: the byte as the file holds it.
    #[field(name = "mUseComp", kind = "bool", member_offset = 0xf8)]
    pub use_comp: u8,
    #[field(name = "mGrassType", member_offset = 0x104)]
    pub grass_type: u32,
    #[field(name = "mVertexCount", member_offset = 0xfc)]
    #[br(temp)]
    #[bw(try_calc = count(vertices.len(), "mVertexCount"))]
    vertex_count: u32,
    #[field(name = "mVertexStride", member_offset = 0x100)]
    #[br(temp)]
    #[bw(calc = vertices.stride())]
    vertex_stride: u32,
    #[field(name = "mMaxLength", member_offset = 0x108)]
    pub max_length: F32,
    /// `mpVertexBuffer`'s content: `mVertexCount` vertices of the layout `mUseComp` selects.
    #[field(name = "mpVertexBuffer", member_offset = 0x110)]
    #[br(args_raw = VertexArgs { use_comp, vertex_count, vertex_stride })]
    #[bw(assert(vertices.matches(*use_comp), VERTEX_LAYOUT))]
    pub vertices: Vertices,
    #[field(name = "mClusters", member_offset = 0xd0, elements)]
    pub clusters: List<Cluster>,
    #[field(name = "mSettingList", member_offset = 0x120, elements)]
    pub settings: List<Setting>,
}

/// `rGrass::cCluster`: a range of the vertex buffer and the box its coordinates span.
#[derive(FieldTable)]
#[field_table(record = "rGrass::cCluster")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Cluster {
    #[field(name = "mVertexBase", member_offset = 0x144)]
    pub vertex_base: i32,
    #[field(name = "mVertexCount", member_offset = 0xc)]
    pub vertex_count: u32,
    #[field(name = "mIndexCount", member_offset = 0x8)]
    pub index_count: u32,
    #[field(
        name = "mDequantizationCoordScale",
        kind = "MtVector4",
        member_offset = 0x20
    )]
    pub dequantization_coord_scale: Vector4,
    #[field(
        name = "mDequantizationCoordOffset",
        kind = "MtVector4",
        member_offset = 0x30
    )]
    pub dequantization_coord_offset: Vector4,
}

/// `rGrass::cSetting`: how one kind of blade is drawn.
#[derive(FieldTable)]
#[field_table(record = "rGrass::cSetting")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    #[field(name = "mCurveBeginValue", member_offset = 0xc)]
    pub curve_begin_value: F32,
    #[field(name = "mCurveEndValue", member_offset = 0x10)]
    pub curve_end_value: F32,
    #[field(name = "mRatio", member_offset = 0x8)]
    pub ratio: F32,
    /// `mChain.chain`.
    #[field(name = "mChain.chain", kind = "MtVector4[16]", member_offset = 0x90)]
    pub chain: ChainVectors,
    /// `mChain.normal`.
    #[field(name = "mChain.normal", kind = "MtVector3[16]", member_offset = 0x190)]
    pub normal: ChainVectors,
    /// `mChain.tangent`.
    #[field(name = "mChain.tangent", kind = "MtVector3[16]", member_offset = 0x290)]
    pub tangent: ChainVectors,
    #[field(name = "mScale", member_offset = 0x508)]
    pub scale: F32,
    #[field(name = "mAspect", member_offset = 0x50c)]
    pub aspect: F32,
    #[field(name = "mBegin", member_offset = 0x510)]
    pub begin: F32,
    #[field(name = "mWidth", member_offset = 0x514)]
    pub width: F32,
    #[field(name = "mGlobalWindParam", kind = "MtVector4", member_offset = 0x60)]
    pub global_wind_param: Vector4,
    #[field(name = "mColorOffset", kind = "MtVector4", member_offset = 0x70)]
    pub color_offset: Vector4,
    #[field(name = "mColorScale", kind = "MtVector4", member_offset = 0x80)]
    pub color_scale: Vector4,
    #[field(name = "mSpecularPower", member_offset = 0x500)]
    pub specular_power: F32,
    #[field(name = "mpAlbedoMap", member_offset = 0x4e8)]
    pub albedo_map: TextureSlot,
    #[field(name = "mpMaskMap", member_offset = 0x4f0)]
    pub mask_map: TextureSlot,
    #[field(name = "mpNormalMap", member_offset = 0x4f8)]
    pub normal_map: TextureSlot,
}

/// A texture a setting names: its class id and its path.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextureName {
    /// The id of the texture's class.
    pub dti: u32,
    /// The path, without the NUL the file ends it with.
    pub path: Text,
}

/// One of a setting's textures as `cSetting::load` reads it: a `u32` path length, zero for no
/// texture, else the class id and the path's bytes, the last of them its NUL. The writer
/// computes the length from the path it holds.
#[model]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[serde(transparent)]
pub struct TextureSlot(pub Option<TextureName>);

impl BinRead for TextureSlot {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, (): ()) -> BinResult<Self> {
        let start = position(reader)?;
        let length = u32::read_options(reader, endian, ())?;
        let Some(text) = length.checked_sub(1) else {
            return Ok(Self(None));
        };
        let dti = u32::read_options(reader, endian, ())?;
        let here = position(reader)?;
        let room = stream_end(reader)?.saturating_sub(here);
        if u64::from(length) > room {
            let what = "a texture path's length";
            return Err(refused(
                start,
                Error::Truncated {
                    what,
                    at: at(start),
                },
            ));
        }
        let mut bytes = vec![0; usize::try_from(text).unwrap_or(usize::MAX)];
        reader.read_exact(&mut bytes).map_err(binrw::Error::Io)?;
        let end = position(reader)?;
        if u8::read_options(reader, endian, ())? != 0 {
            let what = "a texture path's terminator";
            return Err(refused(end, Error::NonZero { what, at: at(end) }));
        }
        let path = Text::from(bytes.as_slice());
        Ok(Self(Some(TextureName { dti, path })))
    }
}

impl BinWrite for TextureSlot {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        let Some(texture) = &self.0 else {
            return 0u32.write_options(writer, endian, ());
        };
        let pos = position(writer)?;
        let bytes = texture.path.as_bytes();
        let what = "a texture path's length";
        u32::try_from(bytes.len())
            .ok()
            .and_then(|length| length.checked_add(1))
            .ok_or_else(|| refused(pos, Error::Overflow { what }))?
            .write_options(writer, endian, ())?;
        texture.dti.write_options(writer, endian, ())?;
        writer.write_all(bytes).map_err(binrw::Error::Io)?;
        writer.write_all(&[0]).map_err(binrw::Error::Io)
    }
}

impl FieldType for TextureSlot {
    fn kind(_: ReadContext) -> &'static str {
        "texture"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}
