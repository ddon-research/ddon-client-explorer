//! rNavigationMesh (`.nav`): a stage part's navigation mesh, the ground its AI walks on, as
//! polygon nodes over shared vertices, with each node's attributes and links to its neighbours.
//!
//! `rNavigationMesh::load` (`rNavigationMesh.h`) reads, through an `MtDataReader`, `mCoreHeader`:
//! `magic` (`NAV\0`), `version` (33), `type` and `attributeBuffer` (`u32` each), and at version 33
//! `loadNavigation`:
//!
//! 1. the name: a `u32` length and the characters to a NUL (`readString`);
//! 2. `mNumberOfVertex`, `mNumberOfNode`, `mNumberOfNodeInfo` (`u32` each), then a byte that is 1
//!    when each vertex carries its wall data, and the vertices ([`Vertices`]);
//! 3. the nodes ([`Node`]), whose attributes, polygon indices and links fill one buffer of
//!    `attributeBuffer` words;
//! 4. `rAIPathBase::load`, the hierarchy of areas ([`PathBase`]);
//! 5. `mNumberOfTotalLink`, `mNumberOfTotalAttribute`, `mNumberOfTotalIndex` (`u32` each), the
//!    node infos ([`NodeInfo`]) and the quad tree over the nodes ([`QuadTree`]).
//!
//! `rNavigationMesh::save` writes the same, with `attributeBuffer` and the three totals computed
//! from the nodes; the writer computes them and every count, and the reader refuses a file
//! whose values are not those the nodes give. Every value is read by its own width, the same
//! in both layouts, so the PS4 file is the PC file.

mod records;

pub use records::{
    Area, AreaEntry, GEOMETRIES, Geometry, LinkInfo, Node, NodeInfo, PathBase, QuadNode,
    QuadObject, QuadTree, Vertices, WALLS, Wall,
};

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, count, resource};
use crate::{Error, Text, wide};
use binrw::binrw;

/// `mCoreHeader.magic`, `NAV\0`.
pub const MAGIC: u32 = 0x0056_414e;
/// `mCoreHeader.version`, the version the season 2 build loads.
pub const VERSION: u32 = 33;
/// The words of `mpNodeBuffer` one link takes.
const LINK_WORDS: u64 = 6;

/// A navigation mesh file: `mCoreHeader.magic`, then the version that selects its layout.
#[resource(
    class = "rNavigationMesh",
    ext = "nav",
    magic = 0x0056_414e_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(
    record = "rNavigationMesh",
    magic = "mCoreHeader.magic",
    version = "mCoreHeader.version"
)]
pub enum NavigationMesh {
    /// Version 33, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 33u32)]
    V33(Mesh),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl NavigationMesh {
    /// The mesh, for a file of the version with a layout.
    pub const fn mesh(&self) -> Option<&Mesh> {
        match self {
            Self::V33(mesh) => Some(mesh),
            Self::Unknown { .. } => None,
        }
    }
}

/// Version 33's header after the version, and the mesh `loadNavigation` reads.
#[derive(FieldTable)]
#[field_table(record = "rNavigationMesh")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    /// `mCoreHeader.type`.
    #[field(name = "mCoreHeader.type", member_offset = 0x88)]
    pub kind: u32,
    /// `mCoreHeader.attributeBuffer`: the words of every node's attributes, polygon indices and
    /// links.
    #[field(name = "mCoreHeader.attributeBuffer", member_offset = 0x8c)]
    #[br(temp)]
    #[bw(try_calc = total(node_words(nodes), "mCoreHeader.attributeBuffer"))]
    attribute_buffer: u32,
    #[field(name = "NameLength")]
    #[br(temp)]
    #[bw(try_calc = count(name.as_bytes().len(), "the name's length"))]
    name_length: u32,
    /// `mName`.
    #[field(name = "mName", member_offset = 0x98)]
    #[br(assert(name_length_matches(&name, name_length), mismatch("the name's length", name_length.into(), wide(name.as_bytes().len()))))]
    pub name: Text,
    #[field(name = "mNumberOfVertex", member_offset = 0xb8)]
    #[br(temp)]
    #[bw(try_calc = count(vertices.positions.len(), "mNumberOfVertex"))]
    vertex_count: u32,
    #[field(name = "mNumberOfNode", member_offset = 0xc8)]
    #[br(temp)]
    #[bw(try_calc = count(nodes.len(), "mNumberOfNode"))]
    node_count: u32,
    #[field(name = "mNumberOfNodeInfo", member_offset = 0xd8)]
    #[br(temp)]
    #[bw(try_calc = count(node_infos.len(), "mNumberOfNodeInfo"))]
    node_info_count: u32,
    /// `mpPolygonVertex`, with `mpNearWall` and `mpWallDistance` where the file holds them.
    #[field(name = "mpPolygonVertex", member_offset = 0xa0)]
    #[br(args(vertex_count))]
    pub vertices: Vertices,
    /// `mpNode`.
    #[field(skip, elements)]
    #[br(
        count = node_count,
        assert(u64::from(attribute_buffer) == node_words(&nodes), mismatch("mCoreHeader.attributeBuffer", attribute_buffer.into(), node_words(&nodes)))
    )]
    pub nodes: Vec<Node>,
    /// `rAIPathBase`'s areas.
    #[field(record)]
    pub path_base: PathBase,
    #[field(name = "mNumberOfTotalLink", member_offset = 0xe0)]
    #[br(temp, assert(u64::from(total_link) == links(&nodes), mismatch("mNumberOfTotalLink", total_link.into(), links(&nodes))))]
    #[bw(try_calc = total(links(nodes), "mNumberOfTotalLink"))]
    total_link: u32,
    #[field(name = "mNumberOfTotalAttribute", member_offset = 0xdc)]
    #[br(temp, assert(u64::from(total_attribute) == attributes(&nodes), mismatch("mNumberOfTotalAttribute", total_attribute.into(), attributes(&nodes))))]
    #[bw(try_calc = total(attributes(nodes), "mNumberOfTotalAttribute"))]
    total_attribute: u32,
    #[field(name = "mNumberOfTotalIndex", member_offset = 0xe4)]
    #[br(temp, assert(u64::from(total_index) == indices(&nodes), mismatch("mNumberOfTotalIndex", total_index.into(), indices(&nodes))))]
    #[bw(try_calc = total(indices(nodes), "mNumberOfTotalIndex"))]
    total_index: u32,
    /// `mpNodeInfo`.
    #[field(skip, elements)]
    #[br(count = node_info_count)]
    pub node_infos: Vec<NodeInfo>,
    /// `mpQuadTree`.
    #[field(record)]
    pub quad_tree: QuadTree,
}

