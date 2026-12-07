//! rNavigationMesh's records: the vertices, the nodes with their links, `rAIPathBase`'s areas,
//! the node infos and the quad tree, in the order `loadNavigation` reads them.

use crate::Error;
use crate::Text;
use crate::core::model;
use crate::core::{FieldTable, FieldType, ReadContext, count, position, refused, stream_end};
use crate::tbl2::types::{Bool, List};
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
use std::io::{Read, Seek, Write};

/// The bytes of a vertex without its wall data: three `f32`s.
const POSITION_BYTES: u64 = 12;
/// The bytes of a vertex with its wall data: the position, a byte and a `u16`.
const WALLED_BYTES: u64 = 15;

/// The refusal of wall data that is not one entry per vertex.
pub const WALLS: Error = Error::Invalid {
    what: "the vertices' wall data",
    why: "there is not one entry per vertex",
};

/// The refusal of more geometries than `mNumberOfGeometry`, a `u8`, holds: the load reads the
/// count's low byte's worth.
pub const GEOMETRIES: Error = Error::Invalid {
    what: "an area's geometry count",
    why: "it is past 255, and the load keeps its low byte",
};

/// The vertices: `mpPolygonVertex`, three `f32`s each, and, when the byte before them is 1,
/// each one's `mpNearWall` (a byte, 1 for true) and `mpWallDistance` (`u16`) after its
/// position. The writer writes that byte from whether the walls are held.
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vertices {
    /// `mpPolygonVertex`.
    #[serde(with = "positions")]
    pub positions: Vec<[f32; 3]>,
    /// `mpNearWall` and `mpWallDistance`, one per vertex, where the file holds them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walls: Option<Vec<Wall>>,
}

/// A vertex's wall data.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wall {
    /// `mpNearWall`: the vertex lies near a wall.
    pub near_wall: Bool,
    /// `mpWallDistance`.
    pub wall_distance: u16,
}

impl BinRead for Vertices {
    type Args<'a> = (u32,);

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: Endian,
        (count,): (u32,),
    ) -> BinResult<Self> {
        let pos = position(reader)?;
        let walled = u8::read_options(reader, endian, ())? == 1;
        let width = if walled { WALLED_BYTES } else { POSITION_BYTES };
        let room = stream_end(reader)?.saturating_sub(pos.saturating_add(1));
        if u64::from(count).saturating_mul(width) > room {
            return Err(refused(
                pos,
                Error::Truncated {
                    what: "mNumberOfVertex",
                    at: crate::core::at(pos),
                },
            ));
        }
        let mut positions = Vec::new();
        let mut walls = walled.then(Vec::new);
        for _ in 0..count {
            positions.push(<[f32; 3]>::read_options(reader, endian, ())?);
            if let Some(walls) = &mut walls {
                walls.push(Wall::read_options(reader, endian, ())?);
            }
        }
        Ok(Self { positions, walls })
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
        let pos = position(writer)?;
        if let Some(walls) = &self.walls
            && walls.len() != self.positions.len()
        {
            return Err(refused(pos, WALLS));
        }
        u8::from(self.walls.is_some()).write_options(writer, endian, ())?;
        for (at, vertex) in self.positions.iter().enumerate() {
            vertex.write_options(writer, endian, ())?;
            if let Some(wall) = self.walls.as_ref().and_then(|walls| walls.get(at)) {
                wall.write_options(writer, endian, ())?;
            }
        }
        Ok(())
    }
}

impl FieldType for Vertices {
    fn kind(_: ReadContext) -> &'static str {
        "vertices"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}

/// The positions' serde form: each one an array of three `f32`s in their exact form.
mod positions {
    use schemars::{Schema, SchemaGenerator, json_schema};
    use serde::{Deserialize, Deserializer, Serializer};

    /// One position.
    #[crate::core::model]
    #[serde(transparent)]
    struct Position(#[serde(with = "crate::float::array")] [f32; 3]);

    pub(super) fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": "array", "items": crate::float::array::json_schema(generator) })
    }

