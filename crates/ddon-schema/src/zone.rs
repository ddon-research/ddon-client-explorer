//! rZone (`.zon`): a stage's zones, their shapes, groups and contents, 3,141 loose files on the
//! PC client.
//!
//! `rZone::load` (`recompilation/src/XFramework/rZone.cpp:38`) reads, through an
//! `MtDataReader`: `DATA_MAGIC` (`zon\0`) and `DATA_VERSION` (2016020100), `mBroadPhaseMode`,
//! the category's name (a `u32` length and that many bytes, into a 512-byte buffer it ends
//! with a NUL), `mCategoryDtiID` and `mCategoryAttribute`; then
//!
//! 1. `cMemoryHeader::load` (line 461, its parts inline in `rZone.h:417-510`): the layout
//!    count and each layout's `mShapeType`, the group count and each group's
//!    `mRegisterLayoutNum` and `mGlobalShapeNum` (and, with broad-phase mode 1, its grid's
//!    `cGridInfo`: `mGridRegisterNum`, `mGridCellNum`), `mContentsListNum`,
//!    `mGlobalLayoutIndexArrayNum`, `mUniqueIDTableNum` and, with mode 2, the whole grid's
//!    `cGridInfo`;
//! 2. the contents pool, an XFS graph (`nZone::cContentsPool::load`, `nZone.cpp:3058`), read
//!    by [`Xfs`];
//! 3. each layout element ([`LayoutElement`]);
//! 4. each group (`cGroupManager::loadBinary`, line 324): `mIndex`, `mGroupID`, its layout
//!    and global layout indices (`u32`s, the header's counts) and, with mode 1 and a grid of
//!    cells (`loadBeforeAllocateAlign16`, line 315), its grid and a register info per layout;
//! 5. with mode 2, the whole grid and a register info per layout element ([`Grid`],
//!    [`RegistInfo`]);
//! 6. the global layout indices and the unique id table (`u32`s).
//!
//! `rZone::save` (line 103) writes the same, its memory header from the parts
//! (`importMemoryInfo`, line 437; `rZone.h:584-605`), so the model keeps the parts and the
//! writer computes the header; the reader refuses a header the parts do not give back. The one
//! count kept is `mContentsListNum`, which sizes the pool's slots and is not a field of the
//! graph.
//!
//! The whole grid follows `save`, not the PS4 `load`: `divideMemory` always allocates one
//! with mode 2 and `load` reads it, but `save` writes none where the zone has none, and 399 of
//! the PC client's 1,239 mode-2 zones hold none, their header's info zero (measured
//! 2026-11-30: each then ends with its index tables). So the whole grid, like a group's, is
//! read where the header's info gives it cells.
//!
//! The PC layout only: the PS4's contents pool is XFS in its own layout, and no PS4 zone file
//! was compared, so the PS4 one is refused.

mod element;
mod grid;
#[cfg(test)]
mod tests;

pub use element::{ExtendedDecay, LayoutElement, Shape, ShapeKind};
pub use grid::{Cells, GRID_MAGIC, GRID_VERSION, Grid, RegistInfo, Registered, StaticGridInfo};

use crate::stream::{Reader, Writer};
use crate::xfs::Xfs;
use crate::{Error, FieldRow, Layout, Text, expect};
use grid::GridInfo;
use serde::{Deserialize, Serialize};

/// `DATA_MAGIC`, `zon\0`.
pub const MAGIC: u32 = 7_237_498;
/// `DATA_VERSION`.
pub const VERSION: u32 = 2_016_020_100;
/// The load's buffer for the category's name, its NUL included.
const NAME_BUFFER: usize = 512;
/// `mBroadPhaseMode`'s modes with grids: one per group, or one for the whole zone.
const GROUP_GRIDS: u32 = 1;
const WHOLE_GRID: u32 = 2;

/// The PS4 layout's refusal.
pub const PS4_REFUSED: Error = Error::Invalid {
    what: "rZone's PS4 layout",
    why: "no PS4 zone was compared: its contents pool is XFS in the PS4 layout",
};

