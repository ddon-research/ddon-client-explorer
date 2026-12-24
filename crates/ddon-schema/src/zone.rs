//! rZone (`.zon`): a stage's zones, their shapes, groups and contents.
//!
//! `rZone::load` (`rZone.cpp`) reads, through an `MtDataReader`: `DATA_MAGIC` (`zon\0`) and
//! `DATA_VERSION` (2016020100), then at that version `mBroadPhaseMode`, the category's name (a
//! `u32` length and that many bytes, into a 512-byte buffer it ends with a NUL),
//! `mCategoryDtiID` and `mCategoryAttribute`; then
//!
//! 1. `cMemoryHeader::load` (its parts inline in `rZone.h`): the layout count and each layout's
//!    `mShapeType`, the group count and each group's `mRegisterLayoutNum` and
//!    `mGlobalShapeNum` (and, with broad-phase mode 1, its grid's `cGridInfo`:
//!    `mGridRegisterNum`, `mGridCellNum`), `mContentsListNum`, `mGlobalLayoutIndexArrayNum`,
//!    `mUniqueIDTableNum` and, with mode 2, the whole grid's `cGridInfo`;
//! 2. the contents pool, an XFS graph of major version 15 (`nZone::cContentsPool::load`);
//! 3. each layout element ([`LayoutElement`]), its shape the header's shape type;
//! 4. each group (`cGroupManager::loadBinary`): `mIndex`, `mGroupID`, its layout and global
//!    layout indices (`u32`s, the header's counts) and, with mode 1 and a grid of cells
//!    (`loadBeforeAllocateAlign16`), its grid and a register info per layout;
//! 5. with mode 2, the whole grid and a register info per layout element ([`Grid`],
//!    [`RegistInfo`]);
//! 6. the global layout indices and the unique id table (`u32`s).
//!
//! `rZone::save` writes the same, its memory header from the parts (`importMemoryInfo`), so the
//! model keeps the parts and the writer computes the header; the reader refuses a header the
//! parts do not give back. The one count kept is `mContentsListNum`, which sizes the pool's
//! slots and is not a field of the graph: the file's value is kept.
//!
//! The whole grid follows `save`, not the PS4 `load`: `divideMemory` always allocates one with
//! mode 2 and `load` reads it, but `save` writes none where the zone has none, its header's info
//! then zero. So the whole grid, like a group's, is read where the header's info gives it cells.
//!
//! The PC layout only: the PS4's contents pool is XFS in its own layout, and no PS4 zone file
//! was compared, so the PS4 one is refused.

mod element;
mod grid;

pub use element::{
    Aabb, Area, Capsule, Cone, Cylinder, LayoutElement, Line, Obb, Panel, Point, Shape, ShapeKind,
    Sphere,
};
pub use grid::{
    CELL_MODE, Cells, GRID_MAGIC, GRID_VERSION, Grid, RegistInfo, Registered, StaticGridInfo,
};

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, ReadContext, Rest, count, resource};
use crate::xfs::{Xfs, read_graph, write_graph};
use crate::{Error, Text};
use binrw::{BinRead, BinResult, binrw};
use element::SHAPE_TYPES;
use grid::GridInfo;

/// `DATA_MAGIC`, `zon\0`.
pub const MAGIC: u32 = 7_237_498;
/// `DATA_VERSION`.
pub const VERSION: u32 = 2_016_020_100;
/// The load's buffer for the category's name, its NUL included.
const NAME_BUFFER: u32 = 512;
/// `mBroadPhaseMode`'s modes with grids: one per group, or one for the whole zone.
const GROUP_GRIDS: u32 = 1;
const WHOLE_GRID: u32 = 2;

/// The PS4 layout's refusal.
pub const PS4_REFUSED: Error = Error::Invalid {
    what: PS4_WHAT,
    why: PS4_WHY,
};
const PS4_WHAT: &str = "rZone's PS4 layout";
const PS4_WHY: &str = "no PS4 zone was compared: its contents pool is XFS in the PS4 layout";

/// A category name the load's buffer cannot hold with its NUL.
pub const NAME_PAST_BUFFER: Error = Error::Invalid {
    what: "the category name",
    why: "it does not fit the load's 512-byte buffer with its NUL",
};

/// A shape type past `SHAPE_TYPE_GLOBAL`, for which the load allocates no shape.
pub const SHAPE_TYPE: Error = Error::Invalid {
    what: "mShapeType",
    why: "the load allocates no shape for it",
};

/// A memory header whose grid infos are not those its parts give.
pub const HEADER_MISMATCH: Error = Error::Invalid {
    what: "cMemoryHeader",
    why: "a grid's info is not the one the grid gives",
};

