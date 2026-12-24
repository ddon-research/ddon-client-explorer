//! Season 1 parameter records (`rHumanEnemyParam`, `rJobBaseParam`): no erosion or item seal
//! resistance after the status resistances.

use crate::core::{FieldTable, model};
use crate::tbl2::types as t;
use binrw::binrw;

/// `cHumanEnemyParam`'s reads in `rHumanEnemyParam::load` (version 9).
#[derive(FieldTable)]
#[field_table(record = "cHumanEnemyParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CHumanEnemyParamS1 {
    #[field(name = "mLv_pri", member_offset = 0x04)]
    pub lv_pri: u16,
    #[field(name = "mMaxHp", member_offset = 0x68)]
    pub max_hp: u32,
    #[field(name = "mAtk_pri", member_offset = 0x10)]
    pub atk_pri: u32,
    #[field(name = "mWepAtk", member_offset = 0x70)]
    pub wep_atk: u32,
    #[field(name = "mDef_pri", member_offset = 0x14)]
    pub def_pri: u32,
    #[field(name = "mMAtk_pri", member_offset = 0x18)]
    pub m_atk_pri: u32,
    #[field(name = "mWepMAtk", member_offset = 0x74)]
    pub wep_m_atk: u32,
    #[field(name = "mMDef_pri", member_offset = 0x1c)]
    pub m_def_pri: u32,
    #[field(name = "mStrength_pri", member_offset = 0x20)]
    pub strength_pri: u32,
    #[field(name = "mStanPower_pri", member_offset = 0x2c)]
    pub stan_power_pri: u32,
    #[field(name = "mConstitution_pri", member_offset = 0x30)]
    pub constitution_pri: u32,
    #[field(name = "mFireResist_pri", member_offset = 0x40)]
    pub fire_resist_pri: i16,
    #[field(name = "mIceResist_pri", member_offset = 0x42)]
    pub ice_resist_pri: i16,
    #[field(name = "mThunderResist_pri", member_offset = 0x44)]
    pub thunder_resist_pri: i16,
    #[field(name = "mHolyResist_pri", member_offset = 0x46)]
    pub holy_resist_pri: i16,
    #[field(name = "mDarkResist_pri", member_offset = 0x48)]
    pub dark_resist_pri: i16,
    #[field(name = "mSpreadResist_pri", member_offset = 0x4a)]
    pub spread_resist_pri: u8,
    #[field(name = "mFreezeResist_pri", member_offset = 0x4b)]
    pub freeze_resist_pri: u8,
    #[field(name = "mShockResist_pri", member_offset = 0x4c)]
    pub shock_resist_pri: u8,
    #[field(name = "mAbsorbResist_pri", member_offset = 0x4d)]
    pub absorb_resist_pri: u8,
    #[field(name = "mDarkElmResist_pri", member_offset = 0x4e)]
    pub dark_elm_resist_pri: u8,
    #[field(name = "mPoisonResist_pri", member_offset = 0x4f)]
    pub poison_resist_pri: u8,
    #[field(name = "mSlowResist_pri", member_offset = 0x50)]
    pub slow_resist_pri: u8,
    #[field(name = "mSleepResist_pri", member_offset = 0x51)]
    pub sleep_resist_pri: u8,
    #[field(name = "mStunResist_pri", member_offset = 0x52)]
    pub stun_resist_pri: u8,
    #[field(name = "mWetResist_pri", member_offset = 0x53)]
    pub wet_resist_pri: u8,
    #[field(name = "mOilResist_pri", member_offset = 0x54)]
    pub oil_resist_pri: u8,
    #[field(name = "mSealResist_pri", member_offset = 0x55)]
    pub seal_resist_pri: u8,
    #[field(name = "mCurseResist_pri", member_offset = 0x56)]
    pub curse_resist_pri: u8,
    #[field(name = "mSoftResist_pri", member_offset = 0x57)]
    pub soft_resist_pri: u8,
    #[field(name = "mStoneResist_pri", member_offset = 0x58)]
    pub stone_resist_pri: u8,
    #[field(name = "mGoldResist_pri", member_offset = 0x59)]
    pub gold_resist_pri: u8,
    #[field(name = "mFireReduceResist_pri", member_offset = 0x5a)]
    pub fire_reduce_resist_pri: u8,
    #[field(name = "mIceReduceResist_pri", member_offset = 0x5b)]
    pub ice_reduce_resist_pri: u8,
    #[field(name = "mThunderReduceResist_pri", member_offset = 0x5c)]
    pub thunder_reduce_resist_pri: u8,
    #[field(name = "mHolyReduceResist_pri", member_offset = 0x5d)]
    pub holy_reduce_resist_pri: u8,
    #[field(name = "mDarkReduceResist_pri", member_offset = 0x5e)]
    pub dark_reduce_resist_pri: u8,
    #[field(name = "mAtkDownResist_pri", member_offset = 0x5f)]
    pub atk_down_resist_pri: u8,
    #[field(name = "mDefDownResist_pri", member_offset = 0x60)]
    pub def_down_resist_pri: u8,
    #[field(name = "mMAtkDownResist_pri", member_offset = 0x61)]
    pub m_atk_down_resist_pri: u8,
    #[field(name = "mMDefDownResist_pri", member_offset = 0x62)]
    pub m_def_down_resist_pri: u8,
    #[field(name = "mGuardDef", member_offset = 0x6c)]
    pub guard_def: u32,
    #[field(name = "mReturnTerritoryContTime", member_offset = 0x7c)]
    pub return_territory_cont_time: t::F32,
    #[field(name = "mBeardownEffective", member_offset = 0x80)]
    pub beardown_effective: u8,
    #[field(name = "mGuardCounterCnt", member_offset = 0x78)]
    pub guard_counter_cnt: u32,
}

