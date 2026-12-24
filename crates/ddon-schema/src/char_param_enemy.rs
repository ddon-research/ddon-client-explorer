//! rCharParamEnemy (`.cpe`): one enemy's parameters: its attack, defence and guard bases, its
//! sound and push groups, its jump attack speeds, its guard counters, its scales, how each job
//! and sex of player weighs it, and, for an enemy that flies, its hover and flight settings.
//!
//! `rCharParamEnemy::save` (`rCharParamEnemy.cpp`) writes, through an `MtDataWriter` and
//! `nDDOIO::writeData` (`nDDOIO.h`): the magic `cpe\0` and `DATA_VERSION` 10 (`u32` each),
//! `mFlgEnemyFly` (one byte), then the members of the `cCharParamEnemy` it holds
//! (`cCharParamEnemy.h`), each at its own width and a `bool` as one byte, from
//! `mAttackBasePhys` to `mShakeRateSequence`: the four `cJumpAttackSpeed`s and the ten
//! `cGuardCounter`s as their members in turn, and `mEvaluationPLJobs` and `mEvaluationPLSex`
//! by `writeDataArray`, a `u32` count (10 and 2) and that many `f32`s. Where `mFlgEnemyFly`
//! is set the members `cCharParamEnemyFly` adds follow (`cCharParamEnemyFly.h`),
//! `mHoverAltitude` by `writeDataArray` with the count 4; `mScaleDispGui` is last.
//! `rCharParamEnemy::load` reads the same values in the same order, and creates a
//! `cCharParamEnemyFly` where `mFlgEnemyFly` is set.
//!
//! The writer computes `mFlgEnemyFly` from whether the model holds the flight settings, and
//! each array's count from the values it holds. No value is a pointer, so the PC and PS4
//! layouts are the same bytes.

use crate::core::model;
use crate::core::{FieldTable, FieldType, Ps4Route, ReadContext, Rest, resource};
use crate::tbl2::types::{Array, Bool, F32, List};
use binrw::binrw;

/// An enemy parameter file: the magic, then the version that selects its layout.
#[resource(
    class = "rCharParamEnemy",
    ext = "cpe",
    magic = 0x0065_7063_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rCharParamEnemy", magic = "Magic", version = "DATA_VERSION")]
pub enum CharParamEnemy {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 10u32)]
    V10(Box<CharParam>),
    /// `DATA_VERSION`, the version the season 1 build loads (`rCharParamEnemy::load`).
    #[field(skip)]
    #[builds(from = 01010004, to = 01020003)]
    #[brw(magic = 3u32)]
    V3(Box<CharParamV3>),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 3's values, omitting the trailing `mScaleDispGui` and six `cCharParamEnemy` fields.
#[derive(FieldTable)]
#[field_table(record = "rCharParamEnemy")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CharParamV3 {
    /// `mFlgEnemyFly`: whether the flight settings follow.
    #[field(name = "mFlgEnemyFly", kind = "bool")]
    #[br(temp)]
    #[bw(calc = Bool(fly.is_some()))]
    flg_enemy_fly: Bool,
    #[field(name = "mpCharParamEnemy", elements = "EnemyV3")]
    pub enemy: EnemyV3,
    #[field(skip, elements = "EnemyFly")]
    #[br(if(flg_enemy_fly.0))]
    pub fly: Option<EnemyFly>,
}

