//! What the edit family adds to the whole folder's checks; its rows read the
//! client's files through the command line.

use crate::support::FamilyInfo;

// The edit classes, counted by version status and crossed to the PS4 layout and back.
pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &["rNpcEditData", "rCharacterEdit"],
    same_crossed: &["rNpcEditData", "rCharacterEdit"],
    ..FamilyInfo::NONE
};
