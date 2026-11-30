//! A zone's broad-phase grids: `cGridCollision` and its `cGridCollisionRegistInfo`s
//! (`recompilation/src/XFramework/cGridCollision.h`, DWARF's members).
//!
//! `cGridCollision::loadCore` (line 430) reads `mMagic` and `mVersion`, `mBoundingAABB` (an
//! `MtAABB`, 0x20 bytes), `mGridNumX` and `mGridNumZ` (`u16`), `mCellMode` (`u8`) and
//! `mFlgStaticMode` (`bool`, a byte); a static grid then holds `mGridNumX * mGridNumZ`
//! `StaticGridInfo`s (8 bytes: `mLeafNum`, `u16`, at 0, two bytes the record pads, `mLeafStart`,
//! `u32`, at 4), `mStaticGridRegistParamNum` and that many parameters, `u32` with cell mode 0
//! and `u16` with 1; another grid holds, cell by cell (`x` outer, `z` inner), a `u32` count and
//! that many parameters of the cell mode's width. `saveCore` (line 518) writes the same.
//! `cGridCollisionRegistInfo::load` (line 353) reads `mRegistAABBMinPos` (`MtFloat3`, 12
//! bytes), `mRegistParam` (`u32`) and `mRegistAABBMaxPos` (12 bytes).
//!
//! A cell mode other than 0 or 1 reads its parameters by no width; no file was seen with one,
//! so it is refused rather than given a width.

use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow, expect};
use serde::{Deserialize, Serialize};

/// `cGridCollision::MAGIC` (`cGridCollision.cpp:15`), `grco`.
pub const GRID_MAGIC: u32 = 0x6f63_7267;
/// `cGridCollision::VERSION` (`cGridCollision.cpp:16`).
pub const GRID_VERSION: u32 = 0x77c0_9c94;

/// A `cGridCollision`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Grid {
    /// `mBoundingAABB`: `MtAABB`'s minimum and maximum, each four floats.
    #[serde(with = "crate::float::array")]
    pub bounding_aabb: [f32; 8],
    pub grid_num_x: u16,
    pub grid_num_z: u16,
    /// `mCellMode`: 0 for `u32` parameters, 1 for `u16` ones.
    pub cell_mode: u8,
    pub cells: Cells,
}

/// A grid's cells, by `mFlgStaticMode`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cells {
    /// `mFlgStaticMode` set: one `StaticGridInfo` per cell and the parameters they range over
    /// (`mpStaticGridRegistParam`), each widened to a `u32`.
    Static {
        infos: Vec<StaticGridInfo>,
        params: Vec<u32>,
    },
    /// `mFlgStaticMode` clear: each cell's parameters, in the file's order.
    Dynamic(Vec<Vec<u32>>),
}

/// `cGridCollision::StaticGridInfo`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StaticGridInfo {
    pub leaf_num: u16,
    /// The two bytes the record pads after `mLeafNum`, as the file holds them.
    pub padding: u16,
    pub leaf_start: u32,
}

/// A `cGridCollisionRegistInfo`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RegistInfo {
    #[serde(with = "crate::float::array")]
    pub min: [f32; 3],
    pub param: u32,
    #[serde(with = "crate::float::array")]
    pub max: [f32; 3],
}

/// A grid and the register infos read after it, one per layout element the grid covers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Registered {
    pub grid: Grid,
    pub regist_infos: Vec<RegistInfo>,
}

/// `cMemoryHeader::cGridInfo`: what the memory header says of a grid
/// (`importGridInfo`: `mStaticGridRegistParamNum` and `mGridNumX * mGridNumZ`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct GridInfo {
    /// Where the file holds it, for a refusal; 0 for one the parts give.
    pub(super) at: usize,
    pub(super) register_num: u32,
    pub(super) cell_num: u32,
}

impl GridInfo {
    pub(super) const NONE: Self = Self {
        at: 0,
        register_num: 0,
        cell_num: 0,
    };

    pub(super) fn read(reader: &mut Reader<'_>) -> Result<Self, Error> {
        Ok(Self {
            at: reader.at(),
            register_num: reader.u32("mGridRegisterNum")?,
            cell_num: reader.u32("mGridCellNum")?,
        })
    }

