//! `rNavigationMesh` (`.nav`) export to glTF 2.0 / GLB with a `.ddon-navmesh.json` sidecar
//! and import back into `.nav`, preserving header metadata, wall data, polygon attributes,
//! off-mesh/neighbour links, `rAIPathBase` areas, node infos, and the quad tree.

mod export;
mod import;
mod sidecar;

pub use crate::model::Container;
pub use sidecar::{AreaExtras, FORMAT, PolygonRef, PrimitiveExtras, RootExtras, Sidecar};

use ddon_client::Layout;

/// What a navigation mesh export reads and how it writes.
pub struct ExportSource<'a> {
    /// Raw `.nav` file bytes.
    pub bytes: &'a [u8],
    /// Client layout (`Pc` or `Ps4`).
    pub layout: Layout,
    /// Input file stem naming the glTF root node and mesh.
    pub stem: &'a str,
    /// Original path or archive path recorded in the sidecar.
    pub source_path: &'a str,
    /// Output container format (`.gltf` + `.bin`, or `.glb`).
    pub container: Container,
    /// Output stem naming the `.bin` buffer URI when exporting `.gltf`.
    pub name: &'a str,
}

/// Summary counts of an exported or imported navigation mesh.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    /// Internal `mName` string.
    pub name: String,
    /// `mCoreHeader.type`.
    pub kind: u32,
    /// Number of vertices (`mNumberOfVertex`).
    pub vertices: usize,
    /// Number of polygon nodes (`mNumberOfNode`).
    pub nodes: usize,
    /// Number of triangulated triangles across polygon nodes.
    pub triangles: usize,
    /// Number of hierarchy areas (`rAIPathBase`).
    pub areas: usize,
    /// Number of neighbour/off-mesh links (`mNumberOfTotalLink`).
    pub links: usize,
    /// Whether per-vertex wall proximity records are present.
    pub walled: bool,
}

/// The output of exporting a navigation mesh to glTF/GLB.
#[derive(Debug)]
pub struct Exported {
    /// glTF JSON or GLB container bytes.
    pub document: Vec<u8>,
    /// External `.bin` buffer bytes when exporting `.gltf` with geometry.
    pub buffer: Option<Vec<u8>>,
    /// Sidecar preserving header, wall, link, area, and spatial metadata.
    pub sidecar: Sidecar,
    /// Summary counts of the exported navigation mesh.
    pub summary: Summary,
}

/// What a navigation mesh import reads: the glTF/GLB document, external buffer loader, and
/// either a sidecar or a base `.nav` template (or both).
pub struct ImportSource<'a> {
    /// Bytes of the `.gltf` or `.glb` document.
    pub document: &'a [u8],
    /// Loader for external buffer URIs referenced by a `.gltf` document.
    pub buffer: &'a dyn Fn(&str) -> Result<Vec<u8>, crate::gltf_builder::BufferError>,
    /// Optional `.ddon-navmesh.json` sidecar template.
    pub sidecar: Option<&'a Sidecar>,
    /// Optional base `.nav` bytes used as template when `--like` is supplied.
    pub base_nav: Option<&'a [u8]>,
    /// Client layout used to read `base_nav` and write the output `.nav`.
    pub layout: Layout,
}

/// The result of importing a glTF/GLB document back into `.nav`.
#[derive(Debug, PartialEq, Eq)]
pub struct Imported {
    /// Compiled `rNavigationMesh` (`.nav`) bytes.
    pub bytes: Vec<u8>,
    /// Summary counts of the imported navigation mesh.
    pub summary: Summary,
    /// True when the compiled bytes match the template byte-for-byte.
    pub identical: bool,
    /// Notes describing what was updated or rebuilt.
    pub notes: Vec<String>,
}

/// Why a navigation mesh export or import failed.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct NavmeshError(pub String);

/// Exports an `rNavigationMesh` (`.nav`) file to glTF 2.0 or GLB and its [`Sidecar`].
pub fn export(source: &ExportSource<'_>) -> Result<Exported, NavmeshError> {
    export::export(source)
}

/// Imports a glTF 2.0 or GLB document back into an `rNavigationMesh` (`.nav`) file.
pub fn import(source: &ImportSource<'_>) -> Result<Imported, NavmeshError> {
    import::import(source)
}
