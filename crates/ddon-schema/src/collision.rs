//! rCollision (`.sbc`): a stage's or an object's collision mesh, its parts and their bounding
//! volume trees, 3,350 loose files on the PC client.
//!
//! `rCollision::loadCore` (`recompilation/src/XFramework/rCollision.cpp:143`, its types in
//! `rCollision.h` and `cBVHCollision.h` from DWARF) reads, through an `MtDataReader`:
//!
//! 1. `Header`, 0x50 bytes: `Id` (`SBC` and a byte the load does not check), `Version` (less
//!    its last two digits 2011120600), the two space-division types, the counts, three padding
//!    words and `TotalAABB`;
//! 2. `BroadPhaseInsideBufferSize` (`u32`), which sizes the load's one buffer: every PC file
//!    holds the bytes of all the trees' nodes there, which the writer computes;
//! 3. `PartsInfoNum` `PartsInfo`s, read whole: `bv`, three pointers the load clears (zero in
//!    every PC file), the leaf, triangle and vertex ranges and `Id`; 0x60 bytes on the PS4
//!    (pointers of 8 bytes at 0x20) and 0x50 on the PC (of 4 bytes);
//! 4. with `SpaceDivisionTypeTriangle` 0 or 1 one tree per part, then with
//!    `SpaceDivisionTypeParts` 0 or 1 the whole's tree (`cBVHCollision::loadCore`,
//!    `cBVHCollision.cpp:49`: its 0x40-byte `Header`, magic `BVHC` and version 0x77b17b24, then
//!    `NodeNum` `NodeQuad`s of 0x70 bytes for type 1, `NodeBinaryOptimize`s of 0x50 bytes for
//!    type 2, none otherwise); type 2, `cGridCollision`, is refused here, since no PC file has
//!    it;
//! 5. `TotalTriangleNum` `Triangle`s (0x20 bytes), `TotalVertexNum` `Vertex`es (0x10),
//!    `MaterialInfoNum` `MaterialInfo`s (0x20) and `TotalLeafNum` `Leaf`s (0xa), read whole; the
//!    file ends there.
//!
//! The nodes, triangles, vertices, materials and leaves are pointer-free and read by DWARF's
//! members ([`Record`]): `NodeQuad` (`NodeQuadBase`'s status bytes, `ChildIndex[4]` and
//! `_padding`, then `NodeAABB`, an `MtAABB4`) and `NodeBinaryOptimize` (`ChildAABB[2]`, then
//! `NodeCommon`'s `ChildIndex[2]` and `Status` and the eleven bytes the record pads to 0x50,
//! kept as the file holds them) in `cBVHCollision.h`; `Triangle`, `Vertex`, `Leaf` and
//! `MaterialInfo` (its base `nCollision::ScrMaterialInfo`, `nCollision.h`) in `rCollision.h`.

use crate::core::{Ctx, FieldTable, Parsed, Ps4Route, Resource};
use crate::record::{Member, Record};
use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow, Layout, expect, wide};
use serde::{Deserialize, Serialize};

/// `Id`'s three letters, `SBC`.
pub const MAGIC: [u8; 3] = *b"SBC";
/// `Version` less its last two digits.
pub const MAIN_VERSION: u32 = 2_011_120_600;
/// `cBVHCollision::Header::magic`, `BVHC`.
pub const BVH_MAGIC: u32 = 0x4348_5642;
/// `cBVHCollision::Header::version`.
pub const BVH_VERSION: u32 = 0x77b1_7b24;
/// The space-division type of `cGridCollision`.
const GRID: u32 = 2;
/// `rCollision::Triangle` (0x20 bytes).
pub const TRIANGLE: [Member; 7] = [
    member("normal", "MtFloat3"),
    member("vert_index", "u16[3]"),
    member("material_index", "u16"),
    member("attribute", "u32[1]"),
    member("adjustParam", "u8[3]"),
    member("reserved", "u8"),
    member("PhysicsReserved", "u32"),
];
/// `rCollision::Vertex` (0x10 bytes).
pub const VERTEX: [Member; 4] = [
    member("x", "f32"),
    member("y", "f32"),
    member("z", "f32"),
    member("attribute", "u32"),
];
/// `rCollision::MaterialInfo`, all its base's (0x20 bytes).
pub const MATERIAL: [Member; 3] = [
    member("attribute", "u32"),
    member("attr", "u32[4]"),
    member("pading", "u32[3]"),
];
/// `rCollision::Leaf` (0xa bytes).
pub const LEAF: [Member; 4] = [
    member("TriangleIndex", "u16[2]"),
    member("CommonUseVertexIndex", "u8[2]"),
    member("NoCommonVertexIndex", "u8[2]"),
    member("MaterialIndex", "u16"),
];
/// `cBVHCollision::NodeQuad` (0x70 bytes).
pub const NODE_QUAD: [Member; 7] = [
    member("Status", "u8"),
    member("Status0", "u8"),
    member("Status1", "u8"),
    member("Status2", "u8"),
    member("ChildIndex", "u16[4]"),
    member("_padding", "u32"),
    member("NodeAABB", "MtAABB4"),
];
/// `cBVHCollision::NodeBinaryOptimize` (0x50 bytes): `NodeCommon`'s members and the bytes the
/// record pads after them, which DWARF names nothing (`padding` here).
pub const NODE_BINARY: [Member; 4] = [
    member("ChildAABB", "MtAABB[2]"),
    member("ChildIndex", "u16[2]"),
    member("Status", "u8"),
    member("padding", "u8[11]"),
];

