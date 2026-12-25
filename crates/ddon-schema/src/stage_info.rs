//! rStageInfo (`.sti`): the stage's hub, its number and the resources it is built from.
//!
//! `rStageInfo::load` (`rStageInfo.cpp`) reads, through an `MtDataReader`, every value by
//! `nDDOIO::readData`: the magic `sti\0` and `DATA_VERSION` (81, `u32` each), then `mStageNo`
//! and the members in the order [`Info`] holds them. A resource reference (`cResource*` or
//! `res_ptr<T>`) is its class's name to a NUL and, when that is not empty, its path to a NUL;
//! an `MtVector3` is three `f32`s, a `bool` one byte, `mAnotherMapName` a string to its NUL.
//! `rStageInfo::save` writes the same values in the same order. No value is a pointer, so the
//! PC and PS4 layouts are the same bytes.

use crate::Text;
use crate::core::model;
use crate::core::{FieldTable, FieldType, Ps4Route, ReadContext, Rest, resource};
use crate::dti::{ResourcePath, type_id_of_class};
use crate::tbl2::types::{Array, Bool, F32, ResPtr, ResourceRef};
use binrw::binrw;

/// A stage info file: the magic, then the version that selects its layout.
#[resource(
    class = "rStageInfo",
    ext = "sti",
    magic = 0x0069_7473_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rStageInfo")]
pub enum StageInfo {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 81u32)]
    V81(Box<Info>),
    /// `DATA_VERSION`, the version the season 1 build loads (`rStageInfo::load`).
    #[field(skip)]
    #[builds(from = 01010004, to = 01020003)]
    #[brw(magic = 74u32)]
    V74(Box<InfoV74>),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl StageInfo {
    /// Projects any known stage info version into the canonical [`Info`] model, returning `None`
    /// for [`Self::Unknown`].
    pub fn to_info(self) -> Option<Info> {
        match self {
            Self::V81(info) => Some(*info),
            Self::V74(info) => Some(info.to_v81()),
            Self::Unknown { .. } => None,
        }
    }
}

/// Version 74's members: identical to [`Info`] without the trailing `mAnotherMapName`.
#[derive(FieldTable)]
#[field_table(record = "rStageInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct InfoV74 {
    #[field(name = "mStageNo")]
    pub stage_no: i32,
    #[field(name = "mprModel")]
    pub model: ResPtr,
    #[field(name = "mprFilter")]
    pub filter: ResPtr,
    #[field(name = "mprScrSbc, mprEffSbc")]
    pub sbc: Array<Sbc, 3>,
    #[field(name = "mprNaviMesh")]
    pub navi_mesh: ResPtr,
    #[field(name = "mprWayPoint")]
    pub way_point: ResPtr,
    #[field(name = "mprOCC")]
    pub occ: ResPtr,
    #[field(name = "mprStartPos")]
    pub start_pos: ResPtr,
    #[field(name = "mprCmrPrmLstFld")]
    pub cmr_prm_lst_fld: ResPtr,
    #[field(name = "mprCmrPrmLstEvt")]
    pub cmr_prm_lst_evt: ResPtr,
    #[field(name = "mPos", kind = "vector3")]
    pub pos: Array<F32, 3>,
    #[field(name = "mAng")]
    pub ang: F32,
    #[field(name = "mSceLoadFlag")]
    pub sce_load_flag: u32,
    #[field(name = "mFlag")]
    pub flag: u32,
    #[field(name = "mpWeatherStageInfo")]
    pub weather_stage_info: ResPtr,
    #[field(name = "mpWeatherParamInfoTbl")]
    pub weather_param_info_tbl: ResPtr,
    #[field(name = "mpWeatherParamEfcInfo")]
    pub weather_param_efc_info: ResPtr,
    #[field(name = "mpWep")]
    pub wep: ResPtr,
    #[field(name = "mpStageLightSchdl")]
    pub stage_light_schdl: ResPtr,
    #[field(name = "mprEpv")]
    pub epv: ResPtr,
    #[field(name = "mEpvIndexAlways")]
    pub epv_index_always: i32,
    #[field(name = "mEpvIndexDay")]
    pub epv_index_day: i32,
    #[field(name = "mEpvIndexNight")]
    pub epv_index_night: i32,
    #[field(name = "mpZoneList")]
    pub zone_list: Array<ResPtr, 4>,
    #[field(name = "mpZoneIndoorScr")]
    pub zone_indoor_scr: ResPtr,
    #[field(name = "mpZoneIndoorEfc")]
    pub zone_indoor_efc: ResPtr,
    #[field(name = "mDayNightLightChgFrame")]
    pub day_night_light_chg_frame: F32,
    #[field(name = "mDayNightFogChgFrame")]
    pub day_night_fog_chg_frame: F32,
    #[field(name = "mSkyInfiniteLightGroupType")]
    pub sky_infinite_light_group_type: i32,
    #[field(name = "mpZoneUnitCtrl")]
    pub zone_unit_ctrl: Array<ResPtr, 3>,
    #[field(name = "mpZoneStatus")]
    pub zone_status: ResPtr,
    #[field(name = "mprSoundZone")]
    pub sound_zone: Array<ResPtr, 3>,
    #[field(name = "mEqLength")]
    pub eq_length: Array<F32, 4>,
    #[field(name = "mprSoundInfo")]
    pub sound_info: ResPtr,
    #[field(name = "mprEffectSchdl")]
    pub effect_schdl: ResPtr,
    #[field(name = "mprLanternSchdl")]
    pub lantern_schdl: ResPtr,
    #[field(name = "mIsCraftStage")]
    pub is_craft_stage: Bool,
    #[field(name = "mprLocation")]
    pub location: ResPtr,
    #[field(name = "mGrassVisiblePercentMulValue")]
    pub grass_visible_percent_mul_value: F32,
    #[field(name = "mGrassFadeBeginDistance")]
    pub grass_fade_begin_distance: F32,
    #[field(name = "mGrassFadeEndDistance")]
    pub grass_fade_end_distance: F32,
    #[field(name = "mPerformanceFlag")]
    pub performance_flag: u16,
}

