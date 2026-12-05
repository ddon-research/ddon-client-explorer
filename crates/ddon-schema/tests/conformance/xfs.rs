//! The standalone XFS classes: the 21 round-trip every one of their files (the whole folder's
//! check), and each one's files are counted by version status.

use crate::support::FamilyInfo;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    least: Some(("XFS", 21)),
    ..FamilyInfo::NONE
};
