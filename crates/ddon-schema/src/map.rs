//! The map classes: rGUIMapSetting (`.gmp`), how a map screen lays out a stage's floors, and
//! rFieldMapData (`.fmd`), the points a field map marks; the map spots ([`spot`]):
//! rMapSpotData (`.msd`) and rMapSpotStageList (`.msl`).
//!
//! `rGUIMapSetting::load` (`rGUIMapSetting.cpp`) reads, through an `MtDataReader` and
//! `nDDOIO::readData`: the magic `GMP\0` and the version (`u32` each; the season 2 build loads
//! version 6 and refuses another), `mCenter` (two `f32`), `mFloorBaseId` (`s32`),
//! `mFloorBaseSizeId`, `mTextureNumX` and `mTextureNumY` (`u32`), `mRect` (four `s32`),
//! `mFoundationScale`, `mOffsetPosX` and `mOffsetPosY` (`f32`), `mUseIdTex` (a bool, one byte)
//! and `mArray` by `nDDOIO::readMtArray` (a `u32` count, then each `cData::load`: a `u32` that
//! is not 0 where a shape follows, the shape's class name to its NUL and that class's `load`,
//! then `mFloorId`). `rGUIMapSetting::save` writes the same values in the same order.
//!
//! `rFieldMapData::load` (`rFieldMapData.cpp`) reads the magic `fmd\0` and the version (18),
//! then a `u32` count of `rFieldMapData::Data` by `Data::load` ([`FieldMapPoint`]). The class
//! has no save; the writer writes the load's reads in their order.
//!
//! The writers compute every count from the records they hold. No value is a pointer, so the
//! PC and PS4 layouts are the same bytes.

pub mod spot;

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, refused, resource};
use crate::layout_group::AreaHitShape;
use crate::tbl2::types::{Array, Bool, Bool32, F32, List};
use crate::{Error, Text};
use binrw::{BinRead, BinResult, binrw};

/// The one shape class whose `load` is read here: `AreaHitShape` itself.
pub const AREA_HIT_SHAPE: &str = "AreaHitShape";

/// A shape of another class than `AreaHitShape`, whose `load` has no layout here.
pub const SHAPE_CLASS: Error = Error::Invalid {
    what: "a map setting's shape class",
    why: "only AreaHitShape's load has a layout here",
};

/// A map setting file: the magic, then the version that selects its layout.
#[resource(
    class = "rGUIMapSetting",
    ext = "gmp",
    magic = 0x0050_4d47_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rGUIMapSetting")]
pub enum GuiMapSetting {
    /// The version the season 2 build loads.
    #[brw(magic = 6u32)]
    V6(MapSetting),
    /// The version the season 1 build loads (`rGUIMapSetting::load`).
    #[field(skip)]
    #[builds(from = 01010004, to = 01020003)]
    #[brw(magic = 4u32)]
    V4(MapSettingV4),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 4's members, omitting `mFoundationScale`, `mOffsetPosX`, `mOffsetPosY`, and
/// `mUseIdTex`.
#[derive(FieldTable)]
#[field_table(record = "rGUIMapSetting")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct MapSettingV4 {
    #[field(name = "mCenter", kind = "f32[2]")]
    pub center: Array<F32, 2>,
    #[field(name = "mFloorBaseId")]
    pub floor_base_id: i32,
    #[field(name = "mFloorBaseSizeId")]
    pub floor_base_size_id: u32,
    #[field(name = "mTextureNumX")]
    pub texture_num_x: u32,
    #[field(name = "mTextureNumY")]
    pub texture_num_y: u32,
    /// `mRect`: `l`, `t`, `r` and `b`.
    #[field(name = "mRect", kind = "s32[4]")]
    pub rect: [i32; 4],
    #[field(name = "mArray", kind = "cData[count]", elements)]
    pub data: List<MapData>,
}

