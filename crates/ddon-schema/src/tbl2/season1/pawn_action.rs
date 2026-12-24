//! Season 1 `rPawnAIAction` records: the action, its act interfaces, and the
//! `cPawnActInterBase` classes the season 1 build registers.

use crate::core::{FieldTable, model};
use crate::tbl2::types as t;
use crate::tbl2::{
    CPawnActInterActArrow, CPawnActInterActArrowChange, CPawnActInterActBindAnchor,
    CPawnActInterActCircleCancel, CPawnActInterActElementArrow, CPawnActInterActElementChange,
    CPawnActInterActEnchant, CPawnActInterActLight, CPawnActInterActNo, CPawnActInterActProvoke,
    CPawnActInterActRapid, CPawnActInterAtkHerald, CPawnActInterAutoMotion, CPawnActInterBase,
    CPawnActInterBreak, CPawnActInterCliffClimb, CPawnActInterClimbBegin, CPawnActInterCommon,
    CPawnActInterDamage, CPawnActInterEnemyClimb, CPawnActInterEscape, CPawnActInterEscapeNotice,
    CPawnActInterFree, CPawnActInterGuard, CPawnActInterGuardCancel, CPawnActInterHold,
    CPawnActInterHoldWait, CPawnActInterIfLen, CPawnActInterLantern, CPawnActInterMove,
    CPawnActInterMoveEnergySpot, CPawnActInterMoveJump, CPawnActInterReload, CPawnActInterRot,
    CPawnActInterStandOff, CPawnActInterStandOffHmEm, CPawnActInterTalkToPl, CPawnActInterWait,
    CPawnActInterWaitFootwork, CPawnActInterWarp,
};
use binrw::binrw;

/// `cPawnActInterActChant`'s reads in the season 1 build: `cPawnActInterActArrow::load`'s,
/// with no `mChantFlag`.
#[derive(FieldTable)]
#[field_table(record = "cPawnActInterActChant")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CPawnActInterActChantS1 {
    #[field(name = "mLifeFrame")]
    pub life_frame: t::F32,
    #[field(name = "mDisableNotice")]
    pub disable_notice: u32,
    #[field(name = "mDoActType")]
    pub do_act_type: u32,
    #[field(name = "mDoActNo")]
    pub do_act_no: u32,
    #[field(name = "mDoAutoSituation")]
    pub do_auto_situation: u32,
    #[field(name = "mDoEndMinFrame")]
    pub do_end_min_frame: t::F32,
    #[field(name = "mOptFlag")]
    pub opt_flag: t::Words,
}

/// `cPawnActInterDisableMgr`: its `load` reads nothing.
#[derive(FieldTable)]
#[field_table(record = "cPawnActInterDisableMgr")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CPawnActInterDisableMgr {}

/// `cPawnActInterEnemyClimbAttack`'s reads in the season 1 build, with no
/// `mIsUseUpGradeSkill`.
#[derive(FieldTable)]
#[field_table(record = "cPawnActInterEnemyClimbAttack")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CPawnActInterEnemyClimbAttackS1 {
    #[field(name = "mLifeFrame")]
    pub life_frame: t::F32,
    #[field(name = "mDisableNotice")]
    pub disable_notice: u32,
    #[field(name = "mType")]
    pub type_: u32,
    #[field(name = "mTrgType")]
    pub trg_type: u32,
    #[field(name = "mClimbTargetOnly")]
    pub climb_target_only: t::Bool,
}

/// `cPawnActInterEnemyClimbMove`'s reads in the season 1 build: `cPawnActInterBase::load`'s,
/// with no `mOptFlag`.
#[derive(FieldTable)]
#[field_table(record = "cPawnActInterEnemyClimbMove")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CPawnActInterEnemyClimbMoveS1 {
    #[field(name = "mLifeFrame")]
    pub life_frame: t::F32,
    #[field(name = "mDisableNotice")]
    pub disable_notice: u32,
}

/// `cPawnActInterRecover`'s reads in the season 1 build: `cPawnActInterBase::load`'s, with no
/// `mIsTargetErosion`.
#[derive(FieldTable)]
#[field_table(record = "cPawnActInterRecover")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CPawnActInterRecoverS1 {
    #[field(name = "mLifeFrame")]
    pub life_frame: t::F32,
    #[field(name = "mDisableNotice")]
    pub disable_notice: u32,
}

/// `cPawnActInterSearchCorePoint`'s reads in the season 1 build, with no `mOptFlag`.
#[derive(FieldTable)]
#[field_table(record = "cPawnActInterSearchCorePoint")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CPawnActInterSearchCorePointS1 {
    #[field(name = "mLifeFrame")]
    pub life_frame: t::F32,
    #[field(name = "mDisableNotice")]
    pub disable_notice: u32,
}