impl InfoV74 {
    /// Widens version 74 into [`Info`] (version 81), setting `another_map_name` to an empty
    /// string.
    pub fn to_v81(self) -> Info {
        Info {
            stage_no: self.stage_no,
            model: self.model,
            filter: self.filter,
            sbc: self.sbc,
            navi_mesh: self.navi_mesh,
            way_point: self.way_point,
            occ: self.occ,
            start_pos: self.start_pos,
            cmr_prm_lst_fld: self.cmr_prm_lst_fld,
            cmr_prm_lst_evt: self.cmr_prm_lst_evt,
            pos: self.pos,
            ang: self.ang,
            sce_load_flag: self.sce_load_flag,
            flag: self.flag,
            weather_stage_info: self.weather_stage_info,
            weather_param_info_tbl: self.weather_param_info_tbl,
            weather_param_efc_info: self.weather_param_efc_info,
            wep: self.wep,
            stage_light_schdl: self.stage_light_schdl,
            epv: self.epv,
            epv_index_always: self.epv_index_always,
            epv_index_day: self.epv_index_day,
            epv_index_night: self.epv_index_night,
            zone_list: self.zone_list,
            zone_indoor_scr: self.zone_indoor_scr,
            zone_indoor_efc: self.zone_indoor_efc,
            day_night_light_chg_frame: self.day_night_light_chg_frame,
            day_night_fog_chg_frame: self.day_night_fog_chg_frame,
            sky_infinite_light_group_type: self.sky_infinite_light_group_type,
            zone_unit_ctrl: self.zone_unit_ctrl,
            zone_status: self.zone_status,
            sound_zone: self.sound_zone,
            eq_length: self.eq_length,
            sound_info: self.sound_info,
            effect_schdl: self.effect_schdl,
            lantern_schdl: self.lantern_schdl,
            is_craft_stage: self.is_craft_stage,
            location: self.location,
            grass_visible_percent_mul_value: self.grass_visible_percent_mul_value,
            grass_fade_begin_distance: self.grass_fade_begin_distance,
            grass_fade_end_distance: self.grass_fade_end_distance,
            performance_flag: self.performance_flag,
            another_map_name: Text::from(""),
        }
    }
}

