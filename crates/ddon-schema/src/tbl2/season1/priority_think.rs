//! Season 1 `rPriorityThink` records: the code and the `cPrioThkCmd` classes the season 1
//! build registers.

use crate::core::{FieldTable, model};
use crate::tbl2::types as t;
use crate::tbl2::{
    CPrioThkCmd, CPrioThkCmdAddAnimalCoop, CPrioThkCmdAddAnimalProtect, CPrioThkCmdAddBase,
    CPrioThkCmdAddCoreNearTarget, CPrioThkCmdAddEnemy, CPrioThkCmdAddEnemyClimb,
    CPrioThkCmdAddEnemyHp, CPrioThkCmdAddEnemyRange, CPrioThkCmdAddEvaluation, CPrioThkCmdAddParty,
    CPrioThkCmdAddPartyAction, CPrioThkCmdAddPartyHp, CPrioThkCmdAddPartyHpForShift,
    CPrioThkCmdAddPartyOcd, CPrioThkCmdAddPartyStatus, CPrioThkCmdConCureSpot,
    CPrioThkCmdConEventOmElf, CPrioThkCmdConFollowArea, CPrioThkCmdConHealFountain,
    CPrioThkCmdConHealSpot, CPrioThkCmdConSpot, CPrioThkCmdFilTargetStatus, CPrioThkCmdIsAction,
    CPrioThkCmdIsAutoSituation, CPrioThkCmdIsBakuensen, CPrioThkCmdIsBase, CPrioThkCmdIsBattle,
    CPrioThkCmdIsBattleAct, CPrioThkCmdIsCanSetEmotion, CPrioThkCmdIsDamage, CPrioThkCmdIsDanger,
    CPrioThkCmdIsEnableArea, CPrioThkCmdIsEvaluation, CPrioThkCmdIsFollowEnable,
    CPrioThkCmdIsGuardBit, CPrioThkCmdIsHp, CPrioThkCmdIsLanternOff, CPrioThkCmdIsLanternOn,
    CPrioThkCmdIsMasterDead, CPrioThkCmdIsNotice, CPrioThkCmdIsOrder, CPrioThkCmdIsOtherFlag,
    CPrioThkCmdIsReload, CPrioThkCmdIsShl, CPrioThkCmdIsStageNo, CPrioThkCmdIsStageType,
    CPrioThkCmdIsStamina, CPrioThkCmdIsStandOffTime, CPrioThkCmdIsStatus,
    CPrioThkCmdIsStatusCounter, CPrioThkCmdIsStatusEx, CPrioThkCmdIsTalkWithPl,
    CPrioThkCmdIsTarget, CPrioThkCmdRetActGroup, CPrioThkCmdRetActInter,
    CPrioThkCmdRetActInterTarget, CPrioThkCmdRetCureAct, CPrioThkCmdRetDispersion,
    CPrioThkCmdRetEnemyTable, CPrioThkCmdRetFollow, CPrioThkCmdRetFreeParam, CPrioThkCmdRetGoto,
    CPrioThkCmdRetHealAct, CPrioThkCmdRetNoMoveJump, CPrioThkCmdRetOrder, CPrioThkCmdRetRouteInfo,
    CPrioThkCmdRetStaminaHealAct, CPrioThkCmdRetSupport,
};
use binrw::binrw;

/// `cPrioThkCmdAddHiPrioEnemy`'s reads in the season 1 build, with no `mRemoveFlgs`.
#[derive(FieldTable)]
#[field_table(record = "cPrioThkCmdAddHiPrioEnemy")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CPrioThkCmdAddHiPrioEnemyS1 {
    #[field(name = "mFilter")]
    pub filter: t::Bool,
}

