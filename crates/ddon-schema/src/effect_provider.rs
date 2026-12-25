//! rEffectProvider (`.epv`): which effects a unit plays and how, 1,882 loose files on the PC
//! client.
//!
//! `rEffectProvider::load` reads, through an `MtDataReader` and `nDDOIO::readData`: the magic
//! `epv\0` and `EP_VERSION` (20), then three counted lists. The effect indices, each a counted
//! list of `EffectElement`s: the release version, `EFC_LIST_MAX` (8) rEffectList paths and
//! `EFC_2D_MAX` (1) 2D path (each `readData(r, path, 64)`, a string to its NUL), the resource
//! and effect types and the `EffectParam`'s values (a `bool` as a `u32` 0 or 1,
//! `mWeatherOnBit` a `cBitSet<32>`); the motion-synchronised effects (`EffectMotSyncParam`);
//! the events (`EffectEventParam`). `rEffectProvider::save` writes the same values in the same
//! order. Every read is one of [`crate::tbl2::types`]'s values; no value is a pointer, so the
//! PC and PS4 layouts are the same bytes.

use crate::Text;
use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, resource};
use crate::tbl2::types::{Array, Bool32, F32, List, Words};
use binrw::binrw;
use std::borrow::Cow;

/// An effect provider file: the magic, then the version that selects its layout.
#[resource(
    class = "rEffectProvider",
    ext = "epv",
    magic = 0x0076_7065_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rEffectProvider")]
pub enum EffectProvider {
    /// `EP_VERSION`, the version the season 2 build loads.
    #[brw(magic = 20u32)]
    V20(Info),
    /// `EP_VERSION`, the version the season 1 build loads (`rEffectProvider::load`).
    #[field(skip)]
    #[builds(from = 01010004, to = 01020003)]
    #[brw(magic = 16u32)]
    V16(InfoV16),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl EffectProvider {
    /// Projects this provider into version 20's canonical [`Info`] representation; `None` for an
    /// unknown version.
    pub fn to_info(&self) -> Option<Cow<'_, Info>> {
        match self {
            Self::V20(info) => Some(Cow::Borrowed(info)),
            Self::V16(info) => Some(Cow::Owned(info.to_v20())),
            Self::Unknown { .. } => None,
        }
    }
}

/// Version 16's `mInfo`: the three lists.
#[derive(FieldTable)]
#[field_table(record = "rEffectProvider")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct InfoV16 {
    #[field(name = "mInfo.mpEffectIndex", elements)]
    pub effect_indices: List<EffectIndexV16>,
    #[field(name = "mInfo.mpMotSyncList", elements)]
    pub mot_syncs: List<EffectMotSyncParam>,
    #[field(name = "mInfo.mpEventList", elements)]
    pub events: List<EffectEventParam>,
}

impl InfoV16 {
    /// Projects version 16's `mInfo` into version 20's canonical [`Info`] representation.
    pub fn to_v20(&self) -> Info {
        Info {
            effect_indices: List(
                self.effect_indices
                    .0
                    .iter()
                    .map(EffectIndexV16::to_v20)
                    .collect(),
            ),
            mot_syncs: self.mot_syncs.clone(),
            events: self.events.clone(),
        }
    }
}

/// `EffectIndex` in version 16: its elements.
#[derive(FieldTable)]
#[field_table(record = "rEffectProvider::EffectIndex")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct EffectIndexV16 {
    #[field(name = "mpEffectElement:mEffectElementNum", elements)]
    pub elements: List<EffectElementV16>,
}

impl EffectIndexV16 {
    /// Projects this version 16 index into version 20's [`EffectIndex`].
    pub fn to_v20(&self) -> EffectIndex {
        EffectIndex {
            elements: List(
                self.elements
                    .0
                    .iter()
                    .map(EffectElementV16::to_v20)
                    .collect(),
            ),
        }
    }
}