/// `cPawnActInterBase` or a class derived from it that the season 1 build registers, chosen by
/// the `u32` DTI id before its reads (`nDDOIO::readData` of a `cScopedPtr`).
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum CPawnActInterBaseByDtiS1 {
    /// `cPawnActInterActArrow`.
    #[brw(magic = 0x3998_484a_u32)]
    CPawnActInterActArrow(CPawnActInterActArrow),
    /// `cPawnActInterActArrowChange`.
    #[brw(magic = 0x0202_6ce3_u32)]
    CPawnActInterActArrowChange(CPawnActInterActArrowChange),
    /// `cPawnActInterActBindAnchor`.
    #[brw(magic = 0x214d_5323_u32)]
    CPawnActInterActBindAnchor(CPawnActInterActBindAnchor),
    /// `cPawnActInterActChant`.
    #[brw(magic = 0x628e_d103_u32)]
    CPawnActInterActChant(CPawnActInterActChantS1),
    /// `cPawnActInterActCircleCancel`.
    #[brw(magic = 0x1d83_ce2b_u32)]
    CPawnActInterActCircleCancel(CPawnActInterActCircleCancel),
    /// `cPawnActInterActElementArrow`.
    #[brw(magic = 0x3c0e_d14c_u32)]
    CPawnActInterActElementArrow(CPawnActInterActElementArrow),
    /// `cPawnActInterActElementChange`.
    #[brw(magic = 0x2cba_3882_u32)]
    CPawnActInterActElementChange(CPawnActInterActElementChange),
    /// `cPawnActInterActEnchant`.
    #[brw(magic = 0x0620_9b03_u32)]
    CPawnActInterActEnchant(CPawnActInterActEnchant),
    /// `cPawnActInterActLight`.
    #[brw(magic = 0x0ab5_fa83_u32)]
    CPawnActInterActLight(CPawnActInterActLight),
    /// `cPawnActInterActNo`.
    #[brw(magic = 0x0edf_ccc3_u32)]
    CPawnActInterActNo(CPawnActInterActNo),
    /// `cPawnActInterActProvoke`.
    #[brw(magic = 0x2fbd_de9a_u32)]
    CPawnActInterActProvoke(CPawnActInterActProvoke),
    /// `cPawnActInterActRapid`.
    #[brw(magic = 0x0d14_6f5f_u32)]
    CPawnActInterActRapid(CPawnActInterActRapid),
    /// `cPawnActInterAtkHerald`.
    #[brw(magic = 0x6de0_bd58_u32)]
    CPawnActInterAtkHerald(CPawnActInterAtkHerald),
    /// `cPawnActInterAutoMotion`.
    #[brw(magic = 0x065a_2d17_u32)]
    CPawnActInterAutoMotion(CPawnActInterAutoMotion),
    /// `cPawnActInterBase`.
    #[brw(magic = 0x7688_e560_u32)]
    CPawnActInterBase(CPawnActInterBase),
    /// `cPawnActInterBreak`.
    #[brw(magic = 0x294f_b3da_u32)]
    CPawnActInterBreak(CPawnActInterBreak),
    /// `cPawnActInterCliffClimb`.
    #[brw(magic = 0x379d_0e00_u32)]
    CPawnActInterCliffClimb(CPawnActInterCliffClimb),
    /// `cPawnActInterClimbBegin`.
    #[brw(magic = 0x0927_daf3_u32)]
    CPawnActInterClimbBegin(CPawnActInterClimbBegin),
    /// `cPawnActInterCommon`.
    #[brw(magic = 0x374b_ac3f_u32)]
    CPawnActInterCommon(CPawnActInterCommon),
    /// `cPawnActInterDamage`.
    #[brw(magic = 0x436f_8802_u32)]
    CPawnActInterDamage(CPawnActInterDamage),
    /// `cPawnActInterDisableMgr`.
    #[brw(magic = 0x4a1e_e0c0_u32)]
    CPawnActInterDisableMgr(CPawnActInterDisableMgr),
    /// `cPawnActInterEnemyClimb`.
    #[brw(magic = 0x335d_a73a_u32)]
    CPawnActInterEnemyClimb(CPawnActInterEnemyClimb),
    /// `cPawnActInterEnemyClimbAttack`.
    #[brw(magic = 0x6837_79d5_u32)]
    CPawnActInterEnemyClimbAttack(CPawnActInterEnemyClimbAttackS1),
    /// `cPawnActInterEnemyClimbMove`.
    #[brw(magic = 0x7094_d555_u32)]
    CPawnActInterEnemyClimbMove(CPawnActInterEnemyClimbMoveS1),
    /// `cPawnActInterEscape`.
    #[brw(magic = 0x774f_6ce0_u32)]
    CPawnActInterEscape(CPawnActInterEscape),
    /// `cPawnActInterEscapeNotice`.
    #[brw(magic = 0x4719_4da7_u32)]
    CPawnActInterEscapeNotice(CPawnActInterEscapeNotice),
    /// `cPawnActInterFree`.
    #[brw(magic = 0x7b12_dac9_u32)]
    CPawnActInterFree(CPawnActInterFree),
    /// `cPawnActInterGuard`.
    #[brw(magic = 0x0a21_f0cc_u32)]
    CPawnActInterGuard(CPawnActInterGuard),
    /// `cPawnActInterGuardCancel`.
    #[brw(magic = 0x5b7f_a2f8_u32)]
    CPawnActInterGuardCancel(CPawnActInterGuardCancel),
    /// `cPawnActInterHold`.
    #[brw(magic = 0x29f6_1606_u32)]
    CPawnActInterHold(CPawnActInterHold),
    /// `cPawnActInterHoldWait`.
    #[brw(magic = 0x410c_ad8e_u32)]
    CPawnActInterHoldWait(CPawnActInterHoldWait),
    /// `cPawnActInterIfLen`.
    #[brw(magic = 0x227e_0ee7_u32)]
    CPawnActInterIfLen(CPawnActInterIfLen),
    /// `cPawnActInterLantern`.
    #[brw(magic = 0x5148_8119_u32)]
    CPawnActInterLantern(CPawnActInterLantern),
    /// `cPawnActInterMove`.
    #[brw(magic = 0x5902_2c79_u32)]
    CPawnActInterMove(CPawnActInterMove),
    /// `cPawnActInterMoveEnergySpot`.
    #[brw(magic = 0x445e_d00c_u32)]
    CPawnActInterMoveEnergySpot(CPawnActInterMoveEnergySpot),
    /// `cPawnActInterMoveJump`.
    #[brw(magic = 0x4c9c_2e54_u32)]
    CPawnActInterMoveJump(CPawnActInterMoveJump),
    /// `cPawnActInterRecover`.
    #[brw(magic = 0x0d52_f543_u32)]
    CPawnActInterRecover(CPawnActInterRecoverS1),
    /// `cPawnActInterReload`.
    #[brw(magic = 0x701f_123b_u32)]
    CPawnActInterReload(CPawnActInterReload),
    /// `cPawnActInterRot`.
    #[brw(magic = 0x2d02_20ed_u32)]
    CPawnActInterRot(CPawnActInterRot),
    /// `cPawnActInterSearchCorePoint`.
    #[brw(magic = 0x5b22_7e77_u32)]
    CPawnActInterSearchCorePoint(CPawnActInterSearchCorePointS1),
    /// `cPawnActInterStandOff`.
    #[brw(magic = 0x5746_129a_u32)]
    CPawnActInterStandOff(CPawnActInterStandOff),
    /// `cPawnActInterStandOffHmEm`.
    #[brw(magic = 0x5369_572e_u32)]
    CPawnActInterStandOffHmEm(CPawnActInterStandOffHmEm),
    /// `cPawnActInterTalkToPl`.
    #[brw(magic = 0x3db4_f26e_u32)]
    CPawnActInterTalkToPl(CPawnActInterTalkToPl),
    /// `cPawnActInterWait`.
    #[brw(magic = 0x4bd2_98e4_u32)]
    CPawnActInterWait(CPawnActInterWait),
    /// `cPawnActInterWaitFootwork`.
    #[brw(magic = 0x3e9e_7cc6_u32)]
    CPawnActInterWaitFootwork(CPawnActInterWaitFootwork),
    /// `cPawnActInterWarp`.
    #[brw(magic = 0x6589_9767_u32)]
    CPawnActInterWarp(CPawnActInterWarp),
    /// `MtObject`'s id: no object, and nothing more read.
    #[brw(magic = 0x2ea1_0ceb_u32)]
    None,
}