/// A zone file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    /// `mBroadPhaseMode`: 1 gives each group a grid, 2 the whole zone one.
    pub broad_phase_mode: u32,
    /// `mCategoryName`.
    pub category_name: Text,
    /// `mCategoryDtiID`.
    pub category_dti_id: u32,
    /// `mCategoryAttribute`.
    pub category_attribute: u32,
    /// `cContentsPoolInfo::mContentsListNum`.
    pub contents_list_num: u32,
    /// `mContentsPool`'s graph.
    pub contents_pool: Xfs,
    /// `mpLayoutElements`.
    pub layout_elements: Vec<LayoutElement>,
    /// `mpGroupManagerArray`.
    pub groups: Vec<Group>,
    /// `mpGrid` and `mpGridRegisterInfo`, with broad-phase mode 2 and a grid of cells.
    pub grid: Option<Registered>,
    /// `mpGlobalLayoutIndexArray`.
    pub global_layout_indices: Vec<u32>,
    /// `mpUniqueIDTable`.
    pub unique_ids: Vec<u32>,
}

/// An `rZone::cGroupManager`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub index: u32,
    pub group_id: i32,
    /// `mpLayoutIndexArray`.
    pub layout_indices: Vec<u32>,
    /// `mpGlobalLayoutIndexArray`.
    pub global_layout_indices: Vec<u32>,
    /// `mpGrid` and `mpGridRegisterInfo`, with broad-phase mode 1 and a grid of cells.
    pub grid: Option<Registered>,
}

/// A group's memory header record, `cGroupInfo`.
struct GroupInfo {
    register_layout_num: u32,
    global_shape_num: u32,
    grid: GridInfo,
}

impl Group {
    fn info(&self) -> Result<GroupInfo, Error> {
        Ok(GroupInfo {
            register_layout_num: Writer::len32(self.layout_indices.len(), "mRegisterLayoutNum")?,
            global_shape_num: Writer::len32(self.global_layout_indices.len(), "mGlobalShapeNum")?,
            grid: grid_info(self.grid.as_ref())?,
        })
    }
}

fn grid_info(registered: Option<&Registered>) -> Result<GridInfo, Error> {
    registered.map_or(Ok(GridInfo::NONE), |registered| registered.grid.info())
}