/// `cCharParamEnemy`'s members in version 3.
#[derive(FieldTable)]
#[field_table(record = "cCharParamEnemy")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct EnemyV3 {
    #[field(name = "mAttackBasePhys")]
    pub attack_base_phys: F32,
    #[field(name = "mAttackBaseMagic")]
    pub attack_base_magic: F32,
    #[field(name = "mAttackWepPhys")]
    pub attack_wep_phys: F32,
    #[field(name = "mAttackWepMagic")]
    pub attack_wep_magic: F32,
    #[field(name = "mDefenceBasePhys")]
    pub defence_base_phys: F32,
    #[field(name = "mDefenceBaseMagic")]
    pub defence_base_magic: F32,
    #[field(name = "mDefenceWepPhys")]
    pub defence_wep_phys: F32,
    #[field(name = "mDefenceWepMagic")]
    pub defence_wep_magic: F32,
    #[field(name = "mPower")]
    pub power: F32,
    #[field(name = "mWeight")]
    pub weight: F32,
    #[field(name = "mGuardAttackBase")]
    pub guard_attack_base: F32,
    #[field(name = "mGuardDefenceBase")]
    pub guard_defence_base: F32,
    #[field(name = "mGuardDefenceWep")]
    pub guard_defence_wep: F32,
    #[field(name = "mWeaponTypeSe")]
    pub weapon_type_se: u32,
    #[field(name = "mEnemyBodySizeSe")]
    pub enemy_body_size_se: u32,
    #[field(name = "mPushGroup")]
    pub push_group: u32,
    #[field(name = "mScrAdjustType")]
    pub scr_adjust_type: u32,
    #[field(name = "mScrAdjustSize")]
    pub scr_adjust_size: u32,
    #[field(name = "mShakeCureRateRage")]
    pub shake_cure_rate_rage: F32,
    #[field(
        name = "mJumpAttackSpeed",
        kind = "cJumpAttackSpeed[4]",
        elements = "JumpAttackSpeed"
    )]
    pub jump_attack_speed: Array<JumpAttackSpeed, 4>,
    #[field(name = "mFallDamageCheckHeight")]
    pub fall_damage_check_height: F32,
    #[field(name = "mUseMotionBlendNum")]
    pub use_motion_blend_num: u32,
    #[field(name = "mUseMotionHistory")]
    pub use_motion_history: Bool,
    #[field(name = "mUseMotionHistoryNum")]
    pub use_motion_history_num: u32,
    #[field(name = "mReturnTerritoryContTime")]
    pub return_territory_cont_time: F32,
    #[field(name = "mBeardownEffective")]
    pub beardown_effective: u8,
    #[field(
        name = "mGuardCounter",
        kind = "cGuardCounter[10]",
        elements = "GuardCounter"
    )]
    pub guard_counter: Array<GuardCounter, 10>,
    #[field(name = "mGuardReactionCheckType")]
    pub guard_reaction_check_type: u32,
    #[field(name = "mEnemyScaleBase")]
    pub enemy_scale_base: F32,
    #[field(name = "mEnemyScaleThinkTable")]
    pub enemy_scale_think_table: F32,
    #[field(name = "mIsShakedActionEnemy")]
    pub is_shaked_action_enemy: Bool,
    #[field(name = "mHangdType")]
    pub hangd_type: u32,
    #[field(name = "mcThinkMgrScaleParam")]
    pub think_mgr_scale_param: F32,
    #[field(name = "mEnemyLinkRadiusA")]
    pub enemy_link_radius_a: F32,
    #[field(name = "mEnemyLinkRadiusBOn")]
    pub enemy_link_radius_b_on: Bool,
    #[field(name = "mEnemyLinkRadiusB")]
    pub enemy_link_radius_b: F32,
    #[field(name = "mEvaluationPLJobs")]
    pub evaluation_pl_jobs: List<F32>,
    #[field(name = "mEvaluationPLSex")]
    pub evaluation_pl_sex: List<F32>,
    #[field(name = "mDownPerformanceOff")]
    pub down_performance_off: Bool,
    #[field(name = "mIsDispDownGuage")]
    pub is_disp_down_guage: Bool,
    #[field(name = "mIsNoneAdbantageBGM")]
    pub is_none_adbantage_bgm: Bool,
}

impl FieldType for EnemyV3 {
    fn kind(_: ReadContext) -> &'static str {
        "cCharParamEnemy"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}

/// Version 10's values, in the save's order.
#[derive(FieldTable)]
#[field_table(record = "rCharParamEnemy")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CharParam {
    /// `mFlgEnemyFly`: whether the flight settings follow.
    #[field(name = "mFlgEnemyFly", kind = "bool", member_offset = 0x70)]
    #[br(temp)]
    #[bw(calc = Bool(fly.is_some()))]
    flg_enemy_fly: Bool,
    /// `mpCharParamEnemy`'s members to `mShakeRateSequence`.
    #[field(name = "mpCharParamEnemy", member_offset = 0x78, elements = "Enemy")]
    pub enemy: Enemy,
    /// The members `cCharParamEnemyFly` adds: present exactly when `mFlgEnemyFly` is set.
    #[field(skip, elements = "EnemyFly")]
    #[br(if(flg_enemy_fly.0))]
    pub fly: Option<EnemyFly>,
    /// `cCharParamEnemy::mScaleDispGui`, which the save writes last.
    #[field(name = "mpCharParamEnemy->mScaleDispGui")]
    pub scale_disp_gui: F32,
}