    pub(super) fn serialize<S: Serializer>(
        values: &[[f32; 3]],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(values.iter().map(|value| Position(*value)))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<[f32; 3]>, D::Error> {
        Vec::<Position>::deserialize(deserializer)
            .map(|values| values.into_iter().map(|Position(value)| value).collect())
    }
}

/// `rNavigationMesh::nodeData`: a convex polygon the AI can stand on, its attributes and its
/// links to the neighbouring nodes.
#[derive(FieldTable)]
#[field_table(record = "rNavigationMesh::nodeData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    /// `mIndex`.
    #[field(name = "mIndex", member_offset = 0x8)]
    pub index: i32,
    /// `mpAttribute`, after its count `mNumberOfAttribute`.
    #[field(name = "mpAttribute", member_offset = 0x10)]
    pub attributes: List<u32>,
    /// `mConnect`.
    #[field(name = "mConnect", member_offset = 0x64)]
    pub connect: Bool,
    /// `mDir`.
    #[field(name = "mDir", kind = "vector3", member_offset = 0x20)]
    #[serde(with = "crate::float::array")]
    pub dir: [f32; 3],
    /// `mLength`.
    #[field(name = "mLength", member_offset = 0x30)]
    #[serde(with = "crate::float")]
    pub length: f32,
    #[field(name = "mNumberOfCAttribute", member_offset = 0x40)]
    #[br(temp)]
    #[bw(try_calc = count(c_attributes.len(), "mNumberOfCAttribute"))]
    c_attribute_count: u8,
    /// `mpCAttribute`.
    #[field(
        name = "mpCAttribute",
        kind = "u32[mNumberOfCAttribute]",
        member_offset = 0x38
    )]
    #[br(count = c_attribute_count)]
    pub c_attributes: Vec<u32>,
    /// `mPolygonArea.mpVertexIndex`, after its count `mPolygonArea.mNumberOfIndex`: indices into
    /// the vertices.
    #[field(name = "mPolygonArea", member_offset = 0x48)]
    pub polygon: List<i32>,
    /// `mpLinkInformation`, after its count `mNumberOfLink`.
    #[field(name = "mpLinkInformation", member_offset = 0x58, elements)]
    pub links: List<LinkInfo>,
}

/// `rNavigationMesh::nodeData::LinkInfo`: a link to a neighbouring node, six words.
#[derive(FieldTable)]
#[field_table(record = "rNavigationMesh::nodeData::LinkInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LinkInfo {
    /// `mLinkNodeIndex`: the node the link leads to.
    #[field(name = "mLinkNodeIndex", member_offset = 0x0)]
    pub link_node_index: i32,
    #[field(name = "mAttribute", member_offset = 0x4)]
    pub attribute: u32,
    #[field(name = "mPortalNumber", member_offset = 0x8)]
    pub portal_number: u32,
    #[field(name = "mLinkCost", member_offset = 0xc)]
    #[serde(with = "crate::float")]
    pub link_cost: f32,
    #[field(name = "mSize", member_offset = 0x10)]
    #[serde(with = "crate::float")]
    pub size: f32,
    #[field(name = "mHeight", member_offset = 0x14)]
    #[serde(with = "crate::float")]
    pub height: f32,
}