/// `EffectElement` in version 16: adds `rDDOProjectionTexture` and trailing `u32[24]` words,
/// omitting `mFinishFadeOutFrame`.
#[derive(FieldTable)]
#[field_table(record = "rEffectProvider::EffectElement")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct EffectElementV16 {
    #[field(name = "EffectReleaseVer")]
    pub effect_release_ver: u32,
    #[field(name = "mpEffectList", kind = "string[8]")]
    pub effect_lists: Array<Text, 8>,
    #[field(name = "mpEffect2D[0]")]
    pub effect_2d: Text,
    #[field(name = "mpProjectionTexture[0]")]
    pub projection_texture: Text,
    #[field(name = "mResourceType")]
    pub resource_type: u32,
    #[field(name = "mEffectType")]
    pub effect_type: u32,
    #[field(name = "mEffectParam.mSetType")]
    pub set_type: u32,
    #[field(name = "mEffectParam.mEndType")]
    pub end_type: u32,
    #[field(name = "mEffectParam.mGroupFlag")]
    pub group_flag: u32,
    #[field(name = "mEffectParam.mMaterialFlag")]
    pub material_flag: u32,
    #[field(name = "mEffectParam.mPosition", kind = "vector3")]
    pub position: Array<F32, 3>,
    #[field(name = "mEffectParam.mCamOfs", kind = "vector3")]
    pub cam_ofs: Array<F32, 3>,
    #[field(name = "mEffectParam.mDirection", kind = "vector3")]
    pub direction: Array<F32, 3>,
    #[field(name = "mEffectParam.mDirectionAmp", kind = "vector3")]
    pub direction_amp: Array<F32, 3>,
    #[field(name = "mEffectParam.mAxisType")]
    pub axis_type: u32,
    #[field(name = "mEffectParam.mOrder")]
    pub order: u32,
    #[field(name = "mEffectParam.mParentNo")]
    pub parent_no: u32,
    #[field(name = "mEffectParam.mJointNo")]
    pub joint_no: u32,
    #[field(name = "mEffectParam.mPosType")]
    pub pos_type: u32,
    #[field(name = "mEffectParam.mRotType")]
    pub rot_type: u32,
    #[field(name = "mEffectParam.mDefaultColor")]
    pub default_color: u32,
    #[field(name = "mEffectParam.mDefaultColorRate")]
    pub default_color_rate: F32,
    #[field(name = "mEffectParam.mDefaultColorMode")]
    pub default_color_mode: u32,
    #[field(name = "mEffectParam.mAlphaScale")]
    pub alpha_scale: F32,
    #[field(name = "mEffectParam.mLightPriority")]
    pub light_priority: u32,
    #[field(name = "mEffectParam.mScale")]
    pub scale: F32,
    #[field(name = "mEffectParam.mScaleAmp")]
    pub scale_amp: F32,
    #[field(name = "mEffectParam.mDeltaTimeCoef")]
    pub delta_time_coef: F32,
    #[field(name = "mEffectParam.mIncidenceAngleEnable")]
    pub incidence_angle_enable: Bool32,
    #[field(name = "mEffectParam.mLandSetEnable")]
    pub land_set_enable: Bool32,
    #[field(name = "mEffectParam.mLandDirEnable")]
    pub land_dir_enable: Bool32,
    #[field(name = "mEffectParam.mOMMaterialEnable")]
    pub om_material_enable: Bool32,
    #[field(name = "mEffectParam.mBit4")]
    pub bit4_enable: Bool32,
    #[field(name = "mEffectParam.mZoneCorrectType")]
    pub zone_correct_type: u32,
    #[field(name = "mEffectParam.mLoopFrame")]
    pub loop_frame: u32,
    #[field(name = "mEffectParam.mE2DType")]
    pub e2d_type: u32,
    #[field(name = "mEffectParam.mLandLength")]
    pub land_length: F32,
    #[field(name = "mEffectParam.mCustomFlag")]
    pub custom_flag: u32,
    #[field(name = "mEffectParam.mParentRelationFlag")]
    pub parent_relation_flag: u32,
    #[field(name = "mEffectParam.mAdhesionDivideMax")]
    pub adhesion_divide_max: u32,
    #[field(name = "mEffectParam.mWeatherOnBit")]
    pub weather_on_bit: Words,
    #[field(name = "mEffectParam.mZoneOnBit")]
    pub zone_on_bit: u32,
    #[field(name = "mEffectParam.mQuakeType")]
    pub quake_type: u32,
    #[field(name = "mEffectParam.mCreateCost")]
    pub create_cost: u32,
    #[field(name = "mEffectParam.mBitWords", kind = "u32[24]")]
    pub bit_words: Array<u32, 24>,
}

