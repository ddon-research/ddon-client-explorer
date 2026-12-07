//! rCollision's records: `PartsInfo`, the trees (`cBVHCollision.h`: `Header`, `NodeQuad`,
//! `NodeBinaryOptimize`) and the pointer-free arrays (`rCollision.h`: `Triangle`, `Vertex`,
//! `MaterialInfo`, `Leaf`), each at its members' offsets.

use crate::Error;
use crate::core::model;
use crate::core::{
    Computed, FieldTable, FieldType, Magic, Ps4Zeros, ReadContext, Version32, Word, Zeros, count,
    position, refused,
};
use binrw::{BinRead, BinResult, BinWrite, Endian, VecArgs, binrw};
use std::io::{Read, Seek, Write};

/// `cBVHCollision::Header::magic`, `BVHC`.
const BVH_MAGIC: u32 = 0x4348_5642;
/// `cBVHCollision::Header::version`.
const BVH_VERSION: u32 = 0x77b1_7b24;

/// `rCollision::PartsInfo`.
#[derive(FieldTable)]
#[field_table(record = "PartsInfo")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    /// `bv`: `MtAABB`'s minimum and maximum, each four floats; the file's value kept.
    #[field(kind = "MtAABB", member_offset = 0)]
    #[serde(with = "crate::float::array")]
    pub bv: [f32; 8],
    /// `pBvh`, a run-time slot the load clears.
    #[field(name = "pBvh", member_offset = 0x20)]
    #[brw(args_raw = ctx)]
    pub bvh: Word,
    /// `pGrid`, a run-time slot the load clears.
    #[field(name = "pGrid", member_offset = 0x28)]
    #[brw(args_raw = ctx)]
    pub grid: Word,
    /// `pGridRegistInfo`, a run-time slot the load clears.
    #[field(name = "pGridRegistInfo", member_offset = 0x30)]
    #[brw(args_raw = ctx)]
    pub grid_regist_info: Word,
    #[field(name = "LeafIndex", member_offset = 0x38)]
    #[br(temp)]
    #[bw(calc = leaf_index.unwrap_or_default())]
    leaf_index_at: u32,
    /// `LeafIndex`: where the part's range starts, where the part before it ends. Left out, the
    /// writer computes it.
    #[field(skip)]
    #[br(calc = Some(leaf_index_at))]
    #[bw(ignore)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaf_index: Option<u32>,
    #[field(name = "LeafNum", member_offset = 0x3c)]
    pub leaf_num: u16,
    #[field(name = "padding")]
    #[br(temp)]
    #[bw(calc = Zeros)]
    leaf_pad: Zeros<2>,
    #[field(name = "TriangleIndex", member_offset = 0x40)]
    #[br(temp)]
    #[bw(calc = triangle_index.unwrap_or_default())]
    triangle_index_at: u32,
    /// `TriangleIndex`: where the part's range starts, where the part before it ends. Left out, the
    /// writer computes it.
    #[field(skip)]
    #[br(calc = Some(triangle_index_at))]
    #[bw(ignore)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub triangle_index: Option<u32>,
    #[field(name = "TriangleNum", member_offset = 0x44)]
    pub triangle_num: u16,
    #[field(name = "padding")]
    #[br(temp)]
    #[bw(calc = Zeros)]
    triangle_pad: Zeros<2>,
    #[field(name = "VertexIndex", member_offset = 0x48)]
    #[br(temp)]
    #[bw(calc = vertex_index.unwrap_or_default())]
    vertex_index_at: u32,
    /// `VertexIndex`: where the part's range starts, where the part before it ends. Left out, the
    /// writer computes it.
    #[field(skip)]
    #[br(calc = Some(vertex_index_at))]
    #[bw(ignore)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertex_index: Option<u32>,
    #[field(name = "VertexNum", member_offset = 0x4c)]
    pub vertex_num: u16,
    #[field(name = "padding")]
    #[br(temp)]
    #[bw(calc = Zeros)]
    vertex_pad: Zeros<2>,
    #[field(name = "Id", member_offset = 0x50)]
    pub id: u32,
    /// The record's padding to 16 bytes: 8 bytes on the PC, 12 on the PS4.
    #[field(name = "padding")]
    #[br(temp)]
    #[bw(calc = Zeros)]
    tail: Zeros<8>,
    #[field(name = "padding")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Ps4Zeros, ctx))]
    ps4_tail: Computed<Ps4Zeros<4>>,
}