/// `rAIPathBase`'s part, `rAIPathBase::load`: the areas, then the totals of their children and
/// links, which the writer computes.
#[derive(FieldTable)]
#[field_table(record = "rAIPathBase")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PathBase {
    #[field(name = "mNumberOfArea", member_offset = 0x78)]
    #[br(temp)]
    #[bw(try_calc = count(areas.len(), "mNumberOfArea"))]
    area_count: u16,
    /// `mpHierarchyArea`.
    #[field(skip, elements)]
    #[br(count = area_count)]
    pub areas: Vec<Area>,
    #[field(name = "mNumberOfTotalAreaChild", member_offset = 0x7a)]
    #[br(temp, assert(usize::from(total_child) == children(&areas), area_mismatch("mNumberOfTotalAreaChild", total_child, children(&areas))))]
    #[bw(try_calc = count(children(areas), "mNumberOfTotalAreaChild"))]
    total_child: u16,
    #[field(name = "mNumberOfTotalAreaLink", member_offset = 0x7c)]
    #[br(temp, assert(usize::from(total_link) == area_links(&areas), area_mismatch("mNumberOfTotalAreaLink", total_link, area_links(&areas))))]
    #[bw(try_calc = count(area_links(areas), "mNumberOfTotalAreaLink"))]
    total_link: u16,
}

/// Every area's children.
fn children(areas: &[Area]) -> usize {
    areas.iter().map(|area| area.children.len()).sum()
}

/// Every area's links.
fn area_links(areas: &[Area]) -> usize {
    areas.iter().map(|area| area.links.len()).sum()
}

/// The refusal of an area total the areas do not give.
fn area_mismatch(field: &'static str, found: u16, computed: usize) -> Error {
    Error::Field {
        record: "rAIPathBase".to_owned(),
        field,
        why: format!("is {found}, not the computed {computed}"),
    }
}

/// `rAIPathBase::HierarchyArea`: an area of the hierarchy, its shapes, its range of nodes, its
/// parent, its children and its links.
#[derive(FieldTable)]
#[field_table(record = "rAIPathBase::HierarchyArea")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Area {
    #[field(name = "mID", member_offset = 0x20)]
    pub id: u16,
    #[field(name = "NameLength")]
    #[br(temp)]
    #[bw(try_calc = count(name.as_bytes().len(), "an area's name length"))]
    name_length: u32,
    /// `mName`, to a NUL; the length before it is the name's.
    #[field(name = "mName", member_offset = 0x8)]
    #[br(assert(crate::wide(name.as_bytes().len()) == u64::from(name_length), Error::Field {
        record: "rAIPathBase::HierarchyArea".to_owned(),
        field: "the name's length",
        why: format!("is {name_length}, not the name's {}", name.as_bytes().len()),
    }))]
    pub name: Text,
    #[field(name = "mAttribute", member_offset = 0x28)]
    pub attribute: u32,
    #[field(name = "mNumberOfGeometry", member_offset = 0x10)]
    #[br(temp, assert(u8::try_from(geometry_count).is_ok(), GEOMETRIES))]
    #[bw(try_calc = geometry_count(geometries))]
    geometry_count: u32,
    /// `mpGeometryList`.
    #[field(skip)]
    #[br(count = geometry_count)]
    pub geometries: Vec<Geometry>,
    #[field(name = "mFirstIndex", member_offset = 0x22)]
    pub first_index: u16,
    #[field(name = "mLastIndex", member_offset = 0x24)]
    pub last_index: u16,
    #[field(name = "mParentID", member_offset = 0x2c)]
    pub parent_id: i16,
    #[field(name = "mNumberOfChild", member_offset = 0x38)]
    #[br(temp)]
    #[bw(try_calc = count(children.len(), "mNumberOfChild"))]
    child_count: u8,
    /// `mpChild`, a `u8` each.
    #[field(name = "mpChild", kind = "u8[mNumberOfChild]", member_offset = 0x30)]
    #[br(count = child_count)]
    pub children: Vec<AreaEntry>,
    #[field(name = "mNumberOfLink", member_offset = 0x48)]
    #[br(temp)]
    #[bw(try_calc = count(links.len(), "mNumberOfLink"))]
    link_count: u8,
    /// `mpLink`, a `u8` each.
    #[field(name = "mpLink", kind = "u8[mNumberOfLink]", member_offset = 0x40)]
    #[br(count = link_count)]
    pub links: Vec<AreaEntry>,
}

/// An entry of an area's `mpChild` or `mpLink`: a `u8` value of its own, not a byte of a buffer.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(transparent)]
pub struct AreaEntry(pub u8);