/// `nJobParam::cJobInfo`'s reads in `rJobBaseParam::load` (version 262).
#[derive(FieldTable)]
#[field_table(record = "nJobParam::cJobInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct NJobParamCJobInfoS1 {
    #[field(name = "mLv_pri", member_offset = 0x04)]
    pub lv_pri: u16,
    #[field(name = "mExp_pri", member_offset = 0x08)]
    pub exp_pri: u64,
    #[field(name = "mAtk_pri", member_offset = 0x10)]
    pub atk_pri: u32,
    #[field(name = "mDef_pri", member_offset = 0x14)]
    pub def_pri: u32,
    #[field(name = "mMAtk_pri", member_offset = 0x18)]
    pub m_atk_pri: u32,
    #[field(name = "mMDef_pri", member_offset = 0x1c)]
    pub m_def_pri: u32,
    #[field(name = "mStrength_pri", member_offset = 0x20)]
    pub strength_pri: u32,
    #[field(name = "mDownPower_pri", member_offset = 0x24)]
    pub down_power_pri: u32,
    #[field(name = "mShakePower_pri", member_offset = 0x28)]
    pub shake_power_pri: u32,
    #[field(name = "mStanPower_pri", member_offset = 0x2c)]
    pub stan_power_pri: u32,
    #[field(name = "mConstitution_pri", member_offset = 0x30)]
    pub constitution_pri: u32,
    #[field(name = "mGuts_pri", member_offset = 0x34)]
    pub guts_pri: u32,
    #[field(name = "mJobPoint_pri", member_offset = 0x38)]
    pub job_point_pri: u64,
    #[field(name = "mFireResist_pri", member_offset = 0x40)]
    pub fire_resist_pri: i16,
    #[field(name = "mIceResist_pri", member_offset = 0x42)]
    pub ice_resist_pri: i16,
    #[field(name = "mThunderResist_pri", member_offset = 0x44)]
    pub thunder_resist_pri: i16,
    #[field(name = "mHolyResist_pri", member_offset = 0x46)]
    pub holy_resist_pri: i16,
    #[field(name = "mDarkResist_pri", member_offset = 0x48)]
    pub dark_resist_pri: i16,
    #[field(name = "mSpreadResist_pri", member_offset = 0x4a)]
    pub spread_resist_pri: u8,
    #[field(name = "mFreezeResist_pri", member_offset = 0x4b)]
    pub freeze_resist_pri: u8,
    #[field(name = "mShockResist_pri", member_offset = 0x4c)]
    pub shock_resist_pri: u8,
    #[field(name = "mAbsorbResist_pri", member_offset = 0x4d)]
    pub absorb_resist_pri: u8,
    #[field(name = "mDarkElmResist_pri", member_offset = 0x4e)]
    pub dark_elm_resist_pri: u8,
    #[field(name = "mPoisonResist_pri", member_offset = 0x4f)]
    pub poison_resist_pri: u8,
    #[field(name = "mSlowResist_pri", member_offset = 0x50)]
    pub slow_resist_pri: u8,
    #[field(name = "mSleepResist_pri", member_offset = 0x51)]
    pub sleep_resist_pri: u8,
    #[field(name = "mStunResist_pri", member_offset = 0x52)]
    pub stun_resist_pri: u8,
    #[field(name = "mWetResist_pri", member_offset = 0x53)]
    pub wet_resist_pri: u8,
    #[field(name = "mOilResist_pri", member_offset = 0x54)]
    pub oil_resist_pri: u8,
    #[field(name = "mSealResist_pri", member_offset = 0x55)]
    pub seal_resist_pri: u8,
    #[field(name = "mCurseResist_pri", member_offset = 0x56)]
    pub curse_resist_pri: u8,
    #[field(name = "mSoftResist_pri", member_offset = 0x57)]
    pub soft_resist_pri: u8,
    #[field(name = "mStoneResist_pri", member_offset = 0x58)]
    pub stone_resist_pri: u8,
    #[field(name = "mGoldResist_pri", member_offset = 0x59)]
    pub gold_resist_pri: u8,
    #[field(name = "mFireReduceResist_pri", member_offset = 0x5a)]
    pub fire_reduce_resist_pri: u8,
    #[field(name = "mIceReduceResist_pri", member_offset = 0x5b)]
    pub ice_reduce_resist_pri: u8,
    #[field(name = "mThunderReduceResist_pri", member_offset = 0x5c)]
    pub thunder_reduce_resist_pri: u8,
    #[field(name = "mHolyReduceResist_pri", member_offset = 0x5d)]
    pub holy_reduce_resist_pri: u8,
    #[field(name = "mDarkReduceResist_pri", member_offset = 0x5e)]
    pub dark_reduce_resist_pri: u8,
    #[field(name = "mAtkDownResist_pri", member_offset = 0x5f)]
    pub atk_down_resist_pri: u8,
    #[field(name = "mDefDownResist_pri", member_offset = 0x60)]
    pub def_down_resist_pri: u8,
    #[field(name = "mMAtkDownResist_pri", member_offset = 0x61)]
    pub m_atk_down_resist_pri: u8,
    #[field(name = "mMDefDownResist_pri", member_offset = 0x62)]
    pub m_def_down_resist_pri: u8,
}