const fn member(name: &'static str, kind: &'static str) -> Member {
    Member { name, kind }
}

/// A collision file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Collision {
    /// `Id[3]`, which the load does not check.
    pub id_reserved: u8,
    /// `Version`.
    pub version: u32,
    pub space_division_type_parts: u32,
    pub space_division_type_triangle: u32,
    /// `TotalModifyNum`.
    pub total_modify_num: u32,
    /// `TotalAABB`: `MtAABB`'s minimum and maximum, each four floats.
    #[serde(with = "crate::float::array")]
    pub total_aabb: [f32; 8],
    pub parts: Vec<Part>,
    /// Each part's tree, then the whole's.
    pub trees: Vec<Bvh>,
    /// `Triangle`s.
    pub triangles: Vec<Record>,
    /// `Vertex`es.
    pub vertices: Vec<Record>,
    /// `MaterialInfo`s.
    pub materials: Vec<Record>,
    /// `Leaf`s.
    pub leaves: Vec<Record>,
}

/// `rCollision::PartsInfo`, its pointers left out (zero in the file).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    /// `bv`: `MtAABB`'s minimum and maximum, each four floats.
    #[serde(with = "crate::float::array")]
    pub bv: [f32; 8],
    pub leaf_index: u32,
    pub leaf_num: u16,
    pub triangle_index: u32,
    pub triangle_num: u16,
    pub vertex_index: u32,
    pub vertex_num: u16,
    pub id: u32,
}

/// A `cBVHCollision`: its header's own fields and its nodes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bvh {
    /// `type`: 1 for `NodeQuad`s, 2 for `NodeBinaryOptimize`s; another reads no node.
    pub kind: u32,
    /// The word at 0xc, before `aabb`.
    pub padding: u32,
    #[serde(with = "crate::float::array")]
    pub aabb: [f32; 8],
    /// `NodeNum`.
    pub node_num: u32,
    /// `LeafNum`.
    pub leaf_num: u32,
    /// `FlgBasicAllocedMultiple` and `FlgNodeOutsideAllocateMemory` as the file holds them,
    /// and the six bytes after them.
    pub flags: [u8; 8],
    /// `NodeNum` nodes of the type's record; none for a type other than 1 or 2.
    pub nodes: Vec<Record>,
}

impl Bvh {
    /// The tree's node record: `NodeQuad` for type 1, `NodeBinaryOptimize` for 2, none
    /// otherwise.
    pub const fn node_members(&self) -> Option<&'static [Member]> {
        match self.kind {
            1 => Some(&NODE_QUAD),
            2 => Some(&NODE_BINARY),
            _ => None,
        }
    }

    /// The bytes of the tree's nodes.
    fn node_bytes(&self) -> usize {
        match self.kind {
            1 => 0x70 * self.nodes.len(),
            2 => 0x50 * self.nodes.len(),
            _ => 0,
        }
    }
}

fn aabb(reader: &mut Reader<'_>, what: &'static str) -> Result<[f32; 8], Error> {
    let mut values = [0.0; 8];
    for value in &mut values {
        *value = reader.f32(what)?;
    }
    Ok(values)
}

