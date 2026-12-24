//! rPlantTree (`.plt`): a stage's trees, each an object's id and the points it stands at.
//!
//! `rPlantTree::save` (`rPlantTree.cpp`, its types in `rPlantTree.h`) writes the magic `plt\0`,
//! `DATA_VERSION`, the tree count and `nSizeBinary` (`u32` each), then each `Tree`: `mOmId`,
//! its point count, and each `Tree::Point`'s `mPosition`, `mAngle` and `mScale`, three floats
//! each. `rPlantTree::load` refuses another magic or version, allocates `nSizeBinary` bytes and
//! constructs the trees and their points in them.
//!
//! `nSizeBinary` is that block's size: the `Tree`s, rounded up to 16, then each tree's
//! `Point`s, rounded up to 16 again. A `Tree` is 16 bytes in the 32-bit client (its virtual
//! table's pointer, `mOmId`, `mpPointList` and `mPointListNum`) and a `Point` 64 (the pointer
//! and three `MtVector3`, aligned to 16). The writer computes both counts and the size, and
//! the reader refuses another size. The PS4 build's `Tree` is 32 bytes, so its `nSizeBinary`
//! is another number and the PS4 layout is refused by name.

use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, count, placed_refusal, placed_size, resource};
use crate::tbl2::types::{Array, F32, List};
use binrw::binrw;

/// What a PS4 file is refused for.
pub const PS4_WHAT: &str = "rPlantTree's PS4 layout";
/// Why a PS4 file is refused.
pub const PS4_WHY: &str = "nSizeBinary counts the trees as the 64-bit build holds them";

/// The refusal of a PS4 file.
pub const PS4_REFUSED: Error = Error::Invalid {
    what: PS4_WHAT,
    why: PS4_WHY,
};

/// `sizeof(Tree)` and `sizeof(Tree::Point)` in the 32-bit client.
const TREE_SIZE: usize = 16;
const POINT_SIZE: usize = 64;

/// A plant tree file: the magic, then the version that selects its layout.
#[resource(
    class = "rPlantTree",
    ext = "plt",
    magic = 0x0074_6c70_u32,
    ps4 = Ps4Route::Refused { what: PS4_WHAT, why: PS4_WHY },
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rPlantTree")]
pub enum PlantTree {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 2u32)]
    V2(Trees),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 2's members: the tree count, the block's size, then the trees.
#[derive(FieldTable)]
#[field_table(record = "rPlantTree")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trees {
    #[field(name = "mArrayNum", member_offset = 0x78)]
    #[br(temp)]
    #[bw(try_calc = count(trees.len(), "mArrayNum"))]
    array_num: u32,
    #[field(name = "nSizeBinary")]
    #[br(temp)]
    #[bw(try_calc = binary_size(trees))]
    size_binary: u32,
    /// `mpArray`: the trees, in the file's order.
    #[field(
        name = "mpArray",
        kind = "Tree[mArrayNum]",
        member_offset = 0x70,
        elements
    )]
    #[br(
        count = array_num,
        assert(
            binary_size(&trees) == Ok(size_binary),
            placed_refusal("nSizeBinary", 12, size_binary, binary_size(&trees))
        )
    )]
    pub trees: Vec<Tree>,
}

/// `nSizeBinary`: the block `load` constructs `trees` and their points in.
fn binary_size(trees: &[Tree]) -> Result<u32, Error> {
    let points = trees.iter().map(|tree| tree.points.0.len());
    placed_size(TREE_SIZE, POINT_SIZE, points, "nSizeBinary")
}

/// `rPlantTree::Tree` as a file holds it.
#[derive(FieldTable)]
#[field_table(record = "rPlantTree::Tree")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tree {
    /// `mOmId`: the object the tree is.
    #[field(name = "mOmId", member_offset = 0x8)]
    pub om_id: u32,
    /// `mpPointList`: where the tree stands, `mPointListNum` points.
    #[field(name = "mpPointList", member_offset = 0x10, elements)]
    pub points: List<Point>,
}

/// `rPlantTree::Tree::Point` as a file holds it.
#[derive(FieldTable)]
#[field_table(record = "rPlantTree::Tree::Point")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    #[field(name = "mPosition", kind = "vector3", member_offset = 0x10)]
    pub position: Array<F32, 3>,
    #[field(name = "mAngle", kind = "vector3", member_offset = 0x20)]
    pub angle: Array<F32, 3>,
    #[field(name = "mScale", kind = "vector3", member_offset = 0x30)]
    pub scale: Array<F32, 3>,
}
