//! Season 1 record and head structs for `rTbl2` classes whose wire layout differs from season 2.

mod attack;
mod params;
mod pawn;
mod pawn_action;
mod priority_think;
mod region;
mod tables;

pub use attack::CAttackParamS1;
pub use params::{CHumanEnemyParamS1, NJobParamCJobInfoS1};
pub use pawn::{CAIPawnAutoWordNodeS1, CAIPawnEmNodeS1, CAIPawnOrderParamS1};
pub use pawn_action::{
    CPawnAIActInterS1, CPawnAIActionS1, CPawnActInterActChantS1, CPawnActInterBaseByDtiS1,
    CPawnActInterDisableMgr, CPawnActInterEnemyClimbAttackS1, CPawnActInterEnemyClimbMoveS1,
    CPawnActInterRecoverS1, CPawnActInterSearchCorePointS1,
};
pub use priority_think::{
    CPrioThkCmdAddHiPrioEnemyS1, CPrioThkCmdAddPartyStaminaS1, CPrioThkCmdByDtiS1, CPrioThkCodeS1,
};
pub use region::{
    CChildRegionStatusParamListS1, CChildRegionStatusParamS1, CParentRegionStatusParamS1,
    CRegionBreakInfoS1,
};
pub use tables::{
    CAreaMasterSpotDataS1, CAreaMasterSpotDetailDataS1, CDmJobAdjParamS1, CDmLvPawnAdjParamS1,
    CEventParamS1, CJumpParamTblS1, CKeyCustomParamS1, COcdPriorityParamS1, CSpotItemDataS1,
    CWarpLocationS1, EventParamHeadS1,
};