/// A `cBVHCollision`: its header's own fields and its nodes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Bvh {
    #[br(temp)]
    #[bw(calc = Magic)]
    magic: Magic<BVH_MAGIC>,
    #[br(temp)]
    #[bw(calc = Version32)]
    version: Version32<BVH_VERSION>,
    #[br(temp)]
    #[bw(calc = nodes.kind())]
    kind: u32,
    /// The word at 0xc, before `aabb`.
    pub padding: u32,
    /// The tree's box, the file's value kept.
    #[serde(with = "crate::float::array")]
    pub aabb: [f32; 8],
    #[br(temp)]
    #[bw(try_calc = nodes.node_num())]
    node_num: u32,
    /// `LeafNum`, the file's value kept.
    pub leaf_num: u32,
    /// `FlgBasicAllocedMultiple`, the file's value kept.
    pub flg_basic_alloced_multiple: u8,
    /// `FlgNodeOutsideAllocateMemory`, the file's value kept.
    pub flg_node_outside_allocate_memory: u8,
    /// The header's padding to 0x40: zero in all 6,700 files of the client (3,350 loose, 3,350
    /// archive entries), written as zeros; a file that sets a byte is refused.
    #[br(temp)]
    #[bw(calc = Zeros)]
    flags_padding: Zeros<6>,
    #[br(args(kind, node_num))]
    pub nodes: Nodes,
}

/// A tree's nodes, of the record its `type` names.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum Nodes {
    /// Type 1: `NodeNum` `NodeQuad`s.
    Quad(Vec<NodeQuad>),
    /// Type 2: `NodeNum` `NodeBinaryOptimize`s.
    Binary(Vec<NodeBinaryOptimize>),
    /// Another type, which reads no node: the type and `NodeNum` as the file holds them.
    Other { kind: u32, node_num: u32 },
}

impl Nodes {
    /// The tree's `type`.
    pub const fn kind(&self) -> u32 {
        match self {
            Self::Quad(_) => 1,
            Self::Binary(_) => 2,
            Self::Other { kind, .. } => *kind,
        }
    }

    /// `NodeNum`: the nodes', or for another type the value kept.
    pub fn node_num(&self) -> Result<u32, Error> {
        match self {
            Self::Quad(nodes) => count(nodes.len(), "NodeNum"),
            Self::Binary(nodes) => count(nodes.len(), "NodeNum"),
            Self::Other { kind: 1 | 2, .. } => Err(Error::Invalid {
                what: "a tree's type",
                why: "types 1 and 2 hold their nodes",
            }),
            Self::Other { node_num, .. } => Ok(*node_num),
        }
    }

    /// The bytes of the nodes.
    pub const fn bytes(&self) -> usize {
        match self {
            Self::Quad(nodes) => 0x70 * nodes.len(),
            Self::Binary(nodes) => 0x50 * nodes.len(),
            Self::Other { .. } => 0,
        }
    }
}

impl BinRead for Nodes {
    type Args<'a> = (u32, u32);

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: Endian,
        (kind, node_num): (u32, u32),
    ) -> BinResult<Self> {
        let pos = position(reader)?;
        let count = usize::try_from(node_num)
            .map_err(|_| refused(pos, Error::Overflow { what: "NodeNum" }))?;
        let args = VecArgs { count, inner: () };
        Ok(match kind {
            1 => Self::Quad(Vec::read_options(reader, endian, args)?),
            2 => Self::Binary(Vec::read_options(reader, endian, args)?),
            kind => Self::Other { kind, node_num },
        })
    }
}

impl BinWrite for Nodes {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        match self {
            Self::Quad(nodes) => nodes.write_options(writer, endian, ()),
            Self::Binary(nodes) => nodes.write_options(writer, endian, ()),
            Self::Other { .. } => Ok(()),
        }
    }
}

/// `cBVHCollision::NodeQuad`: `NodeQuadBase`'s status bytes, `ChildIndex[4]` and `_padding`,
/// then `NodeAABB`.
#[derive(FieldTable)]
#[field_table(record = "NodeQuad")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NodeQuad {
    #[field(name = "Status", member_offset = 0)]
    pub status: u8,
    #[field(name = "Status0", member_offset = 1)]
    pub status0: u8,
    #[field(name = "Status1", member_offset = 2)]
    pub status1: u8,
    #[field(name = "Status2", member_offset = 3)]
    pub status2: u8,
    #[field(name = "ChildIndex", kind = "u16[4]", member_offset = 4)]
    pub child_index: [u16; 4],
    #[field(name = "_padding", member_offset = 0xc)]
    pub padding: u32,
    /// `NodeAABB`: `MtAABB4`, four boxes by axis.
    #[field(name = "NodeAABB", kind = "MtAABB4", member_offset = 0x10)]
    #[serde(with = "crate::float::array")]
    pub node_aabb: [f32; 24],
}