fn count(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

fn read_u32s(reader: &mut Reader<'_>, count: usize, what: &'static str) -> Result<Vec<u32>, Error> {
    let mut values = Vec::new();
    for _ in 0..count {
        values.push(reader.u32(what)?);
    }
    Ok(values)
}

fn write_u32s(writer: &mut Writer, values: &[u32]) {
    for value in values {
        writer.u32(*value);
    }
}

impl Zone {
    /// Reads a `.zon` file in the PC layout; the PS4 one is refused ([`PS4_REFUSED`]).
    pub fn read(bytes: &[u8], layout: Layout) -> Result<Self, Error> {
        if layout == Layout::Ps4 {
            return Err(PS4_REFUSED);
        }
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("DATA_MAGIC")?;
        expect("DATA_MAGIC", 0, magic.into(), MAGIC.into())?;
        let version = reader.u32("DATA_VERSION")?;
        expect("DATA_VERSION", 4, version.into(), VERSION.into())?;
        let broad_phase_mode = reader.u32("mBroadPhaseMode")?;
        let length =
            usize::try_from(reader.u32("the category name's length")?).unwrap_or(usize::MAX);
        if length >= NAME_BUFFER {
            return Err(Error::Invalid {
                what: "the category name",
                why: "it does not fit the load's 512-byte buffer with its NUL",
            });
        }
        let category_name = Text::from(reader.take(length, "the category name")?);
        let category_dti_id = reader.u32("mCategoryDtiID")?;
        let category_attribute = reader.u32("mCategoryAttribute")?;
        let header = Header::read(&mut reader, broad_phase_mode)?;
        let contents_pool = Xfs::read_from(&mut reader, Layout::Pc)?;
        let mut layout_elements = Vec::new();
        for shape_type in &header.shape_types {
            layout_elements.push(LayoutElement::read(&mut reader, *shape_type)?);
        }
        let mut groups = Vec::new();
        for info in &header.groups {
            groups.push(read_group(&mut reader, info, broad_phase_mode)?);
        }
        let grid = if broad_phase_mode == WHOLE_GRID && header.whole_grid.cell_num != 0 {
            Some(Registered::read(&mut reader, layout_elements.len())?)
        } else {
            None
        };
        let global_layout_indices = read_u32s(
            &mut reader,
            count(header.global_layout_index_num),
            "mpGlobalLayoutIndexArray",
        )?;
        let unique_ids = read_u32s(&mut reader, count(header.unique_id_num), "mpUniqueIDTable")?;
        reader.finish()?;
        let zone = Self {
            broad_phase_mode,
            category_name,
            category_dti_id,
            category_attribute,
            contents_list_num: header.contents_list_num,
            contents_pool,
            layout_elements,
            groups,
            grid,
            global_layout_indices,
            unique_ids,
        };
        header.check(&zone.header()?)?;
        Ok(zone)
    }

    /// The memory header `importMemoryInfo` builds from the parts.
    fn header(&self) -> Result<Header, Error> {
        let groups = self
            .groups
            .iter()
            .map(Group::info)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Header {
            shape_types: self
                .layout_elements
                .iter()
                .map(|element| element.shape.kind.shape_type())
                .collect(),
            groups,
            contents_list_num: self.contents_list_num,
            global_layout_index_num: Writer::len32(
                self.global_layout_indices.len(),
                "mGlobalLayoutIndexArrayNum",
            )?,
            unique_id_num: Writer::len32(self.unique_ids.len(), "mUniqueIDTableNum")?,
            whole_grid: grid_info(self.grid.as_ref())?,
        })
    }

    /// Writes the file in the PC layout; the PS4 one is refused ([`PS4_REFUSED`]).
    pub fn write(&self, layout: Layout) -> Result<Vec<u8>, Error> {
        if layout == Layout::Ps4 {
            return Err(PS4_REFUSED);
        }
        let name = self.category_name.as_bytes();
        if name.len() >= NAME_BUFFER {
            return Err(Error::Overflow {
                what: "the category name",
            });
        }
        self.check_grids()?;
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u32(VERSION);
        writer.u32(self.broad_phase_mode);
        writer.u32(Writer::len32(name.len(), "the category name's length")?);
        writer.bytes.extend_from_slice(name);
        writer.u32(self.category_dti_id);
        writer.u32(self.category_attribute);
        self.header()?.write(&mut writer, self.broad_phase_mode)?;
        self.contents_pool.write_to(&mut writer, Layout::Pc)?;
        for element in &self.layout_elements {
            element.write(&mut writer)?;
        }
        for group in &self.groups {
            writer.u32(group.index);
            writer.s32(group.group_id);
            write_u32s(&mut writer, &group.layout_indices);
            write_u32s(&mut writer, &group.global_layout_indices);
            if let Some(registered) = &group.grid {
                registered.write(&mut writer, group.layout_indices.len())?;
            }
        }
        if let Some(registered) = &self.grid {
            registered.write(&mut writer, self.layout_elements.len())?;
        }
        write_u32s(&mut writer, &self.global_layout_indices);
        write_u32s(&mut writer, &self.unique_ids);
        Ok(writer.bytes)
    }

    /// The grids the broad-phase mode reads, each only where it has cells: a group's with
    /// mode 1, the whole zone's with mode 2.
    fn check_grids(&self) -> Result<(), Error> {
        let read = |registered: &Registered, mode| -> Result<bool, Error> {
            Ok(self.broad_phase_mode == mode && registered.grid.info()?.cell_num != 0)
        };
        for group in &self.groups {
            if let Some(registered) = &group.grid
                && !read(registered, GROUP_GRIDS)?
            {
                return Err(Error::Invalid {
                    what: "a group's grid",
                    why: "the load reads one only with broad-phase mode 1 and cells",
                });
            }
        }
        if let Some(registered) = &self.grid
            && !read(registered, WHOLE_GRID)?
        {
            return Err(Error::Invalid {
                what: "the zone's grid",
                why: "the load reads one only with broad-phase mode 2 and cells",
            });
        }
        Ok(())
    }

    /// The field table of the header, the memory header, the groups, the layout elements and
    /// the grids; the contents pool's and the extensions' are XFS's.
    pub fn field_table(_layout: Layout) -> Vec<FieldRow> {
        let row = |record, name, kind, offset, width, member| FieldRow {
            record,
            name,
            kind,
            offset,
            width,
            member_offset: member,
        };
        let list = |record, name, kind| row(record, name, kind, None, None, None);
        let mut rows = vec![
            row("rZone", "DATA_MAGIC", "u32", Some(0), Some(4), None),
            row("rZone", "DATA_VERSION", "u32", Some(4), Some(4), None),
            row(
                "rZone",
                "mBroadPhaseMode",
                "u32",
                Some(8),
                Some(4),
                Some(0xec),
            ),
            row("rZone", "CategoryNameLen", "u32", Some(0xc), Some(4), None),
            row(
                "rZone",
                "mCategoryName",
                "char[CategoryNameLen]",
                Some(0x10),
                None,
                None,
            ),
            row("rZone", "mCategoryDtiID", "u32", None, Some(4), Some(0x80)),
            row(
                "rZone",
                "mCategoryAttribute",
                "u32",
                None,
                Some(4),
                Some(0x74),
            ),
            list("rZone", "mContentsPool", "XFS"),
            list(
                "rZone",
                "mpGlobalLayoutIndexArray",
                "u32[mGlobalLayoutIndexArrayNum]",
            ),
            list("rZone", "mpUniqueIDTable", "u32[mUniqueIDTableNum]"),
            row(
                "cMemoryHeader",
                "mLayoutInfoNum",
                "u32",
                Some(0),
                Some(4),
                Some(0),
            ),
            row(
                "cMemoryHeader",
                "mGroupInfoNum",
                "u32",
                None,
                Some(4),
                Some(0x14),
            ),
            row(
                "cMemoryHeader",
                "mGlobalLayoutIndexArrayNum",
                "u32",
                None,
                Some(4),
                Some(0x10),
            ),
            row(
                "cMemoryHeader",
                "mUniqueIDTableNum",
                "u32",
                None,
                Some(4),
                Some(0x24),
            ),
            row(
                "cLayoutInfo",
                "mShapeType",
                "u32",
                Some(0),
                Some(4),
                Some(0),
            ),
            row(
                "cGroupInfo",
                "mRegisterLayoutNum",
                "u32",
                Some(0),
                Some(4),
                Some(0),
            ),
            row(
                "cGroupInfo",
                "mGlobalShapeNum",
                "u32",
                Some(4),
                Some(4),
                Some(4),
            ),
            row(
                "cGridInfo",
                "mGridRegisterNum",
                "u32",
                Some(0),
                Some(4),
                Some(0),
            ),
            row(
                "cGridInfo",
                "mGridCellNum",
                "u32",
                Some(4),
                Some(4),
                Some(4),
            ),
            row(
                "cContentsPoolInfo",
                "mContentsListNum",
                "u32",
                Some(0),
                Some(4),
                Some(0),
            ),
            row(
                "cGroupManager",
                "mIndex",
                "u32",
                Some(0),
                Some(4),
                Some(0x10),
            ),
            row(
                "cGroupManager",
                "mGroupID",
                "s32",
                Some(4),
                Some(4),
                Some(0x14),
            ),
            row(
                "cGroupManager",
                "mpLayoutIndexArray",
                "u32[mRegisterLayoutNum]",
                Some(8),
                None,
                None,
            ),
            list(
                "cGroupManager",
                "mpGlobalLayoutIndexArray",
                "u32[mGlobalShapeNum]",
            ),
        ];
        rows.extend(element::field_table());
        rows.extend(grid::field_table());
        rows
    }
}

