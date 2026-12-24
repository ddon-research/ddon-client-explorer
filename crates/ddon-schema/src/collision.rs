//! rCollision (`.sbc`): a stage's or an object's collision mesh, its parts and their bounding
//! volume trees.
//!
//! `rCollision::loadCore` (its types in `rCollision.h` and `cBVHCollision.h`) reads, through an
//! `MtDataReader`:
//!
//! 1. `Header`, 0x50 bytes: `Id` (`SBC` and a byte the load does not check), `Version`
//!    (2011120600, which the load compares), the two space-division types, the counts, three
//!    padding words and `TotalAABB`;
//! 2. `BroadPhaseInsideBufferSize` (`u32`), which sizes the load's one buffer: the bytes of all
//!    the trees' nodes, which the writer computes;
//! 3. `PartsInfoNum` `PartsInfo`s, read whole: `bv`, three pointers the load clears, the leaf,
//!    triangle and vertex ranges and `Id`; 0x60 bytes on the PS4 (pointers of 8 bytes at 0x20)
//!    and 0x50 on the PC (of 4 bytes);
//! 4. with `SpaceDivisionTypeTriangle` 0 or 1 one tree per part, then with
//!    `SpaceDivisionTypeParts` 0 or 1 the whole's tree (`cBVHCollision::loadCore`: its 0x40-byte
//!    `Header`, magic `BVHC` and version 0x77b17b24, then `NodeNum` `NodeQuad`s of 0x70 bytes
//!    for type 1, `NodeBinaryOptimize`s of 0x50 bytes for type 2, none otherwise); type 2,
//!    `cGridCollision`, has no layout here and is refused;
//! 5. `TotalTriangleNum` `Triangle`s (0x20 bytes), `TotalVertexNum` `Vertex`es (0x10),
//!    `MaterialInfoNum` `MaterialInfo`s (0x20) and `TotalLeafNum` `Leaf`s (0xa), read whole; the
//!    file ends there.
//!
//! The counts that size the lists and the buffer size are computed on write; the trees' boxes
//! and leaf counts, `TotalAABB` and each part's ranges are kept while valid and enclosing the
//! geometry, or recomputed when geometry is modified or bounds or trees are absent or stale.

mod bvh;
mod mesh;
mod records;

pub use mesh::{NO_LAYOUT, PartMesh, PartTriangle};
pub use records::{
    Bvh, Leaf, MaterialInfo, NodeBinaryOptimize, NodeCommon, NodeQuad, Nodes, Part, Triangle,
    Vertex,
};

use crate::core::model;
use crate::core::{
    FieldTable, FieldType, KNOWN_VERSION, Parsed, Ps4Route, ReadContext, Resource, Rest,
    VersionStatus, Zeros, count, derived, emit_binrw, parse_binrw, position, refused, starts,
};
use crate::{Error, SEASON1_TO_2, VersionInfo};
use binrw::{BinResult, BinWrite, binrw};

/// `Version`, the version the season 2 build loads.
pub const VERSION: u32 = 2_011_120_600;
/// The space-division type of `cGridCollision`.
const GRID: u32 = 2;
/// Where the header ends and `BroadPhaseInsideBufferSize` lies.
const BUFFER_SIZE_AT: usize = 0x50;

/// The refusal of a grid, whose layout is not cited here.
pub const GRID_REFUSED: Error = Error::Invalid {
    what: "a space-division type",
    why: "a grid (`cGridCollision`) has no layout here",
};

/// The refusal of trees that are not one per part and one for the whole.
pub const TREES: Error = Error::Invalid {
    what: "the trees",
    why: "there is not one per part and one for the whole",
};

/// A collision file: `Id`, then the version that selects its layout.
#[derive(FieldTable)]
#[field_table(record = "Header")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Collision {
    #[field(name = "Id", member_offset = 0)]
    pub id: Id,
    #[field(record)]
    #[brw(args_raw = ctx)]
    pub version: CollisionVersion,
}

/// `Id`: `SBC`, then a byte the load does not check, kept.
#[binrw]
#[brw(little, magic = b"SBC")]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[serde(transparent)]
pub struct Id(pub u8);

impl FieldType for Id {
    fn kind(_: ReadContext) -> &'static str {
        "u8[4]"
    }

    fn width(_: ReadContext) -> Option<usize> {
        Some(4)
    }
}

/// The versions after `Id`.
#[derive(FieldTable)]
#[field_table(record = "Header", version = "Version")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum CollisionVersion {
    /// `Version`, the version the season 2 build loads. A file of it whose trees' header has
    /// another magic or version is refused, since its layout is not cited here.
    #[brw(magic = 2_011_120_600u32)]
    V2011120600(#[brw(args_raw = ctx)] Mesh),
    /// A version with no layout here, kept as bytes.
    Unknown {
        #[br(assert(version != VERSION, KNOWN_VERSION))]
        version: u32,
        bytes: Rest,
    },
}