/// Version 81's members, in the load's order; each member's offset is its offset in the class
/// in memory.
#[derive(FieldTable)]
#[field_table(record = "rStageInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    #[field(name = "mStageNo", member_offset = 0x70)]
    pub stage_no: i32,
    #[field(name = "mprModel", member_offset = 0x78)]
    pub model: ResPtr,
    #[field(name = "mprFilter", member_offset = 0x80)]
    pub filter: ResPtr,
    /// `mprScrSbc[i]` and `mprEffSbc[i]`, read in turn for each `i`.
    #[field(name = "mprScrSbc, mprEffSbc", member_offset = 0x88)]
    pub sbc: Array<Sbc, 3>,
    #[field(name = "mprNaviMesh", member_offset = 0xb8)]
    pub navi_mesh: ResPtr,
    #[field(name = "mprWayPoint", member_offset = 0xc0)]
    pub way_point: ResPtr,
    #[field(name = "mprOCC", member_offset = 0xc8)]
    pub occ: ResPtr,
    #[field(name = "mprStartPos", member_offset = 0xd0)]
    pub start_pos: ResPtr,
    #[field(name = "mprCmrPrmLstFld", member_offset = 0xd8)]
    pub cmr_prm_lst_fld: ResPtr,
    #[field(name = "mprCmrPrmLstEvt", member_offset = 0xe0)]
    pub cmr_prm_lst_evt: ResPtr,
    #[field(name = "mPos", kind = "vector3", member_offset = 0xf0)]
    pub pos: Array<F32, 3>,
    #[field(name = "mAng", member_offset = 0x100)]
    pub ang: F32,
    #[field(name = "mSceLoadFlag", member_offset = 0x110)]
    pub sce_load_flag: u32,
    #[field(name = "mFlag", member_offset = 0x104)]
    pub flag: u32,
    #[field(name = "mpWeatherStageInfo", member_offset = 0x180)]
    pub weather_stage_info: ResPtr,
    #[field(name = "mpWeatherParamInfoTbl", member_offset = 0x188)]
    pub weather_param_info_tbl: ResPtr,
    #[field(name = "mpWeatherParamEfcInfo", member_offset = 0x1c8)]
    pub weather_param_efc_info: ResPtr,
    #[field(name = "mpWep", member_offset = 0x1d0)]
    pub wep: ResPtr,
    #[field(name = "mpStageLightSchdl", member_offset = 0x190)]
    pub stage_light_schdl: ResPtr,
    #[field(name = "mprEpv", member_offset = 0x1d8)]
    pub epv: ResPtr,
    #[field(name = "mEpvIndexAlways", member_offset = 0x1e0)]
    pub epv_index_always: i32,
    #[field(name = "mEpvIndexDay", member_offset = 0x1e4)]
    pub epv_index_day: i32,
    #[field(name = "mEpvIndexNight", member_offset = 0x1e8)]
    pub epv_index_night: i32,
    #[field(name = "mpZoneList", member_offset = 0x198)]
    pub zone_list: Array<ResPtr, 4>,
    #[field(name = "mpZoneIndoorScr", member_offset = 0x1b8)]
    pub zone_indoor_scr: ResPtr,
    #[field(name = "mpZoneIndoorEfc", member_offset = 0x1c0)]
    pub zone_indoor_efc: ResPtr,
    #[field(name = "mDayNightLightChgFrame", member_offset = 0x108)]
    pub day_night_light_chg_frame: F32,
    #[field(name = "mDayNightFogChgFrame", member_offset = 0x10c)]
    pub day_night_fog_chg_frame: F32,
    #[field(name = "mSkyInfiniteLightGroupType", member_offset = 0x1ec)]
    pub sky_infinite_light_group_type: i32,
    #[field(name = "mpZoneUnitCtrl", member_offset = 0x1f0)]
    pub zone_unit_ctrl: Array<ResPtr, 3>,
    #[field(name = "mpZoneStatus", member_offset = 0x208)]
    pub zone_status: ResPtr,
    #[field(name = "mprSoundZone", member_offset = 0x120)]
    pub sound_zone: Array<ResPtr, 3>,
    #[field(name = "mEqLength", member_offset = 0x138)]
    pub eq_length: Array<F32, 4>,
    #[field(name = "mprSoundInfo", member_offset = 0x148)]
    pub sound_info: ResPtr,
    #[field(name = "mprEffectSchdl", member_offset = 0x168)]
    pub effect_schdl: ResPtr,
    #[field(name = "mprLanternSchdl", member_offset = 0x170)]
    pub lantern_schdl: ResPtr,
    #[field(name = "mIsCraftStage", member_offset = 0x150)]
    pub is_craft_stage: Bool,
    #[field(name = "mprLocation", member_offset = 0x178)]
    pub location: ResPtr,
    #[field(name = "mGrassVisiblePercentMulValue", member_offset = 0x114)]
    pub grass_visible_percent_mul_value: F32,
    #[field(name = "mGrassFadeBeginDistance", member_offset = 0x118)]
    pub grass_fade_begin_distance: F32,
    #[field(name = "mGrassFadeEndDistance", member_offset = 0x11c)]
    pub grass_fade_end_distance: F32,
    #[field(name = "mPerformanceFlag", member_offset = 0x162)]
    pub performance_flag: u16,
    #[field(name = "mAnotherMapName", member_offset = 0x151)]
    pub another_map_name: Text,
}