impl EffectElementV16 {
    /// Projects this version 16 element into version 20's [`EffectElement`], defaulting
    /// `mFinishFadeOutFrame` to `0.0` and omitting `projection_texture`, `bit4_enable`, and
    /// `bit_words`.
    pub fn to_v20(&self) -> EffectElement {
        EffectElement {
            effect_release_ver: self.effect_release_ver,
            effect_lists: self.effect_lists.clone(),
            effect_2d: self.effect_2d.clone(),
            resource_type: self.resource_type,
            effect_type: self.effect_type,
            set_type: self.set_type,
            end_type: self.end_type,
            group_flag: self.group_flag,
            material_flag: self.material_flag,
            position: self.position,
            cam_ofs: self.cam_ofs,
            direction: self.direction,
            direction_amp: self.direction_amp,
            axis_type: self.axis_type,
            order: self.order,
            parent_no: self.parent_no,
            joint_no: self.joint_no,
            pos_type: self.pos_type,
            rot_type: self.rot_type,
            default_color: self.default_color,
            default_color_rate: self.default_color_rate,
            default_color_mode: self.default_color_mode,
            alpha_scale: self.alpha_scale,
            light_priority: self.light_priority,
            scale: self.scale,
            scale_amp: self.scale_amp,
            delta_time_coef: self.delta_time_coef,
            incidence_angle_enable: self.incidence_angle_enable,
            land_set_enable: self.land_set_enable,
            land_dir_enable: self.land_dir_enable,
            om_material_enable: self.om_material_enable,
            zone_correct_type: self.zone_correct_type,
            loop_frame: self.loop_frame,
            e2d_type: self.e2d_type,
            land_length: self.land_length,
            custom_flag: self.custom_flag,
            parent_relation_flag: self.parent_relation_flag,
            adhesion_divide_max: self.adhesion_divide_max,
            weather_on_bit: self.weather_on_bit.clone(),
            zone_on_bit: self.zone_on_bit,
            quake_type: self.quake_type,
            create_cost: self.create_cost,
            finish_fade_out_frame: F32(0.0),
        }
    }
}

/// Version 20's `mInfo`: the three lists.
#[derive(FieldTable)]
#[field_table(record = "rEffectProvider")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    #[field(name = "mInfo.mpEffectIndex", elements)]
    pub effect_indices: List<EffectIndex>,
    #[field(name = "mInfo.mpMotSyncList", elements)]
    pub mot_syncs: List<EffectMotSyncParam>,
    #[field(name = "mInfo.mpEventList", elements)]
    pub events: List<EffectEventParam>,
}

/// `EffectIndex`: its elements.
#[derive(FieldTable)]
#[field_table(record = "rEffectProvider::EffectIndex")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct EffectIndex {
    #[field(name = "mpEffectElement:mEffectElementNum", elements)]
    pub elements: List<EffectElement>,
}