/// `cPrioThkCmdAddPartyStamina`'s reads in the season 1 build, with no `mIgnoreTired`.
#[derive(FieldTable)]
#[field_table(record = "cPrioThkCmdAddPartyStamina")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CPrioThkCmdAddPartyStaminaS1 {
    #[field(name = "mFilter")]
    pub filter: t::Bool,
    #[field(name = "mTargetPartyFlag")]
    pub target_party_flag: u32,
    #[field(name = "mTargetRange")]
    pub target_range: t::F32,
    #[field(name = "mAddSortType")]
    pub add_sort_type: u32,
    #[field(name = "mStaminaRateMin")]
    pub stamina_rate_min: t::F32,
    #[field(name = "mStaminaRateMax")]
    pub stamina_rate_max: t::F32,
}

/// `cPrioThkCmd` or a class derived from it that the season 1 build registers, chosen by the
/// `u32` DTI id before its reads (`nDDOIO::readMtArrayEx`).
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum CPrioThkCmdByDtiS1 {
    /// `cPrioThkCmd`.
    #[brw(magic = 0x327f_d1f0_u32)]
    CPrioThkCmd(CPrioThkCmd),
    /// `cPrioThkCmdAddAnimalCoop`.
    #[brw(magic = 0x3620_bcf6_u32)]
    CPrioThkCmdAddAnimalCoop(CPrioThkCmdAddAnimalCoop),
    /// `cPrioThkCmdAddAnimalProtect`.
    #[brw(magic = 0x73ef_4a63_u32)]
    CPrioThkCmdAddAnimalProtect(CPrioThkCmdAddAnimalProtect),
    /// `cPrioThkCmdAddBase`.
    #[brw(magic = 0x2d8c_6813_u32)]
    CPrioThkCmdAddBase(CPrioThkCmdAddBase),
    /// `cPrioThkCmdAddCoreNearTarget`.
    #[brw(magic = 0x7ca0_6981_u32)]
    CPrioThkCmdAddCoreNearTarget(CPrioThkCmdAddCoreNearTarget),
    /// `cPrioThkCmdAddEnemy`.
    #[brw(magic = 0x177b_9da2_u32)]
    CPrioThkCmdAddEnemy(CPrioThkCmdAddEnemy),
    /// `cPrioThkCmdAddEnemyClimb`.
    #[brw(magic = 0x7923_e1f0_u32)]
    CPrioThkCmdAddEnemyClimb(CPrioThkCmdAddEnemyClimb),
    /// `cPrioThkCmdAddEnemyHp`.
    #[brw(magic = 0x7a2a_12d8_u32)]
    CPrioThkCmdAddEnemyHp(CPrioThkCmdAddEnemyHp),
    /// `cPrioThkCmdAddEnemyRange`.
    #[brw(magic = 0x370d_ecb3_u32)]
    CPrioThkCmdAddEnemyRange(CPrioThkCmdAddEnemyRange),
    /// `cPrioThkCmdAddEvaluation`.
    #[brw(magic = 0x2ee8_e911_u32)]
    CPrioThkCmdAddEvaluation(CPrioThkCmdAddEvaluation),
    /// `cPrioThkCmdAddHiPrioEnemy`.
    #[brw(magic = 0x3355_8939_u32)]
    CPrioThkCmdAddHiPrioEnemy(CPrioThkCmdAddHiPrioEnemyS1),
    /// `cPrioThkCmdAddParty`.
    #[brw(magic = 0x6571_89eb_u32)]
    CPrioThkCmdAddParty(CPrioThkCmdAddParty),
    /// `cPrioThkCmdAddPartyAction`.
    #[brw(magic = 0x4d7d_c417_u32)]
    CPrioThkCmdAddPartyAction(CPrioThkCmdAddPartyAction),
    /// `cPrioThkCmdAddPartyHp`.
    #[brw(magic = 0x414b_40e3_u32)]
    CPrioThkCmdAddPartyHp(CPrioThkCmdAddPartyHp),
    /// `cPrioThkCmdAddPartyHpForShift`.
    #[brw(magic = 0x3f56_645d_u32)]
    CPrioThkCmdAddPartyHpForShift(CPrioThkCmdAddPartyHpForShift),
    /// `cPrioThkCmdAddPartyOcd`.
    #[brw(magic = 0x173d_0ad4_u32)]
    CPrioThkCmdAddPartyOcd(CPrioThkCmdAddPartyOcd),
    /// `cPrioThkCmdAddPartyStamina`.
    #[brw(magic = 0x7456_e51e_u32)]
    CPrioThkCmdAddPartyStamina(CPrioThkCmdAddPartyStaminaS1),
    /// `cPrioThkCmdAddPartyStatus`.
    #[brw(magic = 0x71b1_2d99_u32)]
    CPrioThkCmdAddPartyStatus(CPrioThkCmdAddPartyStatus),
    /// `cPrioThkCmdConCureSpot`.
    #[brw(magic = 0x4f00_40c4_u32)]
    CPrioThkCmdConCureSpot(CPrioThkCmdConCureSpot),
    /// `cPrioThkCmdConEventOmElf`.
    #[brw(magic = 0x4241_81a3_u32)]
    CPrioThkCmdConEventOmElf(CPrioThkCmdConEventOmElf),
    /// `cPrioThkCmdConFollowArea`.
    #[brw(magic = 0x5de3_08ee_u32)]
    CPrioThkCmdConFollowArea(CPrioThkCmdConFollowArea),
    /// `cPrioThkCmdConHealFountain`.
    #[brw(magic = 0x4e25_333e_u32)]
    CPrioThkCmdConHealFountain(CPrioThkCmdConHealFountain),
    /// `cPrioThkCmdConHealSpot`.
    #[brw(magic = 0x7de6_d218_u32)]
    CPrioThkCmdConHealSpot(CPrioThkCmdConHealSpot),
    /// `cPrioThkCmdConSpot`.
    #[brw(magic = 0x63e2_154a_u32)]
    CPrioThkCmdConSpot(CPrioThkCmdConSpot),
    /// `cPrioThkCmdFilTargetStatus`.
    #[brw(magic = 0x03e5_37ba_u32)]
    CPrioThkCmdFilTargetStatus(CPrioThkCmdFilTargetStatus),
    /// `cPrioThkCmdIsAction`.
    #[brw(magic = 0x785c_c3ac_u32)]
    CPrioThkCmdIsAction(CPrioThkCmdIsAction),
    /// `cPrioThkCmdIsAutoSituation`.
    #[brw(magic = 0x644a_b7d9_u32)]
    CPrioThkCmdIsAutoSituation(CPrioThkCmdIsAutoSituation),
    /// `cPrioThkCmdIsBakuensen`.
    #[brw(magic = 0x62c5_3544_u32)]
    CPrioThkCmdIsBakuensen(CPrioThkCmdIsBakuensen),
    /// `cPrioThkCmdIsBase`.
    #[brw(magic = 0x0366_9abc_u32)]
    CPrioThkCmdIsBase(CPrioThkCmdIsBase),
    /// `cPrioThkCmdIsBattle`.
    #[brw(magic = 0x2c09_580a_u32)]
    CPrioThkCmdIsBattle(CPrioThkCmdIsBattle),
    /// `cPrioThkCmdIsBattleAct`.
    #[brw(magic = 0x6ec9_80b4_u32)]
    CPrioThkCmdIsBattleAct(CPrioThkCmdIsBattleAct),
    /// `cPrioThkCmdIsCanSetEmotion`.
    #[brw(magic = 0x51aa_273b_u32)]
    CPrioThkCmdIsCanSetEmotion(CPrioThkCmdIsCanSetEmotion),
    /// `cPrioThkCmdIsDamage`.
    #[brw(magic = 0x2e58_1b52_u32)]
    CPrioThkCmdIsDamage(CPrioThkCmdIsDamage),
    /// `cPrioThkCmdIsDanger`.
    #[brw(magic = 0x0985_2f4b_u32)]
    CPrioThkCmdIsDanger(CPrioThkCmdIsDanger),
    /// `cPrioThkCmdIsEnableArea`.
    #[brw(magic = 0x35da_479f_u32)]
    CPrioThkCmdIsEnableArea(CPrioThkCmdIsEnableArea),
    /// `cPrioThkCmdIsEvaluation`.
    #[brw(magic = 0x1e72_9821_u32)]
    CPrioThkCmdIsEvaluation(CPrioThkCmdIsEvaluation),
    /// `cPrioThkCmdIsFollowEnable`.
    #[brw(magic = 0x2cb6_80cd_u32)]
    CPrioThkCmdIsFollowEnable(CPrioThkCmdIsFollowEnable),
    /// `cPrioThkCmdIsGuardBit`.
    #[brw(magic = 0x0394_d035_u32)]
    CPrioThkCmdIsGuardBit(CPrioThkCmdIsGuardBit),
    /// `cPrioThkCmdIsHp`.
    #[brw(magic = 0x5feb_8bb6_u32)]
    CPrioThkCmdIsHp(CPrioThkCmdIsHp),
    /// `cPrioThkCmdIsLanternOff`.
    #[brw(magic = 0x5f3c_0d4d_u32)]
    CPrioThkCmdIsLanternOff(CPrioThkCmdIsLanternOff),
    /// `cPrioThkCmdIsLanternOn`.
    #[brw(magic = 0x5239_06f8_u32)]
    CPrioThkCmdIsLanternOn(CPrioThkCmdIsLanternOn),
    /// `cPrioThkCmdIsMasterDead`.
    #[brw(magic = 0x0c5a_390e_u32)]
    CPrioThkCmdIsMasterDead(CPrioThkCmdIsMasterDead),
    /// `cPrioThkCmdIsNotice`.
    #[brw(magic = 0x779d_0afc_u32)]
    CPrioThkCmdIsNotice(CPrioThkCmdIsNotice),
    /// `cPrioThkCmdIsOrder`.
    #[brw(magic = 0x5f0a_0018_u32)]
    CPrioThkCmdIsOrder(CPrioThkCmdIsOrder),
    /// `cPrioThkCmdIsOtherFlag`.
    #[brw(magic = 0x2863_a0f4_u32)]
    CPrioThkCmdIsOtherFlag(CPrioThkCmdIsOtherFlag),
    /// `cPrioThkCmdIsReload`.
    #[brw(magic = 0x1d28_816b_u32)]
    CPrioThkCmdIsReload(CPrioThkCmdIsReload),
    /// `cPrioThkCmdIsShl`.
    #[brw(magic = 0x7431_0489_u32)]
    CPrioThkCmdIsShl(CPrioThkCmdIsShl),
    /// `cPrioThkCmdIsStageNo`.
    #[brw(magic = 0x3c4b_beb8_u32)]
    CPrioThkCmdIsStageNo(CPrioThkCmdIsStageNo),
    /// `cPrioThkCmdIsStageType`.
    #[brw(magic = 0x352d_0268_u32)]
    CPrioThkCmdIsStageType(CPrioThkCmdIsStageType),
    /// `cPrioThkCmdIsStamina`.
    #[brw(magic = 0x28d0_ae1d_u32)]
    CPrioThkCmdIsStamina(CPrioThkCmdIsStamina),
    /// `cPrioThkCmdIsStandOffTime`.
    #[brw(magic = 0x4bc7_e791_u32)]
    CPrioThkCmdIsStandOffTime(CPrioThkCmdIsStandOffTime),
    /// `cPrioThkCmdIsStatus`.
    #[brw(magic = 0x4490_2a22_u32)]
    CPrioThkCmdIsStatus(CPrioThkCmdIsStatus),
    /// `cPrioThkCmdIsStatusCounter`.
    #[brw(magic = 0x2896_9405_u32)]
    CPrioThkCmdIsStatusCounter(CPrioThkCmdIsStatusCounter),
    /// `cPrioThkCmdIsStatusEx`.
    #[brw(magic = 0x2fd9_8928_u32)]
    CPrioThkCmdIsStatusEx(CPrioThkCmdIsStatusEx),
    /// `cPrioThkCmdIsTalkWithPl`.
    #[brw(magic = 0x0d1b_b8cb_u32)]
    CPrioThkCmdIsTalkWithPl(CPrioThkCmdIsTalkWithPl),
    /// `cPrioThkCmdIsTarget`.
    #[brw(magic = 0x79ff_60c2_u32)]
    CPrioThkCmdIsTarget(CPrioThkCmdIsTarget),
    /// `cPrioThkCmdRetActGroup`.
    #[brw(magic = 0x1d73_20cd_u32)]
    CPrioThkCmdRetActGroup(CPrioThkCmdRetActGroup),
    /// `cPrioThkCmdRetActInter`.
    #[brw(magic = 0x0c33_4967_u32)]
    CPrioThkCmdRetActInter(CPrioThkCmdRetActInter),
    /// `cPrioThkCmdRetActInterTarget`.
    #[brw(magic = 0x3aa2_3b18_u32)]
    CPrioThkCmdRetActInterTarget(CPrioThkCmdRetActInterTarget),
    /// `cPrioThkCmdRetCureAct`.
    #[brw(magic = 0x1ba3_241c_u32)]
    CPrioThkCmdRetCureAct(CPrioThkCmdRetCureAct),
    /// `cPrioThkCmdRetDispersion`.
    #[brw(magic = 0x296c_5aa3_u32)]
    CPrioThkCmdRetDispersion(CPrioThkCmdRetDispersion),
    /// `cPrioThkCmdRetEnemyTable`.
    #[brw(magic = 0x6e3d_7b0c_u32)]
    CPrioThkCmdRetEnemyTable(CPrioThkCmdRetEnemyTable),
    /// `cPrioThkCmdRetFollow`.
    #[brw(magic = 0x13b1_7456_u32)]
    CPrioThkCmdRetFollow(CPrioThkCmdRetFollow),
    /// `cPrioThkCmdRetFreeParam`.
    #[brw(magic = 0x04be_8131_u32)]
    CPrioThkCmdRetFreeParam(CPrioThkCmdRetFreeParam),
    /// `cPrioThkCmdRetGoto`.
    #[brw(magic = 0x42d2_0886_u32)]
    CPrioThkCmdRetGoto(CPrioThkCmdRetGoto),
    /// `cPrioThkCmdRetHealAct`.
    #[brw(magic = 0x403a_d0a5_u32)]
    CPrioThkCmdRetHealAct(CPrioThkCmdRetHealAct),
    /// `cPrioThkCmdRetNoMoveJump`.
    #[brw(magic = 0x4b21_97f1_u32)]
    CPrioThkCmdRetNoMoveJump(CPrioThkCmdRetNoMoveJump),
    /// `cPrioThkCmdRetOrder`.
    #[brw(magic = 0x4e58_6b74_u32)]
    CPrioThkCmdRetOrder(CPrioThkCmdRetOrder),
    /// `cPrioThkCmdRetRouteInfo`.
    #[brw(magic = 0x054c_e69e_u32)]
    CPrioThkCmdRetRouteInfo(CPrioThkCmdRetRouteInfo),
    /// `cPrioThkCmdRetStaminaHealAct`.
    #[brw(magic = 0x10e5_4be2_u32)]
    CPrioThkCmdRetStaminaHealAct(CPrioThkCmdRetStaminaHealAct),
    /// `cPrioThkCmdRetSupport`.
    #[brw(magic = 0x0070_04e5_u32)]
    CPrioThkCmdRetSupport(CPrioThkCmdRetSupport),
}

