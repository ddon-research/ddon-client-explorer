//! Season 1 records for `rAreaMasterSpotData`, `rAreaMasterSpotDetailData`, `rDmJobAdjParam`,
//! `rDmLvPawnAdjParam`, `rEventParam`, `rJumpParamTbl`, `rKeyCustomParam`,
//! `rOcdPriorityParam`, and `rWarpLocation`.

use crate::core::{FieldTable, model};
use crate::tbl2::CSpotEnemyData;
use crate::tbl2::types as t;
use binrw::binrw;

/// `cAreaMasterSpotData`'s reads in `rAreaMasterSpotData::loadData` (version 6).
#[derive(FieldTable)]
#[field_table(record = "cAreaMasterSpotData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CAreaMasterSpotDataS1 {
    #[field(name = "mSpotId", member_offset = 0x04)]
    pub spot_id: u32,
    #[field(name = "mCategoryNo", member_offset = 0x08)]
    pub category_no: u32,
    #[field(name = "mMessageId", member_offset = 0x0c)]
    pub message_id: u32,
    #[field(name = "mStageNoMap", member_offset = 0x10)]
    pub stage_no_map: i32,
    #[field(name = "mPosX", member_offset = 0x14)]
    pub pos_x: t::F32,
    #[field(name = "mPosY", member_offset = 0x18)]
    pub pos_y: t::F32,
    #[field(name = "mPosZ", member_offset = 0x1c)]
    pub pos_z: t::F32,
    #[field(name = "mImageId", member_offset = 0x20)]
    pub image_id: u16,
    #[field(name = "mRecommendLevel", member_offset = 0x22)]
    pub recommend_level: u8,
    #[field(name = "mKeyType", member_offset = 0x23)]
    pub key_type: u8,
    #[field(name = "mPosHide", member_offset = 0x24)]
    pub pos_hide: t::Bool,
}

/// `cSpotItemData`'s reads in `rAreaMasterSpotDetailData::load` (version 3): no
/// `mIsCannotPawnTake`.
#[derive(FieldTable)]
#[field_table(record = "cSpotItemData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CSpotItemDataS1 {
    #[field(name = "mItemId", member_offset = 0x04)]
    pub item_id: u32,
    #[field(name = "mIsFeature", member_offset = 0x08)]
    pub is_feature: t::Bool,
}

/// `cAreaMasterSpotDetailData`'s reads in `rAreaMasterSpotDetailData::load` (version 3).
#[derive(FieldTable)]
#[field_table(record = "cAreaMasterSpotDetailData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CAreaMasterSpotDetailDataS1 {
    #[field(name = "mSpotId", member_offset = 0x04)]
    pub spot_id: u32,
    #[field(name = "mItemArray", member_offset = 0x08, elements)]
    pub item_array: t::List<CSpotItemDataS1>,
    #[field(name = "mEnemyArray", member_offset = 0x1c, elements)]
    pub enemy_array: t::List<CSpotEnemyData>,
}

/// `cDmJobAdjParam`'s reads in `rDmJobAdjParam::loadData` (version 7).
#[derive(FieldTable)]
#[field_table(record = "cDmJobAdjParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CDmJobAdjParamS1 {
    #[field(name = "mJobType", member_offset = 0x04)]
    pub job_type: u32,
    #[field(name = "mActionRateAdj", member_offset = 0x08)]
    pub action_rate_adj: t::F32,
    #[field(name = "mDamageAdj", member_offset = 0x0c)]
    pub damage_adj: t::F32,
    #[field(name = "mStaminaDamageAdj", member_offset = 0x10)]
    pub stamina_damage_adj: t::F32,
    #[field(name = "mEnchantDamageAdj", member_offset = 0x14)]
    pub enchant_damage_adj: t::F32,
    #[field(name = "mAbilityBlowAdj", member_offset = 0x18)]
    pub ability_blow_adj: t::F32,
    #[field(name = "mHumanEmOcdAdj", member_offset = 0x1c)]
    pub human_em_ocd_adj: t::F32,
    #[field(name = "mTiredDamageAdj", member_offset = 0x20)]
    pub tired_damage_adj: t::F32,
    #[field(name = "mChanceDamageAdj", member_offset = 0x24)]
    pub chance_damage_adj: t::F32,
    #[field(name = "mAtDmRateMaxPhys", member_offset = 0x28)]
    pub at_dm_rate_max_phys: t::F32,
    #[field(name = "mAtDmRateMaxMagic", member_offset = 0x2c)]
    pub at_dm_rate_max_magic: t::F32,
    #[field(name = "mHealBaseMagicAdjAdd", member_offset = 0x30)]
    pub heal_base_magic_adj_add: t::F32,
    #[field(name = "mHealBaseMagicAdjMulti", member_offset = 0x34)]
    pub heal_base_magic_adj_multi: t::F32,
    #[field(name = "mHealWepMagicAdjAdd", member_offset = 0x38)]
    pub heal_wep_magic_adj_add: t::F32,
    #[field(name = "mHealWepMagicAdjMulti", member_offset = 0x3c)]
    pub heal_wep_magic_adj_multi: t::F32,
}

/// `cDmLvPawnAdjParam`'s reads in `rDmLvPawnAdjParam::loadData` (version 1).
#[derive(FieldTable)]
#[field_table(record = "cDmLvPawnAdjParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CDmLvPawnAdjParamS1 {
    #[field(name = "mKeyLv", member_offset = 0x04)]
    pub key_lv: u32,
    #[field(name = "mLvAdjRateBase", member_offset = 0x08)]
    pub lv_adj_rate_base: t::F32,
}