/// Version 2011120600's header after `Version`, and the mesh.
#[derive(FieldTable)]
#[field_table(record = "Header")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    #[field(name = "SpaceDivisionTypeParts", member_offset = 8)]
    #[br(assert(space_division_type_parts != GRID, GRID_REFUSED))]
    #[bw(assert(*space_division_type_parts != GRID, GRID_REFUSED))]
    pub space_division_type_parts: u32,
    #[field(name = "SpaceDivisionTypeTriangle", member_offset = 0xc)]
    #[br(assert(space_division_type_triangle != GRID, GRID_REFUSED))]
    #[bw(assert(*space_division_type_triangle != GRID, GRID_REFUSED))]
    pub space_division_type_triangle: u32,
    #[field(name = "PartsInfoNum", member_offset = 0x10)]
    #[br(temp)]
    #[bw(try_calc = count(parts.len(), "PartsInfoNum"))]
    parts_num: u16,
    #[field(name = "MaterialInfoNum", member_offset = 0x12)]
    #[br(temp)]
    #[bw(try_calc = count(materials.len(), "MaterialInfoNum"))]
    material_num: u16,
    #[field(name = "TotalLeafNum", member_offset = 0x14)]
    #[br(temp)]
    #[bw(try_calc = count(leaves.len(), "TotalLeafNum"))]
    leaf_num: u32,
    #[field(name = "TotalTriangleNum", member_offset = 0x18)]
    #[br(temp)]
    #[bw(try_calc = count(triangles.len(), "TotalTriangleNum"))]
    triangle_num: u32,
    #[field(name = "TotalVertexNum", member_offset = 0x1c)]
    #[br(temp)]
    #[bw(try_calc = count(vertices.len(), "TotalVertexNum"))]
    vertex_num: u32,
    /// `TotalModifyNum`.
    #[field(name = "TotalModifyNum", member_offset = 0x20)]
    pub total_modify_num: u32,
    #[field(name = "_padding", kind = "u32[3]", member_offset = 0x24)]
    #[br(temp)]
    #[bw(calc = Zeros)]
    padding: Zeros<12>,
    /// `TotalAABB`: `MtAABB`'s minimum and maximum, each four floats; the file's value kept.
    #[field(name = "TotalAABB", kind = "MtAABB", member_offset = 0x30)]
    #[serde(with = "crate::float::array")]
    pub total_aabb: [f32; 8],
    /// `BroadPhaseInsideBufferSize`: the bytes of every tree's nodes.
    #[field(skip)]
    #[br(temp)]
    #[bw(try_calc = count(node_bytes(trees), "BroadPhaseInsideBufferSize"))]
    buffer_size: u32,
    /// The parts, each holding consecutive ranges of the leaves, the triangles and the
    /// vertices: a part's ranges start where the part before it ends.
    #[field(skip, elements)]
    #[br(count = parts_num, args { inner: ctx })]
    #[bw(write_with = write_parts, args(ctx, Lists { leaves: leaves.len(), triangles: triangles.len(), vertices: vertices.len() }))]
    pub parts: Vec<Part>,
    /// Each part's tree, then the whole's.
    #[field(skip, elements = "NodeBinaryOptimize, NodeQuad")]
    #[br(
        count = usize::from(parts_num) + 1,
        assert(usize::try_from(buffer_size).ok() == Some(node_bytes(&trees)), buffer_mismatch(buffer_size, &trees))
    )]
    #[bw(assert(trees.len() == parts.len() + 1, TREES))]
    pub trees: Vec<Bvh>,
    #[field(skip, elements)]
    #[br(count = triangle_num)]
    pub triangles: Vec<Triangle>,
    #[field(skip, elements)]
    #[br(count = vertex_num)]
    pub vertices: Vec<Vertex>,
    #[field(skip, elements)]
    #[br(count = material_num)]
    pub materials: Vec<MaterialInfo>,
    #[field(skip, elements)]
    #[br(count = leaf_num)]
    pub leaves: Vec<Leaf>,
}

/// The bytes of every tree's nodes: `BroadPhaseInsideBufferSize`.
fn node_bytes(trees: &[Bvh]) -> usize {
    trees.iter().map(|tree| tree.nodes.bytes()).sum()
}

/// The refusal of a buffer size other than the bytes of the trees' nodes.
fn buffer_mismatch(found: u32, trees: &[Bvh]) -> Error {
    Error::Unexpected {
        what: "BroadPhaseInsideBufferSize",
        at: BUFFER_SIZE_AT,
        found: found.into(),
        expected: crate::wide(node_bytes(trees)),
    }
}

impl Collision {
    /// Recomputes `TotalAABB`, each part's `bv`, and every BVH tree's bounds from the current
    /// geometry; rebuilds leaves and quad trees if topology is absent or stale. Refused for a
    /// version with no layout here.
    pub fn recompute_bounds(&mut self) -> Result<(), Error> {
        match &mut self.version {
            CollisionVersion::V2011120600(mesh) => mesh.recompute_bounds(),
            CollisionVersion::Unknown { .. } => Err(NO_LAYOUT),
        }
    }