fn count(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

fn take(reader: &mut Reader<'_>, count: usize, members: &[Member]) -> Result<Vec<Record>, Error> {
    let mut records = Vec::new();
    for _ in 0..count {
        records.push(Record::read(reader, members)?);
    }
    Ok(records)
}

fn put(writer: &mut Writer, records: &[Record], members: &[Member]) -> Result<(), Error> {
    records
        .iter()
        .try_for_each(|record| record.write(writer, members))
}

fn read_bvh(reader: &mut Reader<'_>) -> Result<Bvh, Error> {
    let at = reader.at();
    let magic = reader.u32("BVH magic")?;
    expect("BVH magic", at, magic.into(), BVH_MAGIC.into())?;
    let version = reader.u32("BVH version")?;
    expect("BVH version", at + 4, version.into(), BVH_VERSION.into())?;
    let kind = reader.u32("BVH type")?;
    let padding = reader.u32("BVH padding")?;
    let aabb = aabb(reader, "BVH aabb")?;
    let node_num = reader.u32("NodeNum")?;
    let leaf_num = reader.u32("LeafNum")?;
    let mut flags = [0; 8];
    flags.copy_from_slice(reader.take(8, "BVH flags")?);
    let mut bvh = Bvh {
        kind,
        padding,
        aabb,
        node_num,
        leaf_num,
        flags,
        nodes: Vec::new(),
    };
    if let Some(members) = bvh.node_members() {
        bvh.nodes = take(reader, count(node_num), members)?;
    }
    Ok(bvh)
}

/// The trees the load reads: one per part unless the triangles are a grid, and the whole's
/// unless the parts are.
fn trees_expected(parts: usize, triangle: u32, whole: u32) -> Result<usize, Error> {
    if triangle == GRID || whole == GRID {
        return Err(Error::Invalid {
            what: "a space-division type",
            why: "a grid (`cGridCollision`) is not read here: no PC file has one",
        });
    }
    Ok(parts + 1)
}

impl Collision {
    /// Reads a `.sbc` file in `layout`.
    fn read_file(bytes: &[u8], layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let id = reader.take(4, "Id")?;
        if id[..3] != MAGIC {
            return Err(Error::Invalid {
                what: "Id",
                why: "it is not `SBC`",
            });
        }
        let id_reserved = id[3];
        let version = reader.u32("Version")?;
        expect(
            "Version",
            4,
            wide(count(version - version % 100)),
            MAIN_VERSION.into(),
        )?;
        let space_division_type_parts = reader.u32("SpaceDivisionTypeParts")?;
        let space_division_type_triangle = reader.u32("SpaceDivisionTypeTriangle")?;
        let parts_num = reader.u16("PartsInfoNum")?;
        let material_num = reader.u16("MaterialInfoNum")?;
        let leaf_num = reader.u32("TotalLeafNum")?;
        let triangle_num = reader.u32("TotalTriangleNum")?;
        let vertex_num = reader.u32("TotalVertexNum")?;
        let total_modify_num = reader.u32("TotalModifyNum")?;
        reader.zeros(12, "Header::_padding")?;
        let total_aabb = aabb(&mut reader, "TotalAABB")?;
        let buffer_at = reader.at();
        let buffer_size = reader.u32("BroadPhaseInsideBufferSize")?;
        let mut parts = Vec::new();
        for _ in 0..parts_num {
            parts.push(read_part(&mut reader, layout)?);
        }
        let trees_num = trees_expected(
            parts.len(),
            space_division_type_triangle,
            space_division_type_parts,
        )?;
        let mut trees = Vec::new();
        for _ in 0..trees_num {
            trees.push(read_bvh(&mut reader)?);
        }
        let triangles = take(&mut reader, count(triangle_num), &TRIANGLE)?;
        let vertices = take(&mut reader, count(vertex_num), &VERTEX)?;
        let materials = take(&mut reader, usize::from(material_num), &MATERIAL)?;
        let leaves = take(&mut reader, count(leaf_num), &LEAF)?;
        reader.finish()?;
        let collision = Self {
            id_reserved,
            version,
            space_division_type_parts,
            space_division_type_triangle,
            total_modify_num,
            total_aabb,
            parts,
            trees,
            triangles,
            vertices,
            materials,
            leaves,
        };
        let nodes = collision.node_bytes();
        expect(
            "BroadPhaseInsideBufferSize",
            buffer_at,
            buffer_size.into(),
            wide(nodes),
        )?;
        Ok(collision)
    }

    /// The bytes of every tree's nodes: `BroadPhaseInsideBufferSize`.
    pub fn node_bytes(&self) -> usize {
        self.trees.iter().map(Bvh::node_bytes).sum()
    }

    /// Writes the file in `layout`, its counts and buffer size computed.
    fn write_file(&self, layout: Layout) -> Result<Vec<u8>, Error> {
        let trees = trees_expected(
            self.parts.len(),
            self.space_division_type_triangle,
            self.space_division_type_parts,
        )?;
        if self.trees.len() != trees {
            return Err(Error::Invalid {
                what: "the trees",
                why: "there is not one per part and one for the whole",
            });
        }
        for tree in &self.trees {
            let nodes = if tree.node_members().is_some() {
                count(tree.node_num)
            } else {
                0
            };
            if tree.nodes.len() != nodes {
                return Err(Error::Invalid {
                    what: "a tree's nodes",
                    why: "they are not NodeNum nodes, or the type reads none",
                });
            }
        }
        let triangles = self.triangles.len();
        let vertices = self.vertices.len();
        let materials = self.materials.len();
        let leaves = self.leaves.len();
        let short = |value: usize, what| u16::try_from(value).map_err(|_| Error::Overflow { what });
        let mut writer = Writer::default();
        writer.bytes.extend_from_slice(&MAGIC);
        writer.u8(self.id_reserved);
        if self.version - self.version % 100 != MAIN_VERSION {
            return Err(Error::Invalid {
                what: "Version",
                why: "less its last two digits it is not 2011120600",
            });
        }
        writer.u32(self.version);
        writer.u32(self.space_division_type_parts);
        writer.u32(self.space_division_type_triangle);
        writer.u16(short(self.parts.len(), "PartsInfoNum")?);
        writer.u16(short(materials, "MaterialInfoNum")?);
        writer.u32(Writer::len32(leaves, "TotalLeafNum")?);
        writer.u32(Writer::len32(triangles, "TotalTriangleNum")?);
        writer.u32(Writer::len32(vertices, "TotalVertexNum")?);
        writer.u32(self.total_modify_num);
        writer.zeros(12);
        for value in self.total_aabb {
            writer.f32(value);
        }
        writer.u32(Writer::len32(
            self.node_bytes(),
            "BroadPhaseInsideBufferSize",
        )?);
        for part in &self.parts {
            write_part(&mut writer, part, layout);
        }
        for tree in &self.trees {
            writer.u32(BVH_MAGIC);
            writer.u32(BVH_VERSION);
            writer.u32(tree.kind);
            writer.u32(tree.padding);
            for value in tree.aabb {
                writer.f32(value);
            }
            writer.u32(tree.node_num);
            writer.u32(tree.leaf_num);
            writer.bytes.extend_from_slice(&tree.flags);
            if let Some(members) = tree.node_members() {
                put(&mut writer, &tree.nodes, members)?;
            }
        }
        put(&mut writer, &self.triangles, &TRIANGLE)?;
        put(&mut writer, &self.vertices, &VERTEX)?;
        put(&mut writer, &self.materials, &MATERIAL)?;
        put(&mut writer, &self.leaves, &LEAF)?;
        Ok(writer.bytes)
    }

    /// The field table of `Header` and `PartsInfo` in `layout`.
    fn fields(layout: Layout) -> Vec<FieldRow> {
        let row = |record, name, kind, offset, width, member| FieldRow {
            record,
            name,
            kind,
            offset: Some(offset),
            width: Some(width),
            member_offset: Some(member),
        };
        let header = [
            ("Id", "u8[4]", 0, 4),
            ("Version", "u32", 4, 4),
            ("SpaceDivisionTypeParts", "u32", 8, 4),
            ("SpaceDivisionTypeTriangle", "u32", 0xc, 4),
            ("PartsInfoNum", "u16", 0x10, 2),
            ("MaterialInfoNum", "u16", 0x12, 2),
            ("TotalLeafNum", "u32", 0x14, 4),
            ("TotalTriangleNum", "u32", 0x18, 4),
            ("TotalVertexNum", "u32", 0x1c, 4),
            ("TotalModifyNum", "u32", 0x20, 4),
            ("_padding", "u32[3]", 0x24, 12),
            ("TotalAABB", "MtAABB", 0x30, 0x20),
        ];
        let mut rows: Vec<FieldRow> = header
            .into_iter()
            .map(|(name, kind, at, width)| row("Header", name, kind, at, width, at))
            .collect();
        let word = layout.pointer_width();
        let pointer = if word == 4 { "u32" } else { "u64" };
        rows.push(row("PartsInfo", "bv", "MtAABB", 0, 0x20, 0));
        for (index, name) in ["pBvh", "pGrid", "pGridRegistInfo"].into_iter().enumerate() {
            rows.push(row(
                "PartsInfo",
                name,
                pointer,
                0x20 + index * word,
                word,
                0x20 + index * 8,
            ));
        }
        let indices = 0x20 + 3 * word;
        let ranges = [
            ("LeafIndex", "u32", 0, 4),
            ("LeafNum", "u16", 4, 2),
            ("TriangleIndex", "u32", 8, 4),
            ("TriangleNum", "u16", 0xc, 2),
            ("VertexIndex", "u32", 0x10, 4),
            ("VertexNum", "u16", 0x14, 2),
            ("Id", "u32", 0x18, 4),
        ];
        for (name, kind, at, width) in ranges {
            rows.push(row("PartsInfo", name, kind, indices + at, width, 0x38 + at));
        }
        // `NodeBinaryOptimize` by DWARF's two members: `NodeCommon` holds the record's tail.
        rows.push(row(
            "NodeBinaryOptimize",
            "ChildAABB",
            "MtAABB[2]",
            0,
            0x40,
            0,
        ));
        rows.push(row(
            "NodeBinaryOptimize",
            "NodeCommon",
            "cBVHCollision::NodeBinaryCommon",
            0x40,
            0x10,
            0x40,
        ));
        let records: [(&'static str, &[Member], &[usize]); 5] = [
            (
                "Triangle",
                &TRIANGLE,
                &[0, 0xc, 0x12, 0x14, 0x18, 0x1b, 0x1c],
            ),
            ("Vertex", &VERTEX, &[0, 4, 8, 0xc]),
            ("MaterialInfo", &MATERIAL, &[0, 4, 0x14]),
            ("Leaf", &LEAF, &[0, 4, 6, 8]),
            ("NodeQuad", &NODE_QUAD, &[0, 1, 2, 3, 4, 0xc, 0x10]),
        ];
        for (record, members, offsets) in records {
            rows.extend(crate::record::field_rows(record, members, |index| {
                offsets.get(index).copied()
            }));
        }
        rows
    }
}

/// `PartsInfo`'s size in `layout`: 0x50 on the PC, 0x60 on the PS4.
const fn part_size(layout: Layout) -> usize {
    match layout {
        Layout::Pc => 0x50,
        Layout::Ps4 => 0x60,
    }
}

fn read_part(reader: &mut Reader<'_>, layout: Layout) -> Result<Part, Error> {
    let start = reader.at();
    let bv = aabb(reader, "PartsInfo::bv")?;
    reader.zeros(3 * layout.pointer_width(), "PartsInfo's pointers")?;
    let leaf_index = reader.u32("LeafIndex")?;
    let leaf_num = reader.u16("LeafNum")?;
    reader.zeros(2, "PartsInfo's padding")?;
    let triangle_index = reader.u32("TriangleIndex")?;
    let triangle_num = reader.u16("TriangleNum")?;
    reader.zeros(2, "PartsInfo's padding")?;
    let vertex_index = reader.u32("VertexIndex")?;
    let vertex_num = reader.u16("VertexNum")?;
    reader.zeros(2, "PartsInfo's padding")?;
    let id = reader.u32("PartsInfo::Id")?;
    let rest = part_size(layout) - (reader.at() - start);
    reader.zeros(rest, "PartsInfo's padding")?;
    Ok(Part {
        bv,
        leaf_index,
        leaf_num,
        triangle_index,
        triangle_num,
        vertex_index,
        vertex_num,
        id,
    })
}

fn write_part(writer: &mut Writer, part: &Part, layout: Layout) {
    let start = writer.bytes.len();
    for value in part.bv {
        writer.f32(value);
    }
    writer.zeros(3 * layout.pointer_width());
    writer.u32(part.leaf_index);
    writer.u16(part.leaf_num);
    writer.zeros(2);
    writer.u32(part.triangle_index);
    writer.u16(part.triangle_num);
    writer.zeros(2);
    writer.u32(part.vertex_index);
    writer.u16(part.vertex_num);
    writer.zeros(2);
    writer.u32(part.id);
    let written = writer.bytes.len() - start;
    writer.zeros(part_size(layout) - written);
}

#[cfg(test)]
mod tests;

impl Resource for Collision {
    const CLASS: &'static str = "rCollision";
    const EXTENSION: &'static str = "sbc";
    const PS4: Ps4Route = Ps4Route::Direct;
    const SEASON2_VERSION: Option<u32> = Some(MAIN_VERSION);

    fn parse(bytes: &[u8], ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_file(bytes, ctx.layout)?, bytes))
    }

    fn emit(&self, ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_file(ctx.layout)
    }
}

impl FieldTable for Collision {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        Self::fields(layout)
    }
}