/// A zone file: the magic, then the version that selects its layout.
#[resource(
    class = "rZone",
    ext = "zon",
    magic = 7_237_498_u32,
    ps4 = Ps4Route::Refused { what: PS4_WHAT, why: PS4_WHY },
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rZone", magic = "DATA_MAGIC", version = "DATA_VERSION")]
pub enum Zone {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 2_016_020_100u32)]
    V2016020100(#[brw(args_raw = ctx)] ZoneData),
    /// `DATA_VERSION`, the version the season 1 build loads (`rZone::load`).
    #[field(skip)]
    #[builds(from = 01010004, to = 01020003)]
    #[brw(magic = 2_012_031_200u32)]
    V2012031200(#[brw(args_raw = ctx)] ZoneData),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 2016020100's members and parts.
#[derive(FieldTable)]
#[field_table(record = "rZone")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ZoneData {
    /// `mBroadPhaseMode`: 1 gives each group a grid, 2 the whole zone one.
    #[field(name = "mBroadPhaseMode", member_offset = 0xec)]
    pub broad_phase_mode: u32,
    #[field(name = "CategoryNameLen")]
    #[br(temp, assert(category_name_len < NAME_BUFFER, NAME_PAST_BUFFER))]
    #[bw(try_calc = name_length(category_name))]
    category_name_len: u32,
    /// `mCategoryName`.
    #[field(name = "mCategoryName", kind = "char[CategoryNameLen]")]
    #[br(count = category_name_len, map = |bytes: Vec<u8>| Text::from(bytes.as_slice()))]
    #[bw(map = |name: &Text| name.as_bytes().to_vec())]
    pub category_name: Text,
    #[field(name = "mCategoryDtiID", member_offset = 0x80)]
    pub category_dti_id: u32,
    #[field(name = "mCategoryAttribute", member_offset = 0x74)]
    pub category_attribute: u32,
    #[field(record)]
    #[br(temp, args(broad_phase_mode))]
    #[bw(try_calc = MemoryHeader::of(self))]
    header: MemoryHeader,
    /// `cContentsPoolInfo::mContentsListNum`: the slots the pool reserves; the file's value is
    /// kept.
    #[field(skip)]
    #[br(calc = header.contents_pool_info.contents_list_num)]
    #[bw(ignore)]
    pub contents_list_num: u32,
    /// `mContentsPool`'s graph.
    #[field(name = "mContentsPool", kind = "XFS")]
    #[br(parse_with = read_graph, args(ctx))]
    #[bw(write_with = write_graph, args(ctx))]
    pub contents_pool: Xfs,
    /// `mpLayoutElements`.
    #[field(skip, elements = "LayoutElement")]
    #[br(parse_with = read_elements, args(&header.layout_infos, ctx))]
    #[bw(args(ctx))]
    pub layout_elements: Vec<LayoutElement>,
    /// `mpGroupManagerArray`.
    #[field(skip, elements = "Group")]
    #[br(parse_with = read_groups, args(&header.group_infos, broad_phase_mode))]
    pub groups: Vec<Group>,
    /// `mpGrid` and `mpGridRegisterInfo`, with broad-phase mode 2 and a grid of cells.
    #[field(skip, elements = "Grid, RegistInfo")]
    #[br(
        if(broad_phase_mode == WHOLE_GRID && has_cells(header.whole_grid)),
        args(wide32(layout_elements.len()))
    )]
    pub grid: Option<Registered>,
    /// `mpGlobalLayoutIndexArray`.
    #[field(
        name = "mpGlobalLayoutIndexArray",
        kind = "u32[mGlobalLayoutIndexArrayNum]"
    )]
    #[br(count = header.global_layout_index_array_num)]
    pub global_layout_indices: Vec<u32>,
    /// `mpUniqueIDTable`.
    #[field(name = "mpUniqueIDTable", kind = "u32[mUniqueIDTableNum]")]
    #[br(count = header.unique_id_table_num)]
    pub unique_ids: Vec<u32>,
    /// The header read against the one the parts give.
    #[field(skip)]
    #[br(temp, try_calc = header.check(broad_phase_mode, &layout_elements, &groups, grid.as_ref()))]
    #[bw(ignore)]
    checked: (),
}

impl Zone {
    /// The XFS graphs the zone holds: `mContentsPool`'s, then each layout element's extension
    /// in their order; none for a version with no layout.
    #[must_use]
    pub fn graphs(&self) -> Vec<&Xfs> {
        match self {
            Self::V2016020100(zone) | Self::V2012031200(zone) => {
                std::iter::once(&zone.contents_pool)
                    .chain(
                        zone.layout_elements
                            .iter()
                            .filter_map(|element| element.extend.as_ref()),
                    )
                    .collect()
            }
            Self::Unknown { .. } => Vec::new(),
        }
    }
}

