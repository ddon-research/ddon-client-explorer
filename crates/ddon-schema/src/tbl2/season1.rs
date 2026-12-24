//! Season 1 record and head structs for `rTbl2` classes whose wire layout differs from season 2.

mod attack;
mod pawn;
mod region;
mod tables;

pub use attack::CAttackParamS1;
pub use pawn::{CAIPawnAutoWordNodeS1, CAIPawnEmNodeS1, CAIPawnOrderParamS1};
pub use region::{
    CChildRegionStatusParamListS1, CChildRegionStatusParamS1, CParentRegionStatusParamS1,
    CRegionBreakInfoS1,
};
pub use tables::{
    CAreaMasterSpotDataS1, CDmJobAdjParamS1, CDmLvPawnAdjParamS1, CEventParamS1, CJumpParamTblS1,
    CKeyCustomParamS1, COcdPriorityParamS1, CWarpLocationS1, EventParamHeadS1,
};