/// One turn of the load's loop over the collision meshes: `mprScrSbc[i]`, then `mprEffSbc[i]`.
#[derive(FieldTable)]
#[field_table(record = "rStageInfo mprScrSbc, mprEffSbc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sbc {
    #[field(name = "mprScrSbc")]
    pub scr: ResPtr,
    #[field(name = "mprEffSbc")]
    pub eff: ResPtr,
}

impl FieldType for Sbc {
    fn kind(_: ReadContext) -> &'static str {
        "resource pair"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}

/// A resource the stage info names, with the member that names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reference<'a> {
    /// The member, with its index for an array (`mprScrSbc[1]`).
    pub member: &'static str,
    /// The class's name and the path.
    pub resource: &'a ResourceRef,
}

impl Reference<'_> {
    /// The resource as its class's DTI id and its path, `None` for a class the DTI table does
    /// not name.
    pub fn resource_path(&self) -> Option<ResourcePath> {
        let class = std::str::from_utf8(self.resource.class.as_bytes()).ok()?;
        Some(ResourcePath {
            type_id: type_id_of_class(class)?,
            path: self.resource.path.clone(),
        })
    }
}

impl Info {
    /// Every resource reference the file sets, in the load's order.
    pub fn references(&self) -> Vec<Reference<'_>> {
        let refs = StageInfoRefs {
            model: &self.model,
            filter: &self.filter,
            sbc: &self.sbc,
            navi_mesh: &self.navi_mesh,
            way_point: &self.way_point,
            occ: &self.occ,
            start_pos: &self.start_pos,
            cmr_prm_lst_fld: &self.cmr_prm_lst_fld,
            cmr_prm_lst_evt: &self.cmr_prm_lst_evt,
            weather_stage_info: &self.weather_stage_info,
            weather_param_info_tbl: &self.weather_param_info_tbl,
            weather_param_efc_info: &self.weather_param_efc_info,
            wep: &self.wep,
            stage_light_schdl: &self.stage_light_schdl,
            epv: &self.epv,
            zone_list: &self.zone_list,
            zone_indoor_scr: &self.zone_indoor_scr,
            zone_indoor_efc: &self.zone_indoor_efc,
            zone_unit_ctrl: &self.zone_unit_ctrl,
            zone_status: &self.zone_status,
            sound_zone: &self.sound_zone,
            sound_info: &self.sound_info,
            effect_schdl: &self.effect_schdl,
            lantern_schdl: &self.lantern_schdl,
            location: &self.location,
        };
        refs.collect()
    }
}

impl InfoV74 {
    /// Every resource reference the file sets, in the load's order.
    pub fn references(&self) -> Vec<Reference<'_>> {
        let refs = StageInfoRefs {
            model: &self.model,
            filter: &self.filter,
            sbc: &self.sbc,
            navi_mesh: &self.navi_mesh,
            way_point: &self.way_point,
            occ: &self.occ,
            start_pos: &self.start_pos,
            cmr_prm_lst_fld: &self.cmr_prm_lst_fld,
            cmr_prm_lst_evt: &self.cmr_prm_lst_evt,
            weather_stage_info: &self.weather_stage_info,
            weather_param_info_tbl: &self.weather_param_info_tbl,
            weather_param_efc_info: &self.weather_param_efc_info,
            wep: &self.wep,
            stage_light_schdl: &self.stage_light_schdl,
            epv: &self.epv,
            zone_list: &self.zone_list,
            zone_indoor_scr: &self.zone_indoor_scr,
            zone_indoor_efc: &self.zone_indoor_efc,
            zone_unit_ctrl: &self.zone_unit_ctrl,
            zone_status: &self.zone_status,
            sound_zone: &self.sound_zone,
            sound_info: &self.sound_info,
            effect_schdl: &self.effect_schdl,
            lantern_schdl: &self.lantern_schdl,
            location: &self.location,
        };
        refs.collect()
    }
}