/// `cCharParamEnemy`'s members from `mAttackBasePhys` to `mShakeRateSequence`.
#[derive(FieldTable)]
#[field_table(record = "cCharParamEnemy")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Enemy {
    #[field(name = "mAttackBasePhys", member_offset = 0xc)]
    pub attack_base_phys: F32,
    #[field(name = "mAttackBaseMagic", member_offset = 0x10)]
    pub attack_base_magic: F32,
    #[field(name = "mAttackWepPhys", member_offset = 0x14)]
    pub attack_wep_phys: F32,
    #[field(name = "mAttackWepMagic", member_offset = 0x18)]
    pub attack_wep_magic: F32,
    #[field(name = "mDefenceBasePhys", member_offset = 0x1c)]
    pub defence_base_phys: F32,
    #[field(name = "mDefenceBaseMagic", member_offset = 0x20)]
    pub defence_base_magic: F32,
    #[field(name = "mDefenceWepPhys", member_offset = 0x24)]
    pub defence_wep_phys: F32,
    #[field(name = "mDefenceWepMagic", member_offset = 0x28)]
    pub defence_wep_magic: F32,
    #[field(name = "mPower", member_offset = 0x2c)]
    pub power: F32,
    #[field(name = "mWeight", member_offset = 0x30)]
    pub weight: F32,
    #[field(name = "mGuardAttackBase", member_offset = 0x34)]
    pub guard_attack_base: F32,
    #[field(name = "mGuardDefenceBase", member_offset = 0x38)]
    pub guard_defence_base: F32,
    #[field(name = "mGuardDefenceWep", member_offset = 0x3c)]
    pub guard_defence_wep: F32,
    #[field(name = "mWeaponTypeSe", member_offset = 0x40)]
    pub weapon_type_se: u32,
    #[field(name = "mEnemyBodySizeSe", member_offset = 0x44)]
    pub enemy_body_size_se: u32,
    #[field(name = "mPushGroup", member_offset = 0x48)]
    pub push_group: u32,
    #[field(name = "mScrAdjustType", member_offset = 0x4c)]
    pub scr_adjust_type: u32,
    #[field(name = "mScrAdjustSize", member_offset = 0x50)]
    pub scr_adjust_size: u32,
    #[field(name = "mShakeCureRateRage", member_offset = 0x54)]
    pub shake_cure_rate_rage: F32,
    #[field(
        name = "mJumpAttackSpeed",
        kind = "cJumpAttackSpeed[4]",
        member_offset = 0x58,
        elements = "JumpAttackSpeed"
    )]
    pub jump_attack_speed: Array<JumpAttackSpeed, 4>,
    #[field(name = "mFallDamageCheckHeight", member_offset = 0xb8)]
    pub fall_damage_check_height: F32,
    #[field(name = "mUseMotionBlendNum", member_offset = 0xbc)]
    pub use_motion_blend_num: u32,
    #[field(name = "mUseMotionHistory", member_offset = 0xc0)]
    pub use_motion_history: Bool,
    #[field(name = "mUseMotionHistoryNum", member_offset = 0xc4)]
    pub use_motion_history_num: u32,
    #[field(name = "mReturnTerritoryContTime", member_offset = 0xc8)]
    pub return_territory_cont_time: F32,
    #[field(name = "mBeardownEffective", member_offset = 0xcc)]
    pub beardown_effective: u8,
    #[field(
        name = "mGuardCounter",
        kind = "cGuardCounter[10]",
        member_offset = 0xd0,
        elements = "GuardCounter"
    )]
    pub guard_counter: Array<GuardCounter, 10>,
    #[field(name = "mGuardReactionCheckType", member_offset = 0x170)]
    pub guard_reaction_check_type: u32,
    #[field(name = "mEnemyScaleBase", member_offset = 0x174)]
    pub enemy_scale_base: F32,
    #[field(name = "mEnemyScaleThinkTable", member_offset = 0x178)]
    pub enemy_scale_think_table: F32,
    #[field(name = "mIsShakedActionEnemy", member_offset = 0x17c)]
    pub is_shaked_action_enemy: Bool,
    #[field(name = "mHangdType", member_offset = 0x180)]
    pub hangd_type: u32,
    #[field(name = "mcThinkMgrScaleParam", member_offset = 0x184)]
    pub think_mgr_scale_param: F32,
    #[field(name = "mEnemyLinkRadiusA", member_offset = 0x188)]
    pub enemy_link_radius_a: F32,
    #[field(name = "mEnemyLinkRadiusBOn", member_offset = 0x18c)]
    pub enemy_link_radius_b_on: Bool,
    #[field(name = "mEnemyLinkRadiusB", member_offset = 0x190)]
    pub enemy_link_radius_b: F32,
    /// `mEvaluationPLJobs`: a weight per job, ten in the save, after their count.
    #[field(name = "mEvaluationPLJobs", member_offset = 0x194)]
    pub evaluation_pl_jobs: List<F32>,
    /// `mEvaluationPLSex`: a weight per sex, two in the save, after their count.
    #[field(name = "mEvaluationPLSex", member_offset = 0x1bc)]
    pub evaluation_pl_sex: List<F32>,
    #[field(name = "mDownPerformanceOff", member_offset = 0x1c4)]
    pub down_performance_off: Bool,
    #[field(name = "mIsDispDownGuage", member_offset = 0x1c5)]
    pub is_disp_down_guage: Bool,
    #[field(name = "mIsNoneAdbantageBGM", member_offset = 0x1c6)]
    pub is_none_adbantage_bgm: Bool,
    #[field(name = "mIsUseEnchant", member_offset = 0x1c7)]
    pub is_use_enchant: Bool,
    #[field(name = "mEnchantType", member_offset = 0x1c8)]
    pub enchant_type: u32,
    #[field(name = "mDamageSpecialAdjType", member_offset = 0x1cc)]
    pub damage_special_adj_type: u32,
    #[field(name = "mDamageBounisFlag", member_offset = 0x1d0)]
    pub damage_bounis_flag: u32,
    #[field(name = "mShrinkBounisShakeRate", member_offset = 0x1d4)]
    pub shrink_bounis_shake_rate: F32,
    #[field(name = "mShakeRateSequence", member_offset = 0x1d8)]
    pub shake_rate_sequence: F32,
}

