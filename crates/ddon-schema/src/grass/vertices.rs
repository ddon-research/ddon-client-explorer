//! rGrass's vertex buffer, typed by the input layout the draw binds for it.
//!
//! `uGrass`'s draw (`0x1596150` and `0x15996A0` in the PC client) binds the stream's input
//! layout by `mUseComp`: set, the shader package's `IAGrassHicomp` (layout index 92, 8 bytes a
//! vertex); clear, `IAGrass` (index 91, 12 bytes). It binds `mVertexStride` as the stream's
//! stride. Every element of both layouts is one byte a value: `IEF_U8N` (`n / 255`) or, for
//! `IAGrass`'s `COS_SIN`, `IEF_S8N` (`(n - 127) / 127`); a vertex holds each value's stored
//! byte. All 858 grs files of the client (429 loose, 429 archive entries) set `mUseComp`, with a
//! stride of 8.
//!
//! The writer computes `mVertexCount` from the vertices and `mVertexStride` from their layout;
//! a stride other than the layout's is refused on read, and vertices of the other layout than
//! `mUseComp` selects are refused on write.

use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, FieldType, ReadContext, at, position, refused};
use binrw::{BinRead, BinResult, BinWrite, Endian, VecArgs, binrw};
use std::io::{Read, Seek, Write};

/// `IAGrassHicomp`'s stride.
const COMPRESSED_STRIDE: u32 = 8;
/// `IAGrass`'s stride.
const FULL_STRIDE: u32 = 12;

/// The refusal of vertices of the layout `mUseComp` does not select.
pub const VERTEX_LAYOUT: Error = Error::Invalid {
    what: "the vertices",
    why: "their layout is not the one `mUseComp` selects",
};

/// `IAGrassHicomp`: a vertex as the draw reads it when `mUseComp` is set; each value
/// `IEF_U8N`.
#[derive(FieldTable)]
#[field_table(record = "IAGrassHicomp")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompressedVertex {
    #[field(name = "POSITION", kind = "IEF_U8N[3]", member_offset = 0)]
    #[serde(with = "crate::small_ints::three")]
    pub position: [u8; 3],
    #[field(name = "VERTEX_NO", member_offset = 3)]
    pub vertex_no: u8,
    #[field(name = "ANGLE", member_offset = 4)]
    pub angle: u8,
    #[field(name = "LIGHTMAP", member_offset = 5)]
    pub lightmap: u8,
    #[field(name = "COLOR_BLEND", member_offset = 6)]
    pub color_blend: u8,
    #[field(name = "AMBOCC", member_offset = 7)]
    pub ambocc: u8,
}

/// `IAGrass`: a vertex as the draw reads it when `mUseComp` is clear; each value `IEF_U8N`
/// but `COS_SIN`, `IEF_S8N`.
#[derive(FieldTable)]
#[field_table(record = "IAGrass")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FullVertex {
    #[field(name = "POSITION", kind = "IEF_U8N[3]", member_offset = 0)]
    #[serde(with = "crate::small_ints::three")]
    pub position: [u8; 3],
    #[field(name = "COLOR_BLEND", member_offset = 3)]
    pub color_blend: u8,
    #[field(name = "COS_SIN", kind = "IEF_S8N[2]", member_offset = 4)]
    #[serde(with = "crate::small_ints::two")]
    pub cos_sin: [u8; 2],
    #[field(name = "LIGHTMAP", member_offset = 6)]
    pub lightmap: u8,
    #[field(name = "VERTEX_NO", member_offset = 7)]
    pub vertex_no: u8,
    #[field(name = "WIDTH_HEIGHT", kind = "IEF_U8N[2]", member_offset = 8)]
    #[serde(with = "crate::small_ints::two")]
    pub width_height: [u8; 2],
    #[field(name = "GRASS_POWER", member_offset = 10)]
    pub grass_power: u8,
    #[field(name = "AMBOCC", member_offset = 11)]
    pub ambocc: u8,
}

/// `mpVertexBuffer`'s vertices, of the layout `mUseComp` selects.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Vertices {
    /// `mUseComp` set: `IAGrassHicomp`.
    Compressed(Vec<CompressedVertex>),
    /// `mUseComp` clear: `IAGrass`.
    Full(Vec<FullVertex>),
}

impl Vertices {
    /// The number of vertices: `mVertexCount`.
    pub const fn len(&self) -> usize {
        match self {
            Self::Compressed(vertices) => vertices.len(),
            Self::Full(vertices) => vertices.len(),
        }
    }

    /// Whether there is no vertex.
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The layout's stride: `mVertexStride`.
    pub const fn stride(&self) -> u32 {
        match self {
            Self::Compressed(_) => COMPRESSED_STRIDE,
            Self::Full(_) => FULL_STRIDE,
        }
    }

    /// Whether the vertices are of the layout `use_comp` selects.
    pub const fn matches(&self, use_comp: u8) -> bool {
        matches!(
            (self, use_comp),
            (Self::Compressed(_), 1..) | (Self::Full(_), 0)
        )
    }
}

/// What the vertices' read takes from the fields before them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VertexArgs {
    /// `mUseComp`.
    pub use_comp: u8,
    /// `mVertexCount`.
    pub vertex_count: u32,
    /// `mVertexStride`.
    pub vertex_stride: u32,
}

impl BinRead for Vertices {
    type Args<'a> = VertexArgs;

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: Endian,
        VertexArgs {
            use_comp,
            vertex_count,
            vertex_stride,
        }: VertexArgs,
    ) -> BinResult<Self> {
        let pos = position(reader)?;
        let expected = if use_comp == 0 {
            FULL_STRIDE
        } else {
            COMPRESSED_STRIDE
        };
        if vertex_stride != expected {
            // `mVertexStride` lies before `mMaxLength`, the word before the buffer.
            return Err(refused(
                pos,
                Error::Unexpected {
                    what: "mVertexStride",
                    at: at(pos).saturating_sub(8),
                    found: vertex_stride.into(),
                    expected: expected.into(),
                },
            ));
        }
        let count = usize::try_from(vertex_count).map_err(|_| {
            refused(
                pos,
                Error::Overflow {
                    what: "mVertexCount",
                },
            )
        })?;
        let args = VecArgs { count, inner: () };
        Ok(if use_comp == 0 {
            Self::Full(Vec::read_options(reader, endian, args)?)
        } else {
            Self::Compressed(Vec::read_options(reader, endian, args)?)
        })
    }
}

impl BinWrite for Vertices {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        match self {
            Self::Compressed(vertices) => vertices.write_options(writer, endian, ()),
            Self::Full(vertices) => vertices.write_options(writer, endian, ()),
        }
    }
}

impl FieldType for Vertices {
    fn kind(_: ReadContext) -> &'static str {
        "IAGrassHicomp[mVertexCount] or IAGrass[mVertexCount]"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}