impl MapSettingV4 {
    /// Promotes a version 4 setting to version 6 with the defaults the older format omits.
    pub fn to_v6(self) -> MapSetting {
        MapSetting {
            center: self.center,
            floor_base_id: self.floor_base_id,
            floor_base_size_id: self.floor_base_size_id,
            texture_num_x: self.texture_num_x,
            texture_num_y: self.texture_num_y,
            rect: self.rect,
            foundation_scale: F32(1.0),
            offset_pos_x: F32(0.0),
            offset_pos_y: F32(0.0),
            use_id_tex: Bool(false),
            data: self.data,
        }
    }
}

/// Version 6's members.
#[derive(FieldTable)]
#[field_table(record = "rGUIMapSetting")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct MapSetting {
    #[field(name = "mCenter", kind = "f32[2]", member_offset = 0x90)]
    pub center: Array<F32, 2>,
    #[field(name = "mFloorBaseId", member_offset = 0xa8)]
    pub floor_base_id: i32,
    #[field(name = "mFloorBaseSizeId", member_offset = 0xac)]
    pub floor_base_size_id: u32,
    #[field(name = "mTextureNumX", member_offset = 0xb0)]
    pub texture_num_x: u32,
    #[field(name = "mTextureNumY", member_offset = 0xb4)]
    pub texture_num_y: u32,
    /// `mRect`: `l`, `t`, `r` and `b`.
    #[field(name = "mRect", kind = "s32[4]", member_offset = 0x98)]
    pub rect: [i32; 4],
    #[field(name = "mFoundationScale", member_offset = 0xb8)]
    pub foundation_scale: F32,
    #[field(name = "mOffsetPosX", member_offset = 0xbc)]
    pub offset_pos_x: F32,
    #[field(name = "mOffsetPosY", member_offset = 0xc0)]
    pub offset_pos_y: F32,
    #[field(name = "mUseIdTex", member_offset = 0xc4)]
    pub use_id_tex: Bool,
    #[field(name = "mArray", kind = "cData[count]", member_offset = 0x70, elements)]
    pub data: List<MapData>,
}

/// `rGUIMapSetting::cData`: a floor's shape and its id.
#[derive(FieldTable)]
#[field_table(record = "rGUIMapSetting::cData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct MapData {
    /// Whether a shape follows: `mpShape` not null.
    #[field(name = "mpShape != nullptr")]
    #[br(temp)]
    #[bw(calc = Bool32(shape.is_some()))]
    has_shape: Bool32,
    /// `mpShape`: its class's name, then its `load`.
    #[field(skip, elements = "AreaHitShape")]
    #[br(parse_with = read_shape, args(has_shape.0))]
    #[bw(write_with = write_shape)]
    pub shape: Option<AreaHitShape>,
    #[field(name = "mFloorId", member_offset = 0x14)]
    pub floor_id: u32,
}

/// Where `present`, the shape's class name, refused unless it is `AreaHitShape`, then its `load`.
#[binrw::parser(reader, endian)]
fn read_shape(present: bool) -> BinResult<Option<AreaHitShape>> {
    if !present {
        return Ok(None);
    }
    let pos = crate::core::position(reader)?;
    let class = Text::read_options(reader, endian, ())?;
    if class.as_bytes() != AREA_HIT_SHAPE.as_bytes() {
        return Err(refused(pos, SHAPE_CLASS));
    }
    AreaHitShape::read_options(reader, endian, ()).map(Some)
}

/// The shape, where there is one, after its class's name.
#[expect(
    clippy::ref_option,
    reason = "binrw's write_with passes the field by reference"
)]
#[binrw::writer(writer, endian)]
fn write_shape(shape: &Option<AreaHitShape>) -> BinResult<()> {
    use binrw::BinWrite;
    let Some(shape) = shape else {
        return Ok(());
    };
    Text::from(AREA_HIT_SHAPE).write_options(writer, endian, ())?;
    shape.write_options(writer, endian, ())
}

/// A field map file: the magic, then the version that selects its layout.
#[resource(
    class = "rFieldMapData",
    ext = "fmd",
    magic = 0x0064_6d66_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rFieldMapData")]
