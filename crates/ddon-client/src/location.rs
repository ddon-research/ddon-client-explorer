//! rLocationData (`.lcd`): a stage's named locations, each a point with a radius, an angle and
//! a range, the message that names it, its type, its warp point and whether it is a safe zone.
//!
//! `rLocationData::load` (`rLocationData.cpp`) reads, through an `MtDataReader`: the magic
//! `lcd\0` and the version (`u32` each; the season 2 build loads version 16 and refuses
//! another), a `u32` count, then each `rLocationData::Data` by `Data::load`: `mPos` by
//! `readV3`, `mRadius`, `mAngle` and `mRange` (`f32`), `mMessageNo` and `mType` (`u16`),
//! `mWarpPointId` (`u32`) and `mSafeZone` (a bool, one byte). `mVersion` is not read.
//!
//! The class has no save; the writer writes the load's reads in their order and computes the
//! count from the records it holds. No value is a pointer, so the PC and PS4 layouts are the
//! same bytes.

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, resource};
use crate::tbl2::types::{Array, Bool, F32, List};
use binrw::binrw;

/// A location file: the magic, then the version that selects its layout.
#[resource(
    class = "rLocationData",
    ext = "lcd",
    magic = 0x0064_636c_u32,
    ps4 = Ps4Route::Same,
    season2 = V16
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rLocationData")]
pub enum LocationData {
    /// The version the season 2 build loads.
    #[brw(magic = 16u32)]
    V16(Locations),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl LocationData {
    /// The locations, for a file of the version with a layout.
    pub const fn locations(&self) -> Option<&Locations> {
        match self {
            Self::V16(locations) => Some(locations),
            Self::Unknown { .. } => None,
        }
    }
}

/// Version 16's members: the locations.
#[derive(FieldTable)]
#[field_table(record = "rLocationData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Locations {
    #[field(name = "mpArray", kind = "Data[count]", member_offset = 0x70, elements)]
    pub data: List<Data>,
}

/// `rLocationData::Data`: one location.
#[derive(FieldTable)]
#[field_table(record = "rLocationData::Data")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Data {
    #[field(name = "mPos", kind = "vector3", member_offset = 0x10)]
    pub pos: Array<F32, 3>,
    #[field(name = "mRadius", member_offset = 0x20)]
    pub radius: F32,
    #[field(name = "mAngle", member_offset = 0x24)]
    pub angle: F32,
    #[field(name = "mRange", member_offset = 0x28)]
    pub range: F32,
    #[field(name = "mMessageNo", member_offset = 0x2c)]
    pub message_no: u16,
    #[field(name = "mType", member_offset = 0x2e)]
    pub kind: u16,
    #[field(name = "mWarpPointId", member_offset = 0x30)]
    pub warp_point_id: u32,
    #[field(name = "mSafeZone", member_offset = 0x34)]
    pub safe_zone: Bool,
}