/// An `rZone::cGroupManager`.
#[derive(FieldTable)]
#[field_table(record = "cGroupManager")]
#[binrw]
#[brw(little)]
#[br(import(register_layout_num: u32, global_shape_num: u32, grid_cells: bool))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    #[field(name = "mIndex", member_offset = 0x10)]
    pub index: u32,
    #[field(name = "mGroupID", member_offset = 0x14)]
    pub group_id: i32,
    /// `mpLayoutIndexArray`.
    #[field(name = "mpLayoutIndexArray", kind = "u32[mRegisterLayoutNum]")]
    #[br(count = register_layout_num)]
    pub layout_indices: Vec<u32>,
    /// `mpGlobalLayoutIndexArray`.
    #[field(name = "mpGlobalLayoutIndexArray", kind = "u32[mGlobalShapeNum]")]
    #[br(count = global_shape_num)]
    pub global_layout_indices: Vec<u32>,
    /// `mpGrid` and `mpGridRegisterInfo`, with broad-phase mode 1 and a grid of cells.
    #[field(skip)]
    #[br(if(grid_cells), args(register_layout_num))]
    pub grid: Option<Registered>,
}

/// `rZone::cMemoryHeader` as the file holds it.
#[derive(FieldTable)]
#[field_table(record = "cMemoryHeader")]
#[binrw]
#[brw(little)]
#[br(import(mode: u32))]
#[derive(Clone, Debug, PartialEq, Eq)]
struct MemoryHeader {
    #[field(name = "mLayoutInfoNum", member_offset = 0)]
    #[br(temp)]
    #[bw(try_calc = count(layout_infos.len(), "mLayoutInfoNum"))]
    layout_info_num: u32,
    #[field(skip, elements = "LayoutInfo")]
    #[br(count = layout_info_num)]
    layout_infos: Vec<LayoutInfo>,
    #[field(name = "mGroupInfoNum", member_offset = 0x14)]
    #[br(temp)]
    #[bw(try_calc = count(group_infos.len(), "mGroupInfoNum"))]
    group_info_num: u32,
    #[field(skip, elements = "GroupInfo")]
    #[br(count = group_info_num, args { inner: (mode,) })]
    group_infos: Vec<GroupInfo>,
    #[field(record)]
    contents_pool_info: ContentsPoolInfo,
    #[field(name = "mGlobalLayoutIndexArrayNum", member_offset = 0x10)]
    global_layout_index_array_num: u32,
    #[field(name = "mUniqueIDTableNum", member_offset = 0x24)]
    unique_id_table_num: u32,
    #[field(skip, elements = "GridInfo")]
    #[br(if(mode == WHOLE_GRID))]
    whole_grid: Option<GridInfo>,
}

/// `cMemoryHeader::cLayoutInfo`.
#[derive(FieldTable)]
#[field_table(record = "cLayoutInfo")]
#[binrw]
#[brw(little)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LayoutInfo {
    #[field(name = "mShapeType", member_offset = 0)]
    #[br(assert(shape_type < SHAPE_TYPES, SHAPE_TYPE))]
    shape_type: u32,
}

/// `cMemoryHeader::cGroupInfo`.
#[derive(FieldTable)]
#[field_table(record = "cGroupInfo")]
#[binrw]
#[brw(little)]
#[br(import(mode: u32))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GroupInfo {
    #[field(name = "mRegisterLayoutNum", member_offset = 0)]
    register_layout_num: u32,
    #[field(name = "mGlobalShapeNum", member_offset = 4)]
    global_shape_num: u32,
    #[field(skip, elements = "GridInfo")]
    #[br(if(mode == GROUP_GRIDS))]
    grid: Option<GridInfo>,
}

/// `cMemoryHeader::cContentsPoolInfo`.
#[derive(FieldTable)]
#[field_table(record = "cContentsPoolInfo")]
#[binrw]
#[brw(little)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ContentsPoolInfo {
    #[field(name = "mContentsListNum", member_offset = 0)]
    contents_list_num: u32,
}

impl GroupInfo {
    /// The group's read arguments: its counts and whether a grid of cells follows it.
    const fn args(&self, mode: u32) -> (u32, u32, bool) {
        (
            self.register_layout_num,
            self.global_shape_num,
            mode == GROUP_GRIDS && has_cells(self.grid),
        )
    }

