//! Season 1 region status table records (`rRegionBreakInfo`, `rChildRegionStatusParam`,
//! `rChildRegionStatusParamList`, `rParentRegionStatusParam`).

use crate::core::{FieldTable, model};
use crate::tbl2::types as t;
use binrw::binrw;

/// `cRegionBreakInfo`'s reads in `rRegionBreakInfo::loadData` (version 1).
#[derive(FieldTable)]
#[field_table(record = "cRegionBreakInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CRegionBreakInfoS1 {
    #[field(name = "mLockOnJointID", member_offset = 0x04)]
    pub lock_on_joint_id: i32,
}

/// `cChildRegionStatusParam`'s reads in `rChildRegionStatusParam::loadData` (version 50).
#[derive(FieldTable)]
#[field_table(record = "cChildRegionStatusParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CChildRegionStatusParamS1 {
    #[field(name = "mNo", member_offset = 0x04)]
    pub no: u32,
    #[field(name = "mParentNo", kind = "u32[2]")]
    pub parent_no: t::Array<u32, 2>,
    #[field(name = "mAttackTolerance", kind = "f32[4]")]
    pub attack_tolerance: t::Array<t::F32, 4>,
    #[field(name = "mMagicTolerance[1..7]", kind = "f32[6]")]
    pub magic_tolerance_1_7: t::Array<t::F32, 6>,
    #[field(name = "mShrinkAdj", member_offset = 0x3c)]
    pub shrink_adj: t::F32,
    #[field(name = "mBlowAdj", member_offset = 0x40)]
    pub blow_adj: t::F32,
    #[field(name = "mDownAdj", member_offset = 0x44)]
    pub down_adj: t::F32,
    #[field(name = "mOcdAdj", member_offset = 0x48)]
    pub ocd_adj: t::F32,
    #[field(name = "mShakeAdjPhys", kind = "f32[4]")]
    pub shake_adj_phys: t::Array<t::F32, 4>,
    #[field(name = "mShakeAdjMagic", kind = "f32[7]")]
    pub shake_adj_magic: t::Array<t::F32, 7>,
    #[field(name = "mShakeAdjShake", member_offset = 0x78)]
    pub shake_adj_shake: t::F32,
    #[field(name = "mHitStopAdj", member_offset = 0x7c)]
    pub hit_stop_adj: t::F32,
    #[field(name = "mHitSlowAdj", member_offset = 0x80)]
    pub hit_slow_adj: t::F32,
    #[field(name = "mHitStopDefenceAttr", member_offset = 0x84)]
    pub hit_stop_defence_attr: u32,
    #[field(name = "mSurface", member_offset = 0xb8)]
    pub surface: u32,
    #[field(name = "mIsClimbBonus", member_offset = 0xbc)]
    pub is_climb_bonus: t::Bool,
    #[field(name = "mIsDownWeakRegion", member_offset = 0xbd)]
    pub is_down_weak_region: t::Bool,
    #[field(name = "mCorePointType", member_offset = 0x88)]
    pub core_point_type: u32,
    #[field(name = "mCorePointID", member_offset = 0x8c)]
    pub core_point_id: i32,
    #[field(name = "mCoreJointNo", member_offset = 0x90)]
    pub core_joint_no: i32,
    #[field(name = "mCoreJointOffset", kind = "vector3", member_offset = 0xa0)]
    pub core_joint_offset: t::Array<t::F32, 3>,
    #[field(name = "mCoreEpvIndex", member_offset = 0xb0)]
    pub core_epv_index: i32,
    #[field(name = "mCoreEpvElementNo", member_offset = 0xb4)]
    pub core_epv_element_no: i32,
    #[field(name = "mAttackReactionType", kind = "u32[4]")]
    pub attack_reaction_type: t::Array<u32, 4>,
    #[field(
        name = "mIsElementWeakRegion[1..7]",
        kind = "bool[6]",
        member_offset = 0xd0
    )]
    pub is_element_weak_region_1_7: t::Array<t::Bool, 6>,
}

/// `cChildRegionStatusParamList`'s reads in `rChildRegionStatusParamList::loadData` (version 50).
#[derive(FieldTable)]
#[field_table(record = "cChildRegionStatusParamList")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CChildRegionStatusParamListS1 {
    #[field(name = "mpChildRegion")]
    #[brw(args_raw = crate::core::ReadContext::of_layout(crate::Layout::Pc))]
    pub mp_child_region: super::super::ChildRegionStatusParam,
    #[field(name = "mStatusNo")]
    pub status_no: u32,
    #[field(name = "mStatusType")]
    pub status_type: i32,
    #[field(name = "mStatusPrio")]
    pub status_prio: i32,
    #[field(name = "mFlag")]
    pub flag: t::Bool,
}

/// `cParentRegionStatusParam`'s reads in `rParentRegionStatusParam::loadData` (version 50).
#[derive(FieldTable)]
#[field_table(record = "cParentRegionStatusParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CParentRegionStatusParamS1 {
    #[field(name = "mNo", member_offset = 0x04)]
    pub no: u32,
    #[field(name = "mHPForEdit", kind = "u32[5]", member_offset = 0x4c)]
    pub hp_for_edit: t::Array<u32, 5>,
    #[field(name = "mShPMax", member_offset = 0x10)]
    pub sh_p_max: t::F32,
    #[field(name = "mShPSpeed", member_offset = 0x14)]
    pub sh_p_speed: t::F32,
    #[field(name = "mShPResetTimerMax", member_offset = 0x18)]
    pub sh_p_reset_timer_max: t::F32,
    #[field(name = "mBlPMax", member_offset = 0x1c)]
    pub bl_p_max: t::F32,
    #[field(name = "mBlPSpeed", member_offset = 0x20)]
    pub bl_p_speed: t::F32,
    #[field(name = "mBlResetTimerMax", member_offset = 0x24)]
    pub bl_reset_timer_max: t::F32,
    #[field(name = "mDownPMax", member_offset = 0x28)]
    pub down_p_max: t::F32,
    #[field(name = "mDownPSpeed", member_offset = 0x2c)]
    pub down_p_speed: t::F32,
    #[field(name = "mDownPResetTimerMax", member_offset = 0x30)]
    pub down_p_reset_timer_max: t::F32,
    #[field(name = "mShakePMax", member_offset = 0x34)]
    pub shake_p_max: t::F32,
    #[field(name = "mShakePSpeed", member_offset = 0x38)]
    pub shake_p_speed: t::F32,
    #[field(name = "mShakeResetTimerMax", member_offset = 0x3c)]
    pub shake_reset_timer_max: t::F32,
    #[field(name = "mIsDamageToMain", member_offset = 0x40)]
    pub is_damage_to_main: t::Bool,
    #[field(name = "mBreakReactionNo", member_offset = 0x44)]
    pub break_reaction_no: u32,
    #[field(name = "mpBreakInfo")]
    #[brw(args_raw = crate::core::ReadContext::of_layout(crate::Layout::Pc))]
    pub mp_break_info: super::super::RegionBreakInfo,
}
