//! The stage connection classes: rStageConnect (`.scc`), a stage's connectors and the
//! connections between them, and rStageJoint (`.sja`), a joined field's grid of areas and each
//! area's resources.
//!
//! `rStageConnect::load` (`rStageConnect.cpp`) reads, through an `MtDataReader`: the magic
//! `scc\0` and the version (`u32` each; the season 2 build loads version 1 and refuses
//! another), a `u32` count of `Data` (each `mType` (`u32`), `mPos` by `readV3`, `mPartsNo` and
//! `mMapGroup` (`u32`)), then a `u32` count of `Connect` (each `mIndexNum` (`u32`), then a
//! second `u32` and that many `s16`s, read into `mIndex`).
//!
//! `rStageJoint::load` (`rStageJoint.cpp`) reads the magic `sja\0` and the version (19),
//! `mParam` by `Param::load` ([`JointParam`]: `mStartX`, `mStartZ`, `mDeltaX` and `mDeltaZ`
//! (`f32`), `mAreaNumX` and `mAreaNumZ` (`u32`), then `mAreaNumZ` rows of `mAreaNumX` bytes,
//! each an area's `s8`), a `u32` count of `Info` by `Info::load` ([`JointInfo`]), and then
//! `mPersistentInfo`, one more `Info::load`.
//!
//! Neither class has a save; the writers write the loads' reads in their order and compute the
//! counts from the records they hold. No value is a pointer, so the PC and PS4 layouts are the
//! same bytes.

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, position, refused, resource, stream_end};
use crate::dti::ResPathId;
use crate::stage_custom::Sbc;
use crate::tbl2::types::{Array, F32, List};
use crate::{Error, Text, wide};
use binrw::{BinRead, BinResult, binrw};

/// `rStageJoint::Info::JOINT_AREA_MAX`: the areas an `Info` joins.
pub const JOINT_AREA_MAX: usize = 16;

/// A grid whose rows the file does not hold, or a writer's grid of another size.
pub const GRID: Error = Error::Invalid {
    what: "rStageJoint::Param::mpArea",
    why: "it holds mAreaNumZ rows of mAreaNumX areas",
};

/// A stage connection file: the magic, then the version that selects its layout.
#[resource(
    class = "rStageConnect",
    ext = "scc",
    magic = 0x0063_6373_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rStageConnect")]
pub enum StageConnect {
    /// The version the season 2 build loads.
    #[brw(magic = 1u32)]
    V1(Connections),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 1's members: the connectors, then the connections.
#[derive(FieldTable)]
#[field_table(record = "rStageConnect")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Connections {
    #[field(
        name = "mpConnectorArray",
        kind = "Data[count]",
        member_offset = 0x70,
        elements
    )]
    pub connectors: List<Connector>,
    #[field(
        name = "mpConnectionArray",
        kind = "Connect[count]",
        member_offset = 0x80,
        elements
    )]
    pub connections: List<Connection>,
}

/// `rStageConnect::Data`: a connector.
#[derive(FieldTable)]
#[field_table(record = "rStageConnect::Data")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Connector {
    #[field(name = "mType", member_offset = 0x8)]
    pub kind: u32,
    #[field(name = "mPos", kind = "vector3", member_offset = 0x10)]
    pub pos: Array<F32, 3>,
    #[field(name = "mPartsNo", member_offset = 0x20)]
    pub parts_no: u32,
    #[field(name = "mMapGroup", member_offset = 0x24)]
    pub map_group: u32,
}

/// `rStageConnect::Connect`: a connection through connectors.
#[derive(FieldTable)]
#[field_table(record = "rStageConnect::Connect")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Connection {
    /// `mIndexNum`, kept as the file holds it.
    #[field(name = "mIndexNum", member_offset = 0x18)]
    pub index_num: u32,
    /// `mIndex`: the second word's count of `s16`s.
    #[field(name = "mIndex", kind = "s16[count]", member_offset = 0xc)]
    pub index: List<i16>,
}