impl FieldType for Enemy {
    fn kind(_: ReadContext) -> &'static str {
        "cCharParamEnemy"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}

/// `cCharParamEnemy::cJumpAttackSpeed`: one jump attack's speeds and gravity.
#[derive(FieldTable)]
#[field_table(record = "cCharParamEnemy::cJumpAttackSpeed")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JumpAttackSpeed {
    #[field(name = "mIsValid", member_offset = 0x8)]
    pub is_valid: Bool,
    #[field(name = "mSpeedZ", member_offset = 0xc)]
    pub speed_z: F32,
    #[field(name = "mSpeedY", member_offset = 0x10)]
    pub speed_y: F32,
    #[field(name = "mGravity", member_offset = 0x14)]
    pub gravity: F32,
}

impl FieldType for JumpAttackSpeed {
    fn kind(_: ReadContext) -> &'static str {
        "cJumpAttackSpeed"
    }

    fn width(_: ReadContext) -> Option<usize> {
        Some(13)
    }
}

/// `cCharParamEnemy::cGuardCounter`: a guard counter's times and its chance in percent.
#[derive(FieldTable)]
#[field_table(record = "cCharParamEnemy::cGuardCounter")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuardCounter {
    #[field(name = "mTimes", member_offset = 0x8)]
    pub times: u8,
    #[field(name = "mPercent", member_offset = 0x9)]
    pub percent: u8,
}

impl FieldType for GuardCounter {
    fn kind(_: ReadContext) -> &'static str {
        "cGuardCounter"
    }

    fn width(_: ReadContext) -> Option<usize> {
        Some(2)
    }
}

/// The members `cCharParamEnemyFly` adds, in the save's order.
#[derive(FieldTable)]
#[field_table(record = "cCharParamEnemyFly")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct EnemyFly {
    #[field(name = "mHoverSpeed", member_offset = 0x1e0)]
    pub hover_speed: F32,
    /// `mHoverAltitude`: an altitude per hover level, four in the save, after their count.
    #[field(name = "mHoverAltitude", member_offset = 0x1e4)]
    pub hover_altitude: List<F32>,
    #[field(name = "mHoverLevelMax", member_offset = 0x1f4)]
    pub hover_level_max: i32,
    #[field(name = "mHoverLevelRange", member_offset = 0x200)]
    pub hover_level_range: i32,
    #[field(name = "mFlySpeed", member_offset = 0x1f8)]
    pub fly_speed: F32,
    #[field(name = "mFlyAltitude", member_offset = 0x1fc)]
    pub fly_altitude: F32,
}