impl crate::core::FieldType for CPawnActInterBaseByDtiS1 {
    fn kind(_: crate::core::ReadContext) -> &'static str {
        "object"
    }

    fn width(_: crate::core::ReadContext) -> Option<usize> {
        None
    }
}

/// `cPawnAIActInter`'s reads in the season 1 build's `rPawnAIAction::load`.
#[derive(FieldTable)]
#[field_table(record = "cPawnAIActInter")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CPawnAIActInterS1 {
    #[field(name = "mNameID")]
    pub name_id: u32,
    #[field(
        name = "mpCmdInter",
        elements = "CPawnActInterActArrow, CPawnActInterActArrowChange, CPawnActInterActBindAnchor, CPawnActInterActChantS1, CPawnActInterActCircleCancel, CPawnActInterActElementArrow, CPawnActInterActElementChange, CPawnActInterActEnchant, CPawnActInterActLight, CPawnActInterActNo, CPawnActInterActProvoke, CPawnActInterActRapid, CPawnActInterAtkHerald, CPawnActInterAutoMotion, CPawnActInterBase, CPawnActInterBreak, CPawnActInterCliffClimb, CPawnActInterClimbBegin, CPawnActInterCommon, CPawnActInterDamage, CPawnActInterDisableMgr, CPawnActInterEnemyClimb, CPawnActInterEnemyClimbAttackS1, CPawnActInterEnemyClimbMoveS1, CPawnActInterEscape, CPawnActInterEscapeNotice, CPawnActInterFree, CPawnActInterGuard, CPawnActInterGuardCancel, CPawnActInterHold, CPawnActInterHoldWait, CPawnActInterIfLen, CPawnActInterLantern, CPawnActInterMove, CPawnActInterMoveEnergySpot, CPawnActInterMoveJump, CPawnActInterRecoverS1, CPawnActInterReload, CPawnActInterRot, CPawnActInterSearchCorePointS1, CPawnActInterStandOff, CPawnActInterStandOffHmEm, CPawnActInterTalkToPl, CPawnActInterWait, CPawnActInterWaitFootwork, CPawnActInterWarp"
    )]
    pub mp_cmd_inter: CPawnActInterBaseByDtiS1,
}