/// `cBVHCollision::NodeBinaryOptimize`: `ChildAABB[2]`, then `NodeCommon`.
#[derive(FieldTable)]
#[field_table(record = "NodeBinaryOptimize")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NodeBinaryOptimize {
    #[field(name = "ChildAABB", kind = "MtAABB[2]", member_offset = 0)]
    #[serde(with = "crate::float::array")]
    pub child_aabb: [f32; 16],
    #[field(name = "NodeCommon", member_offset = 0x40)]
    pub common: NodeCommon,
}

/// `cBVHCollision::NodeBinaryCommon`'s members, and the bytes the record pads after them to
/// 0x50: written as zeros, and a file that sets one is refused. No file of the client holds a
/// type 2 tree, so no file holds these bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeCommon {
    /// `ChildIndex[2]`.
    pub child_index: [u16; 2],
    /// `Status`.
    pub status: u8,
    #[br(temp)]
    #[bw(calc = Zeros)]
    padding: Zeros<11>,
}

impl FieldType for NodeCommon {
    fn kind(_: ReadContext) -> &'static str {
        "cBVHCollision::NodeBinaryCommon"
    }

    fn width(_: ReadContext) -> Option<usize> {
        Some(0x10)
    }
}

/// `rCollision::Triangle`.
#[derive(FieldTable)]
#[field_table(record = "Triangle")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Triangle {
    #[field(kind = "MtFloat3", member_offset = 0)]
    #[serde(with = "crate::float::array")]
    pub normal: [f32; 3],
    #[field(kind = "u16[3]", member_offset = 0xc)]
    pub vert_index: [u16; 3],
    #[field(member_offset = 0x12)]
    pub material_index: u16,
    /// `attribute[1]`.
    #[field(kind = "u32[1]", member_offset = 0x14)]
    pub attribute: u32,
    /// `adjustParam`, a code per edge.
    #[field(name = "adjustParam", kind = "u8[3]", member_offset = 0x18)]
    #[serde(with = "crate::small_ints::three")]
    pub adjust_param: [u8; 3],
    #[field(member_offset = 0x1b)]
    pub reserved: u8,
    #[field(name = "PhysicsReserved", member_offset = 0x1c)]
    pub physics_reserved: u32,
}

/// `rCollision::Vertex`.
#[derive(FieldTable)]
#[field_table(record = "Vertex")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    #[field(member_offset = 0)]
    #[serde(with = "crate::float")]
    pub x: f32,
    #[field(member_offset = 4)]
    #[serde(with = "crate::float")]
    pub y: f32,
    #[field(member_offset = 8)]
    #[serde(with = "crate::float")]
    pub z: f32,
    #[field(member_offset = 0xc)]
    pub attribute: u32,
}

/// `rCollision::MaterialInfo`: its base `nCollision::ScrMaterialInfo`'s members (`nCollision.h`).
#[derive(FieldTable)]
#[field_table(record = "MaterialInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaterialInfo {
    #[field(member_offset = 0)]
    pub attribute: u32,
    #[field(kind = "u32[4]", member_offset = 4)]
    pub attr: [u32; 4],
    #[field(kind = "u32[3]", member_offset = 0x14)]
    pub pading: [u32; 3],
}

/// `rCollision::Leaf`.
#[derive(FieldTable)]
#[field_table(record = "Leaf")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leaf {
    #[field(name = "TriangleIndex", kind = "u16[2]", member_offset = 0)]
    pub triangle_index: [u16; 2],
    /// `CommonUseVertexIndex`, two vertex numbers.
    #[field(name = "CommonUseVertexIndex", kind = "u8[2]", member_offset = 4)]
    #[serde(with = "crate::small_ints::two")]
    pub common_use_vertex_index: [u8; 2],
    /// `NoCommonVertexIndex`, two vertex numbers.
    #[field(name = "NoCommonVertexIndex", kind = "u8[2]", member_offset = 6)]
    #[serde(with = "crate::small_ints::two")]
    pub no_common_vertex_index: [u8; 2],
    #[field(name = "MaterialIndex", member_offset = 8)]
    pub material_index: u16,
}
