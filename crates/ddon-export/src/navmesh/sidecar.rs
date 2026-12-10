//! The `.ddon-navmesh.json` sidecar and glTF `extras` structures for `rNavigationMesh` (`.nav`)
//! export and import.

use ddon_client::Layout;
use ddon_client::navigation::Mesh;
use serde::{Deserialize, Serialize};

/// The sidecar's `format` identifier.
pub const FORMAT: &str = "ddon-navmesh-gltf";

/// What a glTF document of a navigation mesh has no place for: the header, wall flags, node
/// attributes and links, `rAIPathBase` areas, node infos, and quad tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sidecar {
    /// [`FORMAT`].
    pub format: String,
    /// The layout the navigation mesh was read in and is written back in.
    pub layout: Layout,
    /// The input path or archive path the navigation mesh came from.
    pub source_path: String,
    /// Lowercase hex SHA-256 of the source `.nav` bytes.
    pub sha256: String,
    /// The full `rNavigationMesh` version 33 payload as read.
    pub mesh: Mesh,
}

/// The root node's `extras` in an exported navigation mesh glTF document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RootExtras {
    /// `mName` from the navigation mesh header.
    pub name: String,
    /// `mCoreHeader.type`.
    pub kind: u32,
    /// Number of vertices in `mpPolygonVertex`.
    pub vertices: usize,
    /// Number of polygon nodes in `mpNode`.
    pub nodes: usize,
    /// Total triangulated triangle count across all polygon nodes.
    pub triangles: usize,
    /// Number of hierarchy areas in `rAIPathBase`.
    pub areas: usize,
    /// Total off-mesh/neighbour links across all nodes.
    pub links: usize,
    /// Whether each vertex carries wall proximity data (`mpNearWall`, `mpWallDistance`).
    pub walled: bool,
}

/// One polygon node's slice within a glTF primitive's triangle index stream.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolygonRef {
    /// Index of the node in `Mesh::nodes`.
    pub node: usize,
    /// Number of triangles emitted by fan triangulation of this polygon.
    pub triangles: usize,
}

/// A primitive's `extras`, recording its `mConnect` flag and the polygon nodes in draw order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrimitiveExtras {
    /// Whether this primitive's nodes have `mConnect` set (walkable vs disconnected).
    pub connect: bool,
    /// Polygon nodes emitted into this primitive, in order.
    #[serde(default)]
    pub polygons: Vec<PolygonRef>,
}

/// An area node's `extras`, mirroring `rAIPathBase::HierarchyArea` metadata in the scene tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AreaExtras {
    /// `mID`.
    pub id: u16,
    /// `mName`.
    pub name: String,
    /// `mAttribute`.
    pub attribute: u32,
    /// `mFirstIndex`.
    pub first_index: u16,
    /// `mLastIndex`.
    pub last_index: u16,
    /// `mParentID`.
    pub parent_id: i16,
    /// `mpChild`.
    pub children: Vec<u8>,
    /// `mpLink`.
    pub links: Vec<u8>,
    /// Number of area bounding shapes (`mpGeometryList`).
    pub geometries: usize,
}
