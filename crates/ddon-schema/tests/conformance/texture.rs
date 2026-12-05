//! What the texture family adds to the whole folder's checks; its rows read the
//! client's files through the command line.

use crate::support::FamilyInfo;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &["rRenderTargetTexture", "rTexture"],
    ..FamilyInfo::NONE
};