/// A node's polygon: its vertex indices with the node's attributes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Polygon<'a> {
    /// `mPolygonArea.mpVertexIndex`: indices into the vertices.
    pub indices: &'a [i32],
    /// `mpAttribute`.
    pub attributes: &'a [u32],
    /// `mpCAttribute`.
    pub c_attributes: &'a [u32],
}

/// What a data check found: an index naming nothing in the list it indexes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Warning {
    /// A polygon's vertex index past the vertices.
    Vertex { node: usize, index: i32 },
    /// A link whose `mLinkNodeIndex` names no node.
    Link {
        node: usize,
        link: usize,
        target: i32,
    },
    /// A quad tree cell's object whose node index names no node.
    Object {
        cell: usize,
        object: usize,
        target: u32,
    },
}

impl Mesh {
    /// The vertices' positions.
    pub fn vertices(&self) -> &[[f32; 3]] {
        &self.vertices.positions
    }

    /// Each node's polygon, in the nodes' order.
    pub fn polygons(&self) -> Vec<Polygon<'_>> {
        self.nodes
            .iter()
            .map(|node| Polygon {
                indices: &node.polygon.0,
                attributes: &node.attributes.0,
                c_attributes: &node.c_attributes,
            })
            .collect()
    }

    /// The data checks: each polygon's vertex indices inside the vertices, each link's node and
    /// each quad tree object's node inside the nodes. Empty for a clean file.
    pub fn warnings(&self) -> Vec<Warning> {
        let vertices = self.vertices.positions.len();
        let nodes = self.nodes.len();
        let inside = |index: i64, len: usize| usize::try_from(index).is_ok_and(|index| index < len);
        let mut warnings = Vec::new();
        for (at, node) in self.nodes.iter().enumerate() {
            warnings.extend(
                node.polygon
                    .0
                    .iter()
                    .filter(|&&index| !inside(index.into(), vertices))
                    .map(|&index| Warning::Vertex { node: at, index }),
            );
            warnings.extend(
                node.links
                    .0
                    .iter()
                    .enumerate()
                    .filter(|(_, link)| !inside(link.link_node_index.into(), nodes))
                    .map(|(link, info)| Warning::Link {
                        node: at,
                        link,
                        target: info.link_node_index,
                    }),
            );
        }
        for (cell, quad) in self.quad_tree.nodes.iter().enumerate() {
            warnings.extend(
                quad.objects
                    .0
                    .iter()
                    .enumerate()
                    .filter(|(_, object)| !inside(object.node.into(), nodes))
                    .map(|(object, found)| Warning::Object {
                        cell,
                        object,
                        target: found.node,
                    }),
            );
        }
        warnings
    }
}

/// Whether the name's length word is the name's length.
fn name_length_matches(name: &Text, length: u32) -> bool {
    wide(name.as_bytes().len()) == u64::from(length)
}

/// The sum over the nodes of `of`.
fn sum(nodes: &[Node], of: impl Fn(&Node) -> usize) -> u64 {
    nodes.iter().map(|node| wide(of(node))).sum()
}

/// `mNumberOfTotalLink`: every node's links.
fn links(nodes: &[Node]) -> u64 {
    sum(nodes, |node| node.links.0.len())
}

/// `mNumberOfTotalAttribute`: every node's attributes.
fn attributes(nodes: &[Node]) -> u64 {
    sum(nodes, |node| node.attributes.0.len())
}

/// `mNumberOfTotalIndex`: every node's polygon indices.
fn indices(nodes: &[Node]) -> u64 {
    sum(nodes, |node| node.polygon.0.len())
}

/// `attributeBuffer`: the words every node's attributes, second attributes, polygon indices and
/// links take in `mpNodeBuffer`.
fn node_words(nodes: &[Node]) -> u64 {
    attributes(nodes)
        + sum(nodes, |node| node.c_attributes.len())
        + indices(nodes)
        + LINK_WORDS * links(nodes)
}

/// A total as the `u32` the file holds.
fn total(value: u64, what: &'static str) -> Result<u32, Error> {
    u32::try_from(value).map_err(|_| Error::Overflow { what })
}

/// The refusal of a value the rest of the file does not give.
fn mismatch(field: &'static str, found: u64, computed: u64) -> Error {
    Error::Field {
        record: "rNavigationMesh".to_owned(),
        field,
        why: format!("is {found}, not the computed {computed}"),
    }
}