    pub(super) fn write(self, writer: &mut Writer) {
        writer.u32(self.register_num);
        writer.u32(self.cell_num);
    }

    /// The info the file holds against what the parts give.
    pub(super) fn check(self, expected: Self) -> Result<(), Error> {
        expect(
            "mGridRegisterNum",
            self.at,
            self.register_num.into(),
            expected.register_num.into(),
        )?;
        expect(
            "mGridCellNum",
            self.at + 4,
            self.cell_num.into(),
            expected.cell_num.into(),
        )
    }
}

impl Grid {
    /// The memory header's info for this grid.
    pub(super) fn info(&self) -> Result<GridInfo, Error> {
        let register_num = match &self.cells {
            Cells::Static { params, .. } => Writer::len32(params.len(), "mGridRegisterNum")?,
            Cells::Dynamic(_) => 0,
        };
        Ok(GridInfo {
            at: 0,
            register_num,
            cell_num: u32::from(self.grid_num_x) * u32::from(self.grid_num_z),
        })
    }

    fn cell_count(&self) -> usize {
        usize::from(self.grid_num_x) * usize::from(self.grid_num_z)
    }

    pub(super) fn read(reader: &mut Reader<'_>) -> Result<Self, Error> {
        let at = reader.at();
        let magic = reader.u32("cGridCollision::mMagic")?;
        expect(
            "cGridCollision::mMagic",
            at,
            magic.into(),
            GRID_MAGIC.into(),
        )?;
        let version = reader.u32("cGridCollision::mVersion")?;
        expect(
            "cGridCollision::mVersion",
            at + 4,
            version.into(),
            GRID_VERSION.into(),
        )?;
        let bounding_aabb = reader.f32s("mBoundingAABB")?;
        let grid_num_x = reader.u16("mGridNumX")?;
        let grid_num_z = reader.u16("mGridNumZ")?;
        let cell_mode = reader.u8("mCellMode")?;
        let width = param_width(cell_mode)?;
        let is_static = reader.bool("mFlgStaticMode")?;
        let mut grid = Self {
            bounding_aabb,
            grid_num_x,
            grid_num_z,
            cell_mode,
            cells: Cells::Dynamic(Vec::new()),
        };
        let cells = grid.cell_count();
        grid.cells = if is_static {
            let mut infos = Vec::new();
            for _ in 0..cells {
                infos.push(StaticGridInfo {
                    leaf_num: reader.u16("mLeafNum")?,
                    padding: reader.u16("StaticGridInfo's padding")?,
                    leaf_start: reader.u32("mLeafStart")?,
                });
            }
            let count = reader.u32("mStaticGridRegistParamNum")?;
            let params = read_params(reader, count, width)?;
            Cells::Static { infos, params }
        } else {
            let mut lists = Vec::new();
            for _ in 0..cells {
                let count = reader.u32("a cell's RegistNum")?;
                lists.push(read_params(reader, count, width)?);
            }
            Cells::Dynamic(lists)
        };
        Ok(grid)
    }

    pub(super) fn write(&self, writer: &mut Writer) -> Result<(), Error> {
        let width = param_width(self.cell_mode)?;
        writer.u32(GRID_MAGIC);
        writer.u32(GRID_VERSION);
        writer.f32s(&self.bounding_aabb);
        writer.u16(self.grid_num_x);
        writer.u16(self.grid_num_z);
        writer.u8(self.cell_mode);
        let cells = self.cell_count();
        match &self.cells {
            Cells::Static { infos, params } => {
                writer.bool(true);
                if infos.len() != cells {
                    return Err(Error::Invalid {
                        what: "a grid's StaticGridInfos",
                        why: "there is not one per cell",
                    });
                }
                for info in infos {
                    writer.u16(info.leaf_num);
                    writer.u16(info.padding);
                    writer.u32(info.leaf_start);
                }
                writer.u32(Writer::len32(params.len(), "mStaticGridRegistParamNum")?);
                write_params(writer, params, width)?;
            }
            Cells::Dynamic(lists) => {
                writer.bool(false);
                if lists.len() != cells {
                    return Err(Error::Invalid {
                        what: "a grid's cells",
                        why: "there is not one list per cell",
                    });
                }
                for list in lists {
                    writer.u32(Writer::len32(list.len(), "a cell's RegistNum")?);
                    write_params(writer, list, width)?;
                }
            }
        }
        Ok(())
    }
}