    /// Rebuilds every part's leaves, leaf counts, quad BVH trees, part bounds, whole-mesh quad
    /// BVH, and `TotalAABB` from the current parts, triangles, and vertices. Refused for a version
    /// with no layout here.
    pub fn rebuild_bvh(&mut self) -> Result<(), Error> {
        match &mut self.version {
            CollisionVersion::V2011120600(mesh) => mesh.rebuild_bvh(),
            CollisionVersion::Unknown { .. } => Err(NO_LAYOUT),
        }
    }
}

impl Mesh {
    /// Recomputes `TotalAABB`, each part's `bv`, and every BVH tree's bounds from the current
    /// geometry; rebuilds leaves and quad trees if topology is absent or stale.
    pub fn recompute_bounds(&mut self) -> Result<(), Error> {
        bvh::recompute_bounds(self)
    }

    /// Rebuilds every part's leaves, leaf counts, quad BVH trees, part bounds, whole-mesh quad
    /// BVH, and `TotalAABB` from the current parts, triangles, and vertices.
    pub fn rebuild_bvh(&mut self) -> Result<(), Error> {
        bvh::rebuild_bvh(self)
    }
}

impl Resource for Collision {
    const CLASS: &'static str = "rCollision";
    const EXTENSION: &'static str = "sbc";
    const PS4: Ps4Route = Ps4Route::Direct;
    const VERSIONS: &'static [VersionInfo] = &[VersionInfo {
        word: VERSION,
        builds: SEASON1_TO_2,
        source: module_path!(),
    }];

    fn parse(bytes: &[u8], ctx: &ReadContext) -> Result<Parsed<Self>, Error> {
        parse_binrw(bytes, *ctx, Self::CLASS)
    }

    fn emit(&self, ctx: &ReadContext) -> Result<Vec<u8>, Error> {
        match &self.version {
            CollisionVersion::V2011120600(mesh) => match bvh::classify(mesh) {
                bvh::BvhState::KeepAsIs | bvh::BvhState::Valid => emit_binrw(self, *ctx),
                bvh::BvhState::StaleBounds => {
                    let mut updated = mesh.clone();
                    updated.recompute_bounds()?;
                    emit_binrw(
                        &Self {
                            id: self.id,
                            version: CollisionVersion::V2011120600(updated),
                        },
                        *ctx,
                    )
                }
                bvh::BvhState::StaleTopology => {
                    let mut updated = mesh.clone();
                    updated.rebuild_bvh()?;
                    emit_binrw(
                        &Self {
                            id: self.id,
                            version: CollisionVersion::V2011120600(updated),
                        },
                        *ctx,
                    )
                }
            },
            CollisionVersion::Unknown { .. } => emit_binrw(self, *ctx),
        }
    }

    fn version_status(&self, ctx: &ReadContext) -> VersionStatus {
        match self.version {
            CollisionVersion::V2011120600(_) => VersionStatus::of_cited(SEASON1_TO_2, ctx),
            CollisionVersion::Unknown { version, .. } => VersionStatus::Uncited(version),
        }
    }
}

/// The lengths of the lists the parts hold ranges of.
#[derive(Clone, Copy)]
struct Lists {
    leaves: usize,
    triangles: usize,
    vertices: usize,
}

/// The parts, each one's range starts computed from the counts before it, or checked.
#[binrw::writer(writer, endian)]
#[expect(
    clippy::ptr_arg,
    reason = "binrw's writer takes the field by reference"
)]
fn write_parts(parts: &Vec<Part>, ctx: ReadContext, lists: Lists) -> BinResult<()> {
    let pos = position(writer)?;
    let starts_of = |count: fn(&Part) -> u16, len: usize, list: &'static str| {
        starts(parts.iter().map(|part| count(part).into()), len, list)
            .map_err(|error| refused(pos, error))
    };
    let leaves = starts_of(|part| part.leaf_num, lists.leaves, "the parts' leaf")?;
    let triangles = starts_of(
        |part| part.triangle_num,
        lists.triangles,
        "the parts' triangle",
    )?;
    let vertices = starts_of(|part| part.vertex_num, lists.vertices, "the parts' vertex")?;
    for (at, part) in parts.iter().enumerate() {
        let check = |field: &'static str, given: Option<u32>, start: u64| {
            derived(
                || format!("part {at}"),
                field,
                given,
                u32::try_from(start).unwrap_or(u32::MAX),
            )
            .map(Some)
            .map_err(|error| refused(pos, error))
        };
        Part {
            leaf_index: check("LeafIndex", part.leaf_index, leaves[at])?,
            triangle_index: check("TriangleIndex", part.triangle_index, triangles[at])?,
            vertex_index: check("VertexIndex", part.vertex_index, vertices[at])?,
            ..*part
        }
        .write_options(writer, endian, ctx)?;
    }
    Ok(())
}