/// A joined field file: the magic, then the version that selects its layout.
#[resource(
    class = "rStageJoint",
    ext = "sja",
    magic = 0x0061_6a73_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rStageJoint")]
pub enum StageJoint {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 19u32)]
    V19(Box<Joint>),
    /// `DATA_VERSION`, the version the season 1 build loads (`rStageJoint::load`).
    #[field(skip)]
    #[builds(from = 01010004, to = 01020003)]
    #[brw(magic = 13u32)]
    V13(Box<JointV13>),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 13's header word, grid, and areas (without `mPersistentInfo`).
#[derive(FieldTable)]
#[field_table(record = "rStageJoint")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct JointV13 {
    #[field(name = "format_version")]
    pub format_version: u32,
    #[field(record)]
    pub param: JointParam,
    #[field(name = "mpArrayInfo", kind = "Info[count]", elements)]
    pub infos: List<JointInfoV13>,
}

/// `rStageJoint::Info` in version 13: four joined areas, without `mComment`.
#[derive(FieldTable)]
#[field_table(record = "rStageJoint::Info")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct JointInfoV13 {
    #[field(name = "mModel")]
    pub model: Text,
    #[field(name = "mScrSbc, mEffSbc", elements = "Sbc")]
    pub sbc: Array<Sbc, 3>,
    #[field(name = "mLight")]
    pub light: Text,
    #[field(name = "mNaviMesh")]
    pub navi_mesh: Text,
    #[field(name = "mPlantTree")]
    pub plant_tree: Text,
    #[field(name = "mSndInfo")]
    pub snd_info: Text,
    #[field(name = "mJoint", kind = "s8[4]")]
    pub joint: [i8; 4],
    #[field(name = "mColor")]
    pub color: u32,
    #[field(name = "mEpv")]
    pub epv: Text,
    #[field(name = "mEpvIndexAlways")]
    pub epv_index_always: i32,
    #[field(name = "mEpvIndexDay")]
    pub epv_index_day: i32,
    #[field(name = "mEpvIndexNight")]
    pub epv_index_night: i32,
    #[field(name = "mEfcColorZone")]
    pub efc_color_zone: ResPathId,
    #[field(name = "mEfcCtrlZone")]
    pub efc_ctrl_zone: ResPathId,
    #[field(name = "mIndoorZoneScr")]
    pub indoor_zone_scr: ResPathId,
    #[field(name = "mIndoorZoneEfc")]
    pub indoor_zone_efc: ResPathId,
    #[field(name = "mLightAndFogZone")]
    pub light_and_fog_zone: ResPathId,
    #[field(name = "mZoneUnitCtrl", kind = "cResPathEx[3]")]
    pub zone_unit_ctrl: Array<ResPathId, 3>,
    #[field(name = "mZoneStatus")]
    pub zone_status: ResPathId,
}

/// Version 19's members: the grid, the areas and the persistent area.
#[derive(FieldTable)]
#[field_table(record = "rStageJoint")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Joint {
    #[field(record)]
    pub param: JointParam,
    #[field(
        name = "mpArrayInfo",
        kind = "Info[count]",
        member_offset = 0x98,
        elements
    )]
    pub infos: List<JointInfo>,
    /// `mPersistentInfo`, at the member offset 0xa8.
    #[field(record)]
    pub persistent_info: JointInfo,
}

