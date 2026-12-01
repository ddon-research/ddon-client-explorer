//! A zone's broad-phase grids: `cGridCollision` and its `cGridCollisionRegistInfo`s
//! (`cGridCollision.h`).
//!
//! `cGridCollision::loadCore` reads `mMagic` and `mVersion`, `mBoundingAABB` (an `MtAABB`, 0x20
//! bytes), `mGridNumX` and `mGridNumZ` (`u16`), `mCellMode` (`u8`) and `mFlgStaticMode`
//! (`bool`, a byte); a static grid then holds `mGridNumX * mGridNumZ` `StaticGridInfo`s (8
//! bytes: `mLeafNum`, `u16`, at 0, two bytes the record pads, `mLeafStart`, `u32`, at 4),
//! `mStaticGridRegistParamNum` and that many parameters, `u32` with cell mode 0 and `u16` with
//! 1; another grid holds, cell by cell (`x` outer, `z` inner), a `u32` count and that many
//! parameters of the cell mode's width. `saveCore` writes the same.
//! `cGridCollisionRegistInfo::load` reads `mRegistAABBMinPos` (`MtFloat3`, 12 bytes),
//! `mRegistParam` (`u32`) and `mRegistAABBMaxPos` (12 bytes).
//!
//! A cell mode other than 0 or 1 reads its parameters by no width, so it is refused rather than
//! given one ([`CELL_MODE`]).

use crate::Error;
use crate::core::{FieldTable, Magic, Version32, count, position, refused};
use crate::tbl2::types::Bool;
use binrw::{BinRead, BinResult, BinWrite, binrw};
use serde::{Deserialize, Serialize};

/// `cGridCollision::MAGIC`, `grco`.
pub const GRID_MAGIC: u32 = 0x6f63_7267;
/// `cGridCollision::VERSION`.
pub const GRID_VERSION: u32 = 0x77c0_9c94;

/// A cell mode whose parameters have no width.
pub const CELL_MODE: Error = Error::Invalid {
    what: "mCellMode",
    why: "the load reads the parameters of a cell mode other than 0 or 1 by no width",
};

const STATIC_INFOS: Error = Error::Invalid {
    what: "a grid's StaticGridInfos",
    why: "there is not one per cell",
};

const CELL_LISTS: Error = Error::Invalid {
    what: "a grid's cells",
    why: "there is not one list per cell",
};

/// A `cGridCollision`.
#[derive(FieldTable)]
#[field_table(record = "cGridCollision")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Grid {
    #[field(name = "mMagic", member_offset = 0x8)]
    #[br(temp)]
    #[bw(calc = Magic)]
    magic: Magic<GRID_MAGIC>,
    #[field(name = "mVersion", member_offset = 0xc)]
    #[br(temp)]
    #[bw(calc = Version32)]
    version: Version32<GRID_VERSION>,
    /// `mBoundingAABB`: `MtAABB`'s minimum and maximum, each four floats.
    #[field(name = "mBoundingAABB", kind = "MtAABB", member_offset = 0x20)]
    #[serde(with = "crate::float::array")]
    pub bounding_aabb: [f32; 8],
    #[field(name = "mGridNumX", member_offset = 0x78)]
    pub grid_num_x: u16,
    #[field(name = "mGridNumZ", member_offset = 0x7c)]
    pub grid_num_z: u16,
    /// `mCellMode`: 0 for `u32` parameters, 1 for `u16` ones.
    #[field(name = "mCellMode", member_offset = 0x130)]
    #[br(assert(cell_mode < 2, CELL_MODE))]
    #[bw(assert(*cell_mode < 2, CELL_MODE))]
    pub cell_mode: u8,
    #[field(name = "mFlgStaticMode", kind = "bool", member_offset = 0x131)]
    #[br(temp)]
    #[bw(calc = Bool(matches!(cells, Cells::Static { .. })))]
    is_static: Bool,
    #[field(skip, elements = "StaticGridInfo")]
    #[br(args(is_static.0, cell_count(grid_num_x, grid_num_z), cell_mode))]
    #[bw(args(cell_count(*grid_num_x, *grid_num_z), *cell_mode))]
    pub cells: Cells,
}

/// A grid's cells, by `mFlgStaticMode`.
#[binrw]
#[brw(little)]
#[br(import(is_static: bool, cells: usize, cell_mode: u8))]
#[bw(import(cells: usize, cell_mode: u8))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cells {
    /// `mFlgStaticMode` set: one `StaticGridInfo` per cell and the parameters they range over
    /// (`mpStaticGridRegistParam`), each widened to a `u32`.
    #[br(pre_assert(is_static))]
    Static {
        #[br(count = cells)]
        #[bw(assert(infos.len() == cells, STATIC_INFOS))]
        infos: Vec<StaticGridInfo>,
        #[br(parse_with = read_params, args(cell_mode))]
        #[bw(write_with = write_params, args(cell_mode, "mStaticGridRegistParamNum"))]
        params: Vec<u32>,
    },
    /// `mFlgStaticMode` clear: each cell's parameters, in the file's order.
    #[br(pre_assert(!is_static))]
    Dynamic(
        #[br(parse_with = read_cells, args(cells, cell_mode))]
        #[bw(write_with = write_cells, args(cells, cell_mode))]
        Vec<Vec<u32>>,
    ),
}