struct StageInfoRefs<'a> {
    model: &'a ResPtr,
    filter: &'a ResPtr,
    sbc: &'a Array<Sbc, 3>,
    navi_mesh: &'a ResPtr,
    way_point: &'a ResPtr,
    occ: &'a ResPtr,
    start_pos: &'a ResPtr,
    cmr_prm_lst_fld: &'a ResPtr,
    cmr_prm_lst_evt: &'a ResPtr,
    weather_stage_info: &'a ResPtr,
    weather_param_info_tbl: &'a ResPtr,
    weather_param_efc_info: &'a ResPtr,
    wep: &'a ResPtr,
    stage_light_schdl: &'a ResPtr,
    epv: &'a ResPtr,
    zone_list: &'a Array<ResPtr, 4>,
    zone_indoor_scr: &'a ResPtr,
    zone_indoor_efc: &'a ResPtr,
    zone_unit_ctrl: &'a Array<ResPtr, 3>,
    zone_status: &'a ResPtr,
    sound_zone: &'a Array<ResPtr, 3>,
    sound_info: &'a ResPtr,
    effect_schdl: &'a ResPtr,
    lantern_schdl: &'a ResPtr,
    location: &'a ResPtr,
}

impl<'a> StageInfoRefs<'a> {
    fn collect(&self) -> Vec<Reference<'a>> {
        let [sbc0, sbc1, sbc2] = &self.sbc.0;
        let [zone0, zone1, zone2, zone3] = &self.zone_list.0;
        let [ctrl0, ctrl1, ctrl2] = &self.zone_unit_ctrl.0;
        let [sound0, sound1, sound2] = &self.sound_zone.0;
        let members: [(&'static str, &ResPtr); 37] = [
            ("mprModel", self.model),
            ("mprFilter", self.filter),
            ("mprScrSbc[0]", &sbc0.scr),
            ("mprEffSbc[0]", &sbc0.eff),
            ("mprScrSbc[1]", &sbc1.scr),
            ("mprEffSbc[1]", &sbc1.eff),
            ("mprScrSbc[2]", &sbc2.scr),
            ("mprEffSbc[2]", &sbc2.eff),
            ("mprNaviMesh", self.navi_mesh),
            ("mprWayPoint", self.way_point),
            ("mprOCC", self.occ),
            ("mprStartPos", self.start_pos),
            ("mprCmrPrmLstFld", self.cmr_prm_lst_fld),
            ("mprCmrPrmLstEvt", self.cmr_prm_lst_evt),
            ("mpWeatherStageInfo", self.weather_stage_info),
            ("mpWeatherParamInfoTbl", self.weather_param_info_tbl),
            ("mpWeatherParamEfcInfo", self.weather_param_efc_info),
            ("mpWep", self.wep),
            ("mpStageLightSchdl", self.stage_light_schdl),
            ("mprEpv", self.epv),
            ("mpZoneList[0]", zone0),
            ("mpZoneList[1]", zone1),
            ("mpZoneList[2]", zone2),
            ("mpZoneList[3]", zone3),
            ("mpZoneIndoorScr", self.zone_indoor_scr),
            ("mpZoneIndoorEfc", self.zone_indoor_efc),
            ("mpZoneUnitCtrl[0]", ctrl0),
            ("mpZoneUnitCtrl[1]", ctrl1),
            ("mpZoneUnitCtrl[2]", ctrl2),
            ("mpZoneStatus", self.zone_status),
            ("mprSoundZone[0]", sound0),
            ("mprSoundZone[1]", sound1),
            ("mprSoundZone[2]", sound2),
            ("mprSoundInfo", self.sound_info),
            ("mprEffectSchdl", self.effect_schdl),
            ("mprLanternSchdl", self.lantern_schdl),
            ("mprLocation", self.location),
        ];
        members
            .into_iter()
            .filter_map(|(member, pointer)| {
                pointer
                    .0
                    .as_ref()
                    .map(|resource| Reference { member, resource })
            })
            .collect()
    }
}