/// `rStageJoint::Param`: the grid's origin, its cell size and its areas.
#[derive(FieldTable)]
#[field_table(record = "rStageJoint::Param")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct JointParam {
    #[field(name = "mStartX", member_offset = 0x8)]
    pub start_x: F32,
    #[field(name = "mStartZ", member_offset = 0xc)]
    pub start_z: F32,
    #[field(name = "mDeltaX", member_offset = 0x10)]
    pub delta_x: F32,
    #[field(name = "mDeltaZ", member_offset = 0x14)]
    pub delta_z: F32,
    #[field(name = "mAreaNumX", member_offset = 0x18)]
    pub area_num_x: u32,
    #[field(name = "mAreaNumZ", member_offset = 0x1c)]
    pub area_num_z: u32,
    /// `mpArea`, row by row: `mAreaNumZ` rows of `mAreaNumX` areas.
    #[field(
        name = "mpArea",
        kind = "s8[mAreaNumZ][mAreaNumX]",
        member_offset = 0x20
    )]
    #[br(parse_with = read_grid, args(area_num_x, area_num_z))]
    #[bw(assert(wide(area.len()) == u64::from(*area_num_x) * u64::from(*area_num_z), GRID))]
    pub area: Vec<i8>,
}

/// `rows` rows of `columns` bytes, refused when the rest of the file could not hold them.
#[binrw::parser(reader, endian)]
fn read_grid(columns: u32, rows: u32) -> BinResult<Vec<i8>> {
    let pos = position(reader)?;
    let len = u64::from(columns) * u64::from(rows);
    if stream_end(reader)?.saturating_sub(pos) < len {
        return Err(refused(pos, GRID));
    }
    (0..len)
        .map(|_| i8::read_options(reader, endian, ()))
        .collect()
}

/// `rStageJoint::Info`: one area's resources, the areas it joins and its zones.
#[derive(FieldTable)]
#[field_table(record = "rStageJoint::Info")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct JointInfo {
    #[field(name = "mModel", member_offset = 0x8)]
    pub model: Text,
    /// `mScrSbc[i]` and `mEffSbc[i]`, read in turn for each `i`.
    #[field(name = "mScrSbc, mEffSbc", member_offset = 0x48, elements = "Sbc")]
    pub sbc: Array<Sbc, 3>,
    #[field(name = "mLight", member_offset = 0x1c8)]
    pub light: Text,
    #[field(name = "mNaviMesh", member_offset = 0x208)]
    pub navi_mesh: Text,
    #[field(name = "mPlantTree", member_offset = 0x248)]
    pub plant_tree: Text,
    #[field(name = "mSndInfo", member_offset = 0x2c8)]
    pub snd_info: Text,
    #[field(name = "mJoint", kind = "s8[16]", member_offset = 0x308)]
    pub joint: [i8; JOINT_AREA_MAX],
    /// `mColor`'s `u32`.
    #[field(name = "mColor", member_offset = 0x318)]
    pub color: u32,
    #[field(name = "mEpv", member_offset = 0x288)]
    pub epv: Text,
    #[field(name = "mEpvIndexAlways", member_offset = 0x31c)]
    pub epv_index_always: i32,
    #[field(name = "mEpvIndexDay", member_offset = 0x320)]
    pub epv_index_day: i32,
    #[field(name = "mEpvIndexNight", member_offset = 0x324)]
    pub epv_index_night: i32,
    #[field(name = "mEfcColorZone", member_offset = 0x328)]
    pub efc_color_zone: ResPathId,
    #[field(name = "mEfcCtrlZone", member_offset = 0x330)]
    pub efc_ctrl_zone: ResPathId,
    #[field(name = "mIndoorZoneScr", member_offset = 0x338)]
    pub indoor_zone_scr: ResPathId,
    #[field(name = "mIndoorZoneEfc", member_offset = 0x340)]
    pub indoor_zone_efc: ResPathId,
    #[field(name = "mLightAndFogZone", member_offset = 0x348)]
    pub light_and_fog_zone: ResPathId,
    #[field(name = "mZoneUnitCtrl", kind = "cResPathEx[3]", member_offset = 0x350)]
    pub zone_unit_ctrl: Array<ResPathId, 3>,
    #[field(name = "mZoneStatus", member_offset = 0x368)]
    pub zone_status: ResPathId,
    /// `mComment`, read through a 256-byte buffer.
    #[field(name = "mComment", member_offset = 0x370)]
    pub comment: Text,
}