/// `rEventParam::load`'s header word before the record count (version 9).
#[derive(FieldTable)]
#[field_table(record = "rEventParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventParamHeadS1 {
    #[field(name = "format_version")]
    pub format_version: u32,
}

/// `cEventParam`'s reads in `rEventParam::loadData` (version 9).
#[derive(FieldTable)]
#[field_table(record = "cEventParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CEventParamS1 {
    #[field(name = "mType", member_offset = 0x04)]
    pub type_: u16,
    #[field(name = "mStage", member_offset = 0x06)]
    pub stage: u16,
    #[field(name = "mEvNo", member_offset = 0x08)]
    pub ev_no: u16,
    #[field(name = "mFlag", member_offset = 0x0a)]
    pub flag: u16,
    #[field(name = "mFname", member_offset = 0x0c)]
    pub fname: crate::Text,
    #[field(name = "mQuestId", member_offset = 0x10)]
    pub quest_id: u32,
    #[field(name = "mLightCtrl", member_offset = 0x14)]
    pub light_ctrl: u32,
    #[field(name = "mStartFadeType", member_offset = 0x18)]
    pub start_fade_type: u8,
    #[field(name = "mEndFadeType", member_offset = 0x19)]
    pub end_fade_type: u8,
    #[field(name = "mOmList", elements)]
    pub om_list: t::List<super::super::CEventParamCOmList>,
}

/// `cJumpParam`'s reads in `rJumpParamTbl::loadData` (version 1).
#[derive(FieldTable)]
#[field_table(record = "cJumpParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CJumpParamTblS1 {
    #[field(name = "mSpeedY", member_offset = 0x04)]
    pub speed_y: t::F32,
    #[field(name = "mSpeedZ", member_offset = 0x08)]
    pub speed_z: t::F32,
    #[field(name = "mGravity", member_offset = 0x0c)]
    pub gravity: t::F32,
    #[field(name = "mDampingZ", member_offset = 0x10)]
    pub damping_z: t::F32,
    #[field(name = "mAddMoveSpeedXZ", member_offset = 0x14)]
    pub add_move_speed_xz: t::F32,
}

/// `cKeyCustomParam`'s reads in `rKeyCustomParam::loadData` (version 11).
#[derive(FieldTable)]
#[field_table(record = "cKeyCustomParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CKeyCustomParamS1 {
    #[field(name = "field_04", member_offset = 0x04)]
    pub field_04: u8,
    #[field(name = "field_05", kind = "bool[7]", member_offset = 0x05)]
    pub field_05: t::Array<t::Bool, 7>,
    #[field(name = "field_0c", kind = "u16[3]", member_offset = 0x0c)]
    pub field_0c: t::Array<u16, 3>,
}

/// `cOcdPriorityParam`'s reads in `rOcdPriorityParam::loadData` (version 18).
#[derive(FieldTable)]
#[field_table(record = "cOcdPriorityParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct COcdPriorityParamS1 {
    #[field(name = "mOcdUID", member_offset = 0x04)]
    pub ocd_uid: u32,
    #[field(name = "mIsMultiApply", member_offset = 0x10)]
    pub is_multi_apply: t::Bool,
    #[field(name = "mIsMultiNumLimit", member_offset = 0x11)]
    pub is_multi_num_limit: t::Bool,
    #[field(name = "mMultiApplyNum", member_offset = 0x14)]
    pub multi_apply_num: u32,
    #[field(name = "mOcdClass", member_offset = 0x08)]
    pub ocd_class: u32,
    #[field(name = "mOcdLank", member_offset = 0x0c)]
    pub ocd_lank: u32,
    #[field(name = "mIsAnnihilateGoodOcd", kind = "bool[25]", member_offset = 0x18)]
    pub is_annihilate_good_ocd: t::Array<t::Bool, 25>,
    #[field(name = "mIsAnnihilateBadOcd", kind = "bool[25]", member_offset = 0x31)]
    pub is_annihilate_bad_ocd: t::Array<t::Bool, 25>,
    #[field(
        name = "mIsAnnihilateEnchantOcd",
        kind = "bool[5]",
        member_offset = 0x4a
    )]
    pub is_annihilate_enchant_ocd: t::Array<t::Bool, 5>,
    #[field(name = "mIsAnnihilateHumanOcd", kind = "bool[8]", member_offset = 0x4f)]
    pub is_annihilate_human_ocd: t::Array<t::Bool, 8>,
}

/// `cWarpLocation`'s reads in `rWarpLocation::loadData` (version 304).
#[derive(FieldTable)]
#[field_table(record = "cWarpLocation")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CWarpLocationS1 {
    /// `mId` (`+0x04`): warp location identifier.
    #[field(name = "mId", member_offset = 0x04)]
    #[serde(rename = "id", alias = "field_04")]
    pub field_04: u32,
    /// `mSpotId` (`+0x08`): spot name key (`SPOT_NAME_%d`).
    #[field(name = "mSpotId", member_offset = 0x08)]
    #[serde(rename = "spot_id", alias = "field_08")]
    pub field_08: u32,
    #[field(name = "mStageNo", member_offset = 0x0c)]
    pub stage_no: i32,
    #[field(name = "mPosNo", member_offset = 0x10)]
    pub pos_no: u32,
    #[field(name = "mMapPosX", member_offset = 0x14)]
    pub map_pos_x: u16,
    #[field(name = "mMapPosY", member_offset = 0x16)]
    pub map_pos_y: u16,
}

impl CWarpLocationS1 {
    /// `mId` (`+0x04`).
    pub const fn id(&self) -> u32 {
        self.field_04
    }

    /// `mSpotId` (`+0x08`).
    pub const fn spot_id(&self) -> u32 {
        self.field_08
    }
}