/// `cPrioThkCode`'s reads in `rPriorityThink::load` (version 40).
#[derive(FieldTable)]
#[field_table(record = "cPrioThkCode")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CPrioThkCodeS1 {
    #[field(
        name = "mCommands",
        member_offset = 0x04,
        elements = "CPrioThkCmd, CPrioThkCmdAddAnimalCoop, CPrioThkCmdAddAnimalProtect, CPrioThkCmdAddBase, CPrioThkCmdAddCoreNearTarget, CPrioThkCmdAddEnemy, CPrioThkCmdAddEnemyClimb, CPrioThkCmdAddEnemyHp, CPrioThkCmdAddEnemyRange, CPrioThkCmdAddEvaluation, CPrioThkCmdAddHiPrioEnemyS1, CPrioThkCmdAddParty, CPrioThkCmdAddPartyAction, CPrioThkCmdAddPartyHp, CPrioThkCmdAddPartyHpForShift, CPrioThkCmdAddPartyOcd, CPrioThkCmdAddPartyStaminaS1, CPrioThkCmdAddPartyStatus, CPrioThkCmdConCureSpot, CPrioThkCmdConEventOmElf, CPrioThkCmdConFollowArea, CPrioThkCmdConHealFountain, CPrioThkCmdConHealSpot, CPrioThkCmdConSpot, CPrioThkCmdFilTargetStatus, CPrioThkCmdIsAction, CPrioThkCmdIsAutoSituation, CPrioThkCmdIsBakuensen, CPrioThkCmdIsBase, CPrioThkCmdIsBattle, CPrioThkCmdIsBattleAct, CPrioThkCmdIsCanSetEmotion, CPrioThkCmdIsDamage, CPrioThkCmdIsDanger, CPrioThkCmdIsEnableArea, CPrioThkCmdIsEvaluation, CPrioThkCmdIsFollowEnable, CPrioThkCmdIsGuardBit, CPrioThkCmdIsHp, CPrioThkCmdIsLanternOff, CPrioThkCmdIsLanternOn, CPrioThkCmdIsMasterDead, CPrioThkCmdIsNotice, CPrioThkCmdIsOrder, CPrioThkCmdIsOtherFlag, CPrioThkCmdIsReload, CPrioThkCmdIsShl, CPrioThkCmdIsStageNo, CPrioThkCmdIsStageType, CPrioThkCmdIsStamina, CPrioThkCmdIsStandOffTime, CPrioThkCmdIsStatus, CPrioThkCmdIsStatusCounter, CPrioThkCmdIsStatusEx, CPrioThkCmdIsTalkWithPl, CPrioThkCmdIsTarget, CPrioThkCmdRetActGroup, CPrioThkCmdRetActInter, CPrioThkCmdRetActInterTarget, CPrioThkCmdRetCureAct, CPrioThkCmdRetDispersion, CPrioThkCmdRetEnemyTable, CPrioThkCmdRetFollow, CPrioThkCmdRetFreeParam, CPrioThkCmdRetGoto, CPrioThkCmdRetHealAct, CPrioThkCmdRetNoMoveJump, CPrioThkCmdRetOrder, CPrioThkCmdRetRouteInfo, CPrioThkCmdRetStaminaHealAct, CPrioThkCmdRetSupport"
    )]
    pub commands: t::List<CPrioThkCmdByDtiS1>,
    #[field(name = "mPrio", member_offset = 0x18)]
    pub prio: i32,
    #[field(name = "mID", member_offset = 0x1c)]
    pub id: u32,
    #[field(name = "mDisableOrder", member_offset = 0x20)]
    pub disable_order: t::Words,
    #[field(name = "mDisableTypeFlag", member_offset = 0x40)]
    pub disable_type_flag: t::Words,
    #[field(name = "mCodeFlag", member_offset = 0x44)]
    pub code_flag: u32,
}