/// The geometry count, refused past what `mNumberOfGeometry` holds.
#[expect(clippy::ptr_arg, reason = "binrw's calc takes the field by reference")]
fn geometry_count(geometries: &Vec<Geometry>) -> Result<u32, Error> {
    u8::try_from(geometries.len())
        .map(u32::from)
        .map_err(|_| GEOMETRIES)
}

/// An area's shape: a type byte, then its values (`MtGeomAABB`, `MtGeomOBB`, `MtGeomSphere`).
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum Geometry {
    /// Type 0, `MtGeomAABB`: `minpos` and `maxpos`.
    #[brw(magic = 0u8)]
    Aabb {
        #[serde(with = "crate::float::array")]
        min: [f32; 3],
        #[serde(with = "crate::float::array")]
        max: [f32; 3],
    },
    /// Type 1, `MtGeomOBB`: `extent` and the four rows of `coord`.
    #[brw(magic = 1u8)]
    Obb {
        #[serde(with = "crate::float::array")]
        extent: [f32; 3],
        #[serde(with = "crate::float::array")]
        coord: [f32; 16],
    },
    /// Type 2, `MtGeomSphere`: `r`, then `pos`.
    #[brw(magic = 2u8)]
    Sphere {
        #[serde(with = "crate::float")]
        r: f32,
        #[serde(with = "crate::float::array")]
        pos: [f32; 3],
    },
    /// Another type, after which the load reads nothing.
    Other {
        #[br(assert(kind > 2))]
        kind: u8,
    },
}

/// `rNavigationMesh::nodeInfo`: a node's offset with its bounding box.
#[derive(FieldTable)]
#[field_table(record = "rNavigationMesh::nodeInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NodeInfo {
    #[field(name = "mNodeOffset", member_offset = 0x8)]
    pub node_offset: u32,
    /// `mAABB`: `minpos` and `maxpos`, four `f32`s each, as the file holds them.
    #[field(name = "mAABB", kind = "MtAABB", member_offset = 0x10)]
    #[serde(with = "crate::float::array")]
    pub aabb: [f32; 8],
}

/// The quad tree over the nodes (`cAIQuadTree`): its depth, its cell count, its region and each
/// cell's objects.
#[derive(FieldTable)]
#[field_table(record = "cAIQuadTree")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuadTree {
    #[field(name = "mNest", member_offset = 0x88)]
    pub nest: u8,
    #[field(name = "mNumberOfNode", member_offset = 0x98)]
    #[br(temp)]
    #[bw(try_calc = count(nodes.len(), "the quad tree's mNumberOfNode"))]
    node_count: u32,
    /// The region the tree covers, before the load widens it: `minpos` and `maxpos`, four `f32`s
    /// each, as the file holds them.
    #[field(name = "region", kind = "MtAABB")]
    #[serde(with = "crate::float::array")]
    pub region: [f32; 8],
    /// `mpNode`: the cells.
    #[field(skip, elements)]
    #[br(count = node_count)]
    pub nodes: Vec<QuadNode>,
}

/// `cAITreeBase::Node`: a cell and the objects (nodes of the mesh) in it.
#[derive(FieldTable)]
#[field_table(record = "cAITreeBase::Node")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuadNode {
    /// `mpObjectList`, after its count `mNumberOfObject`.
    #[field(name = "mpObjectList", member_offset = 0x10, elements)]
    pub objects: List<QuadObject>,
}

/// `cAITreeBase::Node::ObjectList`: an object of a cell, as the index of its node and its
/// parameter.
#[derive(FieldTable)]
#[field_table(record = "cAITreeBase::Node::ObjectList")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuadObject {
    /// The node's index, which the load turns into `mpObj`.
    #[field(name = "mpObj", kind = "u32", member_offset = 0x8)]
    pub node: u32,
    #[field(name = "mParam", member_offset = 0x0)]
    pub param: u32,
}