/// `cPawnAIAction`'s reads in `rPawnAIAction::load` (version 52): no `mUseRateFromStamina*`
/// rates between the stamina and support rates.
#[derive(FieldTable)]
#[field_table(record = "cPawnAIAction")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CPawnAIActionS1 {
    #[field(name = "mPawnActID", member_offset = 0x04)]
    pub pawn_act_id: u32,
    #[field(name = "mGroup", member_offset = 0x08)]
    pub group: t::Words,
    #[field(name = "mLifeFrame", member_offset = 0x18)]
    pub life_frame: t::F32,
    #[field(name = "mStandOffFrame", member_offset = 0x1c)]
    pub stand_off_frame: t::F32,
    #[field(name = "mPawnAIActComCtrlFlag", member_offset = 0x34)]
    pub pawn_ai_act_com_ctrl_flag: t::Words,
    #[field(name = "mPawnAIActComCtrlOrderID", member_offset = 0x38)]
    pub pawn_ai_act_com_ctrl_order_id: u32,
    #[field(name = "mPawnAIActCancelFlag", member_offset = 0x3c)]
    pub pawn_ai_act_cancel_flag: t::Words,
    #[field(name = "mpActInters", member_offset = 0x20, elements)]
    pub mp_act_inters: t::List<CPawnAIActInterS1>,
    #[field(name = "mPawnAIActComEnableFlag", member_offset = 0x44)]
    pub pawn_ai_act_com_enable_flag: t::Words,
    #[field(name = "mPawnAIActComDisableFlag", member_offset = 0x48)]
    pub pawn_ai_act_com_disable_flag: t::Words,
    #[field(name = "mProperTargetType", member_offset = 0x5c)]
    pub proper_target_type: u32,
    #[field(name = "mStaminaRateMin", member_offset = 0x60)]
    pub stamina_rate_min: t::F32,
    #[field(name = "mStaminaRateMax", member_offset = 0x64)]
    pub stamina_rate_max: t::F32,
    #[field(name = "mSupportHpRateMin", member_offset = 0x68)]
    pub support_hp_rate_min: t::F32,
    #[field(name = "mSupportHpRateMax", member_offset = 0x6c)]
    pub support_hp_rate_max: t::F32,
    #[field(name = "mSupportPawnActFlag", member_offset = 0x70)]
    pub support_pawn_act_flag: t::Words,
    #[field(name = "mEnableJobFlag", member_offset = 0x40)]
    pub enable_job_flag: u32,
    #[field(name = "mUseRate", member_offset = 0x4c)]
    pub use_rate: i32,
    #[field(name = "mUseRangeMin", member_offset = 0x50)]
    pub use_range_min: t::F32,
    #[field(name = "mUseRangeMax", member_offset = 0x54)]
    pub use_range_max: t::F32,
    #[field(name = "mEnableJobCharge", member_offset = 0x58)]
    pub enable_job_charge: u32,
    #[field(name = "mJustRangeActNo", member_offset = 0x78)]
    pub just_range_act_no: i32,
    #[field(name = "mJustRangeJob", member_offset = 0x7c)]
    pub just_range_job: i32,
    #[field(name = "mAIPawnGroupThinkID", member_offset = 0x74)]
    pub ai_pawn_group_think_id: u32,
}