/// `cGridCollision::StaticGridInfo`.
#[derive(FieldTable)]
#[field_table(record = "StaticGridInfo")]
#[binrw]
#[brw(little)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StaticGridInfo {
    #[field(name = "mLeafNum", member_offset = 0)]
    pub leaf_num: u16,
    /// The two bytes the record pads after `mLeafNum`, as the file holds them.
    #[field(kind = "padding")]
    pub padding: u16,
    #[field(name = "mLeafStart", member_offset = 4)]
    pub leaf_start: u32,
}

/// A `cGridCollisionRegistInfo`.
#[derive(FieldTable)]
#[field_table(record = "cGridCollisionRegistInfo")]
#[binrw]
#[brw(little)]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RegistInfo {
    #[field(name = "mRegistAABBMinPos", kind = "MtFloat3", member_offset = 0)]
    #[serde(with = "crate::float::array")]
    pub min: [f32; 3],
    #[field(name = "mRegistParam", member_offset = 0xc)]
    pub param: u32,
    #[field(name = "mRegistAABBMaxPos", kind = "MtFloat3", member_offset = 0x10)]
    #[serde(with = "crate::float::array")]
    pub max: [f32; 3],
}

/// A grid and the register infos read after it, one per layout element the grid covers.
#[binrw]
#[brw(little)]
#[br(import(count: u32))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Registered {
    pub grid: Grid,
    #[br(count = count)]
    pub regist_infos: Vec<RegistInfo>,
}

/// `cMemoryHeader::cGridInfo`: what the memory header says of a grid (`importGridInfo`:
/// `mStaticGridRegistParamNum` and `mGridNumX * mGridNumZ`).
#[derive(FieldTable)]
#[field_table(record = "cGridInfo")]
#[binrw]
#[brw(little)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct GridInfo {
    #[field(name = "mGridRegisterNum", member_offset = 0)]
    pub(super) register_num: u32,
    #[field(name = "mGridCellNum", member_offset = 4)]
    pub(super) cell_num: u32,
}

impl Grid {
    /// The memory header's info for this grid.
    pub(super) fn info(&self) -> Result<GridInfo, Error> {
        let register_num = match &self.cells {
            Cells::Static { params, .. } => count(params.len(), "mGridRegisterNum")?,
            Cells::Dynamic(_) => 0,
        };
        Ok(GridInfo {
            register_num,
            cell_num: u32::from(self.grid_num_x) * u32::from(self.grid_num_z),
        })
    }
}

impl Registered {
    /// The grid's info, its register infos checked to be `count`, one per layout element it
    /// covers.
    pub(super) fn info(&self, count: usize) -> Result<GridInfo, Error> {
        if self.regist_infos.len() != count {
            return Err(Error::Invalid {
                what: "a grid's register infos",
                why: "there is not one per layout element the grid covers",
            });
        }
        self.grid.info()
    }
}

fn cell_count(x: u16, z: u16) -> usize {
    usize::from(x) * usize::from(z)
}

/// A `u32` count, then that many parameters of the cell mode's width, each widened to a `u32`.
#[binrw::parser(reader, endian)]
fn read_params(cell_mode: u8) -> BinResult<Vec<u32>> {
    let count = u32::read_options(reader, endian, ())?;
    let mut params = Vec::new();
    for _ in 0..count {
        params.push(if cell_mode == 0 {
            u32::read_options(reader, endian, ())?
        } else {
            u16::read_options(reader, endian, ())?.into()
        });
    }
    Ok(params)
}

/// The count and the parameters at the cell mode's width.
#[binrw::writer(writer, endian)]
fn write_params(params: &Vec<u32>, cell_mode: u8, what: &'static str) -> BinResult<()> {
    let pos = position(writer)?;
    count::<u32>(params.len(), what)
        .map_err(|error| refused(pos, error))?
        .write_options(writer, endian, ())?;
    for param in params {
        if cell_mode == 0 {
            param.write_options(writer, endian, ())?;
        } else {
            u16::try_from(*param)
                .map_err(|_| {
                    refused(
                        pos,
                        Error::Overflow {
                            what: "a grid parameter of cell mode 1",
                        },
                    )
                })?
                .write_options(writer, endian, ())?;
        }
    }
    Ok(())
}

/// Each of `cells` cells' parameters.
#[binrw::parser(reader, endian)]
fn read_cells(cells: usize, cell_mode: u8) -> BinResult<Vec<Vec<u32>>> {
    (0..cells)
        .map(|_| read_params(reader, endian, (cell_mode,)))
        .collect()
}

/// Each cell's parameters, one list per cell.
#[binrw::writer(writer, endian)]
fn write_cells(lists: &Vec<Vec<u32>>, cells: usize, cell_mode: u8) -> BinResult<()> {
    if lists.len() != cells {
        return Err(refused(position(writer)?, CELL_LISTS));
    }
    for list in lists {
        write_params(list, writer, endian, (cell_mode, "a cell's RegistNum"))?;
    }
    Ok(())
}
