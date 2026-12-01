//! The effect classes: their files are counted by version status.

use crate::support::FamilyInfo;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &["rEffectAnim", "rEffectList", "rEffectProvider"],
    ..FamilyInfo::NONE
};
