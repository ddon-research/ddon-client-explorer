//! rEditStageParam (`.esp`): the stages the edit mode offers, each with its scene's resources,
//! the player's start, its weather and its effect provider indices, and the lists of stages it
//! groups them into.
//!
//! `rEditStageParam::load` (`rEditStageParam.cpp`) reads, through an `MtDataReader`: the magic
//! `esp\0` and the version (`u32` each; the season 2 build loads version 12 and refuses
//! another), then a `u32` count of `rEditStageParam::Info` ([`Info`], `Info::load`) and a `u32`
//! count of `rEditStageParam::List` ([`List`], `List::load`, `rEditStageParam.h`: eight `s8`).
//! `rEditStageParam::save` writes the same values in the same order; a string is read to its
//! NUL into a 64-byte buffer (`readString`) and written to its NUL (`writeString`).
//!
//! The writer computes both counts from the records it holds. No value is a pointer, so the PC
//! and PS4 layouts are the same bytes.

use crate::Text;
use crate::core::model;
use crate::core::{FieldTable, FieldType, Ps4Route, ReadContext, Rest, resource};
use crate::dti::ResPathId;
use crate::tbl2::types::{Array, F32, List};
use binrw::binrw;

/// `rEditStageParam::List::LIST_TBL_NUM`: the stages a list holds.
pub const LIST_TBL_NUM: usize = 8;

/// An edit stage file: the magic, then the version that selects its layout.
#[resource(
    class = "rEditStageParam",
    ext = "esp",
    magic = 0x0070_7365_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rEditStageParam")]
pub enum EditStageParam {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 12u32)]
    V12(Params),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl EditStageParam {
    /// The stages and lists, for a file of the version with a layout.
    pub const fn params(&self) -> Option<&Params> {
        match self {
            Self::V12(params) => Some(params),
            Self::Unknown { .. } => None,
        }
    }
}

/// Version 12's members: the stages, then the lists.
#[derive(FieldTable)]
#[field_table(record = "rEditStageParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    #[field(
        name = "mpArrayInfo",
        kind = "Info[count]",
        member_offset = 0x70,
        elements
    )]
    pub infos: List<Info>,
    #[field(
        name = "mpArrayList",
        kind = "List[count]",
        member_offset = 0x80,
        elements
    )]
    pub lists: List<StageList>,
}

/// `rEditStageParam::Info`: one stage the edit mode offers.
#[derive(FieldTable)]
#[field_table(record = "rEditStageParam::Info")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    #[field(name = "mModelSdl", member_offset = 0x8)]
    pub model_sdl: Text,
    #[field(name = "mFilterSdl", member_offset = 0x48)]
    pub filter_sdl: Text,
    #[field(name = "mLightSdl", member_offset = 0x88)]
    pub light_sdl: Text,
    #[field(name = "mOmListSdl", member_offset = 0xc8)]
    pub om_list_sdl: Text,
    #[field(name = "mReverb", member_offset = 0x108)]
    pub reverb: u32,
    #[field(name = "mPlPos", kind = "vector3", member_offset = 0x110)]
    pub pl_pos: Array<F32, 3>,
    #[field(name = "mPlRotY", member_offset = 0x120)]
    pub pl_rot_y: F32,
    #[field(name = "mWeatherStageInfo", member_offset = 0x124)]
    pub weather_stage_info: Text,
    #[field(name = "mWeatherParamInfo", member_offset = 0x164)]
    pub weather_param_info: Text,
    #[field(name = "mWeatherData", member_offset = 0x1a8, elements = "WeatherData")]
    pub weather_data: Array<WeatherData, 2>,
    #[field(name = "mpSkyWep", member_offset = 0x1d8)]
    pub sky_wep: ResPathId,
    #[field(name = "mpRoomWep", member_offset = 0x1e0)]
    pub room_wep: ResPathId,
    #[field(name = "mpEpv", member_offset = 0x1e8)]
    pub epv: ResPathId,
    #[field(name = "mEpvIndexAlways", member_offset = 0x1f0)]
    pub epv_index_always: i32,
    #[field(name = "mEpvIndexDay", member_offset = 0x1f4)]
    pub epv_index_day: i32,
    #[field(name = "mEpvIndexNight", member_offset = 0x1f8)]
    pub epv_index_night: i32,
    #[field(name = "mFlag", member_offset = 0x1fc)]
    pub flag: u32,
}

/// `rEditStageParam::Info::WeatherData`: a weather and the time it starts.
#[derive(FieldTable)]
#[field_table(record = "rEditStageParam::Info::WeatherData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct WeatherData {
    #[field(name = "mWeatherID", member_offset = 0x8)]
    pub weather_id: u32,
    #[field(name = "mHour", member_offset = 0xc)]
    pub hour: u32,
    #[field(name = "mMinite", member_offset = 0x10)]
    pub minite: u32,
}

/// `rEditStageParam::List`: one list's entries; `getStageListNum` counts them up to the first
/// negative one.
#[derive(FieldTable)]
#[field_table(record = "rEditStageParam::List")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct StageList {
    #[field(name = "mListTbl", kind = "s8[8]", member_offset = 0x8)]
    pub list_tbl: [i8; LIST_TBL_NUM],
}

impl FieldType for WeatherData {
    fn kind(_: ReadContext) -> &'static str {
        "u32[3]"
    }

    fn width(_: ReadContext) -> Option<usize> {
        Some(12)
    }
}
