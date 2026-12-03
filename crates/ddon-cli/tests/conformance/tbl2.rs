//! The rTbl2 tables: every class with loose files that the generated table reads round-trips
//! every one of them (the whole folder's check), at least as many classes as below.

use crate::support::FamilyInfo;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    least: Some(("rTbl2", 160)),
    ..FamilyInfo::NONE
};