/// `EffectElement`'s reads, each named by the member it fills (`load`'s setters; a path the
/// resource it creates); the release version is a value `load` does not keep.
#[derive(FieldTable)]
#[field_table(record = "rEffectProvider::EffectElement")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct EffectElement {
    #[field(name = "EffectReleaseVer")]
    pub effect_release_ver: u32,
    #[field(name = "mpEffectList", kind = "string[8]")]
    pub effect_lists: Array<Text, 8>,
    #[field(name = "mpEffect2D[0]")]
    pub effect_2d: Text,
    #[field(name = "mResourceType")]
    pub resource_type: u32,
    #[field(name = "mEffectType")]
    pub effect_type: u32,
    #[field(name = "mEffectParam.mSetType")]
    pub set_type: u32,
    #[field(name = "mEffectParam.mEndType")]
    pub end_type: u32,
    #[field(name = "mEffectParam.mGroupFlag")]
    pub group_flag: u32,
    #[field(name = "mEffectParam.mMaterialFlag")]
    pub material_flag: u32,
    #[field(name = "mEffectParam.mPosition", kind = "vector3")]
    pub position: Array<F32, 3>,
    #[field(name = "mEffectParam.mCamOfs", kind = "vector3")]
    pub cam_ofs: Array<F32, 3>,
    #[field(name = "mEffectParam.mDirection", kind = "vector3")]
    pub direction: Array<F32, 3>,
    #[field(name = "mEffectParam.mDirectionAmp", kind = "vector3")]
    pub direction_amp: Array<F32, 3>,
    #[field(name = "mEffectParam.mAxisType")]
    pub axis_type: u32,
    #[field(name = "mEffectParam.mOrder")]
    pub order: u32,
    #[field(name = "mEffectParam.mParentNo")]
    pub parent_no: u32,
    #[field(name = "mEffectParam.mJointNo")]
    pub joint_no: u32,
    #[field(name = "mEffectParam.mPosType")]
    pub pos_type: u32,
    #[field(name = "mEffectParam.mRotType")]
    pub rot_type: u32,
    #[field(name = "mEffectParam.mDefaultColor")]
    pub default_color: u32,
    #[field(name = "mEffectParam.mDefaultColorRate")]
    pub default_color_rate: F32,
    #[field(name = "mEffectParam.mDefaultColorMode")]
    pub default_color_mode: u32,
    #[field(name = "mEffectParam.mAlphaScale")]
    pub alpha_scale: F32,
    #[field(name = "mEffectParam.mLightPriority")]
    pub light_priority: u32,
    #[field(name = "mEffectParam.mScale")]
    pub scale: F32,
    #[field(name = "mEffectParam.mScaleAmp")]
    pub scale_amp: F32,
    #[field(name = "mEffectParam.mDeltaTimeCoef")]
    pub delta_time_coef: F32,
    #[field(name = "mEffectParam.mIncidenceAngleEnable")]
    pub incidence_angle_enable: Bool32,
    #[field(name = "mEffectParam.mLandSetEnable")]
    pub land_set_enable: Bool32,
    #[field(name = "mEffectParam.mLandDirEnable")]
    pub land_dir_enable: Bool32,
    #[field(name = "mEffectParam.mOMMaterialEnable")]
    pub om_material_enable: Bool32,
    #[field(name = "mEffectParam.mZoneCorrectType")]
    pub zone_correct_type: u32,
    #[field(name = "mEffectParam.mLoopFrame")]
    pub loop_frame: u32,
    #[field(name = "mEffectParam.mE2DType")]
    pub e2d_type: u32,
    #[field(name = "mEffectParam.mLandLength")]
    pub land_length: F32,
    #[field(name = "mEffectParam.mCustomFlag")]
    pub custom_flag: u32,
    #[field(name = "mEffectParam.mParentRelationFlag")]
    pub parent_relation_flag: u32,
    #[field(name = "mEffectParam.mAdhesionDivideMax")]
    pub adhesion_divide_max: u32,
    #[field(name = "mEffectParam.mWeatherOnBit")]
    pub weather_on_bit: Words,
    #[field(name = "mEffectParam.mZoneOnBit")]
    pub zone_on_bit: u32,
    #[field(name = "mEffectParam.mQuakeType")]
    pub quake_type: u32,
    #[field(name = "mEffectParam.mCreateCost")]
    pub create_cost: u32,
    #[field(name = "mEffectParam.mFinishFadeOutFrame")]
    pub finish_fade_out_frame: F32,
}

/// `EffectMotSyncParam`: an effect played over a motion's frames.
#[derive(FieldTable)]
#[field_table(record = "rEffectProvider::EffectMotSyncParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct EffectMotSyncParam {
    #[field(name = "mMotionNo")]
    pub motion_no: u32,
    #[field(name = "mBlendIndex")]
    pub blend_index: u32,
    #[field(name = "mStartFrame")]
    pub start_frame: F32,
    #[field(name = "mEndFrame")]
    pub end_frame: F32,
    #[field(name = "mInterval")]
    pub interval: F32,
    #[field(name = "mLeaveFlag")]
    pub leave_flag: Bool32,
    #[field(name = "mSetOnceFlag")]
    pub set_once_flag: Bool32,
    #[field(name = "mEfcIndexNo")]
    pub efc_index_no: u32,
    #[field(name = "mEfcElementNo")]
    pub efc_element_no: u32,
}

/// `EffectEventParam`: an effect an event plays.
#[derive(FieldTable)]
#[field_table(record = "rEffectProvider::EffectEventParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectEventParam {
    #[field(name = "mEventWorkNo")]
    pub event_work_no: u32,
    #[field(name = "mEfcIndexNo")]
    pub efc_index_no: u32,
    #[field(name = "mEfcElementNo")]
    pub efc_element_no: u32,
}
