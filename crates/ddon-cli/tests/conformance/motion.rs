//! The motion and timeline classes: their files are counted by version status.

use crate::support::FamilyInfo;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &["rMotionList", "rScheduler"],
    ..FamilyInfo::NONE
};