impl RegistInfo {
    pub(super) fn read(reader: &mut Reader<'_>) -> Result<Self, Error> {
        Ok(Self {
            min: reader.f32s("mRegistAABBMinPos")?,
            param: reader.u32("mRegistParam")?,
            max: reader.f32s("mRegistAABBMaxPos")?,
        })
    }

    pub(super) fn write(&self, writer: &mut Writer) {
        writer.f32s(&self.min);
        writer.u32(self.param);
        writer.f32s(&self.max);
    }
}

impl Registered {
    /// The grid and `count` register infos.
    pub(super) fn read(reader: &mut Reader<'_>, count: usize) -> Result<Self, Error> {
        let grid = Grid::read(reader)?;
        let mut regist_infos = Vec::new();
        for _ in 0..count {
            regist_infos.push(RegistInfo::read(reader)?);
        }
        Ok(Self { grid, regist_infos })
    }

    /// Writes the grid and its register infos, which must be `count`.
    pub(super) fn write(&self, writer: &mut Writer, count: usize) -> Result<(), Error> {
        if self.regist_infos.len() != count {
            return Err(Error::Invalid {
                what: "a grid's register infos",
                why: "there is not one per layout element the grid covers",
            });
        }
        self.grid.write(writer)?;
        for info in &self.regist_infos {
            info.write(writer);
        }
        Ok(())
    }
}

/// A parameter's width for `mCellMode`: 4 bytes for 0, 2 for 1.
fn param_width(cell_mode: u8) -> Result<usize, Error> {
    match cell_mode {
        0 => Ok(4),
        1 => Ok(2),
        _ => Err(Error::Invalid {
            what: "mCellMode",
            why: "the load reads the parameters of a cell mode other than 0 or 1 by no width",
        }),
    }
}

fn read_params(reader: &mut Reader<'_>, count: u32, width: usize) -> Result<Vec<u32>, Error> {
    let mut params = Vec::new();
    for _ in 0..count {
        params.push(if width == 4 {
            reader.u32("a grid parameter")?
        } else {
            reader.u16("a grid parameter")?.into()
        });
    }
    Ok(params)
}

fn write_params(writer: &mut Writer, params: &[u32], width: usize) -> Result<(), Error> {
    for param in params {
        if width == 4 {
            writer.u32(*param);
        } else {
            writer.u16(u16::try_from(*param).map_err(|_| Error::Overflow {
                what: "a grid parameter of cell mode 1",
            })?);
        }
    }
    Ok(())
}

/// The field table of `cGridCollision`, `StaticGridInfo` and `cGridCollisionRegistInfo`.
pub(super) fn field_table() -> Vec<FieldRow> {
    let row = |record, name, kind, offset, width, member| FieldRow {
        record,
        name,
        kind,
        offset: Some(offset),
        width: Some(width),
        member_offset: Some(member),
    };
    vec![
        row("cGridCollision", "mMagic", "u32", 0, 4, 0x8),
        row("cGridCollision", "mVersion", "u32", 4, 4, 0xc),
        row("cGridCollision", "mBoundingAABB", "MtAABB", 8, 0x20, 0x20),
        row("cGridCollision", "mGridNumX", "u16", 0x28, 2, 0x78),
        row("cGridCollision", "mGridNumZ", "u16", 0x2a, 2, 0x7c),
        row("cGridCollision", "mCellMode", "u8", 0x2c, 1, 0x130),
        row("cGridCollision", "mFlgStaticMode", "bool", 0x2d, 1, 0x131),
        row("StaticGridInfo", "mLeafNum", "u16", 0, 2, 0),
        row("StaticGridInfo", "mLeafStart", "u32", 4, 4, 4),
        row(
            "cGridCollisionRegistInfo",
            "mRegistAABBMinPos",
            "MtFloat3",
            0,
            12,
            0,
        ),
        row(
            "cGridCollisionRegistInfo",
            "mRegistParam",
            "u32",
            12,
            4,
            0xc,
        ),
        row(
            "cGridCollisionRegistInfo",
            "mRegistAABBMaxPos",
            "MtFloat3",
            0x10,
            12,
            0x10,
        ),
    ]
}