    /// The info `importMemoryInfo` gives a group with broad-phase mode `mode`.
    fn of(group: &Group, mode: u32) -> Result<Self, Error> {
        let layouts = group.layout_indices.len();
        Ok(Self {
            register_layout_num: count(layouts, "mRegisterLayoutNum")?,
            global_shape_num: count(group.global_layout_indices.len(), "mGlobalShapeNum")?,
            grid: grid_info(mode == GROUP_GRIDS, group.grid.as_ref(), layouts)?,
        })
    }
}

/// Whether a grid info gives its grid cells, so the grid follows.
const fn has_cells(info: Option<GridInfo>) -> bool {
    matches!(info, Some(GridInfo { cell_num, .. }) if cell_num != 0)
}

/// The header's grid info where `held` (its broad-phase mode's), from the grid and its
/// `count` register infos; an absent grid's is zero.
fn grid_info(
    held: bool,
    registered: Option<&Registered>,
    count: usize,
) -> Result<Option<GridInfo>, Error> {
    if !held {
        return Ok(None);
    }
    registered
        .map_or(Ok(GridInfo::default()), |registered| registered.info(count))
        .map(Some)
}

/// `len` as the `u32` count it reads by; a length past it reads no further than the end.
fn wide32(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

/// The category name's length, which the load's buffer must hold with its NUL.
fn name_length(name: &Text) -> Result<u32, Error> {
    let length = count::<u32>(name.as_bytes().len(), "the category name")?;
    if length < NAME_BUFFER {
        Ok(length)
    } else {
        Err(Error::Overflow {
            what: "the category name",
        })
    }
}

impl MemoryHeader {
    /// The header `importMemoryInfo` builds from the parts, which must hold the grids the
    /// broad-phase mode reads: each only where it has cells, a group's with mode 1, the whole
    /// zone's with mode 2.
    fn of(zone: &ZoneData) -> Result<Self, Error> {
        let mode = zone.broad_phase_mode;
        let read = |registered: &Registered, wanted| -> Result<bool, Error> {
            Ok(mode == wanted && registered.grid.info()?.cell_num != 0)
        };
        for group in &zone.groups {
            if let Some(registered) = &group.grid
                && !read(registered, GROUP_GRIDS)?
            {
                return Err(Error::Invalid {
                    what: "a group's grid",
                    why: "the load reads one only with broad-phase mode 1 and cells",
                });
            }
        }
        if let Some(registered) = &zone.grid
            && !read(registered, WHOLE_GRID)?
        {
            return Err(Error::Invalid {
                what: "the zone's grid",
                why: "the load reads one only with broad-phase mode 2 and cells",
            });
        }
        Ok(Self {
            layout_infos: zone
                .layout_elements
                .iter()
                .map(|element| LayoutInfo {
                    shape_type: element.shape.kind.shape_type(),
                })
                .collect(),
            group_infos: zone
                .groups
                .iter()
                .map(|group| GroupInfo::of(group, mode))
                .collect::<Result<_, _>>()?,
            contents_pool_info: ContentsPoolInfo {
                contents_list_num: zone.contents_list_num,
            },
            global_layout_index_array_num: count(
                zone.global_layout_indices.len(),
                "mGlobalLayoutIndexArrayNum",
            )?,
            unique_id_table_num: count(zone.unique_ids.len(), "mUniqueIDTableNum")?,
            whole_grid: grid_info(
                mode == WHOLE_GRID,
                zone.grid.as_ref(),
                zone.layout_elements.len(),
            )?,
        })
    }

    /// The grid infos the file holds against those the parts give: the counts and shape types
    /// sized what was read, so only a grid's info can differ.
    fn check(
        &self,
        mode: u32,
        elements: &[LayoutElement],
        groups: &[Group],
        grid: Option<&Registered>,
    ) -> Result<(), Error> {
        for (info, group) in self.group_infos.iter().zip(groups) {
            if *info != GroupInfo::of(group, mode)? {
                return Err(HEADER_MISMATCH);
            }
        }
        if self.whole_grid != grid_info(mode == WHOLE_GRID, grid, elements.len())? {
            return Err(HEADER_MISMATCH);
        }
        Ok(())
    }
}

/// The layout elements, each with the shape type its header record gives.
#[binrw::parser(reader, endian)]
fn read_elements(infos: &[LayoutInfo], ctx: ReadContext) -> BinResult<Vec<LayoutElement>> {
    infos
        .iter()
        .map(|info| LayoutElement::read_options(reader, endian, (info.shape_type, ctx)))
        .collect()
}

/// The groups, each sized by its header record.
#[binrw::parser(reader, endian)]
fn read_groups(infos: &[GroupInfo], mode: u32) -> BinResult<Vec<Group>> {
    infos
        .iter()
        .map(|info| Group::read_options(reader, endian, info.args(mode)))
        .collect()
}