pub enum FieldMapData {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 18u32)]
    V18(FieldMapPoints),
    /// `DATA_VERSION`, the version the season 1 build loads (`rFieldMapData::load`).
    #[field(skip)]
    #[builds(from = 01010004, to = 01020003)]
    #[brw(magic = 9u32)]
    V9(FieldMapPointsV9),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl FieldMapData {
    /// Projects any known field map data version into the canonical [`FieldMapPoints`] model,
    /// returning `None` for [`Self::Unknown`].
    pub fn to_points(self) -> Option<FieldMapPoints> {
        match self {
            Self::V18(points) => Some(points),
            Self::V9(points) => Some(points.to_v18()),
            Self::Unknown { .. } => None,
        }
    }
}

/// Version 9's header word and points.
#[derive(FieldTable)]
#[field_table(record = "rFieldMapData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct FieldMapPointsV9 {
    #[field(name = "format_version")]
    pub format_version: u32,
    #[field(name = "mpArrayData", kind = "Data[count]", elements)]
    pub data: List<FieldMapPointV9>,
}

/// `rFieldMapData::Data` in version 9: one point without `mQuestId`.
#[derive(FieldTable)]
#[field_table(record = "rFieldMapData::Data")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct FieldMapPointV9 {
    #[field(name = "mType")]
    pub kind: u32,
    #[field(name = "mMessId")]
    pub mess_id: i32,
    #[field(name = "mID")]
    pub id: u32,
    #[field(name = "mStageNo")]
    pub stage_no: i32,
    #[field(name = "mPoint", kind = "f32[2]")]
    pub point: Array<F32, 2>,
    #[field(name = "mWorldPos", kind = "vector3")]
    pub world_pos: Array<F32, 3>,
    #[field(name = "mDispWideMap")]
    pub disp_wide_map: Bool,
}

impl FieldMapPointsV9 {
    /// Widens version 9 points into [`FieldMapPoints`] (version 18), setting `quest_id` to `0`.
    pub fn to_v18(self) -> FieldMapPoints {
        FieldMapPoints {
            data: List(
                self.data
                    .0
                    .into_iter()
                    .map(FieldMapPointV9::to_v18)
                    .collect(),
            ),
        }
    }
}

impl FieldMapPointV9 {
    /// Widens a version 9 point into [`FieldMapPoint`] (version 18), setting `quest_id` to `0`.
    pub fn to_v18(self) -> FieldMapPoint {
        FieldMapPoint {
            kind: self.kind,
            mess_id: self.mess_id,
            id: self.id,
            stage_no: self.stage_no,
            point: self.point,
            world_pos: self.world_pos,
            disp_wide_map: self.disp_wide_map,
            quest_id: 0,
        }
    }
}

/// Version 18's members: the points.
#[derive(FieldTable)]
#[field_table(record = "rFieldMapData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct FieldMapPoints {
    #[field(
        name = "mpArrayData",
        kind = "Data[count]",
        member_offset = 0x70,
        elements
    )]
    pub data: List<FieldMapPoint>,
}

/// `rFieldMapData::Data`: one point a field map marks.
#[derive(FieldTable)]
#[field_table(record = "rFieldMapData::Data")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct FieldMapPoint {
    #[field(name = "mType", member_offset = 0x8)]
    pub kind: u32,
    #[field(name = "mMessId", member_offset = 0xc)]
    pub mess_id: i32,
    #[field(name = "mID", member_offset = 0x14)]
    pub id: u32,
    #[field(name = "mStageNo", member_offset = 0x18)]
    pub stage_no: i32,
    #[field(name = "mPoint", kind = "f32[2]", member_offset = 0x1c)]
    pub point: Array<F32, 2>,
    #[field(name = "mWorldPos", kind = "vector3", member_offset = 0x30)]
    pub world_pos: Array<F32, 3>,
    #[field(name = "mDispWideMap", member_offset = 0x40)]
    pub disp_wide_map: Bool,
    #[field(name = "mQuestId", member_offset = 0x48)]
    pub quest_id: u32,
}