fn read_group(
    reader: &mut Reader<'_>,
    info: &GroupInfo,
    broad_phase_mode: u32,
) -> Result<Group, Error> {
    let index = reader.u32("cGroupManager::mIndex")?;
    let group_id = reader.s32("cGroupManager::mGroupID")?;
    let layouts = count(info.register_layout_num);
    let layout_indices = read_u32s(reader, layouts, "mpLayoutIndexArray")?;
    let global_layout_indices = read_u32s(
        reader,
        count(info.global_shape_num),
        "mpGlobalLayoutIndexArray",
    )?;
    let grid = if broad_phase_mode == GROUP_GRIDS && info.grid.cell_num != 0 {
        Some(Registered::read(reader, layouts)?)
    } else {
        None
    };
    Ok(Group {
        index,
        group_id,
        layout_indices,
        global_layout_indices,
        grid,
    })
}

/// `rZone::cMemoryHeader` as the file holds it.
struct Header {
    shape_types: Vec<u32>,
    groups: Vec<GroupInfo>,
    contents_list_num: u32,
    global_layout_index_num: u32,
    unique_id_num: u32,
    whole_grid: GridInfo,
}

impl Header {
    fn read(reader: &mut Reader<'_>, broad_phase_mode: u32) -> Result<Self, Error> {
        let layouts = reader.u32("mLayoutInfoNum")?;
        let shape_types = read_u32s(reader, count(layouts), "mShapeType")?;
        let group_num = reader.u32("mGroupInfoNum")?;
        let mut groups = Vec::new();
        for _ in 0..group_num {
            groups.push(GroupInfo {
                register_layout_num: reader.u32("mRegisterLayoutNum")?,
                global_shape_num: reader.u32("mGlobalShapeNum")?,
                grid: if broad_phase_mode == GROUP_GRIDS {
                    GridInfo::read(reader)?
                } else {
                    GridInfo::NONE
                },
            });
        }
        Ok(Self {
            shape_types,
            groups,
            contents_list_num: reader.u32("mContentsListNum")?,
            global_layout_index_num: reader.u32("mGlobalLayoutIndexArrayNum")?,
            unique_id_num: reader.u32("mUniqueIDTableNum")?,
            whole_grid: if broad_phase_mode == WHOLE_GRID {
                GridInfo::read(reader)?
            } else {
                GridInfo::NONE
            },
        })
    }

    fn write(&self, writer: &mut Writer, broad_phase_mode: u32) -> Result<(), Error> {
        writer.u32(Writer::len32(self.shape_types.len(), "mLayoutInfoNum")?);
        write_u32s(writer, &self.shape_types);
        writer.u32(Writer::len32(self.groups.len(), "mGroupInfoNum")?);
        for group in &self.groups {
            writer.u32(group.register_layout_num);
            writer.u32(group.global_shape_num);
            if broad_phase_mode == GROUP_GRIDS {
                group.grid.write(writer);
            }
        }
        writer.u32(self.contents_list_num);
        writer.u32(self.global_layout_index_num);
        writer.u32(self.unique_id_num);
        if broad_phase_mode == WHOLE_GRID {
            self.whole_grid.write(writer);
        }
        Ok(())
    }

    /// The file's header against the one the parts give. The counts and shape types sized
    /// what was read, so only a grid's info can differ.
    fn check(&self, parts: &Self) -> Result<(), Error> {
        for (read, given) in self.groups.iter().zip(&parts.groups) {
            read.grid.check(given.grid)?;
        }
        self.whole_grid.check(parts.whole_grid)
    }
}
